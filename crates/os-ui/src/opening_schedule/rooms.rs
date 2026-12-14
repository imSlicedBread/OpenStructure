//! Live room intent and topology resolution shared by the schedule window and paper table.
use super::*;
use crate::project_links::RoomInputs;
use os_geometry::rooms::{SeedDiagnostic, derive_qualified_path_faces};
use os_model::ScheduleGroupField;
use std::cmp::Ordering;

#[cfg(test)]
pub(crate) mod tests;

pub(super) struct RoomRow {
    pub id: Id,
    pub level: Id,
    level_name: String,
    parameters: os_model::RoomParams,
    finishes: [String; 3],
    pub area: Option<f64>,
    pub perimeter: Option<f64>,
    pub status: String,
}

#[cfg(test)]
pub(super) fn rows(model: &Model, definition: &ScheduleParams) -> Result<Vec<RoomRow>> {
    rows_with_sources(model, definition, None)
}

pub(super) fn rows_with_sources(
    model: &Model,
    definition: &ScheduleParams,
    editor: Option<&crate::Editor>,
) -> Result<Vec<RoomRow>> {
    definition.validate()?;
    definition.validate_phase_filters(model)?;
    os_core::ensure(
        definition.category == ScheduleCategory::RoomFinish,
        "expected room finish schedule",
    )?;
    let schedule_phase = definition.phase.resolve(model)?;
    let mut levels = std::collections::BTreeMap::new();
    let mut result = Vec::new();
    for room in model.rooms.values() {
        let p = &room.parameters;
        let boundary_phase = if let Some((target, filter)) = schedule_phase {
            let status = model.phase_status(room.id(), target)?;
            if !filter.includes(status) {
                continue;
            }
            match status {
                // A demolished room is reported as it existed immediately before
                // demolition, while all other visible rooms use target topology.
                os_model::PhaseStatus::Demolished => Some(previous_phase(model, target)?),
                _ => Some(target),
            }
        } else {
            None
        };
        let topology_key = (p.level, boundary_phase);
        if let std::collections::btree_map::Entry::Vacant(entry) = levels.entry(topology_key) {
            let inputs = match editor {
                Some(editor) => editor.room_boundary_inputs(p.level, boundary_phase)?,
                None => RoomInputs::native(model, p.level, boundary_phase)?,
            };
            entry.insert(match inputs.diagnostic {
                Some(message) => Err(message),
                None => derive_qualified_path_faces(&inputs.paths)
                    .map_err(|error| format!("Room boundary derivation failed: {error:?}")),
            });
        }
        let resolved = match &levels[&topology_key] {
            Err(error) => Err(error.clone()),
            Ok(faces) => faces
                .key(&p.boundary_signature)
                .ok_or(SeedDiagnostic::FaceChanged)
                .and_then(|key| faces.faces.resolve_seed(p.seed, &key))
                .map(|face| (face.area_m2, face.perimeter_m))
                .map_err(|error| {
                    match error {
                        SeedDiagnostic::InvalidSeed => "Room seed is invalid",
                        SeedDiagnostic::OnBoundary => "Room seed lies on a room boundary",
                        SeedDiagnostic::NotEnclosed => "Room is not enclosed",
                        SeedDiagnostic::AmbiguousBoundary => "Room lies in overlapping boundaries",
                        SeedDiagnostic::FaceChanged => "Room enclosure changed; reassign room",
                    }
                    .to_owned()
                }),
        };
        let (area, perimeter, status) = match resolved {
            Ok((area, perimeter)) => (Some(area), Some(perimeter), "Enclosed".into()),
            Err(message) => (None, None, message),
        };
        let level = model
            .levels
            .get(&p.level)
            .ok_or_else(|| Error::Invalid("Room level is missing".into()))?;
        let row = RoomRow {
            id: room.id(),
            level: p.level,
            level_name: level.parameters.name.clone(),
            parameters: p.clone(),
            finishes: [
                (p.floor_material, &p.floor_finish),
                (p.wall_material, &p.wall_finish),
                (p.ceiling_material, &p.ceiling_finish),
            ]
            .map(|(material, code)| {
                let name = material
                    .and_then(|id| model.materials.get(&id))
                    .map(|m| m.parameters.name.as_str());
                match (name, code.as_deref()) {
                    (Some(name), Some(code)) => format!("{name} · {code}"),
                    (Some(name), None) => name.to_owned(),
                    (None, Some(code)) => code.to_owned(),
                    (None, None) => String::new(),
                }
            }),
            area,
            perimeter,
            status,
        };
        if definition
            .filters
            .iter()
            .all(|filter| row.matches(model, filter))
        {
            result.push(row);
        }
    }
    let descending = definition.sort_descending;
    result.sort_by(|a, b| {
        let order = match definition.sort {
            ScheduleSort::Area => {
                compare_optional(a.area, b.area, descending, |a, b| a.total_cmp(&b))
            }
            ScheduleSort::Perimeter => {
                compare_optional(a.perimeter, b.perimeter, descending, |a, b| a.total_cmp(&b))
            }
            sort => in_direction(
                match sort {
                    ScheduleSort::LevelNumber => (&a.level_name, &a.parameters.number)
                        .cmp(&(&b.level_name, &b.parameters.number)),
                    ScheduleSort::Number => a.parameters.number.cmp(&b.parameters.number),
                    ScheduleSort::Name => a.parameters.name.cmp(&b.parameters.name),
                    _ => unreachable!("validated room sort"),
                },
                descending,
            ),
        };
        order.then(a.id.cmp(&b.id))
    });
    Ok(result)
}

