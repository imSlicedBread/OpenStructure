//! Frozen opening fillings, cut independently from their host and one another.
use super::*;
use os_geometry::{SurfaceIdentity, section::VerticalSectionPlane};
use os_model::{Model, ResolvedOpening, WallParams};
use os_render::plan::PlanLine;

// Reserve a feature range even for components rejected by the crop.
const FEATURES_PER_COMPONENT: usize = 256;

pub(super) struct SectionOpening {
    demolition_outline: bool,
    entity: Id,
    parameters: ResolvedOpening,
    host: WallParams,
    elevation: f64,
}

impl SectionOpening {
    pub(super) fn capture(
        model: &Model,
        building: Option<Id>,
        included: impl Fn(Id) -> bool,
        demolition_phase: Option<Id>,
    ) -> Result<Vec<Self>> {
        let mut sources = Vec::new();
        for opening in model.openings.values() {
            let demolition_outline = !included(opening.id());
            if demolition_outline {
                let Some(target) = demolition_phase else {
                    continue;
                };
                if !included(opening.parameters.host)
                    || model.phase_status(opening.id(), target)?
                        != os_model::PhaseStatus::Demolished
                {
                    continue;
                }
            }
            let host = model.resolve_wall(opening.parameters.host)?.parameters;
            let level = &model.levels[&host.level].parameters;
            if building.is_some_and(|id| level.building != id) {
                continue;
            }
            let parameters = model.resolve_opening(&opening.parameters)?;
            parameters.validate_host(&host)?;
            sources.push(Self {
                demolition_outline,
                entity: opening.id(),
                parameters,
                host,
                elevation: level.elevation,
            });
            ensure(
                sources.len() <= MAX_PLAN_ELEMENTS,
                "section opening source limit exceeded",
            )?;
        }
        Ok(sources)
    }
}

pub(super) fn append_contours(
    openings: Vec<SectionOpening>,
    plane: VerticalSectionPlane,
    crop: Option<PlanCrop>,
    lines: &mut BTreeMap<Id, Vec<PlanLine>>,
    surfaces: &mut BTreeMap<(Id, u32), SurfaceIdentity>,
    raw_segment_count: &mut usize,
    fills: &mut SectionFills,
) -> Result<std::collections::BTreeSet<Id>> {
    let mut demolished = std::collections::BTreeSet::new();
    let mut component_count = 0usize;
    for opening in openings {
        let solids = os_geometry::openings::component_solids(
            &opening.parameters,
            &opening.host,
            opening.elevation,
        )?;
        component_count = component_count.saturating_add(solids.len());
        ensure(
            component_count <= MAX_PLAN_ELEMENTS,
            "section opening component limit exceeded",
        )?;
        ensure(
            !lines.contains_key(&opening.entity),
            "duplicate section source identity",
        )?;
        let output = lines.entry(opening.entity).or_default();
        for (component_index, solid) in solids.into_iter().enumerate() {
            // A supporting plane has no area of cut. This matches other native
            // components and avoids treating a tangent as an opening filling.
            if !section_plane_crosses_component(&solid, plane)? {
                if !opening.demolition_outline {
                    fills.record_projection(
                        opening.entity,
                        solid.surfaces.first().copied().unwrap_or_default(),
                        &solid,
                    )?;
                }
                continue;
            }
            let mut edges = Vec::new();
            let surface = solid.surfaces.first().copied().unwrap_or_default();
            let contours = if opening.demolition_outline {
                match crop {
                    Some(crop) => {
                        os_geometry::section::vertical_section_in_crop(&solid, plane, crop)?
                    }
                    None => os_geometry::section::vertical_section(&solid, plane)?,
                }
            } else {
                fills.capture(2, opening.entity, surface, &solid, plane)?
            };
            add_section_contours(&mut edges, contours, raw_segment_count)?;
            let edges = reduce_section_edges(edges)?;
            ensure(
                edges.len() <= FEATURES_PER_COMPONENT,
                "opening component exceeds cut segment limit",
            )?;
            for (edge_index, segment) in edges.into_iter().enumerate() {
                let feature = u32::try_from(component_index * FEATURES_PER_COMPONENT + edge_index)
                    .map_err(|_| {
                        os_core::Error::Invalid("opening section feature overflow".into())
                    })?;
                output.push(PlanLine {
                    entity: opening.entity,
                    feature,
                    start: segment.start,
                    end: segment.end,
                    role: PlanRole::Cut,
                });
                surfaces.insert((opening.entity, feature), surface);
            }
        }
        if opening.demolition_outline && !output.is_empty() {
            demolished.insert(opening.entity);
        }
    }
    Ok(demolished)
}

// Projection is painted before fills and cut strokes. Remove only coincident
// fragments from the historical ink so it cannot overpaint a physical edge.
pub(super) fn keep_projection_foremost(
    lines: &mut BTreeMap<Id, Vec<PlanLine>>,
    demolished: &std::collections::BTreeSet<Id>,
    surfaces: &mut BTreeMap<(Id, u32), SurfaceIdentity>,
    work: &mut usize,
    mut line_count: usize,
) -> Result<()> {
    let projected: Vec<_> = lines
        .values()
        .flatten()
        .filter(|l| l.role == PlanRole::Projected)
        .map(|l| (l.start, l.end))
        .collect();
    if projected.is_empty() {
        return Ok(());
    }
    for &id in demolished {
        let edges = lines.get_mut(&id).expect("captured demolition edges");
        let mut next_feature = edges.iter().map(|l| l.feature).max().unwrap_or(0) + 1;
        let original = std::mem::take(edges);
        line_count -= original.len();
        for line in original {
            let mut pieces = vec![(line.start, line.end)];
            for &edge in &projected {
                if pieces.is_empty() {
                    break;
                }
                pieces = subtract_section_overlap(pieces, edge, work)?;
            }
            line_count = line_count.saturating_add(pieces.len());
            ensure(
                line_count <= MAX_PLAN_ELEMENTS,
                "Section incomplete: combined line budget exceeded",
            )?;
            let surface = surfaces.remove(&(id, line.feature)).unwrap_or_default();
            for (index, (start, end)) in pieces.into_iter().enumerate() {
                let feature = if index == 0 {
                    line.feature
                } else {
                    let feature = next_feature;
                    next_feature += 1;
                    feature
                };
                edges.push(PlanLine {
                    start,
                    end,
                    feature,
                    ..line.clone()
                });
                surfaces.insert((id, feature), surface);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "opening_section_tests.rs"]
mod tests;
