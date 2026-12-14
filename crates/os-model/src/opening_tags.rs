//! View-owned labels resolved from live opening parameters.
use crate::{Entity, Model, PhaseStatus, ResolvedOpening, ViewKind};
use os_core::{Id, Point2, Result, ensure};
use serde::{Deserialize, Serialize};

pub const MAX_OPENING_TAGS: usize = 10_000;

/// Closed label choices; the actual text always comes from the live opening.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpeningTagLabelPreset {
    #[default]
    Full,
    InstanceName,
    TypeAndDimensions,
    DimensionsOnly,
    Mark,
    CreatedPhase,
    DemolishedPhase,
    PhaseStatus,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpeningTagParams {
    pub view: Id,
    pub opening: Id,
    /// World XY in metres.
    pub position: Point2,
    pub label_preset: OpeningTagLabelPreset,
}
pub type OpeningTag = Entity<OpeningTagParams>;

/// View-specific presentation. A missing property preserves legacy straight leaders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OpeningTagLeader {
    #[default]
    Straight,
    Elbow,
    Hidden,
}

const LEADER: &str = "core.opening_tag.leader";
impl Entity<OpeningTagParams> {
    pub fn leader_style(&self) -> OpeningTagLeader {
        match self.header.properties.get(LEADER).and_then(|v| v.as_str()) {
            Some("elbow") => OpeningTagLeader::Elbow,
            Some("hidden") => OpeningTagLeader::Hidden,
            _ => OpeningTagLeader::Straight,
        }
    }

    pub fn set_leader_style(&mut self, style: OpeningTagLeader) -> Result<()> {
        ensure(
            self.header
                .properties
                .get(LEADER)
                .is_none_or(|v| matches!(v.as_str(), Some("elbow" | "hidden" | "straight"))),
            "Unknown opening tag leader setting",
        )?;
        let code = match style {
            OpeningTagLeader::Straight => {
                self.header.properties.remove(LEADER);
                return Ok(());
            }
            OpeningTagLeader::Elbow => "elbow",
            OpeningTagLeader::Hidden => "hidden",
        };
        self.header.properties.insert(LEADER.into(), code.into());
        Ok(())
    }
}

impl OpeningTagParams {
    pub fn validate(&self, model: &Model) -> Result<()> {
        ensure(
            !self.opening.0.is_nil(),
            "opening tag target must not be nil",
        )?;
        ensure(
            self.position.is_finite()
                && self.position.x.abs() <= 1e6
                && self.position.y.abs() <= 1e6,
            "invalid opening tag position",
        )?;
        ensure(
            model.views.get(&self.view).is_some_and(|v| {
                v.parameters.kind == ViewKind::Plan && v.parameters.level.is_some()
            }),
            "opening tag requires a plan view",
        )
    }

    pub fn resolve(&self, model: &Model) -> std::result::Result<ResolvedOpening, &'static str> {
        let level = model
            .views
            .get(&self.view)
            .filter(|v| v.parameters.kind == ViewKind::Plan)
            .and_then(|v| v.parameters.level)
            .ok_or("Missing plan view")?;
        let opening = model.openings.get(&self.opening).ok_or("Missing opening")?;
        let host = model
            .walls
            .get(&opening.parameters.host)
            .ok_or("Missing host wall")?;
        if host.parameters.level != level {
            return Err("Opening is on another level");
        }
        model
            .resolve_opening(&opening.parameters)
            .map_err(|_| "Invalid opening")
    }

    /// Text is derived, never persisted or used as identity.
    pub fn label(&self, model: &Model) -> (String, Option<String>) {
        match self
            .resolve(model)
            .and_then(|opening| self.resolved_label(model, opening))
        {
            Ok(label) => (label, None),
            Err(reason) => (format!("Opening tag · {reason}"), Some(reason.into())),
        }
    }

    fn resolved_label(
        &self,
        model: &Model,
        opening: ResolvedOpening,
    ) -> std::result::Result<String, &'static str> {
        let dimensions = model
            .project
            .length_display()
            .pair(opening.width, opening.height);
        let type_name = opening.type_name.as_deref().unwrap_or("Legacy");
        Ok(match self.label_preset {
            OpeningTagLabelPreset::Full => format!("{} · {type_name} · {dimensions}", opening.name),
            OpeningTagLabelPreset::InstanceName => opening.name,
            OpeningTagLabelPreset::TypeAndDimensions => format!("{type_name} · {dimensions}"),
            OpeningTagLabelPreset::DimensionsOnly => dimensions,
            OpeningTagLabelPreset::Mark => model
                .opening_mark(self.opening)
                .unwrap_or("Unmarked")
                .to_owned(),
            OpeningTagLabelPreset::CreatedPhase => {
                let lifecycle = model
                    .element_lifecycle(self.opening)
                    .ok_or("Missing opening lifecycle")?;
                model
                    .phases
                    .get(&lifecycle.created_in)
                    .ok_or("Missing creation phase")?
                    .parameters
                    .name
                    .clone()
            }
            OpeningTagLabelPreset::DemolishedPhase => {
                let lifecycle = model
                    .element_lifecycle(self.opening)
                    .ok_or("Missing opening lifecycle")?;
                match lifecycle.demolished_in {
                    Some(phase) => model
                        .phases
                        .get(&phase)
                        .ok_or("Missing demolition phase")?
                        .parameters
                        .name
                        .clone(),
                    None => "No demolition".into(),
                }
            }
            OpeningTagLabelPreset::PhaseStatus => {
                let plan = model
                    .views
                    .get(&self.view)
                    .and_then(|view| view.parameters.plan)
                    .ok_or("Missing plan phase settings")?;
                match plan.target_phase {
                    None => "No target phase".into(),
                    Some(target) => match model
                        .phase_status(self.opening, target)
                        .map_err(|_| "Invalid opening phase")?
                    {
                        PhaseStatus::Existing => "Existing",
                        PhaseStatus::New => "New",
                        PhaseStatus::Demolished => "Demolished",
                        PhaseStatus::Temporary => "Temporary",
                        PhaseStatus::Future => "Future",
                        PhaseStatus::PreviouslyDemolished => "Previously demolished",
                    }
                    .into(),
                }
            }
        })
    }

    pub fn validate_creation(&self, model: &Model) -> Result<()> {
        self.validate(model)?;
        self.resolve(model)
            .map_err(|reason| os_core::Error::Invalid(reason.into()))?;
        Ok(())
    }
}

pub(crate) fn validate(model: &Model) -> Result<()> {
    ensure(
        model.opening_tags.len() <= MAX_OPENING_TAGS,
        "opening tags exceed 10000 elements",
    )?;
    let mut pairs = std::collections::BTreeSet::new();
    for tag in model.opening_tags.values() {
        tag.parameters.validate(model)?;
        ensure(
            pairs.insert((tag.parameters.view, tag.parameters.opening)),
            "only one opening tag per opening per view",
        )?;
    }
    Ok(())
}