fn previous_phase(model: &Model, target: Id) -> Result<Id> {
    let phases = model.ordered_phases();
    let index = phases
        .iter()
        .position(|phase| phase.id() == target)
        .ok_or_else(|| Error::Invalid("schedule phase is unavailable".into()))?;
    index
        .checked_sub(1)
        .map(|previous| phases[previous].id())
        .ok_or_else(|| Error::Invalid("demolished room has no preceding phase".into()))
}

impl RoomRow {
    pub(super) fn matches(&self, model: &Model, filter: &ScheduleFilter) -> bool {
        match filter {
            ScheduleFilter::CreatedIn { phase } => model
                .element_lifecycle(self.id)
                .is_some_and(|lifecycle| lifecycle.created_in == *phase),
            ScheduleFilter::DemolishedIn { phase } => model
                .element_lifecycle(self.id)
                .is_some_and(|lifecycle| lifecycle.demolished_in == *phase),
            ScheduleFilter::Text {
                field,
                operator,
                value,
            } => {
                let text = match field {
                    ScheduleTextField::Name => &self.parameters.name,
                    ScheduleTextField::Number => &self.parameters.number,
                    ScheduleTextField::Level => &self.level_name,
                    ScheduleTextField::FloorFinish => &self.finishes[0],
                    ScheduleTextField::WallFinish => &self.finishes[1],
                    ScheduleTextField::CeilingFinish => &self.finishes[2],
                    ScheduleTextField::EnclosureStatus => &self.status,
                    _ => unreachable!("validated room text filter"),
                };
                operator.matches(text, value)
            }
            ScheduleFilter::Numeric {
                field,
                operator,
                value,
            } => {
                let measured = match field {
                    ScheduleNumericField::Area => self.area,
                    ScheduleNumericField::Perimeter => self.perimeter,
                    _ => unreachable!("validated room number filter"),
                };
                measured.is_some_and(|actual| operator.matches(actual, *value))
            }
        }
    }
    pub(super) fn measurement(&self, column: ScheduleColumn) -> Option<f64> {
        match column {
            ScheduleColumn::Area => self.area,
            ScheduleColumn::Perimeter => self.perimeter,
            _ => None,
        }
    }

    pub(super) fn same_value(&self, other: &Self, column: ScheduleColumn) -> bool {
        let a = &self.parameters;
        let b = &other.parameters;
        match column {
            ScheduleColumn::Level => self.level == other.level,
            ScheduleColumn::Number => a.number == b.number,
            ScheduleColumn::Name => a.name == b.name,
            ScheduleColumn::FloorFinish => {
                (a.floor_material, &a.floor_finish) == (b.floor_material, &b.floor_finish)
            }
            ScheduleColumn::WallFinish => {
                (a.wall_material, &a.wall_finish) == (b.wall_material, &b.wall_finish)
            }
            ScheduleColumn::CeilingFinish => {
                (a.ceiling_material, &a.ceiling_finish) == (b.ceiling_material, &b.ceiling_finish)
            }
            ScheduleColumn::Area => self.area == other.area,
            ScheduleColumn::Perimeter => self.perimeter == other.perimeter,
            ScheduleColumn::EnclosureStatus => self.status == other.status,
            _ => unreachable!("validated room column"),
        }
    }

