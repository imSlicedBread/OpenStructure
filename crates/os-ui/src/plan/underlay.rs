//! Derive a second horizontal band from the current view's frozen physical
//! inputs. Do not resolve another view, duplicate annotations or run plugins.
use super::*;
use os_model::{PlanUnderlay, UnderlayDirection};
use std::collections::BTreeSet;

pub(super) struct Band {
    pub context: PlanContext,
    pub upwards: bool,
    pub ceilings: Vec<(Id, os_model::CeilingParams, f64)>,
    base: Id,
    levels: BTreeSet<Id>,
    components: BTreeMap<Id, Vec<os_render::plan::PlanLine>>,
    count: usize,
}

impl Band {
    pub fn new(
        model: &os_model::Model,
        active: PlanContext,
        level: Id,
        setting: PlanUnderlay,
    ) -> Result<Box<Self>> {
        let (base, limit) = setting.limits(model, level)?;
        let building = model.levels[&level].parameters.building;
        let levels = model
            .levels
            .values()
            .filter(|l| l.parameters.building == building)
            .map(|l| l.id())
            .collect();
        let upwards = setting.direction == UnderlayDirection::LookUp;
        // Reuse the physical cut heights of a new floor or reflected ceiling
        // plan. The saved level boundaries replace its top and depth limits.
        let top = limit.unwrap_or(f64::MAX);
        let nominal = if upwards {
            PlanSettings::reflected_ceiling()
        } else {
            PlanSettings::default()
        };
        let h = nominal.range.at_level_for_view(nominal.view_type, base)?;
        let range = PlanRange {
            top,
            cut: h.cut.min(top),
            bottom: h.bottom.min(top),
            depth: base,
        };
        range.validate()?;
        let context = PlanContext {
            range,
            crop: None,
            annotation_crop: None,
            show_extensions: false,
            ..active
        };
        Ok(Box::new(Self {
            base: setting.base,
            levels,
            upwards,
            context,
            ceilings: Vec::new(),
            components: BTreeMap::new(),
            count: 0,
        }))
    }
    pub fn add(&mut self, id: Id, segments: Vec<os_render::plan::PlanLine>) -> Result<()> {
        self.count = self.count.saturating_add(segments.len());
        ensure(
            self.count <= MAX_PLAN_ELEMENTS,
            "Curtain and railing underlay limit exceeded",
        )?;
        self.components.insert(id, segments);
        Ok(())
    }

    /// Runs on the same bounded worker as the active drawing. Preserve
    /// physical cuts, joined edges, category visibility and phase filtering.
    pub fn project(self, active: &PlanSnapshot) -> Result<PlanDrawing> {
        let here = |level| self.levels.contains(&level);
        let hosts: BTreeMap<_, _> = active
            .opening_symbol_hosts
            .iter()
            .filter(|(_, (p, _))| here(p.level))
            .map(|(&id, p)| (id, p.clone()))
            .collect();
        let wall_ids: BTreeSet<_> = active
            .walls
            .iter()
            .filter(|w| here(w.parameters.level))
            .map(|w| w.entity)
            .collect();
        let source = PlanSnapshot {
            units: active.units,
            underlay: None,
            context: self.context,
            plan_level: self.base,
            wall_contacts: active
                .wall_contacts
                .iter()
                .filter(|c| c.members.iter().all(|id| wall_ids.contains(id)))
                .copied()
                .collect(),
            walls: active
                .walls
                .iter()
                .filter(|w| wall_ids.contains(&w.entity))
                .cloned()
                .collect(),
            wall_ids,
            openings: active
                .openings
                .iter()
                .filter(|(_, p)| hosts.contains_key(&p.host))
                .cloned()
                .collect(),
            opening_symbol_hosts: hosts,
            phase_statuses: active.phase_statuses.clone(),
            floors: active
                .floors
                .iter()
                .filter(|(_, p, _)| here(p.level))
                .cloned()
                .collect(),
            columns: active
                .columns
                .iter()
                .filter(|(_, p, _)| here(p.level))
                .cloned()
                .collect(),
            casework: active
                .casework
                .iter()
                .filter(|(_, p, _, _)| here(p.level))
                .cloned()
                .collect(),
            ceilings: self.ceilings,
            // The capture stage has already restricted these to this building.
            roofs: active.roofs.clone(),
            stairs: active.stairs.clone(),
            ramps: active.ramps.clone(),
            curtain_lines: self.components,
            railing_lines: BTreeMap::new(),
            railing_surfaces: BTreeMap::new(),
            excluded: BTreeSet::new(),
            graphics: None,
            material_colors: BTreeMap::new(),
            element_graphics_overrides: BTreeMap::new(),
            opening_kinds: BTreeMap::new(),
            room_inputs: crate::project_links::RoomInputs {
                paths: Vec::new(),
                diagnostic: None,
            },
            text_notes: Vec::new(),
            callouts: Vec::new(),
            detail_lines: Vec::new(),
            room_separation_lines: Vec::new(),
            room_tags: Vec::new(),
            opening_tags: Vec::new(),
            rooms: Vec::new(),
            dimensions: Vec::new(),
            dimension_walls: Vec::new(),
            section_markers: Vec::new(),
            facade_markers: Vec::new(),
            unavailable: Vec::new(),
            grids: Vec::new(),
        };
        source.derive_drawing(BTreeMap::new())
    }
}
