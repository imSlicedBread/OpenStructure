//! Presentation for selected schedule fields.
use super::*;
use os_model::ScheduleColumnAlignment;

pub(super) fn heading(definition: Option<&ScheduleParams>, column: ScheduleColumn) -> String {
    definition
        .and_then(|definition| definition.column_formatting.get(&column))
        .and_then(|format| format.heading.clone())
        .unwrap_or_else(|| {
            let category =
                definition.map_or(ScheduleCategory::All, |definition| definition.category);
            instance_column_label(category, column).to_owned()
        })
}

pub(super) fn measurement(
    definition: Option<&ScheduleParams>,
    column: ScheduleColumn,
    value: Option<f64>,
) -> Option<String> {
    let precision = definition?.column_precision(column)?;
    let value = value?;
    Some(format!("{value:.precision$}"))
}

pub(super) fn cell(
    ui: &mut egui::Ui,
    definition: Option<&ScheduleParams>,
    column: ScheduleColumn,
    show: impl FnOnce(&mut egui::Ui),
) {
    let alignment = definition.map_or(ScheduleColumnAlignment::Left, |definition| {
        definition.column_alignment(column)
    });
    aligned(ui, alignment, show);
}

pub(super) fn highlighted_cell(
    ui: &mut egui::Ui,
    definition: Option<&ScheduleParams>,
    column: ScheduleColumn,
    background: Option<os_render::sheet::PaperColor>,
    show: impl FnOnce(&mut egui::Ui),
) {
    if let Some(background) = background {
        let width = ui.available_width();
        let color =
            |c: os_render::sheet::PaperColor| egui::Color32::from_rgb(c.red, c.green, c.blue);
        egui::Frame::new().fill(color(background)).show(ui, |ui| {
            ui.set_min_width(width);
            ui.visuals_mut().override_text_color = Some(color(background.contrasting_text()));
            cell(ui, definition, column, show);
        });
    } else {
        cell(ui, definition, column, show);
    }
}

fn aligned(
    ui: &mut egui::Ui,
    alignment: ScheduleColumnAlignment,
    show: impl FnOnce(&mut egui::Ui),
) {
    let align = match alignment {
        ScheduleColumnAlignment::Left => {
            show(ui);
            return;
        }
        ScheduleColumnAlignment::Center => egui::Align::Center,
        ScheduleColumnAlignment::Right => egui::Align::Max,
    };
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 0.0),
        egui::Layout::top_down(align),
        |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            show(ui);
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_cells_share_right_edge_across_label_widths() {
        for scale in [1.0, 1.5] {
            let ctx = egui::Context::default();
            let mut output = egui::FullOutput::default();
            for _ in 0..4 {
                let mut input = egui::RawInput::default();
                input
                    .viewports
                    .get_mut(&egui::ViewportId::ROOT)
                    .unwrap()
                    .native_pixels_per_point = Some(scale);
                output = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        egui::Grid::new("alignment_fixture").show(ui, |ui| {
                            for label in ["Wide column heading", "12.0"] {
                                aligned(ui, ScheduleColumnAlignment::Right, |ui| {
                                    ui.label(label);
                                });
                                ui.end_row();
                            }
                        });
                    });
                });
            }
            let text = |label| {
                output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.job.text == label => Some(text),
                        _ => None,
                    })
                    .unwrap()
            };
            let heading = text("Wide column heading");
            let value = text("12.0");
            let bounds =
                |text: &egui::epaint::TextShape| text.galley.rect.translate(text.pos.to_vec2());
            assert!(bounds(value).left() > bounds(heading).left());
            assert!((bounds(heading).right() - bounds(value).right()).abs() < 1.0);
        }
    }
}