    pub(super) fn display_cell(
        &self,
        column: ScheduleColumn,
        definition: &ScheduleParams,
        units: Units,
    ) -> String {
        units
            .measurement(Some(definition), column, self.measurement(column))
            .unwrap_or_else(|| self.cell(column))
    }

    pub(super) fn cell(&self, column: ScheduleColumn) -> String {
        match column {
            ScheduleColumn::Count => "1".into(),
            ScheduleColumn::Level => self.level_name.clone(),
            ScheduleColumn::Number => self.parameters.number.clone(),
            ScheduleColumn::Name => self.parameters.name.clone(),
            ScheduleColumn::FloorFinish => self.finishes[0].clone(),
            ScheduleColumn::WallFinish => self.finishes[1].clone(),
            ScheduleColumn::CeilingFinish => self.finishes[2].clone(),
            ScheduleColumn::Area => self.area.map(|v| format!("{v:.2}")).unwrap_or_default(),
            ScheduleColumn::Perimeter => self
                .perimeter
                .map(|v| format!("{v:.2}"))
                .unwrap_or_default(),
            ScheduleColumn::EnclosureStatus => self.status.clone(),
            _ => unreachable!("validated room column"),
        }
    }
}

fn finish_key(row: &RoomRow, field: ScheduleGroupField) -> (usize, Option<Id>, Option<&str>) {
    let p = &row.parameters;
    match field {
        ScheduleGroupField::FloorFinish => (0, p.floor_material, p.floor_finish.as_deref()),
        ScheduleGroupField::WallFinish => (1, p.wall_material, p.wall_finish.as_deref()),
        ScheduleGroupField::CeilingFinish => (2, p.ceiling_material, p.ceiling_finish.as_deref()),
        _ => unreachable!("validated finish group key"),
    }
}

fn compare_group(a: &RoomRow, b: &RoomRow, field: ScheduleGroupField) -> Ordering {
    match field {
        ScheduleGroupField::Level => (&a.level_name, a.level).cmp(&(&b.level_name, b.level)),
        ScheduleGroupField::Name => a.parameters.name.cmp(&b.parameters.name),
        ScheduleGroupField::EnclosureStatus => a.status.cmp(&b.status),
        _ => {
            let (index, a_material, a_code) = finish_key(a, field);
            let (_, b_material, b_code) = finish_key(b, field);
            (&a.finishes[index], a_material, a_code).cmp(&(&b.finishes[index], b_material, b_code))
        }
    }
}

fn group_label(row: &RoomRow, field: ScheduleGroupField) -> String {
    match field {
        ScheduleGroupField::Level => format!("{} [{}]", row.level_name, row.level),
        ScheduleGroupField::Name => row.parameters.name.clone(),
        ScheduleGroupField::EnclosureStatus => row.status.clone(),
        _ => {
            let (index, material, code) = finish_key(row, field);
            if row.finishes[index].is_empty() {
                "(No finish)".into()
            } else if let Some(id) = material {
                match code {
                    Some(code) => format!("{} [material {id}, code {code}]", row.finishes[index]),
                    None => format!("{} [material {id}]", row.finishes[index]),
                }
            } else {
                format!("{} [code]", row.finishes[index])
            }
        }
    }
}

fn group_total(members: &[&RoomRow], column: ScheduleColumn, units: Units) -> String {
    members
        .iter()
        .filter_map(|room| room.measurement(column))
        .reduce(|sum, value| sum + value)
        .map(|total| units.formatted(column, total, None))
        .unwrap_or_default()
}

pub(super) fn ordered_by_group<'a>(
    rows: &'a [RoomRow],
    definition: &ScheduleParams,
) -> Vec<&'a RoomRow> {
    grouping::ordered_by(
        rows,
        &definition.group_by,
        definition.group_descending,
        compare_group,
    )
}

