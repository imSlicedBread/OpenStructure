use super::{Command, Error, Id, Model, Result, egui, theme, validate_title_block};
use std::collections::BTreeSet;

struct Row {
    sheet: Id,
    number: String,
}

pub(super) struct Batch {
    rows: Vec<Row>,
}

impl Batch {
    pub(super) fn new(model: &Model) -> Self {
        let mut rows: Vec<_> = model
            .sheets
            .values()
            .map(|sheet| Row {
                sheet: sheet.id(),
                number: sheet.parameters.number.clone(),
            })
            .collect();
        rows.sort_by_cached_key(|row| row.number.trim().to_ascii_lowercase());
        Self { rows }
    }

    fn commands(&self, model: &Model) -> Result<Vec<Command>> {
        let mut numbers = BTreeSet::new();
        let mut commands = Vec::new();
        for row in &self.rows {
            let sheet = model
                .sheets
                .get(&row.sheet)
                .ok_or_else(|| Error::Invalid("Sheet list changed".into()))?;
            let number = row.number.trim();
            os_core::ensure(
                numbers.insert(number.to_ascii_lowercase()),
                format!("Sheet number '{number}' is used more than once"),
            )?;
            if row.number != sheet.parameters.number {
                let mut parameters = sheet.parameters.clone();
                parameters.number.clone_from(&row.number);
                parameters.validate(model)?;
                validate_title_block(&parameters)?;
                commands.push(Command::UpdateSheet {
                    id: row.sheet,
                    parameters,
                });
            }
        }
        Ok(commands)
    }

    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        model: &Model,
    ) -> (bool, Option<Vec<Command>>) {
        let mut cancel = false;
        let mut apply = None;
        let modal = egui::Modal::new(egui::Id::new("batch_sheet_numbers")).show(ctx, |ui| {
            ui.set_min_width(450.0);
            ui.heading("Renumber sheets");
            ui.label("Edit the final numbers, then apply them together.");
            let row_height = ui.spacing().interact_size.y;
            egui::ScrollArea::vertical().max_height(290.0).show_rows(
                ui,
                row_height,
                self.rows.len(),
                |ui, range| {
                    for row in &mut self.rows[range] {
                        let Some(sheet) = model.sheets.get(&row.sheet) else {
                            continue;
                        };
                        ui.horizontal(|ui| {
                            let label =
                                format!("{} — {}", sheet.parameters.number, sheet.parameters.name);
                            let label = ui
                                .add_sized([305.0, row_height], egui::Label::new(&label).truncate())
                                .on_hover_text(label);
                            ui.add(
                                egui::TextEdit::singleline(&mut row.number)
                                    .id(egui::Id::new(("batch_sheet_number", row.sheet)))
                                    .desired_width(104.0)
                                    .char_limit(64),
                            )
                            .labelled_by(label.id);
                        });
                    }
                },
            );
            let commands = self.commands(model);
            if let Err(error) = &commands {
                ui.colored_label(theme::ERROR, error.to_string());
            }
            ui.horizontal(|ui| {
                let ready = commands.as_ref().is_ok_and(|commands| !commands.is_empty());
                if ui
                    .add_enabled(ready, egui::Button::new("Apply numbers"))
                    .clicked()
                {
                    apply = commands.ok();
                }
                cancel = ui.button("Cancel").clicked();
            });
        });
        (cancel || modal.should_close(), apply)
    }
}
