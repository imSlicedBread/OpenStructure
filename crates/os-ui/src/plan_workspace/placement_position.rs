//! Disposable host-end clearance for placement, copy, and rehost.
use super::*;
use os_model::{ClearanceEnd, OpeningClearance};

#[derive(Clone)]
pub(crate) struct ExactPosition {
    end: ClearanceEnd,
    clearance: String,
    pub locked: bool,
}

impl ExactPosition {
    pub fn clearance(&self) -> Result<OpeningClearance> {
        os_core::ensure(
            self.clearance.chars().count() <= 64,
            "Clearance is limited to 64 characters",
        )?;
        let distance = crate::length_input::metres(&self.clearance)
            .map_err(|_| Error::Invalid("Clearance: enter metres, feet or inches".into()))?;
        Ok(OpeningClearance {
            end: self.end,
            distance,
        })
    }
}

impl OpeningPlacementDraft {
    pub fn position_controls(&mut self, ui: &mut egui::Ui) {
        if !self.draw_width {
            position_controls(
                ui,
                &mut self.exact_position,
                "opening_placement_clearance",
                true,
            );
        }
    }
}

pub(crate) fn position_controls(
    ui: &mut egui::Ui,
    position: &mut Option<ExactPosition>,
    field_id: &'static str,
    allow_lock: bool,
) {
    let mut exact = position.is_some();
    if ui
        .checkbox(&mut exact, "Exact position")
        .on_hover_text("Set the clearance from one end of the wall you pick")
        .changed()
    {
        *position = exact.then(|| ExactPosition {
            end: ClearanceEnd::Start,
            clearance: "0".into(),
            locked: false,
        });
    }
    if let Some(position) = position {
        ui.radio_value(&mut position.end, ClearanceEnd::Start, "From start");
        ui.radio_value(&mut position.end, ClearanceEnd::End, "From end");
        let label = ui.label("Clearance (m)");
        let response = ui
            .add(
                egui::TextEdit::singleline(&mut position.clearance)
                    .id(egui::Id::new(field_id))
                    .char_limit(64)
                    .desired_width(62.0),
            )
            .labelled_by(label.id)
            .on_hover_text(crate::length_input::HELP);
        if response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            response.surrender_focus();
        }
        if allow_lock {
            ui.checkbox(&mut position.locked, "Lock clearance")
                .on_hover_text("Keep this clearance when the opening width or wall changes");
        }
    }
}
