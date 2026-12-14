//! Shared read-only group counts for UI, paper and CSV.
use super::*;
use os_model::{MAX_SCHEDULE_GROUP_FIELDS, ScheduleGroupField};
use std::cmp::Ordering;

#[cfg(test)]
mod tests;

fn compare(a: &Row, b: &Row, field: ScheduleGroupField) -> Ordering {
    match field {
        ScheduleGroupField::Level => (a.source_project, a.level).cmp(&(b.source_project, b.level)),
        ScheduleGroupField::Kind => {
            (a.kind == OpeningKind::Window).cmp(&(b.kind == OpeningKind::Window))
        }
        ScheduleGroupField::Type => (a.source_project, a.type_id)
            .cmp(&(b.source_project, b.type_id))
            .then_with(|| {
                if a.type_id.is_none() {
                    (a.kind == OpeningKind::Window).cmp(&(b.kind == OpeningKind::Window))
                } else {
                    Ordering::Equal
                }
            }),
        ScheduleGroupField::Width => number_cmp(a.width, b.width),
        ScheduleGroupField::Height => number_cmp(a.height, b.height),
        ScheduleGroupField::Sill => number_cmp(a.sill, b.sill),
        _ => unreachable!("validated opening group key"),
    }
}

pub(super) fn same_key(a: &Row, b: &Row, field: ScheduleGroupField) -> bool {
    compare(a, b, field).is_eq()
}

fn number_cmp(a: f64, b: f64) -> Ordering {
    if a == b {
        Ordering::Equal
    } else {
        a.total_cmp(&b)
    }
}

fn label(row: &Row, field: ScheduleGroupField, labels: &display::QuantityLabels) -> String {
    let units = labels.units;
    match field {
        ScheduleGroupField::Level => format!("Level: {} [{}]", row.level_name, row.level),
        ScheduleGroupField::Kind => format!("Kind: {:?}", row.kind),
        ScheduleGroupField::Type if row.source_project.is_some() => {
            format!("Type: {} [{}]", row.type_name, row.qualified_type_id())
        }
        ScheduleGroupField::Type => row.type_id.map_or_else(
            || format!("Type: Legacy {:?}", row.kind),
            |id| format!("Type: {} [{id}]", row.type_name),
        ),
        ScheduleGroupField::Width => format!(
            "{}: {}",
            units.title("Width (m)"),
            labels.format(ScheduleColumn::Width, row.width)
        ),
        ScheduleGroupField::Height => format!(
            "{}: {}",
            units.title("Height (m)"),
            labels.format(ScheduleColumn::Height, row.height)
        ),
        ScheduleGroupField::Sill => format!(
            "{}: {}",
            units.title("Sill (m)"),
            labels.format(
                ScheduleColumn::Sill,
                if row.sill == 0.0 { 0.0 } else { row.sill }
            )
        ),
        _ => unreachable!("validated opening group key"),
    }
}

pub(super) fn ordered<'a>(rows: &'a [Row], definition: Option<&ScheduleParams>) -> Vec<&'a Row> {
    let (keys, descending) = definition
        .map_or((&[][..], [false; MAX_SCHEDULE_GROUP_FIELDS]), |params| {
            (params.group_by.as_slice(), params.group_descending)
        });
    ordered_by(rows, keys, descending, compare)
}

pub(super) fn ordered_by<'a, T>(
    rows: &'a [T],
    keys: &[ScheduleGroupField],
    descending: [bool; MAX_SCHEDULE_GROUP_FIELDS],
    compare: impl Fn(&T, &T, ScheduleGroupField) -> Ordering,
) -> Vec<&'a T> {
    let mut rows: Vec<_> = rows.iter().collect();
    // Stable sort retains saved instance sort and UUID ties within groups.
    rows.sort_by(|a, b| {
        keys.iter()
            .zip(descending)
            .map(|(&key, descending)| in_direction(compare(a, b, key), descending))
            .find(|o| !o.is_eq())
            .unwrap_or(Ordering::Equal)
    });
    rows
}

pub(super) struct SummaryRow<'a, T> {
    pub cells: Vec<String>,
    pub members: Option<&'a [&'a T]>,
}

