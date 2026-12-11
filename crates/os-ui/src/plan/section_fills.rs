//! Independently tessellated solids in deterministic section compositing order.
use super::*;
use os_geometry::{
    Mesh, SurfaceIdentity,
    elevation::{ELEVATION_TOLERANCE, ElevationSegment, FacadeVolume, project_section},
    section::{CutContour, MAX_SECTION_INPUT_TRIANGLES, MAX_SECTION_INPUT_VERTICES},
};
use os_render::plan::PlanSectionFill;

// Fills paint in key order. Native cut materials take precedence on coincident cuts.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum FillOrigin {
    Linked,
    Native,
}

#[derive(Default)]
pub(super) struct SectionFills {
    groups: BTreeMap<(FillOrigin, u8, Id), Vec<PlanSectionFill>>,
    triangle_count: usize,
    cut_crop: Option<PlanCrop>,
    projection: Option<FacadeVolume>,
    meshes: Vec<(Id, Mesh)>,
    mesh_triangles: usize,
    mesh_vertices: usize,
}

impl SectionFills {
    pub(super) fn new(projection: Option<FacadeVolume>) -> Self {
        Self {
            projection,
            ..Self::default()
        }
    }

    pub(super) fn with_cut_crop(mut self, crop: Option<PlanCrop>) -> Self {
        self.cut_crop = crop;
        self
    }

    /// Group order: structure, curtain components, opening fillings, railings.
    /// Ring parity is evaluated within this mesh only, before line seam removal.
    pub(super) fn capture(
        &mut self,
        group: u8,
        entity: Id,
        surface: os_geometry::SurfaceIdentity,
        mesh: &Mesh,
        plane: os_geometry::section::VerticalSectionPlane,
    ) -> Result<Vec<CutContour>> {
        self.record_projection(entity, surface, mesh)?;
        let contours = match self.cut_crop {
            Some(crop) => os_geometry::section::vertical_section_in_crop(mesh, plane, crop)?,
            None => os_geometry::section::vertical_section(mesh, plane)?,
        };
        if !contours.is_empty() && section_plane_crosses_component(mesh, plane)? {
            let remaining = os_geometry::section::MAX_SECTION_FILL_TRIANGLES
                .checked_sub(self.triangle_count)
                .ok_or_else(|| os_core::Error::Invalid("section fill budget exhausted".into()))?;
            let triangles = os_geometry::section::tessellate_contours(&contours, remaining)?;
            self.triangle_count = self
                .triangle_count
                .checked_add(triangles.len())
                .ok_or_else(|| {
                    os_core::Error::Invalid("section fill triangle count overflow".into())
                })?;
            let components = self
                .groups
                .entry((FillOrigin::Native, group, entity))
                .or_default();
            components.push(PlanSectionFill {
                entity,
                component: u32::try_from(components.len()).map_err(|_| {
                    os_core::Error::Invalid("section fill component count overflow".into())
                })?,
                surface,
                triangles,
            });
        }
        Ok(contours)
    }

    pub(super) fn record_projection(
        &mut self,
        entity: Id,
        surface: SurfaceIdentity,
        mesh: &Mesh,
    ) -> Result<()> {
        if let Some(volume) = self.projection {
            // Reject certified bounds before allocation or aggregate charging.
            // Depth is positive away from the viewer, unlike solver Z.
            let sign = if volume.left_side { -1.0 } else { 1.0 };
            let mut min = [f64::INFINITY; 3];
            let mut max = [f64::NEG_INFINITY; 3];
            for v in &mesh.vertices {
                let x = v.x - volume.origin.x;
                let y = v.y - volume.origin.y;
                let local = [
                    x * volume.axis.x + y * volume.axis.y,
                    v.z,
                    sign * (-x * volume.axis.y + y * volume.axis.x),
                ];
                for axis in 0..3 {
                    min[axis] = min[axis].min(local[axis]);
                    max[axis] = max[axis].max(local[axis]);
                }
            }
            if [
                (volume.bounds.min_station, volume.bounds.max_station),
                (volume.bounds.bottom_elevation, volume.bounds.top_elevation),
                (volume.near, volume.far),
            ]
            .into_iter()
            .enumerate()
            .any(|(axis, (lo, hi))| {
                max[axis] < lo - ELEVATION_TOLERANCE || min[axis] > hi + ELEVATION_TOLERANCE
            }) {
                return Ok(());
            }
            // Bound the source retained for preparation. The visibility budget
            // is charged only after conservative per-triangle rejection.
            self.mesh_triangles = self.mesh_triangles.saturating_add(mesh.triangles.len());
            self.mesh_vertices = self.mesh_vertices.saturating_add(mesh.vertices.len());
            ensure(
                self.mesh_vertices <= MAX_SECTION_INPUT_VERTICES,
                "Section incomplete: projection vertex budget exceeded",
            )?;
            ensure(
                self.mesh_triangles <= MAX_SECTION_INPUT_TRIANGLES,
                "Section incomplete: projection triangle budget exceeded",
            )?;
            let mut source = mesh.clone();
            if source.surfaces.is_empty() {
                source.surfaces = vec![surface; source.triangles.len()];
            }
            self.meshes.push((entity, source));
        }
        Ok(())
    }

