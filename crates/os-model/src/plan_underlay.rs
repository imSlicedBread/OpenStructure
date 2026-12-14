//! View-local, physical level references. An underlay does not depend on a
//! second view and therefore cannot recursively pull in another underlay.
use crate::Model;
use os_core::{Error, Id, Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum UnderlayDirection {
    #[default]
    LookDown,
    LookUp,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanUnderlay {
    pub base: Id,
    /// None is an explicit unbounded top. Missing fields are malformed.
    #[serde(deserialize_with = "required_top")]
    pub top: Option<Id>,
    pub direction: UnderlayDirection,
}

fn required_top<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<Id>, D::Error> {
    Option::<Id>::deserialize(d)
}

impl PlanUnderlay {
    /// Resolve the default once on selection. Later insertions of intermediate
    /// levels do not silently retarget the user's saved upper boundary.
    pub fn at_level(model: &Model, base: Id) -> Result<Self> {
        let p = &model
            .levels
            .get(&base)
            .ok_or_else(|| Error::Invalid("Underlay base level missing".into()))?
            .parameters;
        let top = model
            .levels
            .values()
            .filter(|l| l.parameters.building == p.building && l.parameters.elevation > p.elevation)
            .min_by(|a, b| {
                a.parameters
                    .elevation
                    .total_cmp(&b.parameters.elevation)
                    .then(a.id().cmp(&b.id()))
            })
            .map(|l| l.id());
        Ok(Self {
            base,
            top,
            direction: UnderlayDirection::LookDown,
        })
    }

    /// Absolute project heights. An invalid edit to either datum must roll
    /// back along with the rest of its transaction.
    pub fn limits(self, model: &Model, associated: Id) -> Result<(f64, Option<f64>)> {
        let level = |id| {
            model.levels.get(&id).map(|l| &l.parameters)
            .ok_or_else(||Error::Invalid("Underlay level missing. Clear the underlay before removing a referenced level.".into()))
        };
        let building = level(associated)?.building;
        let height = |id| {
            let p = level(id)?;
            ensure(
                p.building == building,
                "Underlay levels must belong to the plan's building",
            )?;
            ensure(p.elevation.is_finite(), "Underlay elevation is not finite")?;
            Ok::<_, Error>(p.elevation)
        };
        let base = height(self.base)?;
        let top = self.top.map(height).transpose()?;
        ensure(
            top.is_none_or(|z| z - base > 1e-9 && (z - base).is_finite()),
            "Underlay top must be above the base level",
        )?;
        Ok((base, top))
    }
}
