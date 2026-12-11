use super::*;
use os_document::Command;
use os_model::{
    MAX_SCHEDULE_GROUP_FIELDS, Schedule, ScheduleCalculation, ScheduleColumnAlignment,
    ScheduleMixedValues,
};
mod filters;

pub(super) struct DefinitionDraft {
    id: Option<Id>,
    session: Id,
    revision: u64,
    parameters: ScheduleParams,
    format_column: Option<ScheduleColumn>,
    show_column_formatting: bool,
    show_conditional_formatting: bool,
    error: Option<String>,
}

#[cfg(test)]
mod tests;

fn group_controls(
    ui: &mut egui::Ui,
    parameters: &mut ScheduleParams,
    keys: &[os_model::ScheduleGroupField],
) {
    ui.label("Group counts · up to four keys, in order");
    ui.horizontal_wrapped(|ui| {
        for &key in keys {
            let mut enabled = parameters.group_by.contains(&key);
            if ui
                .add_enabled(
                    enabled || parameters.group_by.len() < MAX_SCHEDULE_GROUP_FIELDS,
                    egui::Checkbox::new(&mut enabled, format!("Group {}", key.label())),
                )
                .changed()
            {
                if enabled {
                    parameters.group_by.push(key);
                } else if let Some(index) = parameters.group_by.iter().position(|k| *k == key) {
                    parameters.group_by.remove(index);
                    parameters.group_descending[index..].rotate_left(1);
                    parameters.group_descending[MAX_SCHEDULE_GROUP_FIELDS - 1] = false;
                    parameters.group_formatting[index..].rotate_left(1);
                    parameters.group_formatting[MAX_SCHEDULE_GROUP_FIELDS - 1] = Default::default();
                    if parameters.group_by.is_empty() {
                        parameters.hide_grand_total = false;
                        parameters.itemize_groups = false;
                    }
                }
            }
        }
    });
    let mut move_up = None;
    let key_count = parameters.group_by.len();
    if key_count == 2 && ui.button("Swap grouping order").clicked() {
        move_up = Some(1);
    }
    ui.horizontal_wrapped(|ui| {
        for (index, key) in parameters.group_by.iter().enumerate() {
            ui.checkbox(
                &mut parameters.group_descending[index],
                format!("{}. {} descending", index + 1, key.label()),
            );
            if key_count > 2 && index > 0 && ui.button(format!("Move {} up", key.label())).clicked()
            {
                move_up = Some(index);
            }
        }
    });
    if let Some(index) = move_up {
        parameters.group_by.swap(index - 1, index);
        parameters.group_descending.swap(index - 1, index);
        parameters.group_formatting.swap(index - 1, index);
    }
    ui.horizontal_wrapped(|ui| {
        if key_count > 0
            && ui
                .checkbox(&mut parameters.itemize_groups, "Itemize every instance")
                .changed()
            && parameters.itemize_groups
        {
            parameters.collapse_groups = false;
        }
        if ui
            .checkbox(
                &mut parameters.collapse_groups,
                "Collapse matching instances",
            )
            .changed()
            && parameters.collapse_groups
        {
            parameters.itemize_groups = false;
        }
    });
    if parameters.collapse_groups {
        ui.horizontal_wrapped(|ui| {
            let label = match parameters.mixed_values {
                ScheduleMixedValues::Varies => "<varies>",
                ScheduleMixedValues::Blank => "Blank",
                ScheduleMixedValues::Custom(_) => "Custom text",
            };
            egui::ComboBox::from_id_salt("schedule_mixed_values")
                .selected_text(format!("Mixed values: {label}"))
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(label == "<varies>", "<varies>")
                        .clicked()
                    {
                        parameters.mixed_values = ScheduleMixedValues::Varies;
                    }
                    if ui.selectable_label(label == "Blank", "Blank").clicked() {
                        parameters.mixed_values = ScheduleMixedValues::Blank;
                    }
                    if ui
                        .selectable_label(label == "Custom text", "Custom text")
                        .clicked()
                        && !matches!(parameters.mixed_values, ScheduleMixedValues::Custom(_))
                    {
                        parameters.mixed_values = ScheduleMixedValues::Custom("<varies>".into());
                    }
                });
            if let ScheduleMixedValues::Custom(text) = &mut parameters.mixed_values {
                ui.add(
                    egui::TextEdit::singleline(text)
                        .desired_width(112.)
                        .hint_text("Mixed-value text"),
                );
            }
        });
    }
    if key_count > 0 {
        ui.collapsing("Group formatting", |ui| {
            let mut grand_total = !parameters.hide_grand_total;
            if ui.checkbox(&mut grand_total, "Show grand total").changed() {
                parameters.hide_grand_total = !grand_total;
            }
            for (index, key) in parameters.group_by.iter().enumerate() {
                let format = &mut parameters.group_formatting[index];
                let name = key.label();
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut format.header, format!("{name} header"));
                    if parameters.itemize_groups
                        || parameters.collapse_groups
                        || index + 1 < key_count
                    {
                        let mut subtotal = !format.hide_subtotal;
                        if ui
                            .checkbox(&mut subtotal, format!("{name} subtotal"))
                            .changed()
                        {
                            format.hide_subtotal = !subtotal;
                        }
                    }
                    ui.checkbox(&mut format.blank_line, format!("{name} blank line"));
                });
            }
        });
    }
}

