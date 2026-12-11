//! Sparse per-view exclusions of project link instances.
use crate::{MAX_PROJECT_LINKS, Model, PlanViewType, ViewKind};
use os_core::{Id, Result, ensure};
use serde::{
    Deserialize, Deserializer,
    de::{Error, MapAccess, SeqAccess, Visitor},
};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_ASSIGNMENTS: usize = 10_000;

#[derive(Deserialize)]
struct LinkSet(#[serde(deserialize_with = "deserialize_project_link_set")] BTreeSet<Id>);

/// Decode a bounded set of unique project-link instance IDs.
pub fn deserialize_project_link_set<'de, D: Deserializer<'de>>(
    d: D,
) -> std::result::Result<BTreeSet<Id>, D::Error> {
    struct Links;
    impl<'de> Visitor<'de> for Links {
        type Value = BTreeSet<Id>;
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("a bounded array of unique project link IDs")
        }
        fn visit_seq<A: SeqAccess<'de>>(
            self,
            mut seq: A,
        ) -> std::result::Result<Self::Value, A::Error> {
            let mut set = BTreeSet::new();
            while let Some(id) = seq.next_element()? {
                if set.len() >= MAX_PROJECT_LINKS || !set.insert(id) {
                    return Err(A::Error::custom("duplicate or excessive project link IDs"));
                }
            }
            Ok(set)
        }
    }
    d.deserialize_seq(Links)
}

pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    d: D,
) -> std::result::Result<BTreeMap<Id, BTreeSet<Id>>, D::Error> {
    struct Views;
    impl<'de> Visitor<'de> for Views {
        type Value = BTreeMap<Id, BTreeSet<Id>>;
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("unique view IDs with nonempty hidden link sets")
        }
        fn visit_map<A: MapAccess<'de>>(
            self,
            mut map: A,
        ) -> std::result::Result<Self::Value, A::Error> {
            let mut views = BTreeMap::new();
            let mut count = 0;
            while let Some((view, LinkSet(hidden))) = map.next_entry::<Id, LinkSet>()? {
                count += hidden.len();
                if hidden.is_empty()
                    || count > MAX_ASSIGNMENTS
                    || views.insert(view, hidden).is_some()
                {
                    return Err(A::Error::custom(
                        "empty, duplicate or excessive hidden project link assignments",
                    ));
                }
            }
            Ok(views)
        }
    }
    d.deserialize_map(Views)
}

impl Model {
    pub fn validate_plan_hidden_project_links_replacement(
        &self,
        view: Id,
        hidden: &BTreeSet<Id>,
    ) -> Result<()> {
        ensure(
            self.views.get(&view).is_some_and(|v| {
                v.parameters.kind == ViewKind::Plan
                    && v.parameters.level.is_some()
                    && v.parameters.plan.is_some_and(|p| {
                        matches!(
                            p.view_type,
                            PlanViewType::FloorPlan | PlanViewType::ReflectedCeilingPlan
                        )
                    })
            }),
            "hidden project links require an authored floor or reflected ceiling plan",
        )?;
        ensure(
            hidden.len() <= MAX_PROJECT_LINKS
                && hidden.iter().all(|id| self.project_links.contains_key(id)),
            "hidden project links must reference existing link instances",
        )
    }

    pub(crate) fn validate_plan_hidden_project_links(&self) -> Result<()> {
        let mut count = 0;
        for (&view, hidden) in &self.plan_hidden_project_links {
            count += hidden.len();
            ensure(
                !hidden.is_empty() && count <= MAX_ASSIGNMENTS,
                "empty or excessive hidden project link assignments",
            )?;
            self.validate_plan_hidden_project_links_replacement(view, hidden)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_rejects_empty_repeated_and_oversized_assignments() {
        #[derive(Deserialize)]
        struct Wire(#[serde(deserialize_with = "deserialize")] BTreeMap<Id, BTreeSet<Id>>);
        let view = Id::new();
        let id = Id::new();
        let entry = format!(r#""{view}":["{id}"]"#);
        let parsed: Wire = serde_json::from_str(&format!("{{{entry}}}")).unwrap();
        assert_eq!(parsed.0[&view], BTreeSet::from([id]));
        for bad in [
            format!("{{{entry},{entry}}}"),
            format!(r#"{{"{view}":[]}}"#),
            format!(r#"{{"{view}":["{id}","{id}"]}}"#),
        ] {
            assert!(serde_json::from_str::<Wire>(&bad).is_err());
        }
        let oversized: Vec<_> = (0..=MAX_PROJECT_LINKS).map(|_| Id::new()).collect();
        let mut map = BTreeMap::from([(view, oversized)]);
        assert!(serde_json::from_value::<Wire>(serde_json::to_value(&map).unwrap()).is_err());
        let links: Vec<_> = (0..MAX_PROJECT_LINKS).map(|_| Id::new()).collect();
        map.clear();
        for _ in 0..=MAX_ASSIGNMENTS / MAX_PROJECT_LINKS {
            map.insert(Id::new(), links.clone());
        }
        assert!(serde_json::from_value::<Wire>(serde_json::to_value(map).unwrap()).is_err());
    }
}