pub(super) fn itemized<'a>(
    rows: &'a [RoomRow],
    definition: &ScheduleParams,
    units: Units,
) -> Vec<grouping::ItemizedRow<'a, RoomRow>> {
    grouping::itemize(group_report(
        &ordered_by_group(rows, definition),
        definition,
        units,
    ))
}

pub(super) fn group_report<'a, 'r>(
    sorted: &'a [&'r RoomRow],
    definition: &ScheduleParams,
    units: Units,
) -> Vec<grouping::GroupReportRow<'a, 'r, RoomRow>> {
    grouping::group_report(
        sorted,
        definition,
        compare_group,
        |row, key| format!("{}: {}", key.label(), group_label(row, key)),
        |members, title| {
            let mut line = format!("{title} · Count: {}", members.len());
            for (column, label) in [
                (ScheduleColumn::Area, "Area"),
                (ScheduleColumn::Perimeter, "Perimeter"),
            ] {
                let unit = units.suffix(column);
                if definition.columns.contains(&column)
                    && (!definition.collapse_groups
                        || definition.calculation(column) == os_model::ScheduleCalculation::None)
                    && let Some(value) = calculations::value_in(
                        members,
                        column,
                        os_model::ScheduleCalculation::Total,
                        RoomRow::measurement,
                        definition.column_precision(column),
                        units,
                    )
                {
                    line.push_str(&format!(" · {label}: {value} {unit}"));
                }
            }
            calculations::append_totals(
                &mut line,
                members,
                definition,
                RoomRow::measurement,
                units,
            );
            line
        },
    )
}

pub(super) fn grouped_table(
    rows: &[RoomRow],
    definition: &ScheduleParams,
    units: Units,
) -> os_render::sheet::PaperTable {
    let keys = &definition.group_by;
    let sorted = ordered_by_group(rows, definition);
    let mut columns = grouping::summary_columns(keys);
    columns.extend([units.title("Area (m²)"), units.title("Perimeter (m)")]);
    os_render::sheet::PaperTable {
        heading: definition.name.clone(),
        columns,
        column_alignments: Vec::new(),
        rows: grouping::summary_rows_by(
            &sorted,
            definition,
            compare_group,
            group_label,
            "Grand total",
        )
        .into_iter()
        .map(|mut group| {
            if let Some(members) = group.members {
                group
                    .cells
                    .push(group_total(members, ScheduleColumn::Area, units));
                group
                    .cells
                    .push(group_total(members, ScheduleColumn::Perimeter, units));
            } else {
                group.cells.extend([String::new(), String::new()]);
            }
            group.cells
        })
        .collect(),
        spanning_rows: Default::default(),
        cell_backgrounds: Default::default(),
        footer: vec![],
    }
}

pub(super) fn area_summary(
    rows: &[RoomRow],
    definition: &ScheduleParams,
    units: Units,
) -> Vec<String> {
    if !definition.columns.contains(&ScheduleColumn::Area) {
        return vec![];
    }
    let (area, count) = rows
        .iter()
        .filter_map(|row| row.area)
        .fold((0.0, 0), |(sum, count), area| (sum + area, count + 1));
    let mut summary = Vec::new();
    if count > 0 {
        let precision = definition
            .column_precision(ScheduleColumn::Area)
            .unwrap_or(2);
        summary.push(format!(
            "Area subtotal: {} {}",
            units.formatted(ScheduleColumn::Area, area, Some(precision)),
            units.suffix(ScheduleColumn::Area)
        ));
    }
    let unresolved = rows.len() - count;
    if unresolved > 0 {
        summary.push(format!("Rooms without a resolved area: {unresolved}"));
    }
    summary
}

impl DesktopApp {
    pub(crate) fn select_schedule_room(&mut self, id: Id) {
        let Some(room) = self.editor.document.model().rooms.get(&id) else {
            return;
        };
        let view = floor_plan(self.editor.document.model(), room.parameters.level);
        if let Some(view) = view {
            self.plans.active_sheet = None;
            self.focus_plan(Some(view));
        }
        self.select(Some(id));
        self.status = if view.is_some() {
            "Room selected in its floor plan."
        } else {
            "Room selected. Create a floor plan on its level to navigate to it."
        }
        .into();
    }

