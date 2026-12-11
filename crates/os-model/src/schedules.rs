//! Saved schedule definitions. Rows are resolved from the current model by consumers.
use crate::{Entity, Model, PhaseFilter};
use os_core::{Id, Result, ensure};
use serde::de::{Error, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_SCHEDULE_EXCLUDED_PROJECT_LINKS: usize = 256;
/// Includes the unavailable child immediately beyond the link loader depth.
pub const MAX_SCHEDULE_PROJECT_LINK_DEPTH: usize = 5;
pub const MAX_SCHEDULES: usize = 256;
pub const MAX_SCHEDULE_NAME_BYTES: usize = 128;
pub const MAX_SCHEDULE_FILTERS: usize = 32;
pub const MAX_SCHEDULE_CONDITIONAL_FORMATS: usize = 32;
pub const MAX_SCHEDULE_GROUP_FIELDS: usize = 4;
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
    Name,
    FloorFinish,
    WallFinish,
    CeilingFinish,
    EnclosureStatus,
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

    pub const ROOM: [Self; 6] = [
        Self::Level,
        Self::Name,
        Self::FloorFinish,
        Self::WallFinish,
        Self::CeilingFinish,
        Self::EnclosureStatus,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Level => "Level",
            Self::Kind => "Kind",
            Self::Type => "Type",
            Self::Width => "Width",
            Self::Height => "Height",
            Self::Sill => "Sill",
            Self::Name => "Name",
            Self::FloorFinish => "Floor finish",
            Self::WallFinish => "Wall finish",
            Self::CeilingFinish => "Ceiling finish",
            Self::EnclosureStatus => "Enclosure status",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleTextField {
    Name,
    Mark,
    Type,
    Level,
    Host,
    Number,
    FloorFinish,
    WallFinish,
    CeilingFinish,
    EnclosureStatus,
}

impl ScheduleTextField {
    pub const OPENING: [(Self, &'static str); 5] = [
        (Self::Name, "Name"),
        (Self::Mark, "Mark"),
        (Self::Type, "Type"),
        (Self::Level, "Level"),
        (Self::Host, "Host"),
    ];
    pub const ROOM: [(Self, &'static str); 7] = [
        (Self::Name, "Name"),
        (Self::Number, "Number"),
        (Self::Level, "Level"),
        (Self::FloorFinish, "Floor finish"),
        (Self::WallFinish, "Wall finish"),
        (Self::CeilingFinish, "Ceiling finish"),
        (Self::EnclosureStatus, "Enclosure status"),
    ];

    pub fn allows_blank(self, operator: ScheduleTextOperator) -> bool {
        matches!(
            operator,
            ScheduleTextOperator::Equals | ScheduleTextOperator::NotEquals
        ) && matches!(
            self,
            Self::Mark | Self::FloorFinish | Self::WallFinish | Self::CeilingFinish
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleNumericField {
    Width,
    Height,
    Sill,
    Area,
    Perimeter,
}

impl ScheduleNumericField {
    pub fn column(self) -> ScheduleColumn {
        match self {
            Self::Width => ScheduleColumn::Width,
            Self::Height => ScheduleColumn::Height,
            Self::Sill => ScheduleColumn::Sill,
            Self::Area => ScheduleColumn::Area,
            Self::Perimeter => ScheduleColumn::Perimeter,
        }
    }

    pub const OPENING: [(Self, &'static str); 3] = [
        (Self::Width, "Width"),
        (Self::Height, "Height"),
        (Self::Sill, "Sill"),
    ];
    pub const ROOM: [(Self, &'static str); 2] =
        [(Self::Area, "Area"), (Self::Perimeter, "Perimeter")];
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
                (!value.is_empty() || field.allows_blank(*operator))
                    && value == value.trim()
                    && value.len() <= MAX_SCHEDULE_FILTER_TEXT_BYTES
                    && !value.chars().any(char::is_control),
                "schedule filter text must be trimmed and at most 256 bytes without control characters; only mark and finish equality comparisons can use an empty value",
            ),
            Self::CreatedIn { .. } | Self::DemolishedIn { .. } => Ok(()),
            Self::Numeric { value, .. } => ensure(
                value.is_finite(),
                "schedule filter threshold must be finite",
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
    Perimeter,
    EnclosureStatus,
    CreatedIn,
    DemolishedIn,
    Source,
    Count,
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
    pub const ROOM_AVAILABLE: [Self; 10] = [
        Self::Level,
        Self::Number,
        Self::Name,
        Self::FloorFinish,
        Self::WallFinish,
        Self::CeilingFinish,
        Self::Area,
        Self::Perimeter,
        Self::EnclosureStatus,
        Self::Count,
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
    pub const OPENING: [Self; 13] = [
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
        Self::Source,
        Self::Count,
    ];
    pub fn measurement_precision(self) -> Option<usize> {
        match self {
            Self::Width | Self::Height | Self::Sill => Some(3),
            Self::Area | Self::Perimeter => Some(2),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Instance / name",
            Self::Mark => "Mark",
            Self::Source => "Source",
            Self::Count => "Count",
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
            Self::Perimeter => "Perimeter (m)",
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
    Perimeter,
    CreatedIn,
    DemolishedIn,
}
impl ScheduleSort {
    pub const ROOM: [Self; 5] = [
        Self::LevelNumber,
        Self::Number,
        Self::Name,
        Self::Area,
        Self::Perimeter,
    ];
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ScheduleGroupFormatting {
    pub header: bool,
    pub hide_subtotal: bool,
    pub blank_line: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleMixedValues {
    #[default]
    Varies,
    Blank,
    Custom(String),
}

impl ScheduleMixedValues {
    pub fn text(&self) -> &str {
        match self {
            Self::Varies => "<varies>",
            Self::Blank => "",
            Self::Custom(text) => text,
        }
    }

    fn is_default(&self) -> bool {
        matches!(self, Self::Varies)
    }

    fn validate(&self) -> Result<()> {
        if let Self::Custom(text) = self {
            ensure(
                !text.trim().is_empty() && text.len() <= 128 && !text.chars().any(char::is_control),
                "custom mixed-value text must contain 1 to 128 bytes without control characters",
            )?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleCalculation {
    #[default]
    None,
    Total,
    Minimum,
    Maximum,
    Range,
}

impl ScheduleCalculation {
    pub const ALL: [Self; 5] = [
        Self::None,
        Self::Total,
        Self::Minimum,
        Self::Maximum,
        Self::Range,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Total => "Total",
            Self::Minimum => "Minimum",
            Self::Maximum => "Maximum",
            Self::Range => "Min–max",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleColumnAlignment {
    #[default]
    Left,
    Center,
    Right,
}

impl ScheduleColumnAlignment {
    pub const ALL: [Self; 3] = [Self::Left, Self::Center, Self::Right];

    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "Left",
            Self::Center => "Center",
            Self::Right => "Right",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScheduleColumnFormatting {
    pub calculation: ScheduleCalculation,
    pub mixed_values: Option<ScheduleMixedValues>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heading: Option<String>,
    #[serde(skip_serializing_if = "left_aligned")]
    pub alignment: ScheduleColumnAlignment,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub precision: Option<u8>,
}

fn left_aligned(alignment: &ScheduleColumnAlignment) -> bool {
    *alignment == ScheduleColumnAlignment::Left
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScheduleConditionalFormat {
    pub target: ScheduleColumn,
    pub condition: ScheduleFilter,
    pub background: [u8; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScheduleParams {
    pub name: String,
    pub category: ScheduleCategory,
    pub columns: Vec<ScheduleColumn>,
    pub sort: ScheduleSort,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sort_descending: bool,
    pub filters: Vec<ScheduleFilter>,
    pub group_by: Vec<ScheduleGroupField>,
    #[serde(default, skip_serializing_if = "group_directions_default")]
    pub group_descending: [bool; MAX_SCHEDULE_GROUP_FIELDS],
    #[serde(default, skip_serializing_if = "default_group_formatting")]
    pub group_formatting: [ScheduleGroupFormatting; MAX_SCHEDULE_GROUP_FIELDS],
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hide_grand_total: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub itemize_groups: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub collapse_groups: bool,
    #[serde(default, skip_serializing_if = "ScheduleMixedValues::is_default")]
    pub mixed_values: ScheduleMixedValues,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub column_formatting: BTreeMap<ScheduleColumn, ScheduleColumnFormatting>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditional_formatting: Vec<ScheduleConditionalFormat>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub conditional_format_on_sheets: bool,
    pub phase: SchedulePhase,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub include_project_links: bool,
    /// Placement IDs in traversal order, starting in the owning project.
    #[serde(
        default,
        skip_serializing_if = "BTreeSet::is_empty",
        deserialize_with = "deserialize_exclusions"
    )]
    pub excluded_project_links: BTreeSet<Vec<Id>>,
}
pub type Schedule = Entity<ScheduleParams>;

fn group_directions_default(directions: &[bool; MAX_SCHEDULE_GROUP_FIELDS]) -> bool {
    !directions.contains(&true)
}

fn default_group_formatting(
    formats: &[ScheduleGroupFormatting; MAX_SCHEDULE_GROUP_FIELDS],
) -> bool {
    *formats == [ScheduleGroupFormatting::default(); MAX_SCHEDULE_GROUP_FIELDS]
}

fn valid_exclusion(path: &[Id]) -> bool {
    (1..=MAX_SCHEDULE_PROJECT_LINK_DEPTH).contains(&path.len())
        && path.iter().all(|id| !id.0.is_nil())
}

fn deserialize_exclusions<'de, D: Deserializer<'de>>(
    d: D,
) -> std::result::Result<BTreeSet<Vec<Id>>, D::Error> {
    #[derive(Deserialize)]
    struct Path(#[serde(deserialize_with = "read_path")] Vec<Id>);

    fn read_path<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<Vec<Id>, D::Error> {
        struct Elements;
        impl<'de> Visitor<'de> for Elements {
            type Value = Vec<Id>;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("one to five non-nil placement IDs")
            }
            fn visit_seq<A: SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                let mut path = Vec::new();
                while let Some(id) = seq.next_element()? {
                    path.push(id);
                    if path.len() > MAX_SCHEDULE_PROJECT_LINK_DEPTH {
                        return Err(A::Error::custom("schedule exclusion path too deep"));
                    }
                }
                if !valid_exclusion(&path) {
                    return Err(A::Error::custom("invalid schedule exclusion path"));
                }
                Ok(path)
            }
        }
        d.deserialize_seq(Elements)
    }

    struct Paths;
    impl<'de> Visitor<'de> for Paths {
        type Value = BTreeSet<Vec<Id>>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("up to 256 unique placement paths")
        }
        fn visit_seq<A: SeqAccess<'de>>(
            self,
            mut seq: A,
        ) -> std::result::Result<Self::Value, A::Error> {
            let mut paths = BTreeSet::new();
            while let Some(Path(path)) = seq.next_element()? {
                if paths.len() >= MAX_SCHEDULE_EXCLUDED_PROJECT_LINKS || !paths.insert(path) {
                    return Err(A::Error::custom(
                        "duplicate or excessive schedule exclusion paths",
                    ));
                }
            }
            Ok(paths)
        }
    }
    d.deserialize_seq(Paths)
}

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
            .chain(
                self.conditional_formatting
                    .iter()
                    .map(|rule| &rule.condition),
            )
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
    pub fn calculation(&self, column: ScheduleColumn) -> ScheduleCalculation {
        self.column_formatting
            .get(&column)
            .map_or(ScheduleCalculation::None, |format| format.calculation)
    }

    pub fn mixed_values_for(&self, column: ScheduleColumn) -> &ScheduleMixedValues {
        self.column_formatting
            .get(&column)
            .and_then(|format| format.mixed_values.as_ref())
            .unwrap_or(&self.mixed_values)
    }

    pub fn column_alignment(&self, column: ScheduleColumn) -> ScheduleColumnAlignment {
        self.column_formatting
            .get(&column)
            .map_or(ScheduleColumnAlignment::Left, |format| format.alignment)
    }

    pub fn column_precision(&self, column: ScheduleColumn) -> Option<usize> {
        self.column_formatting
            .get(&column)
            .and_then(|format| format.precision)
            .map(usize::from)
    }

    pub fn available_columns(&self) -> &'static [ScheduleColumn] {
        if self.category == ScheduleCategory::RoomFinish {
            &ScheduleColumn::ROOM_AVAILABLE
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
            sort_descending: false,
            group_descending: [false; MAX_SCHEDULE_GROUP_FIELDS],
            group_formatting: Default::default(),
            hide_grand_total: false,
            itemize_groups: false,
            collapse_groups: false,
            mixed_values: Default::default(),
            column_formatting: BTreeMap::new(),
            conditional_formatting: Vec::new(),
            conditional_format_on_sheets: false,
            phase: SchedulePhase::LegacyUnphased,
            include_project_links: false,
            excluded_project_links: BTreeSet::new(),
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
            self.excluded_project_links.len() <= MAX_SCHEDULE_EXCLUDED_PROJECT_LINKS
                && self
                    .excluded_project_links
                    .iter()
                    .all(|path| valid_exclusion(path)),
            "invalid schedule project link exclusions",
        )?;
        ensure(
            self.category != ScheduleCategory::RoomFinish
                || (!self.include_project_links && self.excluded_project_links.is_empty()),
            "RoomFinish schedules cannot include project links",
        )?;
        ensure(
            self.group_by.len() <= MAX_SCHEDULE_GROUP_FIELDS
                && self.group_by.iter().collect::<BTreeSet<_>>().len() == self.group_by.len(),
            "schedule grouping requires at most four distinct ordered keys",
        )?;
        ensure(
            !self.group_descending[self.group_by.len()..].contains(&true),
            "schedule group direction requires a grouping key",
        )?;
        ensure(
            self.group_formatting[self.group_by.len()..]
                .iter()
                .all(|format| *format == ScheduleGroupFormatting::default())
                && (!(self.hide_grand_total || self.itemize_groups) || !self.group_by.is_empty()),
            "schedule group formatting requires a grouping key",
        )?;
        ensure(
            self.group_by.iter().all(|key| {
                if self.category == ScheduleCategory::RoomFinish {
                    ScheduleGroupField::ROOM.contains(key)
                } else {
                    ScheduleGroupField::ALL.contains(key)
                }
            }),
            "schedule grouping key does not apply to this category",
        )?;
        ensure(
            !(self.itemize_groups && self.collapse_groups),
            "select either itemized or collapsed schedule rows",
        )?;
        self.mixed_values.validate()?;
        for (column, format) in &self.column_formatting {
            ensure(
                self.columns.contains(column),
                "schedule formatting requires a selected column",
            )?;
            ensure(
                format.calculation == ScheduleCalculation::None
                    || column.measurement_precision().is_some(),
                "schedule calculation requires a measurement column",
            )?;
            if let Some(mixed) = &format.mixed_values {
                ensure(
                    *column != ScheduleColumn::Count,
                    "Count has no mixed-value display",
                )?;
                mixed.validate()?;
            }
            if let Some(heading) = &format.heading {
                ensure(
                    !heading.is_empty()
                        && heading == heading.trim()
                        && heading.len() <= MAX_SCHEDULE_NAME_BYTES
                        && !heading.chars().any(char::is_control),
                    "custom schedule column heading must be trimmed, nonempty, and at most 128 bytes without controls",
                )?;
            }
            if let Some(precision) = format.precision {
                ensure(
                    precision <= 6 && column.measurement_precision().is_some(),
                    "schedule precision requires a measurement column and 0 to 6 decimal places",
                )?;
            }
        }
        ensure(
            self.filters.len() <= MAX_SCHEDULE_FILTERS,
            "too many schedule filters (maximum 32)",
        )?;
        ensure(
            self.conditional_formatting.len() <= MAX_SCHEDULE_CONDITIONAL_FORMATS,
            "too many schedule conditional formats (maximum 32)",
        )?;
        ensure(
            self.conditional_formatting
                .iter()
                .all(|rule| self.columns.contains(&rule.target)),
            "schedule conditional formatting requires a selected target column",
        )?;
        let room = self.category == ScheduleCategory::RoomFinish;
        for filter in self.filters.iter().chain(
            self.conditional_formatting
                .iter()
                .map(|rule| &rule.condition),
        ) {
            filter.validate()?;
            let supported = match filter {
                ScheduleFilter::Text { field, .. } => {
                    let fields = if room {
                        &ScheduleTextField::ROOM[..]
                    } else {
                        &ScheduleTextField::OPENING[..]
                    };
                    fields.iter().any(|(candidate, _)| candidate == field)
                }
                ScheduleFilter::Numeric { field, .. } => {
                    let fields = if room {
                        &ScheduleNumericField::ROOM[..]
                    } else {
                        &ScheduleNumericField::OPENING[..]
                    };
                    fields.iter().any(|(candidate, _)| candidate == field)
                }
                ScheduleFilter::CreatedIn { .. } | ScheduleFilter::DemolishedIn { .. } => true,
            };
            ensure(supported, "schedule filter field must match category")?;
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
        ensure(
            schedule
                .parameters
                .excluded_project_links
                .iter()
                .all(|path| model.project_links.contains_key(&path[0])),
            "schedule exclusion references a missing root project link",
        )?;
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
            let permitted = if category == ScheduleCategory::RoomFinish {
                ScheduleGroupField::ROOM
            } else {
                ScheduleGroupField::ALL
            };
            for key in ScheduleGroupField::ALL
                .into_iter()
                .chain(ScheduleGroupField::ROOM)
            {
                p.group_by = vec![key];
                assert_eq!(p.validate().is_ok(), permitted.contains(&key));
                p.group_by = vec![key, key];
                assert!(p.validate().is_err());
            }
            p.group_by = permitted[..MAX_SCHEDULE_GROUP_FIELDS].to_vec();
            p.group_descending[MAX_SCHEDULE_GROUP_FIELDS - 1] = true;
            p.validate().unwrap();
            p.group_by.push(permitted[MAX_SCHEDULE_GROUP_FIELDS]);
            assert!(p.validate().is_err());
            p.group_by.truncate(2);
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
