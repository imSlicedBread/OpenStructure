//! Persisted phase intent for standalone native Perspective views.
use crate::{Model, SectionPhase};
use os_core::{Id, Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PerspectiveViewSettings {
    pub phase: SectionPhase,
}

impl Default for PerspectiveViewSettings {
    fn default() -> Self {
        Self {
            phase: SectionPhase::LegacyUnphased,
        }
    }
}

impl PerspectiveViewSettings {
    pub fn resolve_phase(&self, model: &Model) -> Result<Option<Id>> {
        let phase = match self.phase {
            SectionPhase::LegacyUnphased => return Ok(None),
            SectionPhase::Latest => model.latest_phase().ok_or_else(|| {
                os_core::Error::Invalid("perspective latest phase is unavailable".into())
            })?,
            SectionPhase::Pinned { phase } => phase,
        };
        ensure(
            model.phases.contains_key(&phase),
            "perspective target phase is missing",
        )?;
        Ok(Some(phase))
    }
}
