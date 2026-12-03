//! Live project-wide review of same-kind opening marks.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod tests;

struct Conflict {
    kind: OpeningKind,
    mark: String,
    ids: BTreeSet<Id>,
}

fn duplicate_marks(model: &Model) -> Result<Vec<Conflict>> {
    let mut matches = BTreeMap::<(bool, String), BTreeSet<Id>>::new();
    for (&id, mark) in &model.opening_marks {
        let opening = model
            .openings
            .get(&id)
            .ok_or_else(|| Error::Invalid("opening mark has no opening".into()))?;
        let kind = model.resolve_opening(&opening.parameters)?.kind;
        matches
            .entry((kind == OpeningKind::Window, mark.to_uppercase()))
            .or_default()
            .insert(id);
    }
    Ok(matches
        .into_iter()
        .filter(|(_, ids)| ids.len() > 1)
        .map(|((window, mark), ids)| Conflict {
            kind: if window {
                OpeningKind::Window
            } else {
                OpeningKind::Door
            },
            mark,
            ids,
        })
        .collect())
}

pub(super) fn show(ui: &mut egui::Ui, model: &Model) -> Option<BTreeSet<Id>> {
    let mut selected = None;
    egui::CollapsingHeader::new("Review duplicate marks").show(ui, |ui| {
        let conflicts = match duplicate_marks(model) {
            Ok(conflicts) => conflicts,
            Err(error) => {
                ui.colored_label(crate::theme::ERROR, error.to_string());
                return;
            }
        };
        if conflicts.is_empty() {
            ui.label("No duplicate opening marks.");
            return;
        }
        ui.label(
            "Checks doors and windows separately across the project, ignoring schedule filters.",
        );
        egui::ScrollArea::vertical()
            .id_salt("duplicate_opening_marks")
            .max_height(165.0)
            .show(ui, |ui| {
                egui::Grid::new("opening_mark_conflicts")
                    .striped(true)
                    .show(ui, |ui| {
                        for heading in ["Action", "Kind", "Mark", "Count"] {
                            ui.strong(heading);
                        }
                        ui.end_row();
                        for conflict in conflicts {
                            if ui.button("Select instances").clicked() {
                                selected = Some(conflict.ids.clone());
                            }
                            ui.label(format!("{:?}", conflict.kind));
                            ui.label(conflict.mark);
                            ui.label(conflict.ids.len().to_string());
                            ui.end_row();
                        }
                    });
            });
    });
    selected
}
