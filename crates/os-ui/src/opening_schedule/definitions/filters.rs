use crate::egui;
use os_model::{
    MAX_SCHEDULE_FILTERS, Model, ScheduleFilter, ScheduleNumericField, ScheduleNumericOperator,
    ScheduleParams, ScheduleTextField, ScheduleTextOperator,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum FilterKind {
    Text,
    Number,
    CreatedIn,
    DemolishedIn,
}

fn choice<T: Copy + PartialEq>(ui: &mut egui::Ui, id: &str, value: &mut T, choices: &[(T, &str)]) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(choices.iter().find(|(v, _)| v == value).unwrap().1)
        .show_ui(ui, |ui| {
            for &(option, label) in choices {
                ui.selectable_value(value, option, label);
            }
        });
}

pub(super) fn controls(ui: &mut egui::Ui, parameters: &mut ScheduleParams, model: &Model) {
    ui.label("Filters · all rules must match (AND); no rules includes all category rows.");
    ui.label("Text ignores case using Rust lowercase; no accent or Unicode normalization.");
    ui.label("Numbers compare full precision in metres, before cell rounding.");
    let mut remove = None;
    let mut move_up = None;
    // Bound the editor height so Save/Cancel remain accessible with many rules.
    egui::ScrollArea::vertical()
        .id_salt("schedule_filters")
        .max_height(180.0)
        .show(ui, |ui| {
            for (index, filter) in parameters.filters.iter_mut().enumerate() {
                ui.push_id(("filter", index), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{}.", index + 1));
                        let mut kind = match filter {
                            ScheduleFilter::Text { .. } => FilterKind::Text,
                            ScheduleFilter::Numeric { .. } => FilterKind::Number,
                            ScheduleFilter::CreatedIn { .. } => FilterKind::CreatedIn,
                            ScheduleFilter::DemolishedIn { .. } => FilterKind::DemolishedIn,
                        };
                        let previous = kind;
                        choice(
                            ui,
                            "kind",
                            &mut kind,
                            &[
                                (FilterKind::Text, "Text"),
                                (FilterKind::Number, "Number"),
                                (FilterKind::CreatedIn, "Created in"),
                                (FilterKind::DemolishedIn, "Demolished in"),
                            ],
                        );
                        if kind != previous {
                            *filter = match kind {
                                FilterKind::Number => ScheduleFilter::Numeric {
                                    field: ScheduleNumericField::Width,
                                    operator: ScheduleNumericOperator::GreaterOrEqual,
                                    value: 0.0,
                                },
                                FilterKind::CreatedIn => ScheduleFilter::CreatedIn {
                                    phase: model
                                        .existing_phase()
                                        .expect("validated model has phases"),
                                },
                                FilterKind::DemolishedIn => {
                                    ScheduleFilter::DemolishedIn { phase: None }
                                }
                                FilterKind::Text => ScheduleFilter::Text {
                                    field: ScheduleTextField::Name,
                                    operator: ScheduleTextOperator::Contains,
                                    value: String::new(),
                                },
                            };
                        }
                        match filter {
                            ScheduleFilter::CreatedIn { phase } => {
                                let mut selected = Some(*phase);
                                phase_choice(ui, &mut selected, model, false);
                                if let Some(id) = selected {
                                    *phase = id;
                                }
                            }
                            ScheduleFilter::DemolishedIn { phase } => {
                                phase_choice(ui, phase, model, true);
                            }
                            ScheduleFilter::Text {
                                field,
                                operator,
                                value,
                            } => {
                                choice(
                                    ui,
                                    "field",
                                    field,
                                    &[
                                        (ScheduleTextField::Name, "Name"),
                                        (ScheduleTextField::Mark, "Mark"),
                                        (ScheduleTextField::Type, "Type"),
                                        (ScheduleTextField::Level, "Level"),
                                        (ScheduleTextField::Host, "Host"),
                                    ],
                                );
                                choice(
                                    ui,
                                    "operator",
                                    operator,
                                    &[
                                        (ScheduleTextOperator::Equals, "Equals"),
                                        (ScheduleTextOperator::NotEquals, "Not equals"),
                                        (ScheduleTextOperator::Contains, "Contains"),
                                        (ScheduleTextOperator::StartsWith, "Starts with"),
                                    ],
                                );
                                let hint = if *field == ScheduleTextField::Mark
                                    && matches!(
                                        operator,
                                        ScheduleTextOperator::Equals
                                            | ScheduleTextOperator::NotEquals
                                    ) {
                                    "Blank means unmarked"
                                } else {
                                    "Filter text"
                                };
                                ui.add(
                                    egui::TextEdit::singleline(value)
                                        .desired_width(140.0)
                                        .hint_text(hint),
                                );
                            }
                            ScheduleFilter::Numeric {
                                field,
                                operator,
                                value,
                            } => {
                                choice(
                                    ui,
                                    "field",
                                    field,
                                    &[
                                        (ScheduleNumericField::Width, "Width"),
                                        (ScheduleNumericField::Height, "Height"),
                                        (ScheduleNumericField::Sill, "Sill"),
                                    ],
                                );
                                choice(
                                    ui,
                                    "operator",
                                    operator,
                                    &[
                                        (ScheduleNumericOperator::Equals, "Equals"),
                                        (ScheduleNumericOperator::NotEquals, "Not equals"),
                                        (ScheduleNumericOperator::Less, "Less"),
                                        (ScheduleNumericOperator::LessOrEqual, "Less or equal"),
                                        (ScheduleNumericOperator::Greater, "Greater"),
                                        (
                                            ScheduleNumericOperator::GreaterOrEqual,
                                            "Greater or equal",
                                        ),
                                    ],
                                );
                                ui.add(
                                    egui::DragValue::new(value)
                                        .speed(0.01)
                                        .max_decimals(15)
                                        .suffix(" m"),
                                );
                            }
                        }
                        if ui
                            .add_enabled(index > 0, egui::Button::new(format!("↑ {}", index + 1)))
                            .on_hover_text("Move filter up")
                            .clicked()
                        {
                            move_up = Some(index);
                        }
                        if ui.button("Remove filter").clicked() {
                            remove = Some(index);
                        }
                    });
                });
            }
        });
    if let Some(index) = remove {
        parameters.filters.remove(index);
    } else if let Some(index) = move_up {
        parameters.filters.swap(index, index - 1);
    }
    if ui
        .add_enabled(
            parameters.filters.len() < MAX_SCHEDULE_FILTERS,
            egui::Button::new("Add filter"),
        )
        .clicked()
    {
        parameters.filters.push(ScheduleFilter::Text {
            field: ScheduleTextField::Name,
            operator: ScheduleTextOperator::Contains,
            value: String::new(),
        });
    }
}

fn phase_choice(
    ui: &mut egui::Ui,
    selected: &mut Option<os_core::Id>,
    model: &Model,
    allow_none: bool,
) {
    egui::ComboBox::from_id_salt("lifecycle_phase")
        .selected_text(selected.map_or("No demolition", |id| {
            model
                .phases
                .get(&id)
                .map_or("Missing phase", |p| p.parameters.name.as_str())
        }))
        .show_ui(ui, |ui| {
            if allow_none {
                ui.selectable_value(selected, None, "No demolition");
            }
            for phase in model.ordered_phases() {
                ui.selectable_value(selected, Some(phase.id()), &phase.parameters.name);
            }
        });
}