fn column_formatting_controls(ui: &mut egui::Ui, draft: &mut DefinitionDraft) {
    let selected = &draft.parameters.columns;
    let Some(mut column) = draft
        .format_column
        .filter(|column| selected.contains(column))
        .or_else(|| selected.first().copied())
    else {
        return;
    };
    let collapsed = draft.parameters.collapse_groups;
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt("format_schedule_column")
            .selected_text(format!("Column: {}", column.label()))
            .show_ui(ui, |ui| {
                for &field in selected {
                    ui.selectable_value(&mut column, field, format!("Format {}", field.label()));
                }
            });
        draft.format_column = Some(column);
        let format = draft
            .parameters
            .column_formatting
            .entry(column)
            .or_default();
        let mut heading = format.heading.clone().unwrap_or_default();
        if ui
            .add(
                egui::TextEdit::singleline(&mut heading)
                    .desired_width(112.)
                    .hint_text("Column heading"),
            )
            .changed()
        {
            format.heading = (!heading.is_empty()).then_some(heading);
        }
        egui::ComboBox::from_id_salt("schedule_column_alignment")
            .selected_text(format!("Alignment: {}", format.alignment.label()))
            .show_ui(ui, |ui| {
                for alignment in ScheduleColumnAlignment::ALL {
                    ui.selectable_value(&mut format.alignment, alignment, alignment.label());
                }
            });
        if column.measurement_precision().is_some() {
            let label = format
                .precision
                .map_or_else(|| "Default".into(), |digits| digits.to_string());
            egui::ComboBox::from_id_salt("schedule_precision")
                .selected_text(format!("Decimal places: {label}"))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut format.precision, None, "Default");
                    for digits in 0..=6 {
                        ui.selectable_value(
                            &mut format.precision,
                            Some(digits),
                            format!("{digits} places"),
                        );
                    }
                });
        }
        if collapsed && column != ScheduleColumn::Count {
            if column.measurement_precision().is_some() {
                egui::ComboBox::from_id_salt("schedule_calculation")
                    .selected_text(format!("Calculation: {}", format.calculation.label()))
                    .show_ui(ui, |ui| {
                        for calculation in ScheduleCalculation::ALL {
                            ui.selectable_value(
                                &mut format.calculation,
                                calculation,
                                calculation.label(),
                            );
                        }
                    });
            }
            let label = match &format.mixed_values {
                None => "Schedule default",
                Some(ScheduleMixedValues::Varies) => "<varies>",
                Some(ScheduleMixedValues::Blank) => "Blank",
                Some(ScheduleMixedValues::Custom(_)) => "Custom text",
            };
            egui::ComboBox::from_id_salt("column_mixed_values")
                .selected_text(format!("Field mixed values: {label}"))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut format.mixed_values, None, "Schedule default");
                    ui.selectable_value(
                        &mut format.mixed_values,
                        Some(ScheduleMixedValues::Varies),
                        "<varies>",
                    );
                    ui.selectable_value(
                        &mut format.mixed_values,
                        Some(ScheduleMixedValues::Blank),
                        "Blank",
                    );
                    if ui
                        .selectable_label(label == "Custom text", "Custom text")
                        .clicked()
                        && !matches!(format.mixed_values, Some(ScheduleMixedValues::Custom(_)))
                    {
                        format.mixed_values = Some(ScheduleMixedValues::Custom("<varies>".into()));
                    }
                });
            if let Some(ScheduleMixedValues::Custom(text)) = &mut format.mixed_values {
                ui.add(
                    egui::TextEdit::singleline(text)
                        .desired_width(112.)
                        .hint_text("Field mixed-value text"),
                );
            }
        }
        if *format == Default::default() {
            draft.parameters.column_formatting.remove(&column);
        }
    });
}

