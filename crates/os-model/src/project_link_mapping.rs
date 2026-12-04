use crate::Model;
use os_core::{Id, Result, ensure};
use std::collections::BTreeMap;

/// Suggests a first mapping for review. Match names in source order, starting
/// at the previous match. A missing or earlier match falls back to the last
/// source phase, so later host phases cannot go backward.
pub fn suggest_project_link_phase_map(host: &Model, source: &Model) -> BTreeMap<Id, Id> {
    let source = source.ordered_phases();
    let Some(last) = source.len().checked_sub(1) else {
        return BTreeMap::new();
    };

    let mut earliest = 0;
    host.ordered_phases()
        .into_iter()
        .map(|phase| {
            earliest = source[earliest..]
                .iter()
                .position(|candidate| candidate.parameters.name == phase.parameters.name)
                .map_or(last, |offset| earliest + offset);
            (phase.id(), source[earliest].id())
        })
        .collect()
}

/// Checks a saved or reviewed mapping against both documents. Missing entries
/// represent unmapped host phases. Several host phases can share a source phase.
pub fn validate_project_link_phase_map(
    host: &Model,
    source: &Model,
    mapping: &BTreeMap<Id, Id>,
) -> Result<()> {
    ensure(
        mapping.keys().all(|phase| host.phases.contains_key(phase)),
        "linked phase mapping refers to a missing host phase",
    )?;
    let mut previous = None;
    for host_phase in host.ordered_phases() {
        let Some(source_id) = mapping.get(&host_phase.id()) else {
            continue;
        };
        let source_phase = source.phases.get(source_id).ok_or_else(|| {
            os_core::Error::Invalid("linked phase mapping refers to a missing source phase".into())
        })?;
        let order = source_phase.parameters.order;
        ensure(
            previous.is_none_or(|earlier| earlier <= order),
            "linked phase mapping must follow chronological order",
        )?;
        previous = Some(order);
    }
    Ok(())
}
