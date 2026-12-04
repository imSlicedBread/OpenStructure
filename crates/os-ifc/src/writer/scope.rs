//! One immutable physical membership for occurrence bodies and every relationship.
use super::*;

pub(super) struct Occurrences {
    members: Option<BTreeSet<Id>>,
}
impl Occurrences {
    pub(super) fn capture(model: &Model, target: Option<Id>) -> Result<Self> {
        let Some(target) = target else {
            return Ok(Self { members: None });
        };
        ensure(
            model.phases.contains_key(&target),
            "IFC export target phase is missing",
        )?;
        let physical = |id| -> Result<bool> {
            Ok(matches!(
                model.phase_status(id, target)?,
                os_model::PhaseStatus::Existing
                    | os_model::PhaseStatus::New
                    | os_model::PhaseStatus::Temporary
            ))
        };
        let mut members = BTreeSet::new();
        for &id in model
            .walls
            .keys()
            .chain(model.floors.keys())
            .chain(model.columns.keys())
            .chain(model.stairs.keys())
            .chain(model.ramps.keys())
        {
            if physical(id)? {
                members.insert(id);
            }
        }
        for opening in model.openings.values() {
            if members.contains(&opening.parameters.host) && physical(opening.id())? {
                members.insert(opening.id());
            }
        }
        for railing in model.railings.values() {
            if members.contains(&railing.parameters.stair) && physical(railing.id())? {
                members.insert(railing.id());
            }
        }
        Ok(Self {
            members: Some(members),
        })
    }
    pub(super) fn includes(&self, id: Id) -> bool {
        self.members
            .as_ref()
            .is_none_or(|members| members.contains(&id))
    }
    pub(super) fn members(&self) -> Option<&BTreeSet<Id>> {
        self.members.as_ref()
    }
}
