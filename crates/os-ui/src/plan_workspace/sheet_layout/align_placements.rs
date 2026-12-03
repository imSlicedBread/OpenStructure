use super::{Draft, Editor, Error, Id, Model, Result, SheetPaperRect, egui, theme};
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    fn span(self, rect: SheetPaperRect) -> (f64, f64) {
        match self {
            Self::Horizontal => (rect.min_mm.x, rect.max_mm.x),
            Self::Vertical => (rect.min_mm.y, rect.max_mm.y),
        }
    }
}

#[derive(Clone, Copy)]
enum Edge {
    Left,
    Center,
    Right,
    Top,
    Middle,
    Bottom,
}

impl Edge {
    const BUTTONS: [(Self, &'static str); 6] = [
        (Self::Left, "Align left"),
        (Self::Center, "Align horizontal centers"),
        (Self::Right, "Align right"),
        (Self::Top, "Align top"),
        (Self::Middle, "Align vertical centers"),
        (Self::Bottom, "Align bottom"),
    ];

    fn axis(self) -> Axis {
        match self {
            Self::Left | Self::Center | Self::Right => Axis::Horizontal,
            Self::Top | Self::Middle | Self::Bottom => Axis::Vertical,
        }
    }

    fn coordinate(self, rect: SheetPaperRect) -> f64 {
        match self {
            Self::Left => rect.min_mm.x,
            Self::Center => (rect.min_mm.x + rect.max_mm.x) / 2.0,
            Self::Right => rect.max_mm.x,
            Self::Top => rect.min_mm.y,
            Self::Middle => (rect.min_mm.y + rect.max_mm.y) / 2.0,
            Self::Bottom => rect.max_mm.y,
        }
    }
}

pub(super) struct Batch {
    anchor: Id,
    targets: BTreeSet<Id>,
    error: Option<String>,
}

impl Batch {
    pub(super) fn new(anchor: Id) -> Self {
        Self {
            anchor,
            targets: BTreeSet::new(),
            error: None,
        }
    }

    fn apply(&self, draft: &mut Draft, editor: &Editor, edge: Edge) -> Result<()> {
        let frames = draft.frames();
        let frame = |id| {
            frames
                .iter()
                .find(|(key, _)| *key == id)
                .map(|(_, r)| *r)
                .ok_or_else(|| Error::Invalid("Alignment placement is missing".into()))
        };
        let anchor = edge.coordinate(frame(self.anchor)?);
        let shifts: Vec<_> = self
            .targets
            .iter()
            .map(|&id| Ok((id, anchor - edge.coordinate(frame(id)?))))
            .collect::<Result<_>>()?;
        Self::translate(draft, editor, edge.axis(), shifts)
    }

    fn distribute(&self, draft: &mut Draft, editor: &Editor, axis: Axis) -> Result<()> {
        let spans = draft
            .frames()
            .into_iter()
            .filter(|(id, _)| *id == self.anchor || self.targets.contains(id))
            .map(|(id, frame)| (id, axis.span(frame)))
            .collect::<Vec<_>>();
        os_core::ensure(
            spans.len() == self.targets.len() + 1,
            "Distribution placement is missing",
        )?;
        let shifts = equal_gap_shifts(spans)?;
        Self::translate(draft, editor, axis, shifts)
    }

    fn translate(
        draft: &mut Draft,
        editor: &Editor,
        axis: Axis,
        shifts: Vec<(Id, f64)>,
    ) -> Result<()> {
        let original = draft.parameters.clone();
        let x = matches!(axis, Axis::Horizontal);
        for (id, shift) in shifts {
            if let Some(view) = draft
                .parameters
                .viewports
                .iter_mut()
                .find(|view| view.id == id)
            {
                let center = &mut view.paper_center_mm;
                *if x { &mut center.x } else { &mut center.y } += shift;
            } else if let Some(table) = draft
                .parameters
                .schedule_placements
                .iter_mut()
                .find(|table| table.id == id)
            {
                let rect = &mut table.paper_rect_mm;
                if x {
                    rect.min_mm.x += shift;
                    rect.max_mm.x += shift;
                } else {
                    rect.min_mm.y += shift;
                    rect.max_mm.y += shift;
                }
            }
        }
        if let Err(error) = draft.validate(editor) {
            draft.parameters = original;
            return Err(error);
        }
        Ok(())
    }

