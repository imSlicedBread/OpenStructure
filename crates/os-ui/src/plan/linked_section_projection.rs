//! Capture accepted placements independently, then merge their physical geometry before visibility.
use super::*;
use os_render::plan::{PlanLine, PlanRampItem, PlanStairItem};
use std::collections::BTreeSet;

pub(super) struct FrozenSectionLink {
    instance: Id,
    pub(super) label: String,
    basis: HorizontalBasis,
    host_axis: Point2,
    z: f64,
    snapshot: PreparedSectionSnapshot,
}

impl PreparedSectionSnapshot {
    pub(super) fn freeze_section_links(&mut self, host: &Editor, target: Id) -> Result<()> {
        let model = host.document.model();
        let mut elements = self.element_count();
        let mut curtains = self.curtain_component_count();
        let mut railings = self.railing_member_count();
        for placement in host.checked_section_link_placements()? {
            let params = &placement.params;
            let label = placement.label;
            let capture = || -> Result<FrozenSectionLink> {
                let source = placement.editor;
                let source_model = source.document.model();
                os_model::validate_project_link_phase_map(model, source_model, &params.phase_map)?;
                let phase = *params.phase_map.get(&target).ok_or_else(|| {
                    os_core::Error::Invalid(format!("No source mapping for section phase {target}"))
                })?;
                let [x, y, z] = params.translation;
                let basis = HorizontalBasis {
                    origin: Point2::new(x, y),
                    rotation: params.yaw,
                };
                let mut settings = self.settings;
                let span = settings.start.distance(settings.end);
                let host_axis = Point2::new(
                    (settings.end.x - settings.start.x) / span,
                    (settings.end.y - settings.start.y) / span,
                );
                settings.start = basis.world_to_plane(settings.start)?;
                settings.end = basis.world_to_plane(settings.end)?;
                settings.bottom_elevation -= z;
                settings.top_elevation -= z;
                settings.phase = os_model::SectionPhase::Pinned { phase };
                settings.validate()?;
                let mut context = self.source.context;
                context.range = context.range.at_level(-z)?;
                if let Some(crop) = &mut context.crop {
                    crop.min.y -= z;
                    crop.max.y -= z;
                    crop.validate()?;
                }
                let snapshot = source.capture_section(context, settings, Some(phase), None)?;
                Ok(FrozenSectionLink {
                    instance: placement.instance,
                    label: label.clone(),
                    basis,
                    host_axis,
                    z,
                    snapshot,
                })
            };
            let link = capture()
                .map_err(|e| os_core::Error::Invalid(format!("Section link {label}: {e}")))?;
            elements += link.snapshot.element_count();
            curtains += link.snapshot.curtain_component_count();
            railings += link.snapshot.railing_member_count();
            ensure(
                elements <= MAX_PLAN_ELEMENTS
                    && curtains <= MAX_PLAN_ELEMENTS
                    && railings <= MAX_PLAN_ELEMENTS,
                format!("Section link {label}: combined section source budget exceeded"),
            )?;
            self.links.push(link);
        }
        Ok(())
    }

    fn element_count(&self) -> usize {
        self.walls.len()
            + self.openings.len()
            + self.floors.len()
            + self.ceilings.len()
            + self.stairs.len()
            + self.ramps.len()
            + self.curtains.len()
            + self.railing_members.len()
            + self.roofs.len()
            + self.columns.len()
            + self.casework.len()
    }

    fn curtain_component_count(&self) -> usize {
        self.curtains
            .iter()
            .map(|(_, parts)| parts.len())
            .sum::<usize>()
    }

    fn railing_member_count(&self) -> usize {
        self.railing_members.values().map(Vec::len).sum()
    }
}

