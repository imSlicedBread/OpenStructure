use super::*;
use os_model::{PlanUnderlay, UnderlayDirection};

impl PlanDraft {
    pub(super) fn underlay_controls(&mut self, ui: &mut egui::Ui, model: &os_model::Model) {
        let building = self
            .level
            .and_then(|id| model.levels.get(&id))
            .map(|l| l.parameters.building);
        let mut levels: Vec<_> = model
            .levels
            .values()
            .filter(|l| Some(l.parameters.building) == building)
            .collect();
        levels.sort_by(|a, b| {
            a.parameters
                .elevation
                .total_cmp(&b.parameters.elevation)
                .then(a.id().cmp(&b.id()))
        });
        let label = |id: Id| {
            model.levels.get(&id).map_or_else(
                || "Missing level".into(),
                |l| format!("{} ({:+.2} m)", l.parameters.name, l.parameters.elevation),
            )
        };
        let selected = self.underlay.map(|u| u.base);
        let mut base = selected;
        ui.label("Underlay base").on_hover_text("Show another height range in halftone. Underlay lines do not intercept picks or snaps.");
        egui::ComboBox::from_id_salt("underlay_base")
            .width(220.)
            .truncate()
            .selected_text(base.map_or_else(|| "No underlay".into(), label))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut base, None, "No underlay");
                for level in &levels {
                    ui.selectable_value(&mut base, Some(level.id()), label(level.id()));
                }
            });
        ui.end_row();
        if base != selected {
            let direction = self.underlay.map(|u| u.direction).unwrap_or_default();
            self.underlay = base
                .and_then(|id| PlanUnderlay::at_level(model, id).ok())
                .map(|u| PlanUnderlay { direction, ..u });
        }
        let Some(setting) = self.underlay.as_mut() else {
            return;
        };
        ui.label("Underlay top").on_hover_text(
            "Starts at the next higher level. Choose a higher boundary to include a mezzanine.",
        );
        egui::ComboBox::from_id_salt("underlay_top")
            .width(220.)
            .truncate()
            .selected_text(setting.top.map_or_else(|| "Unbounded".into(), label))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut setting.top, None, "Unbounded");
                if let Some(low) = model.levels.get(&setting.base) {
                    for level in levels
                        .iter()
                        .filter(|l| l.parameters.elevation > low.parameters.elevation)
                    {
                        ui.selectable_value(&mut setting.top, Some(level.id()), label(level.id()));
                    }
                }
            });
        ui.end_row();
        ui.label("Orientation");
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut setting.direction,
                UnderlayDirection::LookDown,
                "Look down",
            )
            .on_hover_text("Use a floor-plan cut above the base level");
            ui.selectable_value(&mut setting.direction, UnderlayDirection::LookUp, "Look up")
                .on_hover_text("Use a reflected ceiling cut and include visible ceilings");
        });
        ui.end_row();
    }
}