    pub(super) fn room_schedule_rows(&mut self, ui: &mut egui::Ui, definition: &ScheduleParams) {
        let units = Units::project(self.editor.document.model());
        ui.label(format!("Materials and finish codes • Area in {} from schedule-phase boundaries • Click a row to edit room properties",units.suffix(ScheduleColumn::Area)));
        match rows_with_sources(self.editor.document.model(), definition, Some(&self.editor)) {
            Err(error) => {
                ui.colored_label(crate::theme::ERROR, error.to_string());
            }
            Ok(rows) => {
                if rows.is_empty() {
                    ui.label("No rooms.");
                }
                if definition.collapse_groups {
                    let sorted = ordered_by_group(&rows, definition);
                    let selected = egui::ScrollArea::both()
                        .show(ui, |ui| {
                            collapsed::show(
                                ui,
                                units,
                                definition,
                                collapsed::rooms(&sorted, definition, units),
                                |ui, members| {
                                    ui.button("Select rooms")
                                        .clicked()
                                        .then(|| members.iter().map(|room| room.id).collect())
                                },
                                |room, filter| room.matches(self.editor.document.model(), filter),
                                RoomRow::measurement,
                            )
                        })
                        .inner;
                    if let Some(ids) = selected {
                        if ids.len() == 1 {
                            self.select_schedule_room(*ids.first().unwrap());
                        } else {
                            self.set_selection_set(ids);
                        }
                    }
                    return;
                }
                if definition.group_by.is_empty() {
                    for line in area_summary(&rows, definition, units) {
                        ui.label(line);
                    }
                }
                if rows.iter().any(|r| {
                    Some(r.id) == self.selected
                        && floor_plan(self.editor.document.model(), r.level).is_none()
                }) {
                    ui.label("Room selected. Create a floor plan on its level to navigate to it.");
                }
                let mut selected = None;
                egui::ScrollArea::both().show(ui, |ui| {
                    if !definition.group_by.is_empty() && !definition.itemize_groups {
                        let table = grouped_table(&rows, definition, units);
                        ui.heading("Grouped room totals");
                        ui.label(
                            "Area and perimeter totals include rooms with resolved measurements.",
                        );
                        egui::Grid::new("room_group_summary")
                            .striped(true)
                            .show(ui, |ui| {
                                for column in table.columns {
                                    ui.strong(column);
                                }
                                ui.end_row();
                                for row in table.rows {
                                    for cell in row {
                                        ui.label(cell);
                                    }
                                    ui.end_row();
                                }
                            });
                        ui.separator();
                        ui.heading("Room instances");
                    }
                    egui::Grid::new("room_finish_schedule")
                        .striped(true)
                        .show(ui, |ui| {
                            for &column in &definition.columns {
                                display::cell(ui, Some(definition), column, |ui| {
                                    ui.strong(units.heading(Some(definition), column));
                                });
                            }
                            ui.end_row();
                            let lines = if definition.itemize_groups {
                                itemized(&rows, definition, units)
                            } else {
                                rows.iter().map(grouping::ItemizedRow::Instance).collect()
                            };
                            for line in lines {
                                let row = match line {
                                    grouping::ItemizedRow::Instance(row) => row,
                                    grouping::ItemizedRow::Band(text) => {
                                        grouping::draw_band(ui, &text, definition.columns.len());
                                        continue;
                                    }
                                };
                                ui.push_id(row.id, |ui| {
                                    for &column in &definition.columns {
                                        let fill =
                                            conditional::color(definition, column, |filter| {
                                                row.matches(self.editor.document.model(), filter)
                                            });
                                        display::highlighted_cell(
                                            ui,
                                            Some(definition),
                                            column,
                                            fill,
                                            |ui| {
                                                if ui
                                                    .selectable_label(
                                                        self.selected == Some(row.id),
                                                        row.display_cell(column, definition, units),
                                                    )
                                                    .clicked()
                                                {
                                                    selected = Some(row.id);
                                                }
                                            },
                                        );
                                    }
                                    ui.end_row();
                                });
                            }
                        });
                });
                if let Some(id) = selected {
                    self.select_schedule_room(id);
                }
            }
        }
    }
}
