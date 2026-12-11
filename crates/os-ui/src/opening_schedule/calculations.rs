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

pub(super) fn value<T>(
    members: &[&T],
    column: ScheduleColumn,
    calculation: ScheduleCalculation,
    measure: fn(&T, ScheduleColumn) -> Option<f64>,
    precision: Option<usize>,
) -> Option<String> {
    let precision = precision.or_else(|| column.measurement_precision())?;
    let (value, max) = result(members, column, calculation, measure)?;
    Some(if let Some(max) = max {
        format!("{value:.precision$} – {max:.precision$}")
    } else {
        format!("{value:.precision$}")
    })
}

pub(super) fn append_totals<T>(
    text: &mut String,
    members: &[&T],
    definition: &ScheduleParams,
    measure: fn(&T, ScheduleColumn) -> Option<f64>,
) {
    if !definition.collapse_groups {
        return;
    }
    for &column in &definition.columns {
        let calculation = definition.calculation(column);
        if calculation != ScheduleCalculation::None
            && let Some(value) = value(
                members,
                column,
                calculation,
                measure,
                definition.column_precision(column),
            )
        {
            text.push_str(&format!(
                " · {} {}: {value}",
                calculation.label(),
                column.label()
            ));
        }
    }
}
