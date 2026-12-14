//! Interactive view filtering, applied to a disposable derived drawing.
//! Keep the same physical cuts while changing what can be seen or acquired.
use super::*;

// All entity-bearing streams for a horizontal plan. Keep the selection
// eligibility check and the filter in step as new primitives are added.
macro_rules! plan_streams {
    ($visit:ident) => {
        $visit!(
            items,
            lines,
            grids,
            floors,
            ceilings,
            columns,
            casework,
            stairs,
            ramps,
            rooms,
            room_tags,
            opening_tags,
            dimensions,
            angular_dimensions,
            arc_length_dimensions,
            detail_lines,
            room_separation_lines,
            text_notes,
            callouts
        )
    };
}

impl PlanDrawing {
    pub fn visible_plan_entities(&self, current: PlanContext) -> Result<BTreeSet<Id>> {
        self.items(current)?;
        let mut entities = BTreeSet::new();
        macro_rules! collect {
            ($($field:ident),+) => {
                $(entities.extend(self.$field.iter().map(|item|item.entity));)+
            };
        }
        plan_streams!(collect);
        Ok(entities)
    }

    pub fn is_temporary(&self) -> bool {
        self.temporary
    }

    /// Apply only after physical projection, provider composition and snap
    /// preparation. Never issue this drawing or use it as a source view.
    pub fn filter_plan_for_screen(
        &mut self,
        keep: impl Fn(Id) -> bool,
        isolate: bool,
        show_room_faces: bool,
    ) -> Result<()> {
        ensure(
            !self.is_section_drawing(),
            "Temporary visibility needs a plan",
        )?;
        self.temporary = true;
        self.identity = Id::new();
        macro_rules! retain {
            ($($field:ident),+) => {
                $(self.$field.retain(|item|keep(item.entity));)+
            };
        }
        plan_streams!(retain);
        self.opening_tags.retain(|tag| keep(tag.opening));
        self.room_tags.retain(|tag| keep(tag.room));
        self.unavailable.retain(|id| keep(*id));
        self.source_ids.retain(|id| keep(*id));
        self.native_line_ids.retain(|id| keep(*id));
        self.secondary_native_lines.retain(|id| keep(*id));
        self.appearances.retain(|id, _| keep(*id));
        self.line_surfaces.retain(|(id, _), _| keep(*id));
        for lines in [
            &mut self.grid_segments,
            &mut self.line_segments,
            &mut self.detail_segments,
            &mut self.separator_segments,
        ] {
            lines.retain(|s| keep(s.entity));
        }
        if let Some(scene) = self.snaps.as_mut() {
            scene.retain_entities(&keep);
        }
        if isolate {
            self.underlay.clear();
        }
        if !show_room_faces {
            self.room_faces.clear();
            self.room_boundary_diagnostic = None;
        }
        Ok(())
    }
}
