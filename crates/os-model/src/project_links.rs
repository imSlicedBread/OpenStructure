//! Persisted, read-only native project attachment intent. No source I/O here.
use crate::{Entity, MAX_PHASES, Model};
use os_core::{Id, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_PROJECT_LINK_ROOM_LEVELS: usize = 1024;

pub const MAX_PROJECT_LINKS: usize = 64;
pub const MAX_PROJECT_LINK_PATH_BYTES: usize = 4096;
pub const MAX_PROJECT_LINK_TRANSFORM: f64 = 1e6;
pub type ProjectLink = Entity<ProjectLinkParams>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectLinkParams {
    pub relative_path: String,
    pub room_bounding: bool,
    /// Missing keys align elevations; None excludes; Some overrides alignment.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub room_level_map: BTreeMap<Id, Option<Id>>,
    pub source_project: Id,
    pub source_sha256: String,
    pub phase_map: BTreeMap<Id, Id>,
    pub translation: [f64; 3],
    /// Radians about the world vertical axis.
    pub yaw: f64,
}

/// Portable slash-separated relative locator. Parent traversal is deliberately
/// allowed for reviewed links; the viewer resolves it relative to the host file.
pub fn validate_project_link_path(path: &str) -> Result<()> {
    ensure(
        !path.is_empty()
            && path.len() <= MAX_PROJECT_LINK_PATH_BYTES
            && !path.starts_with('/')
            && !path.chars().any(|c| {
                c.is_control() || matches!(c, '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*')
            }),
        "project link path must be portable, relative UTF-8 with forward slashes",
    )?;
    let mut components = path.split('/').peekable();
    while let Some(component) = components.next() {
        ensure(
            !component.is_empty(),
            "project link path has an empty component",
        )?;
        if component == "." || component == ".." {
            ensure(
                components.peek().is_some(),
                "project link path must name an .osb file",
            )?;
            continue;
        }
        ensure(
            !component.ends_with(['.', ' ']),
            "project link path has a nonportable component",
        )?;
        let stem = component
            .split('.')
            .next()
            .unwrap_or("")
            .trim_end_matches(' ')
            .to_ascii_uppercase();
        let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || stem
                .strip_prefix("COM")
                .or_else(|| stem.strip_prefix("LPT"))
                .is_some_and(|number| {
                    matches!(
                        number,
                        "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                    )
                });
        ensure(!device, "project link path contains a reserved device name")?;
        if components.peek().is_none() {
            ensure(
                component.len() > 4 && component.to_ascii_lowercase().ends_with(".osb"),
                "project link path must name an .osb file",
            )?;
        }
    }
    Ok(())
}

impl ProjectLinkParams {
    pub fn validate(&self, model: &Model) -> Result<()> {
        validate_project_link_path(&self.relative_path)?;
        ensure(
            !self.source_project.0.is_nil() && self.source_project != model.project.id(),
            "project link source must be a non-self project identity",
        )?;
        ensure(
            self.source_sha256.len() == 64
                && self.source_sha256.bytes().all(|b| b.is_ascii_hexdigit()),
            "project link digest must contain 64 hexadecimal characters",
        )?;
        ensure(
            self.translation
                .into_iter()
                .chain([self.yaw])
                .all(|v| v.is_finite() && v.abs() <= MAX_PROJECT_LINK_TRANSFORM),
            "project link transform must be finite and within +/- 1000000",
        )?;
        ensure(
            self.phase_map.len() <= MAX_PHASES,
            "project link phase map exceeds 64 phases",
        )?;
        for (host, source) in &self.phase_map {
            ensure(
                model.phases.contains_key(host),
                "project link host phase is missing",
            )?;
            ensure(
                !source.0.is_nil(),
                "project link source phase identity must not be nil",
            )?;
        }
        ensure(
            self.room_level_map.len() <= MAX_PROJECT_LINK_ROOM_LEVELS,
            "project link room level map exceeds 1024 levels",
        )?;
        for (host, source) in &self.room_level_map {
            ensure(
                !host.0.is_nil() && model.levels.contains_key(host),
                "project link host room level is missing",
            )?;
            ensure(
                source.is_none_or(|id| !id.0.is_nil()),
                "project link source room level identity must not be nil",
            )?;
        }
        // The checked source snapshot owns source-project/source-phase existence
        // and chronology validation; those UUIDs do not belong to the host graph.
        Ok(())
    }
}

pub(crate) fn validate(model: &Model) -> Result<()> {
    ensure(
        model.project_links.len() <= MAX_PROJECT_LINKS,
        "project link limit exceeded",
    )?;
    ensure(
        model
            .project_link_attachments
            .iter()
            .all(|id| model.project_links.contains_key(id)),
        "attachment must reference an existing project link instance",
    )?;
    for link in model.project_links.values() {
        link.parameters.validate(model)?;
    }
    Ok(())
}

/// Validates explicit source levels against a checked source snapshot. Host
/// existence is validated by ProjectLinkParams::validate on the host model.
pub fn validate_project_link_room_levels(
    source: &Model,
    level_map: &BTreeMap<Id, Option<Id>>,
) -> Result<()> {
    ensure(
        level_map.len() <= MAX_PROJECT_LINK_ROOM_LEVELS,
        "project link room level map exceeds 1024 levels",
    )?;
    for (host, selected) in level_map {
        ensure(
            !host.0.is_nil(),
            "project link host room level identity must not be nil",
        )?;
        if let Some(id) = selected {
            ensure(
                !id.0.is_nil() && source.levels.contains_key(id),
                "project link source room level is missing",
            )?;
        }
    }
    Ok(())
}