#[cfg(test)]
fn summary_rows<'a>(
    sorted: &'a [&'a Row],
    definition: &ScheduleParams,
) -> Vec<SummaryRow<'a, Row>> {
    summary_rows_in(Units::default(), sorted, definition)
}
pub(super) fn summary_rows_in<'a>(
    units: Units,
    sorted: &'a [&'a Row],
    definition: &ScheduleParams,
) -> Vec<SummaryRow<'a, Row>> {
    let labels = display::QuantityLabels::new(units, sorted.iter().copied());
    summary_rows_by(
        sorted,
        definition,
        compare,
        |row, key| label(row, key, &labels),
        "Grand count",
    )
}

pub(super) fn summary_rows_by<'a, T>(
    sorted: &'a [&'a T],
    definition: &ScheduleParams,
    compare: impl Fn(&T, &T, ScheduleGroupField) -> Ordering,
    label: impl Fn(&T, ScheduleGroupField) -> String,
    grand_label: &str,
) -> Vec<SummaryRow<'a, T>> {
    let mut output = Vec::new();
    let keys = &definition.group_by;
    if !keys.is_empty() {
        visit_groups(sorted, definition, 0, &compare, &mut |event| {
            let (depth, members, kind, count) = match event {
                GroupEvent::Header(depth, members) => (depth, members, "Header", String::new()),
                GroupEvent::End(depth, members) => {
                    let leaf = depth + 1 == keys.len();
                    if !leaf && definition.group_formatting[depth].hide_subtotal {
                        return;
                    }
                    (
                        depth,
                        members,
                        if leaf { "Group" } else { "Subtotal" },
                        members.len().to_string(),
                    )
                }
                GroupEvent::Spacer => {
                    output.push(SummaryRow {
                        cells: vec![String::new(); keys.len() + 2],
                        members: None,
                    });
                    return;
                }
                GroupEvent::Leaf(_) => return,
            };
            let mut cells = vec![kind.into()];
            cells.extend(keys[..=depth].iter().map(|&key| label(members[0], key)));
            cells.resize(1 + keys.len(), String::new());
            let members = (!count.is_empty()).then_some(members);
            cells.push(count);
            output.push(SummaryRow { cells, members });
        });
    }
    if !definition.hide_grand_total {
        let mut grand = vec![grand_label.into()];
        grand.resize(1 + definition.group_by.len(), String::new());
        grand.push(sorted.len().to_string());
        output.push(SummaryRow {
            cells: grand,
            members: Some(sorted),
        });
    }
    output
}

enum GroupEvent<'a, 'r, T> {
    Header(usize, &'a [&'r T]),
    Leaf(&'a [&'r T]),
    End(usize, &'a [&'r T]),
    Spacer,
}

fn visit_groups<'a, 'r, T>(
    rows: &'a [&'r T],
    definition: &ScheduleParams,
    depth: usize,
    compare: &impl Fn(&T, &T, ScheduleGroupField) -> Ordering,
    emit: &mut impl FnMut(GroupEvent<'a, 'r, T>),
) {
    let keys = &definition.group_by;
    let format = definition.group_formatting[depth];
    let leaf = depth + 1 == keys.len();
    let mut start = 0;
    while start < rows.len() {
        let first = rows[start];
        let mut end = start + 1;
        while end < rows.len() && compare(first, rows[end], keys[depth]).is_eq() {
            end += 1;
        }
        let members = &rows[start..end];
        if format.header {
            emit(GroupEvent::Header(depth, members));
        }
        if leaf {
            emit(GroupEvent::Leaf(members));
        } else {
            visit_groups(members, definition, depth + 1, compare, emit);
        }
        emit(GroupEvent::End(depth, members));
        if format.blank_line && end < rows.len() {
            emit(GroupEvent::Spacer);
        }
        start = end;
    }
}

pub(super) enum ItemizedRow<'a, T> {
    Instance(&'a T),
    Band(String),
}

pub(super) enum GroupReportRow<'a, 'r, T> {
    Members(&'a [&'r T]),
    Band(String),
}