pub(super) struct RawSection {
    pub(super) context: PlanContext,
    pub(super) fills: SectionFills,
    pub(super) lines: BTreeMap<Id, Vec<PlanLine>>,
    pub(super) line_surfaces: BTreeMap<(Id, u32), os_geometry::SurfaceIdentity>,
    pub(super) demolished: BTreeSet<Id>,
    pub(super) stair_lines: Vec<PlanStairItem>,
    pub(super) ramp_lines: Vec<PlanRampItem>,
    pub(super) raw_segment_count: usize,
    pub(super) line_count: usize,
    pub(super) foreign: BTreeSet<Id>,
}

impl RawSection {
    pub(super) fn merge_links(
        &mut self,
        links: Vec<FrozenSectionLink>,
        reserved: impl Iterator<Item = Id>,
        colors: &mut BTreeMap<Id, [u8; 3]>,
        patterns: &mut BTreeMap<Id, os_model::MaterialPatternParams>,
    ) -> Result<()> {
        if links.is_empty() {
            return Ok(());
        }
        let mut occupied: BTreeSet<_> = self
            .lines
            .keys()
            .copied()
            .chain(self.fills.owners())
            .chain(self.stair_lines.iter().map(|item| item.entity))
            .chain(self.ramp_lines.iter().map(|item| item.entity))
            .chain(
                self.fills
                    .surfaces()
                    .chain(self.line_surfaces.values().copied())
                    .flat_map(|surface| [surface.material, surface.layer].into_iter().flatten()),
            )
            .chain(colors.keys().copied())
            .chain(reserved)
            .chain(links.iter().map(|link| link.instance))
            .collect();
        for link in links {
            let FrozenSectionLink {
                instance,
                label,
                basis,
                host_axis,
                z,
                mut snapshot,
            } = link;
            let source_colors = std::mem::take(&mut snapshot.material_colors);
            let mut source_patterns = std::mem::take(&mut snapshot.material_patterns);
            let result = snapshot.into_raw_section().and_then(|mut raw| {
                // CutOnly stores native stair and ramp contours in dedicated drawing items.
                // Transfer just the source contours; their count is already in raw.line_count.
                for (id, edges) in raw
                    .stair_lines
                    .into_iter()
                    .map(|item| (item.entity, item.lines))
                    .chain(
                        raw.ramp_lines
                            .into_iter()
                            .map(|item| (item.entity, item.lines)),
                    )
                {
                    ensure(
                        raw.lines.insert(id, edges).is_none(),
                        "duplicate linked cut identity",
                    )?;
                }
                let source_ids: BTreeSet<_> = raw
                    .lines
                    .keys()
                    .copied()
                    .chain(raw.fills.owners())
                    .collect();
                let mut ids = BTreeMap::new();
                for source in source_ids {
                    let synthetic = placed_id(instance, source, PlacedKind::Entity, &mut occupied)?;
                    ids.insert(source, synthetic);
                    self.foreign.insert(synthetic);
                }
                self.raw_segment_count += raw.raw_segment_count;
                self.line_count += raw.line_count;
                ensure(
                    self.raw_segment_count <= MAX_PLAN_ELEMENTS
                        && self.line_count <= MAX_PLAN_ELEMENTS,
                    "combined section cut segment budget exceeded",
                )?;
                let mut materials = BTreeMap::new();
                let mut layers = BTreeMap::new();
                for surface in raw.fills.surfaces() {
                    if let Some(id) = surface.layer
                        && let std::collections::btree_map::Entry::Vacant(slot) = layers.entry(id)
                    {
                        slot.insert(placed_id(instance, id, PlacedKind::Layer, &mut occupied)?);
                    }
                    if let Some(id) = surface.material
                        && let std::collections::btree_map::Entry::Vacant(slot) =
                            materials.entry(id)
                    {
                        let placed = placed_id(instance, id, PlacedKind::Material, &mut occupied)?;
                        slot.insert(placed);
                        let color = source_colors.get(&id).ok_or_else(|| {
                            os_core::Error::Invalid(format!("Missing linked section material {id}"))
                        })?;
                        colors.insert(placed, *color);
                    }
                }
                // Only cut materials contribute hatches. A projection-only material does not
                // consume a pattern assignment or require an origin in the host section.
                for id in raw.fills.cut_materials() {
                    if let Some(mut pattern) = source_patterns.remove(&id) {
                        place_pattern(&mut pattern, basis, z, host_axis)?;
                        patterns.insert(materials[&id], pattern);
                    }
                }
                self.fills.merge_placed(
                    raw.fills,
                    &ids,
                    |s| os_geometry::SurfaceIdentity {
                        material: s.material.map(|id| materials[&id]),
                        layer: s.layer.map(|id| layers[&id]),
                    },
                    basis,
                    z,
                )?;
                for (source, mut edges) in raw.lines {
                    let entity = ids[&source];
                    for edge in &mut edges {
                        edge.entity = entity;
                        edge.start.y += z;
                        edge.end.y += z;
                    }
                    self.lines.insert(entity, edges);
                }
                Ok(())
            });
            result.map_err(|e| os_core::Error::Invalid(format!("Section link {label}: {e}")))?;
        }
        Ok(())
    }
}

