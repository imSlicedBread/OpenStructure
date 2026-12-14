//! Presentation for selected schedule fields.
use super::*;
use os_model::ScheduleColumnAlignment;

/// Project formatting affects human-readable reports. CSV and comparisons stay metric.
#[derive(Clone, Copy, Default)]
pub(super) struct Units(os_model::LengthDisplay);

/// A rounded label must not make two distinct quantity keys look identical.
#[derive(Default)]
pub(super) struct QuantityLabels {
    pub units: Units,
    keys: std::collections::BTreeMap<(ScheduleColumn, String), Option<f64>>,
}

impl QuantityLabels {
    pub fn new<'a>(units: Units, rows: impl IntoIterator<Item = &'a Row>) -> Self {
        let mut labels = Self {
            units,
            ..Default::default()
        };
        if units.0 != os_model::LengthDisplay::Metres {
            for row in rows {
                for (column, value) in [
                    (ScheduleColumn::Width, row.width),
                    (ScheduleColumn::Height, row.height),
                    (ScheduleColumn::Sill, row.sill),
                ] {
                    let key = (column, units.quantity(value));
                    let entry = labels.keys.entry(key).or_insert(Some(value));
                    if *entry != Some(value) {
                        *entry = None;
                    }
                }
            }
        }
        labels
    }
    pub fn format(&self, column: ScheduleColumn, value: f64) -> String {
        let label = self.units.quantity(value);
        if self.keys.is_empty() {
            return label;
        }
        let key = (column, label);
        if matches!(self.keys.get(&key), Some(None)) {
            format!("{} [{} m]", key.1, quantity_dimension(value))
        } else {
            key.1
        }
    }
}

impl Units {
    pub(super) fn project(model: &Model) -> Self {
        Self(model.project.length_display())
    }

    pub(super) fn suffix(self, column: ScheduleColumn) -> &'static str {
        if column == ScheduleColumn::Area {
            return self.0.area_suffix();
        }
        self.length_suffix()
    }

    fn length_suffix(self) -> &'static str {
        use os_model::LengthDisplay::*;
        match self.0 {
            Metres => "m",
            Millimetres => "mm",
            DecimalFeet => "ft",
            FeetInches => "ft-in",
        }
    }

    pub(super) fn title(self, text: &str) -> String {
        if let Some(name) = text.strip_suffix(" (m)") {
            format!("{name} ({})", self.length_suffix())
        } else if let Some(name) = text.strip_suffix(" (m²)") {
            format!("{name} ({})", self.0.area_suffix())
        } else {
            text.to_owned()
        }
    }

    pub(super) fn heading(
        self,
        definition: Option<&ScheduleParams>,
        column: ScheduleColumn,
    ) -> String {
        let original = heading(definition, column);
        if self.0 == os_model::LengthDisplay::Metres
            || column.measurement_precision().is_none()
            || (column == ScheduleColumn::Area && self.0 == os_model::LengthDisplay::Millimetres)
        {
            return original;
        }
        // Preserve custom wording. Identify units even when a custom label
        // omits them, and replace the old default metric suffix if present.
        let suffix = format!(" ({})", self.suffix(column));
        if original.ends_with(&suffix) {
            return original;
        }
        format!(
            "{}{suffix}",
            original
                .strip_suffix(if column == ScheduleColumn::Area {
                    " (m²)"
                } else {
                    " (m)"
                })
                .unwrap_or(&original)
        )
    }

    fn number(self, value: f64, precision: Option<usize>) -> String {
        use os_model::LengthDisplay::*;
        let (value, places) = match self.0 {
            Metres => (value, 3),
            Millimetres => (value * 1000., 0),
            DecimalFeet => (value / 0.3048, 3),
            FeetInches => return self.0.length(value),
        };
        let precision = precision.unwrap_or(places);
        format!("{value:.precision$}")
    }

    pub(super) fn formatted(
        self,
        column: ScheduleColumn,
        value: f64,
        precision: Option<usize>,
    ) -> String {
        if column == ScheduleColumn::Area {
            return self.0.area_number(value, precision.unwrap_or(2));
        }
        let precision = precision.or_else(|| {
            (column == ScheduleColumn::Perimeter && self.0 != os_model::LengthDisplay::Millimetres)
                .then_some(2)
        });
        self.number(value, precision)
    }

    pub(super) fn measurement(
        self,
        definition: Option<&ScheduleParams>,
        column: ScheduleColumn,
        value: Option<f64>,
    ) -> Option<String> {
        if self.0 == os_model::LengthDisplay::Metres {
            return measurement(definition, column, value);
        }
        Some(self.formatted(
            column,
            value?,
            definition.and_then(|d| d.column_precision(column)),
        ))
    }

    pub(super) fn quantity(self, value: f64) -> String {
        if self.0 == os_model::LengthDisplay::Metres {
            quantity_dimension(value)
        } else {
            self.number(value, None)
        }
    }
}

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
