//! Saved schedule definitions. Rows are resolved from the current model by consumers.
use crate::{Entity, Model, PhaseFilter};
use os_core::{Id, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const MAX_SCHEDULES: usize = 256;
pub const MAX_SCHEDULE_NAME_BYTES: usize = 128;
pub const MAX_SCHEDULE_FILTERS: usize = 32;
pub const MAX_SCHEDULE_FILTER_TEXT_BYTES: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleGroupField {
    Level,
    Kind,
    Type,
    Width,
    Height,
    Sill,
}

impl ScheduleGroupField {
    pub const ALL: [Self; 6] = [
        Self::Level,
        Self::Kind,
        Self::Type,
        Self::Width,
        Self::Height,
        Self::Sill,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleTextField {
    Name,
    Mark,
    Type,
    Level,
    Host,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleNumericField {
    Width,
    Height,
    Sill,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleTextOperator {
    Equals,
    NotEquals,
    Contains,
    StartsWith,
}

impl ScheduleTextOperator {
    /// Rust lowercase mapping only; no accent or canonical Unicode normalization.
    pub fn matches(self, actual: &str, expected: &str) -> bool {
        let actual = actual.to_lowercase();
        let expected = expected.to_lowercase();
        match self {
            Self::Equals => actual == expected,
            Self::NotEquals => actual != expected,
            Self::Contains => actual.contains(&expected),
            Self::StartsWith => actual.starts_with(&expected),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleNumericOperator {
    Equals,
    NotEquals,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
}

impl ScheduleNumericOperator {
    /// Compare unrounded metre values without a display tolerance.
    pub fn matches(self, actual: f64, expected: f64) -> bool {
        match self {
            Self::Equals => actual == expected,
            Self::NotEquals => actual != expected,
            Self::Less => actual < expected,
            Self::LessOrEqual => actual <= expected,
            Self::Greater => actual > expected,
            Self::GreaterOrEqual => actual >= expected,
        }
    }
}

/// Tagged wire format keeps field/operator compatibility in the type system.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ScheduleFilter {
    CreatedIn {
        phase: Id,
    },
    DemolishedIn {
        #[serde(deserialize_with = "Option::deserialize")]
        phase: Option<Id>,
    },
    Text {
        field: ScheduleTextField,
        operator: ScheduleTextOperator,
        value: String,
    },
    Numeric {
        field: ScheduleNumericField,
        operator: ScheduleNumericOperator,
        value: f64,
    },
}

impl ScheduleFilter {
    pub fn referenced_phase(&self) -> Option<Id> {
        match self {
            Self::CreatedIn { phase } => Some(*phase),
            Self::DemolishedIn { phase } => *phase,
            Self::Text { .. } | Self::Numeric { .. } => None,
        }
    }

    pub fn validate(&self) -> Result<()> {
        match self {
            Self::Text {
                field,
                operator,
                value,
            } => ensure(
                (!value.is_empty()
                    || (*field == ScheduleTextField::Mark
                        && matches!(
                            operator,
                            ScheduleTextOperator::Equals | ScheduleTextOperator::NotEquals
                        )))
                    && value == value.trim()
                    && value.len() <= MAX_SCHEDULE_FILTER_TEXT_BYTES
                    && !value.chars().any(char::is_control),
                "schedule filter text must be trimmed and at most 256 bytes without control characters; only Mark equality comparisons can use an empty value",
            ),
            Self::CreatedIn { .. } | Self::DemolishedIn { .. } => Ok(()),
            Self::Numeric { value, .. } => ensure(
                value.is_finite(),
                "schedule filter threshold must be finite metres",
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScheduleCategory {
    Door,
    Window,
    All,
    RoomFinish,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ScheduleColumn {
    Name,
    Mark,
    Type,
    Level,
    Host,
    Width,
    Height,
    Sill,
    Id,
    Number,
    FloorFinish,
    WallFinish,
    CeilingFinish,
    Area,
    EnclosureStatus,
    CreatedIn,
    DemolishedIn,
}

impl ScheduleColumn {
    pub const ROOM: [Self; 8] = [
        Self::Level,
        Self::Number,
        Self::Name,
        Self::FloorFinish,
        Self::WallFinish,
        Self::CeilingFinish,
        Self::Area,
        Self::EnclosureStatus,
    ];
    pub const ALL: [Self; 8] = [
        Self::Name,
        Self::Type,
        Self::Level,
        Self::Host,
        Self::Width,
        Self::Height,
        Self::Sill,
        Self::Id,
    ];
    pub const OPENING: [Self; 11] = [
        Self::Mark,
        Self::Name,
        Self::Type,
        Self::Level,
        Self::Host,
        Self::Width,
        Self::Height,
        Self::Sill,
        Self::Id,
        Self::CreatedIn,
        Self::DemolishedIn,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Instance / name",
            Self::Mark => "Mark",
            Self::CreatedIn => "Created in",
            Self::DemolishedIn => "Demolished in",
            Self::Type => "Type",
            Self::Level => "Level",
            Self::Host => "Host wall",
            Self::Width => "Width (m)",
            Self::Height => "Height (m)",
            Self::Sill => "Sill (m)",
            Self::Id => "Stable ID",
            Self::Number => "Number",
            Self::FloorFinish => "Floor Finish",
            Self::WallFinish => "Wall Finish",
            Self::CeilingFinish => "Ceiling Finish",
            Self::Area => "Area (m²)",
            Self::EnclosureStatus => "Enclosure Status",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScheduleSort {
    LevelKindName,
    Name,
    Mark,
    Type,
    Width,
    Height,
    Sill,
    LevelNumber,
    Number,
    Area,
    CreatedIn,
    DemolishedIn,
}
impl ScheduleSort {
    pub const ROOM: [Self; 4] = [Self::LevelNumber, Self::Number, Self::Name, Self::Area];
    pub const ALL: [Self; 9] = [
        Self::LevelKindName,
        Self::Name,
        Self::Mark,
        Self::Type,
        Self::Width,
        Self::Height,
        Self::Sill,
        Self::CreatedIn,
        Self::DemolishedIn,
    ];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScheduleParams {
    pub name: String,
    pub category: ScheduleCategory,
    pub columns: Vec<ScheduleColumn>,
    pub sort: ScheduleSort,
    pub filters: Vec<ScheduleFilter>,
    pub group_by: Vec<ScheduleGroupField>,
    pub phase: SchedulePhase,
}
pub type Schedule = Entity<ScheduleParams>;

/// Saved schedules own their phase context independently of views and sheets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum SchedulePhase {
    LegacyUnphased,
    PhaseAware {
        /// None explicitly follows the latest phase as phases are added/reordered.
        target: Option<Id>,
        filter: PhaseFilter,
    },
}

impl SchedulePhase {
    pub fn resolve(self, model: &Model) -> Result<Option<(Id, PhaseFilter)>> {
        match self {
            Self::LegacyUnphased => Ok(None),
            Self::PhaseAware { target, filter } => {
                let target = target.or_else(|| model.latest_phase()).ok_or_else(|| {
                    os_core::Error::Invalid("schedule phase is unavailable".into())
                })?;
                ensure(
                    model.phases.contains_key(&target),
                    "schedule phase reference is missing",
                )?;
                Ok(Some((target, filter)))
            }
        }
    }
}

impl ScheduleParams {
    pub fn validate_phase_filters(&self, model: &Model) -> Result<()> {
        for phase in self
            .filters
            .iter()
            .filter_map(ScheduleFilter::referenced_phase)
        {
            ensure(
                model.phases.contains_key(&phase),
                "schedule lifecycle filter references a missing phase",
            )?;
        }
        Ok(())
    }

    /// UI creation pins the current latest UUID; generic construction is unphased.
    pub fn new_for_model(
        name: impl Into<String>,
        category: ScheduleCategory,
        model: &Model,
    ) -> Result<Self> {
        let mut parameters = Self::new(name, category);
        let target = model
            .latest_phase()
            .ok_or_else(|| os_core::Error::Invalid("schedule phase is unavailable".into()))?;
        parameters.phase = SchedulePhase::PhaseAware {
            target: Some(target),
            filter: PhaseFilter::ShowAll,
        };
        parameters.validate()?;
        Ok(parameters)
    }
    pub fn available_columns(&self) -> &'static [ScheduleColumn] {
        if self.category == ScheduleCategory::RoomFinish {
            &ScheduleColumn::ROOM
        } else {
            &ScheduleColumn::OPENING
        }
    }
    pub fn available_sorts(&self) -> &'static [ScheduleSort] {
        if self.category == ScheduleCategory::RoomFinish {
            &ScheduleSort::ROOM
        } else {
            &ScheduleSort::ALL
        }
    }
    pub fn new(name: impl Into<String>, category: ScheduleCategory) -> Self {
        Self {
            name: name.into(),
            category,
            filters: Vec::new(),
            group_by: Vec::new(),
            phase: SchedulePhase::LegacyUnphased,
            columns: if category == ScheduleCategory::RoomFinish {
                ScheduleColumn::ROOM.to_vec()
            } else {
                ScheduleColumn::ALL.to_vec()
            },
            sort: if category == ScheduleCategory::RoomFinish {
                ScheduleSort::LevelNumber
            } else {
                ScheduleSort::LevelKindName
            },
        }
    }
    pub fn validate(&self) -> Result<()> {
        ensure(
            self.group_by.len() <= 2
                && self.group_by.iter().collect::<BTreeSet<_>>().len() == self.group_by.len(),
            "schedule grouping requires at most two distinct ordered keys",
        )?;
        ensure(
            self.category != ScheduleCategory::RoomFinish || self.group_by.is_empty(),
            "RoomFinish schedule grouping is not supported",
        )?;
        ensure(
            self.filters.len() <= MAX_SCHEDULE_FILTERS,
            "too many schedule filters (maximum 32)",
        )?;
        ensure(
            self.category != ScheduleCategory::RoomFinish || self.filters.is_empty(),
            "RoomFinish schedule filters are not supported",
        )?;
        for filter in &self.filters {
            filter.validate()?;
        }
        ensure(
            self.columns
                .iter()
                .all(|c| self.available_columns().contains(c))
                && self.available_sorts().contains(&self.sort),
            "schedule columns and sort must match category",
        )?;
        ensure(
            !self.name.trim().is_empty()
                && self.name.len() <= MAX_SCHEDULE_NAME_BYTES
                && self.name == self.name.trim()
                && !self.name.chars().any(char::is_control),
            "schedule name must be trimmed, nonempty, and at most 128 bytes without control characters",
        )?;
        ensure(
            !self.columns.is_empty(),
            "schedule requires at least one column",
        )?;
        ensure(
            self.columns.iter().copied().collect::<BTreeSet<_>>().len() == self.columns.len(),
            "duplicate schedule columns",
        )
    }
}

pub(crate) fn validate(model: &Model) -> Result<()> {
    ensure(
        model.schedules.len() <= MAX_SCHEDULES,
        "too many schedules (maximum 256)",
    )?;
    let mut names = BTreeSet::new();
    for schedule in model.schedules.values() {
        schedule.parameters.validate()?;
        schedule.parameters.phase.resolve(model)?;
        schedule.parameters.validate_phase_filters(model)?;
        ensure(
            names.insert(schedule.parameters.name.to_lowercase()),
            "schedule names must be unique ignoring case",
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod grouping_tests {
    use super::*;

    #[test]
    fn bounded_distinct_opening_group_keys_and_empty_default() {
        for category in [
            ScheduleCategory::Door,
            ScheduleCategory::Window,
            ScheduleCategory::All,
            ScheduleCategory::RoomFinish,
        ] {
            let mut p = ScheduleParams::new("Saved", category);
            assert!(p.group_by.is_empty());
            p.validate().unwrap();
            for key in ScheduleGroupField::ALL {
                p.group_by = vec![key];
                assert_eq!(
                    p.validate().is_ok(),
                    category != ScheduleCategory::RoomFinish
                );
                p.group_by = vec![key, key];
                assert!(p.validate().is_err());
            }
            p.group_by = vec![ScheduleGroupField::Level, ScheduleGroupField::Type];
            assert_eq!(
                p.validate().is_ok(),
                category != ScheduleCategory::RoomFinish
            );
            p.group_by.push(ScheduleGroupField::Width);
            assert!(p.validate().is_err());
        }
    }

    #[test]
    fn grouping_heap_capacity_is_counted() {
        let mut model = Model::new("Grouping memory");
        let mut schedule = Schedule::new(
            "core.schedule",
            ScheduleParams::new("Saved", ScheduleCategory::All),
        );
        let id = schedule.id();
        model.schedules.insert(id, schedule.clone());
        let before = model.estimated_memory_bytes();
        schedule.parameters.group_by = Vec::with_capacity(32);
        let expected =
            schedule.parameters.group_by.capacity() * std::mem::size_of::<ScheduleGroupField>();
        model.schedules.insert(id, schedule);
        assert_eq!(model.estimated_memory_bytes() - before, expected);
    }
}