fn place_pattern(
    pattern: &mut os_model::MaterialPatternParams,
    basis: HorizontalBasis,
    z: f64,
    axis: Point2,
) -> Result<()> {
    let [x, y, origin_z] = pattern.origin;
    let xy = basis.plane_to_world(Point2::new(x, y))?;
    pattern.origin = [xy.x, xy.y, origin_z + z];
    if pattern.origin.iter().any(|value| value.abs() > 1_000_000.0) {
        // A valid source pattern may have an anchor far from its cut geometry.
        // Rebase by whole hatch spacings along the pattern normal so the same
        // infinite family fits the host's bounded pattern-origin representation.
        let (sin, cos) = pattern.angle_degrees.to_radians().sin_cos();
        let normal = [-sin * axis.x, -sin * axis.y, cos];
        let coordinate = (0..3)
            .max_by(|&a, &b| normal[a].abs().total_cmp(&normal[b].abs()))
            .expect("the pattern normal has three coordinates");
        let phase: f64 = normal
            .iter()
            .zip(pattern.origin)
            .map(|(n, value)| n * value)
            .sum();
        pattern.origin = [0.0; 3];
        pattern.origin[coordinate] = phase.rem_euclid(pattern.spacing) / normal[coordinate];
    }
    pattern.validate()
}

#[derive(Clone, Copy)]
enum PlacedKind {
    Entity,
    Material,
    Layer,
}

fn placed_id(
    instance: Id,
    source: Id,
    kind: PlacedKind,
    occupied: &mut BTreeSet<Id>,
) -> Result<Id> {
    let mut key = [0u8; 37];
    key[36] = kind as u8;
    key[..16].copy_from_slice(instance.0.as_bytes());
    key[16..32].copy_from_slice(source.0.as_bytes());
    for nonce in 0u32..=u32::MAX {
        key[32..36].copy_from_slice(&nonce.to_be_bytes());
        // Preserve the original entity namespace and its deterministic fill ordering.
        let digest = match kind {
            PlacedKind::Entity => os_model::sha256(&key[..36]),
            PlacedKind::Material | PlacedKind::Layer => os_model::sha256(&key),
        };
        // Unassigned native layers derive their display swatch from the first three UUID bytes.
        let hex = if matches!(kind, PlacedKind::Layer) {
            format!("{}{}", &source.0.simple().to_string()[..6], &digest[6..32])
        } else {
            digest[..32].to_owned()
        };
        let id = Id(hex.parse().map_err(|_| {
            os_core::Error::Invalid("Invalid section placement UUID digest".into())
        })?);
        if !id.0.is_nil() && occupied.insert(id) {
            return Ok(id);
        }
    }
    Err(os_core::Error::Invalid(
        "Section placement identity exhausted".into(),
    ))
}