pub(super) fn itemized_openings<'a>(
    units: Units,
    sorted: &[&'a Row],
    definition: &ScheduleParams,
) -> Vec<ItemizedRow<'a, Row>> {
    itemize(opening_report(units, sorted, definition))
}

pub(super) fn opening_report<'a, 'r>(
    units: Units,
    sorted: &'a [&'r Row],
    definition: &ScheduleParams,
) -> Vec<GroupReportRow<'a, 'r, Row>> {
    let labels = display::QuantityLabels::new(units, sorted.iter().copied());
    group_report(
        sorted,
        definition,
        compare,
        |row, key| label(row, key, &labels),
        |members, title| {
            let mut line = format!("{title} · Count: {}", members.len());
            calculations::append_totals(&mut line, members, definition, Row::measurement, units);
            line
        },
    )
}

pub(super) fn itemize<'a, T>(rows: Vec<GroupReportRow<'_, 'a, T>>) -> Vec<ItemizedRow<'a, T>> {
    let mut lines = Vec::new();
    for row in rows {
        match row {
            GroupReportRow::Members(members) => {
                lines.extend(members.iter().copied().map(ItemizedRow::Instance));
            }
            GroupReportRow::Band(text) => lines.push(ItemizedRow::Band(text)),
        }
    }
    lines
}

pub(super) fn group_report<'a, 'r, T>(
    sorted: &'a [&'r T],
    definition: &ScheduleParams,
    compare: impl Fn(&T, &T, ScheduleGroupField) -> Ordering,
    label: impl Fn(&T, ScheduleGroupField) -> String,
    total: impl Fn(&[&T], &str) -> String,
) -> Vec<GroupReportRow<'a, 'r, T>> {
    let mut lines = Vec::new();
    let keys = &definition.group_by;
    if keys.is_empty() {
        if !sorted.is_empty() {
            lines.push(GroupReportRow::Members(sorted));
        }
        return lines;
    }

    visit_groups(sorted, definition, 0, &compare, &mut |event| match event {
        GroupEvent::Header(depth, members) => {
            lines.push(GroupReportRow::Band(label(members[0], keys[depth])));
        }
        GroupEvent::Leaf(members) => lines.push(GroupReportRow::Members(members)),
        GroupEvent::End(depth, members) => {
            if !definition.group_formatting[depth].hide_subtotal {
                let title = format!("Subtotal · {}", label(members[0], keys[depth]));
                lines.push(GroupReportRow::Band(total(members, &title)));
            }
        }
        GroupEvent::Spacer => lines.push(GroupReportRow::Band(String::new())),
    });
    if !definition.hide_grand_total {
        lines.push(GroupReportRow::Band(total(sorted, "Grand total")));
    }
    lines
}

pub(super) fn draw_band(ui: &mut egui::Ui, text: &str, columns: usize) {
    if text.is_empty() {
        ui.label("");
    } else {
        ui.strong(text);
    }
    for _ in 1..columns {
        ui.label("");
    }
    ui.end_row();
}

pub(super) fn summary_columns(keys: &[ScheduleGroupField]) -> Vec<String> {
    let mut columns = vec!["Row".into()];
    columns.extend(keys.iter().map(|key| key.label().to_owned()));
    columns.push("Count".into());
    columns
}

pub(super) fn table(rows: &[Row], definition: &ScheduleParams) -> os_render::sheet::PaperTable {
    table_in(rows, definition, Units::default())
}
pub(super) fn table_in(
    rows: &[Row],
    definition: &ScheduleParams,
    units: Units,
) -> os_render::sheet::PaperTable {
    let keys = &definition.group_by;
    let sorted = ordered(rows, Some(definition));
    os_render::sheet::PaperTable {
        heading: definition.name.clone(),
        columns: summary_columns(keys),
        column_alignments: Vec::new(),
        rows: summary_rows_in(units, &sorted, definition)
            .into_iter()
            .map(|row| row.cells)
            .collect(),
        spanning_rows: Default::default(),
        cell_backgrounds: Default::default(),
        footer: vec![],
    }
}