fn conditional_formatting_controls(
    ui: &mut egui::Ui,
    parameters: &mut ScheduleParams,
    model: &Model,
) {
    use os_model::{MAX_SCHEDULE_CONDITIONAL_FORMATS, ScheduleConditionalFormat};
    ui.checkbox(
        &mut parameters.conditional_format_on_sheets,
        "Show conditional formatting on sheets",
    );
    let mut remove = None;
    let mut move_up = None;
    egui::ScrollArea::vertical()
        .id_salt("schedule_conditions")
        .max_height(92.0)
        .show(ui, |ui| {
            let category = parameters.category;
            for (index, rule) in parameters.conditional_formatting.iter_mut().enumerate() {
                ui.push_id(("conditional_rule", index), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{}.", index + 1));
                        egui::ComboBox::from_id_salt("conditional_target")
                            .selected_text(format!("Highlight {}", rule.target.label()))
                            .show_ui(ui, |ui| {
                                for &column in &parameters.columns {
                                    ui.selectable_value(&mut rule.target, column, column.label());
                                }
                            });
                        filters::edit_condition(ui, &mut rule.condition, category, model);
                        ui.color_edit_button_srgb(&mut rule.background)
                            .on_hover_text("Cell background color");
                        if ui
                            .add_enabled(index > 0, egui::Button::new("Move rule up"))
                            .clicked()
                        {
                            move_up = Some(index);
                        }
                        if ui.button("Remove rule").clicked() {
                            remove = Some(index);
                        }
                    });
                });
            }
        });
    if let Some(index) = remove {
        parameters.conditional_formatting.remove(index);
    } else if let Some(index) = move_up {
        parameters.conditional_formatting.swap(index - 1, index);
    }
    if let Some(&target) = parameters.columns.first()
        && ui
            .add_enabled(
                parameters.conditional_formatting.len() < MAX_SCHEDULE_CONDITIONAL_FORMATS,
                egui::Button::new("Add conditional rule"),
            )
            .clicked()
    {
        let field = if parameters.category == ScheduleCategory::RoomFinish {
            ScheduleNumericField::Area
        } else {
            ScheduleNumericField::Width
        };
        parameters
            .conditional_formatting
            .push(ScheduleConditionalFormat {
                target,
                condition: ScheduleFilter::Numeric {
                    field,
                    operator: os_model::ScheduleNumericOperator::GreaterOrEqual,
                    value: 0.0,
                },
                background: [255, 231, 158],
            });
    }
}

fn schedule_link_controls(ui: &mut egui::Ui, editor: &Editor, parameters: &mut ScheduleParams) {
    let excluded = &mut parameters.excluded_project_links;
    let choices = editor.schedule_link_choices();
    if choices.is_empty() && excluded.is_empty() {
        ui.label("No project links");
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt("schedule_link_visibility")
        .max_height(160.)
        .show(ui, |ui| {
            let known: std::collections::BTreeSet<_> = choices
                .iter()
                .map(|choice| choice.path.as_slice())
                .collect();
            for choice in &choices {
                let path = choice.path.as_slice();
                let parent_hidden = (1..path.len()).any(|depth| excluded.contains(&path[..depth]));
                let mut included = !parent_hidden && !excluded.contains(path);
                let can_change = !parent_hidden
                    && (!included
                        || excluded.len() < os_model::MAX_SCHEDULE_EXCLUDED_PROJECT_LINKS);
                let label = if choice.unavailable {
                    format!("{} (source unavailable)", choice.label)
                } else {
                    choice.label.clone()
                };
                ui.push_id(path, |ui| {
                    let response =
                        ui.add_enabled(can_change, egui::Checkbox::new(&mut included, &label));
                    let response = if parent_hidden {
                        response.on_disabled_hover_text("An enclosing link is excluded.")
                    } else {
                        response.on_disabled_hover_text(
                            "This schedule has reached the link exclusion limit.",
                        )
                    };
                    if response.changed() {
                        if included {
                            excluded.remove(path);
                        } else {
                            excluded.insert(choice.path.clone());
                        }
                    }
                });
            }
            let unresolved: Vec<_> = excluded
                .iter()
                .filter(|path| !known.contains(path.as_slice()))
                .cloned()
                .collect();
            for path in unresolved {
                let Some(last) = path.last() else {
                    continue;
                };
                ui.push_id(&path, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("Unresolved exclusion {last}"));
                        if ui.button("Remove exclusion").clicked() {
                            excluded.remove(&path);
                        }
                    });
                });
            }
        });
}