    pub(super) fn has_projection(&self) -> bool {
        self.projection.is_some()
    }

    pub(super) fn owners(&self) -> impl Iterator<Item = Id> + '_ {
        self.groups
            .keys()
            .map(|(_, _, id)| *id)
            .chain(self.meshes.iter().map(|(id, _)| *id))
    }

    pub(super) fn cut_materials(&self) -> impl Iterator<Item = Id> + '_ {
        self.groups
            .values()
            .flatten()
            .filter_map(|fill| fill.surface.material)
    }

    pub(super) fn surfaces(&self) -> impl Iterator<Item = SurfaceIdentity> + '_ {
        self.groups
            .values()
            .flatten()
            .map(|fill| fill.surface)
            .chain(
                self.meshes
                    .iter()
                    .flat_map(|(_, mesh)| mesh.surfaces.iter().copied()),
            )
    }

    pub(super) fn merge_placed(
        &mut self,
        source: Self,
        ids: &BTreeMap<Id, Id>,
        remap_surface: impl Fn(SurfaceIdentity) -> SurfaceIdentity,
        basis: HorizontalBasis,
        z: f64,
    ) -> Result<()> {
        self.mesh_vertices += source.mesh_vertices;
        self.mesh_triangles += source.mesh_triangles;
        self.triangle_count += source.triangle_count;
        ensure(
            self.mesh_vertices <= MAX_SECTION_INPUT_VERTICES
                && self.mesh_triangles <= MAX_SECTION_INPUT_TRIANGLES,
            "combined section projection mesh budget exceeded",
        )?;
        ensure(
            self.triangle_count <= os_geometry::section::MAX_SECTION_FILL_TRIANGLES,
            "combined section cut fill budget exceeded",
        )?;
        for (entity, mut mesh) in source.meshes {
            for v in &mut mesh.vertices {
                let xy = basis.plane_to_world(Point2::new(v.x, v.y))?;
                v.x = xy.x;
                v.y = xy.y;
                v.z += z;
            }
            for surface in &mut mesh.surfaces {
                *surface = remap_surface(*surface);
            }
            self.meshes.push((ids[&entity], mesh));
        }
        for ((_, group, entity), mut components) in source.groups {
            let placed = ids[&entity];
            for fill in &mut components {
                fill.entity = placed;
                fill.surface = remap_surface(fill.surface);
                for vertex in fill.triangles.iter_mut().flatten() {
                    vertex.y += z;
                }
            }
            self.groups
                .insert((FillOrigin::Linked, group, placed), components);
        }
        Ok(())
    }

    pub(super) fn finish(self) -> Vec<PlanSectionFill> {
        self.groups.into_values().flatten().collect()
    }
    pub(super) fn surface(&self, entity: Id) -> Option<SurfaceIdentity> {
        self.groups
            .iter()
            .find(|((_, _, id), _)| *id == entity)
            .and_then(|(_, fills)| fills.first())
            .map(|f| f.surface)
    }

    pub(super) fn projected(&self) -> Result<Vec<ElevationSegment>> {
        let Some(volume) = self.projection else {
            return Ok(Vec::new());
        };
        let source = project_section(&self.meshes, volume)?;
        let masks = self
            .groups
            .values()
            .flatten()
            .flat_map(|f| f.triangles.iter())
            .copied()
            .collect::<Vec<_>>();
        os_geometry::section::mask_projected_segments(source, &masks)
    }
}

pub(super) fn material_surface(material: Option<Id>) -> SurfaceIdentity {
    SurfaceIdentity {
        layer: None,
        material,
    }
}

#[cfg(test)]
#[path = "section_projection_tests.rs"]
mod tests;
