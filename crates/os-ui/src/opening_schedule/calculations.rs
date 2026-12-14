//! Measurement calculations for collapsed schedule rows and their totals.
use super::*;
use os_model::ScheduleCalculation;

pub(super) fn result<T>(
    members: &[&T],
    column: ScheduleColumn,
    calculation: ScheduleCalculation,
    measure: fn(&T, ScheduleColumn) -> Option<f64>,
) -> Option<(f64, Option<f64>)> {
    let mut values = members.iter().filter_map(|row| measure(row, column));
    let first = values.next()?;
    let (value, max) = match calculation {
        ScheduleCalculation::None => return None,
        ScheduleCalculation::Total => (values.fold(first, |sum, value| sum + value), None),
        ScheduleCalculation::Minimum => (values.fold(first, f64::min), None),
        ScheduleCalculation::Maximum => (values.fold(first, f64::max), None),
        ScheduleCalculation::Range => {
            let (min, max) = values.fold((first, first), |(min, max), value| {
                (min.min(value), max.max(value))
            });
            (min, Some(max))
        }
    };
    (value.is_finite() && max.is_none_or(f64::is_finite)).then_some((value, max))
}

#[cfg(test)]
pub(super) fn value<T>(
    members: &[&T],
    column: ScheduleColumn,
    calculation: ScheduleCalculation,
    measure: fn(&T, ScheduleColumn) -> Option<f64>,
    precision: Option<usize>,
) -> Option<String> {
    value_in(
        members,
        column,
        calculation,
        measure,
        precision,
        Units::default(),
    )
}
pub(super) fn value_in<T>(
    members: &[&T],
    column: ScheduleColumn,
    calculation: ScheduleCalculation,
    measure: fn(&T, ScheduleColumn) -> Option<f64>,
    precision: Option<usize>,
    units: Units,
) -> Option<String> {
    column.measurement_precision()?;
    let (value, max) = result(members, column, calculation, measure)?;
    let mut text = units.formatted(column, value, precision);
    if let Some(max) = max {
        text.push_str(" – ");
        text.push_str(&units.formatted(column, max, precision));
    }
    Some(text)
}

pub(super) fn append_totals<T>(
    text: &mut String,
    members: &[&T],
    definition: &ScheduleParams,
    measure: fn(&T, ScheduleColumn) -> Option<f64>,
    units: Units,
) {
    if !definition.collapse_groups {
        return;
    }
    for &column in &definition.columns {
        let calculation = definition.calculation(column);
        if calculation != ScheduleCalculation::None
            && let Some(value) = value_in(
                members,
                column,
                calculation,
                measure,
                definition.column_precision(column),
                units,
            )
        {
            text.push_str(&format!(
                " · {} {}: {value}",
                calculation.label(),
                units.title(column.label())
            ));
        }
    }
}
