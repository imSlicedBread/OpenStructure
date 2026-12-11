//! Conditional cell fills evaluated against the same resolved values as filters.
use super::*;
use os_model::ScheduleCalculation;
use os_render::sheet::PaperColor;

pub(super) fn color(
    definition: &ScheduleParams,
    column: ScheduleColumn,
    matches: impl Fn(&ScheduleFilter) -> bool,
) -> Option<PaperColor> {
    definition
        .conditional_formatting
        .iter()
        .find(|rule| rule.target == column && matches(&rule.condition))
        .map(|rule| {
            let [red, green, blue] = rule.background;
            PaperColor { red, green, blue }
        })
}

pub(super) fn collapsed_color<T>(
    definition: &ScheduleParams,
    column: ScheduleColumn,
    members: &[&T],
    matches: impl Fn(&T, &ScheduleFilter) -> bool,
    measure: fn(&T, ScheduleColumn) -> Option<f64>,
) -> Option<PaperColor> {
    color(definition, column, |condition| {
        if let ScheduleFilter::Numeric {
            field,
            operator,
            value,
        } = condition
        {
            let source = field.column();
            let calculation = definition.calculation(source);
            if calculation != ScheduleCalculation::None {
                return calculations::result(members, source, calculation, measure).is_some_and(
                    |(actual, upper)| {
                        operator.matches(actual, *value)
                            && upper.is_none_or(|upper| operator.matches(upper, *value))
                    },
                );
            }
        }
        members.iter().all(|row| matches(row, condition))
    })
}