    fn labels(draft: &Draft, model: &Model) -> Vec<(Id, String)> {
        draft
            .parameters
            .viewports
            .iter()
            .map(|viewport| {
                let name = viewport
                    .title_override
                    .as_deref()
                    .or_else(|| {
                        model
                            .views
                            .get(&viewport.view)
                            .map(|view| view.parameters.name.as_str())
                    })
                    .unwrap_or("Missing view");
                (
                    viewport.id,
                    format!("Viewport {} — {name}", viewport.detail_number),
                )
            })
            .chain(
                draft
                    .parameters
                    .schedule_placements
                    .iter()
                    .enumerate()
                    .map(|(n, table)| {
                        let name = model
                            .schedules
                            .get(&table.schedule)
                            .map_or("Missing schedule", |schedule| {
                                schedule.parameters.name.as_str()
                            });
                        (table.id, format!("Table {} — {name}", n + 1))
                    }),
            )
            .collect()
    }

    /// Show the editor and report whether it closed and staged a placement change.
    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        draft: &mut Draft,
        editor: &Editor,
    ) -> (bool, bool) {
        let mut applied = false;
        let mut cancel = false;
        let labels = Self::labels(draft, editor.document.model());
        let modal = egui::Modal::new(egui::Id::new("align_sheet_placements")).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.heading("Align placements");
            if let Some((_, label)) = labels.iter().find(|(id, _)| *id == self.anchor) {
                ui.add(egui::Label::new(format!("Reference · {label}")).truncate());
            }
            ui.label("Check the placements to align or distribute with the reference.");
            egui::ScrollArea::vertical()
                .max_height(245.0)
                .show(ui, |ui| {
                    for (id, label) in labels.iter().filter(|(id, _)| *id != self.anchor) {
                        ui.push_id(*id, |ui| {
                            let mut checked = self.targets.contains(id);
                            if ui.checkbox(&mut checked, label).changed() {
                                self.error = None;
                                if checked {
                                    self.targets.insert(*id);
                                } else {
                                    self.targets.remove(id);
                                }
                            }
                        });
                    }
                });
            ui.horizontal_wrapped(|ui| {
                for (edge, label) in Edge::BUTTONS {
                    if ui
                        .add_enabled(!self.targets.is_empty(), egui::Button::new(label))
                        .clicked()
                    {
                        match self.apply(draft, editor, edge) {
                            Ok(()) => applied = true,
                            Err(error) => self.error = Some(error.to_string()),
                        }
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (axis, label) in [
                    (Axis::Horizontal, "Distribute horizontally"),
                    (Axis::Vertical, "Distribute vertically"),
                ] {
                    if ui.add_enabled(self.targets.len() >= 2, egui::Button::new(label))
                        .on_hover_text("Space the reference and checked frames evenly, keeping the first and last fixed")
                        .clicked()
                    {
                        match self.distribute(draft, editor, axis) {
                            Ok(()) => applied = true,
                            Err(error) => self.error = Some(error.to_string()),
                        }
                    }
                }
                cancel = ui.button("Cancel").clicked();
            });
            if let Some(error) = &self.error {
                ui.colored_label(theme::ERROR, error);
            }
        });
        (applied || cancel || modal.should_close(), applied)
    }
}

fn equal_gap_shifts(mut spans: Vec<(Id, (f64, f64))>) -> Result<Vec<(Id, f64)>> {
    os_core::ensure(
        spans.len() >= 3,
        "Select at least three placements to distribute",
    )?;
    // Keep the first and last frames along the paper axis fixed, including ties.
    spans.sort_by(|a, b| {
        a.1.0
            .total_cmp(&b.1.0)
            .then_with(|| a.1.1.total_cmp(&b.1.1))
            .then_with(|| a.0.cmp(&b.0))
    });
    let first = spans[0].1;
    let last = spans[spans.len() - 1].1;
    let occupied: f64 = spans.iter().map(|(_, (start, end))| end - start).sum();
    let gap = (last.1 - first.0 - occupied) / (spans.len() - 1) as f64;
    os_core::ensure(
        gap.is_finite() && gap >= 0.0,
        "Not enough space between the outer placements",
    )?;
    let mut cursor = first.1 + gap;
    Ok(spans[1..spans.len() - 1]
        .iter()
        .map(|&(id, (start, end))| {
            let shift = cursor - start;
            cursor += end - start + gap;
            (id, shift)
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distributes_unequal_widths_and_rejects_an_overfilled_span() {
        let [first, second, third, last] = std::array::from_fn(|_| Id::new());
        let ordered = equal_gap_shifts(vec![
            (last, (170., 190.)),
            (second, (45., 55.)),
            (first, (10., 40.)),
            (third, (70., 100.)),
        ])
        .unwrap();
        assert_eq!(ordered, vec![(second, 25.), (third, 40.)]);
        assert!(
            equal_gap_shifts(vec![
                (first, (10., 40.)),
                (second, (30., 65.)),
                (last, (55., 85.))
            ])
            .is_err()
        );
    }
}
