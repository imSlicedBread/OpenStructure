//! Read-only schedule rows that retain the selected instance columns.
use super::grouping::GroupReportRow;
use super::*;
use os_model::ScheduleCalculation;
use os_render::sheet::PaperTable;
use std::collections::BTreeSet;

pub(super) enum CollapsedRow<'a, 'r, T> {
    Values {
        cells: Vec<String>,
        members: &'a [&'r T],
    },
    Band(String),
}

fn collapse<'a, 'r, T>(
    units: Units,
    rows: Vec<GroupReportRow<'a, 'r, T>>,
    definition: &ScheduleParams,
    cell: fn(&T, ScheduleColumn) -> String,
    same_value: fn(&T, &T, ScheduleColumn) -> bool,
    measure: fn(&T, ScheduleColumn) -> Option<f64>,
) -> Vec<CollapsedRow<'a, 'r, T>> {
    rows.into_iter()
        .map(|row| match row {
            GroupReportRow::Band(text) => CollapsedRow::Band(text),
            GroupReportRow::Members(members) => {
                let first = members[0];
                let cells = definition
                    .columns
                    .iter()
                    .map(|&column| {
                        let calculation = definition.calculation(column);
                        if calculation != ScheduleCalculation::None {
                            calculations::value_in(
                                members,
                                column,
                                calculation,
                                measure,
                                definition.column_precision(column),
                                units,
                            )
                            .unwrap_or_default()
                        } else if column == ScheduleColumn::Count {
                            members.len().to_string()
                        } else if members[1..]
                            .iter()
                            .all(|row| same_value(first, row, column))
                        {
                            units
                                .measurement(Some(definition), column, measure(first, column))
                                .unwrap_or_else(|| cell(first, column))
                        } else {
                            definition.mixed_values_for(column).text().to_owned()
                        }
                    })
                    .collect();
                CollapsedRow::Values { cells, members }
            }
        })
        .collect()
}

#[cfg(test)]
pub(super) fn openings<'a, 'r>(
    sorted: &'a [&'r Row],
    definition: &ScheduleParams,
) -> Vec<CollapsedRow<'a, 'r, Row>> {
    openings_in(sorted, definition, Units::default())
}
pub(super) fn openings_in<'a, 'r>(
    sorted: &'a [&'r Row],
    definition: &ScheduleParams,
    units: Units,
) -> Vec<CollapsedRow<'a, 'r, Row>> {
    collapse(
        units,
        grouping::opening_report(units, sorted, definition),
        definition,
        Row::cell,
        Row::same_value,
        Row::measurement,
    )
}

pub(super) fn rooms<'a, 'r>(
    sorted: &'a [&'r rooms::RoomRow],
    definition: &ScheduleParams,
    units: Units,
) -> Vec<CollapsedRow<'a, 'r, rooms::RoomRow>> {
    collapse(
        units,
        rooms::group_report(sorted, definition, units),
        definition,
        rooms::RoomRow::cell,
        rooms::RoomRow::same_value,
        rooms::RoomRow::measurement,
    )
}

fn append<T>(
    table: &mut PaperTable,
    definition: &ScheduleParams,
    rows: Vec<CollapsedRow<'_, '_, T>>,
    matches: impl Fn(&T, &ScheduleFilter) -> bool,
    measure: fn(&T, ScheduleColumn) -> Option<f64>,
) {
    for row in rows {
        let cells = match row {
            CollapsedRow::Values { cells, members } => {
                if definition.conditional_format_on_sheets {
                    for (index, &column) in definition.columns.iter().enumerate() {
                        if let Some(fill) = conditional::collapsed_color(
                            definition, column, members, &matches, measure,
                        ) {
                            table
                                .cell_backgrounds
                                .insert((table.rows.len(), index), fill);
                        }
                    }
                }
                cells
            }
            CollapsedRow::Band(text) => {
                table.spanning_rows.insert(table.rows.len());
                let mut cells = vec![text];
                cells.resize(table.columns.len(), String::new());
                cells
            }
        };
        table.rows.push(cells);
    }
}

fn column_heading(definition: &ScheduleParams, column: ScheduleColumn, units: Units) -> String {
    let label = units.heading(Some(definition), column);
    let calculation = definition.calculation(column);
    if calculation == ScheduleCalculation::None {
        label
    } else {
        format!("{label} · {}", calculation.label())
    }
}

pub(super) fn paper(
    model: &Model,
    definition: &ScheduleParams,
    editor: Option<&Editor>,
) -> Result<PaperTable> {
    let units = Units::project(model);
    paper_in(model, definition, editor, units)
}
pub(super) fn paper_in(
    model: &Model,
    definition: &ScheduleParams,
    editor: Option<&Editor>,
    units: Units,
) -> Result<PaperTable> {
    definition.validate()?;
    let mut table = empty_instance_table(model, definition, units)?;
    table.columns = definition
        .columns
        .iter()
        .map(|&column| column_heading(definition, column, units))
        .collect();
    if definition.category == ScheduleCategory::RoomFinish {
        let rows = rooms::rows_with_sources(model, definition, editor)?;
        let sorted = rooms::ordered_by_group(&rows, definition);
        append(
            &mut table,
            definition,
            rooms(&sorted, definition, units),
            |row, filter| row.matches(model, filter),
            rooms::RoomRow::measurement,
        );
    } else {
        let rows = schedule_rows(model, Some(definition), editor)?;
        let sorted = grouping::ordered(&rows, Some(definition));
        append(
            &mut table,
            definition,
            openings_in(&sorted, definition, units),
            Row::matches,
            Row::measurement,
        );
    }
    Ok(table)
}

pub(super) fn show<T>(
    ui: &mut egui::Ui,
    units: Units,
    definition: &ScheduleParams,
    rows: Vec<CollapsedRow<'_, '_, T>>,
    mut select: impl FnMut(&mut egui::Ui, &[&T]) -> Option<BTreeSet<Id>>,
    matches: impl Fn(&T, &ScheduleFilter) -> bool,
    measure: fn(&T, ScheduleColumn) -> Option<f64>,
) -> Option<BTreeSet<Id>> {
    let mut selected = None;
    egui::Grid::new("collapsed_schedule")
        .striped(true)
        .show(ui, |ui| {
            ui.strong("Action");
            for &column in &definition.columns {
                display::cell(ui, Some(definition), column, |ui| {
                    ui.strong(column_heading(definition, column, units));
                });
            }
            ui.end_row();
            for (index, row) in rows.into_iter().enumerate() {
                match row {
                    CollapsedRow::Values { cells, members } => {
                        ui.push_id(index, |ui| {
                            if let Some(ids) = select(ui, members) {
                                selected = Some(ids);
                            }
                        });
                        for (&column, text) in definition.columns.iter().zip(cells) {
                            let fill = conditional::collapsed_color(
                                definition, column, members, &matches, measure,
                            );
                            display::highlighted_cell(ui, Some(definition), column, fill, |ui| {
                                ui.label(text);
                            });
                        }
                        ui.end_row();
                    }
                    CollapsedRow::Band(text) => {
                        grouping::draw_band(ui, &text, definition.columns.len() + 1);
                    }
                }
            }
        });
    selected
}