impl DesktopApp {
    pub(super) fn refresh_schedule_definition(&mut self, ctx: &egui::Context) {
        let session = self.editor.document.session_id();
        if self.opening_schedule.session != Some(session) {
            self.opening_schedule.selected = None;
            self.opening_schedule.session = Some(session);
        }
        if self
            .opening_schedule
            .selected
            .is_some_and(|id| !self.editor.document.model().schedules.contains_key(&id))
        {
            self.opening_schedule.selected = None;
        }
        let stale = self
            .opening_schedule
            .definition_draft
            .as_ref()
            .is_some_and(|d| d.session != session || d.revision != self.editor.document.revision());
        if stale || !self.opening_schedule.open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.opening_schedule.definition_draft = None;
            if stale {
                self.status = "Schedule configuration cancelled: document changed.".into();
            }
        }
    }

    fn begin_definition(&mut self, category: Option<ScheduleCategory>) {
        let (id, parameters) = if let Some(category) = category {
            let base = match category {
                ScheduleCategory::Door => "Door schedule",
                ScheduleCategory::Window => "Window schedule",
                ScheduleCategory::All => "Opening schedule",
                ScheduleCategory::RoomFinish => "Room Finish schedule",
            };
            let names: Vec<_> = self
                .editor
                .document
                .model()
                .schedules
                .values()
                .map(|s| s.parameters.name.to_lowercase())
                .collect();
            let name = (1..)
                .map(|i| format!("{base} {i}"))
                .find(|n| !names.contains(&n.to_lowercase()))
                .unwrap();
            let parameters =
                match ScheduleParams::new_for_model(name, category, self.editor.document.model()) {
                    Ok(parameters) => parameters,
                    Err(error) => {
                        self.report(Err(error), "");
                        return;
                    }
                };
            (None, parameters)
        } else if let Some(schedule) = self
            .opening_schedule
            .selected
            .and_then(|id| self.editor.document.model().schedules.get(&id))
        {
            (Some(schedule.id()), schedule.parameters.clone())
        } else {
            return;
        };
        self.opening_schedule.draft = None;
        self.opening_schedule.definition_draft = Some(DefinitionDraft {
            id,
            parameters,
            session: self.editor.document.session_id(),
            revision: self.editor.document.revision(),
            format_column: None,
            show_column_formatting: false,
            show_conditional_formatting: false,
            error: None,
        });
    }

    fn apply_definition(&mut self) {
        let Some(mut draft) = self.opening_schedule.definition_draft.take() else {
            return;
        };
        if draft.session != self.editor.document.session_id()
            || draft.revision != self.editor.document.revision()
        {
            self.status = "Schedule configuration cancelled: document changed.".into();
            return;
        }
        let (id, command) = if let Some(id) = draft.id {
            (
                id,
                Command::UpdateSchedule {
                    id,
                    parameters: draft.parameters.clone(),
                },
            )
        } else {
            let schedule = Schedule::new("core.schedule", draft.parameters.clone());
            (schedule.id(), Command::AddSchedule(schedule))
        };
        match self.editor.command("Save schedule definition", command) {
            Ok(()) => {
                self.opening_schedule.selected = Some(id);
                self.status = "Schedule saved.".into();
            }
            Err(error) => {
                draft.error = Some(error.to_string());
                self.opening_schedule.definition_draft = Some(draft);
            }
        }
    }

    pub(super) fn schedule_definition_controls(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("saved_schedule_picker")
                .selected_text(
                    self.opening_schedule
                        .selected
                        .and_then(|id| self.editor.document.model().schedules.get(&id))
                        .map(|s| s.parameters.name.as_str())
                        .unwrap_or("All openings (live)"),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.opening_schedule.selected,
                        None,
                        "All openings (live)",
                    );
                    for schedule in self.editor.document.model().schedules.values() {
                        ui.selectable_value(
                            &mut self.opening_schedule.selected,
                            Some(schedule.id()),
                            &schedule.parameters.name,
                        );
                    }
                });
            if ui.button("New Door schedule").clicked() {
                self.begin_definition(Some(ScheduleCategory::Door));
            }
            if ui.button("New Window schedule").clicked() {
                self.begin_definition(Some(ScheduleCategory::Window));
            }
            if ui.button("New All schedule").clicked() {
                self.begin_definition(Some(ScheduleCategory::All));
            }
            if ui.button("New Room Finish schedule").clicked() {
                self.begin_definition(Some(ScheduleCategory::RoomFinish));
            }
            if ui
                .add_enabled(
                    self.opening_schedule.selected.is_some(),
                    egui::Button::new("Configure schedule"),
                )
                .clicked()
            {
                self.begin_definition(None);
            }
            if ui
                .add_enabled(
                    self.opening_schedule.selected.is_some(),
                    egui::Button::new("Delete schedule"),
                )
                .clicked()
                && let Some(id) = self.opening_schedule.selected
            {
                let result = self
                    .editor
                    .command("Remove schedule", Command::RemoveSchedule(id));
                self.report(result, "Schedule removed. Undo to restore.");
                self.opening_schedule.selected = None;
                self.opening_schedule.definition_draft = None;
            }
        });
        let mut apply = false;
        let mut cancel = false;
        if let Some(draft) = &mut self.opening_schedule.definition_draft {
            ui.label("Schedule name");
            ui.text_edit_singleline(&mut draft.parameters.name);
            ui.horizontal_wrapped(|ui| {
                let previous = draft.parameters.category;
                for category in [
                    ScheduleCategory::Door,
                    ScheduleCategory::Window,
                    ScheduleCategory::All,
                    ScheduleCategory::RoomFinish,
                ] {
                    ui.selectable_value(
                        &mut draft.parameters.category,
                        category,
                        format!("{category:?}"),
                    );
                }
                if (previous == ScheduleCategory::RoomFinish)
                    != (draft.parameters.category == ScheduleCategory::RoomFinish)
                {
                    match ScheduleParams::new_for_model(
                        draft.parameters.name.clone(),
                        draft.parameters.category,
                        self.editor.document.model(),
                    ) {
                        Ok(parameters) => draft.parameters = parameters,
                        Err(error) => draft.error = Some(error.to_string()),
                    }
                }
                egui::ComboBox::from_id_salt("schedule_sort")
                    .selected_text(format!("Sort: {:?}", draft.parameters.sort))
                    .show_ui(ui, |ui| {
                        for &sort in draft.parameters.available_sorts() {
                            ui.selectable_value(
                                &mut draft.parameters.sort,
                                sort,
                                format!("{sort:?}"),
                            );
                        }
                    });
                ui.checkbox(&mut draft.parameters.sort_descending, "Rows descending");
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Columns · check to include, use arrows to reorder");
                if ui
                    .toggle_value(&mut draft.show_column_formatting, "Column formatting")
                    .changed()
                    && draft.show_column_formatting
                {
                    draft.show_conditional_formatting = false;
                }
                if ui
                    .toggle_value(
                        &mut draft.show_conditional_formatting,
                        "Conditional formatting",
                    )
                    .changed()
                    && draft.show_conditional_formatting
                {
                    draft.show_column_formatting = false;
                }
            });
            if draft.show_conditional_formatting {
                ui.group(|ui| {
                    conditional_formatting_controls(
                        ui,
                        &mut draft.parameters,
                        self.editor.document.model(),
                    )
                });
            }
            if draft.show_column_formatting {
                ui.group(|ui| column_formatting_controls(ui, draft));
            }
            ui.horizontal_wrapped(|ui| {
                for &column in draft.parameters.available_columns() {
                    let mut enabled = draft.parameters.columns.contains(&column);
                    if ui.checkbox(&mut enabled, column.label()).changed() {
                        if enabled {
                            draft.parameters.columns.push(column);
                        } else {
                            draft.parameters.columns.retain(|c| *c != column);
                            draft.parameters.column_formatting.remove(&column);
                            draft
                                .parameters
                                .conditional_formatting
                                .retain(|rule| rule.target != column);
                        }
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                for index in 0..draft.parameters.columns.len() {
                    ui.push_id(index, |ui| {
                        ui.label(draft.parameters.columns[index].label());
                        if ui.add_enabled(index > 0, egui::Button::new("←")).clicked() {
                            draft.parameters.columns.swap(index, index - 1);
                        }
                    });
                }
            });
            phase_controls(
                ui,
                &mut draft.parameters.phase,
                self.editor.document.model(),
            );
            if draft.parameters.category != ScheduleCategory::RoomFinish {
                ui.checkbox(
                    &mut draft.parameters.include_project_links,
                    "Include project links",
                )
                .on_hover_text("Include read-only rows from direct links and nested attachments.");
                if draft.parameters.include_project_links {
                    ui.collapsing("Project link visibility", |ui| {
                        schedule_link_controls(ui, &self.editor, &mut draft.parameters);
                    });
                }
                group_controls(
                    ui,
                    &mut draft.parameters,
                    &os_model::ScheduleGroupField::ALL,
                );
                filters::controls(ui, &mut draft.parameters, self.editor.document.model());
            } else {
                ui.collapsing("Room grouping", |ui| {
                    group_controls(
                        ui,
                        &mut draft.parameters,
                        &os_model::ScheduleGroupField::ROOM,
                    );
                });
                ui.collapsing("Room filters", |ui| {
                    filters::controls(ui, &mut draft.parameters, self.editor.document.model());
                });
            }
            if let Some(error) = &draft.error {
                ui.colored_label(crate::theme::ERROR, error);
            }
            ui.horizontal(|ui| {
                apply = ui.button("Save definition").clicked();
                cancel = ui.button("Cancel definition").clicked();
            });
        }
        if cancel {
            self.opening_schedule.definition_draft = None;
        }
        if apply {
            self.apply_definition();
        }
        ui.separator();
    }
}

fn phase_controls(ui: &mut egui::Ui, phase: &mut SchedulePhase, model: &Model) {
    use os_model::PhaseFilter;
    ui.horizontal_wrapped(|ui| {
        ui.label("Schedule phase");
        ui.selectable_value(phase, SchedulePhase::LegacyUnphased, "Legacy unphased");
        let mut aware = matches!(phase, SchedulePhase::PhaseAware { .. });
        if ui.checkbox(&mut aware, "Phase aware").changed() {
            *phase = if aware {
                SchedulePhase::PhaseAware {
                    target: model.latest_phase(),
                    filter: PhaseFilter::ShowAll,
                }
            } else {
                SchedulePhase::LegacyUnphased
            };
        }
        if let SchedulePhase::PhaseAware { target, filter } = phase {
            egui::ComboBox::from_id_salt("schedule_phase_target")
                .selected_text(target.map_or_else(
                    || "Latest phase (dynamic)".into(),
                    |id| {
                        model.phases.get(&id).map_or_else(
                            || "Missing phase".into(),
                            |p| format!("Pinned: {}", p.parameters.name),
                        )
                    },
                ))
                .show_ui(ui, |ui| {
                    ui.selectable_value(target, None, "Latest phase (dynamic)");
                    for p in model.ordered_phases() {
                        ui.selectable_value(
                            target,
                            Some(p.id()),
                            format!("Pinned: {}", p.parameters.name),
                        );
                    }
                });
            egui::ComboBox::from_id_salt("schedule_phase_filter")
                .height(
                    PhaseFilter::PRESETS.len() as f32
                        * (ui.spacing().interact_size.y + ui.spacing().item_spacing.y),
                )
                .selected_text(filter.label())
                .show_ui(ui, |ui| {
                    for &value in PhaseFilter::PRESETS.iter() {
                        ui.selectable_value(filter, value, value.label());
                    }
                });
        }
    });
}
