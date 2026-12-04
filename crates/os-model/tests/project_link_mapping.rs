use os_core::Id;
use os_model::{Model, new_phase, suggest_project_link_phase_map, validate_project_link_phase_map};
use std::collections::BTreeMap;

fn phases(names: &[&str]) -> (Model, Vec<Id>) {
    let mut model = Model::new("Phase map fixture");
    model.phases.clear();
    let ids = names
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let phase = new_phase(*name, index as u32);
            let id = phase.id();
            model.phases.insert(id, phase);
            id
        })
        .collect();
    model.validate().unwrap();
    (model, ids)
}

#[test]
fn suggestions_match_names_in_order_and_keep_the_last_source_phase_after_fallback() {
    let (host, h) = phases(&["Existing", "Renovation", "New Construction", "Final"]);
    let (source, s) = phases(&["Existing", "New Construction", "Final"]);
    let mapping = suggest_project_link_phase_map(&host, &source);
    assert_eq!(
        mapping,
        BTreeMap::from([(h[0], s[0]), (h[1], s[2]), (h[2], s[2]), (h[3], s[2])])
    );
    validate_project_link_phase_map(&host, &source, &mapping).unwrap();
}

#[test]
fn suggestions_never_go_back_to_a_name_that_precedes_the_previous_source_phase() {
    let (host, h) = phases(&["Renovation", "Existing"]);
    let (source, s) = phases(&["Existing", "Renovation", "Final"]);
    assert_eq!(
        suggest_project_link_phase_map(&host, &source),
        BTreeMap::from([(h[0], s[1]), (h[1], s[2])])
    );
}

#[test]
fn validation_accepts_unmapped_and_repeated_phases_and_rejects_stale_or_reversed_pairs() {
    let (host, h) = phases(&["Existing", "Remodel", "Final"]);
    let (source, s) = phases(&["Before", "After"]);
    validate_project_link_phase_map(
        &host,
        &source,
        &BTreeMap::from([(h[0], s[1]), (h[2], s[1])]),
    )
    .unwrap();

    for (mapping, message) in [
        (
            BTreeMap::from([(h[0], s[1]), (h[2], s[0])]),
            "chronological order",
        ),
        (BTreeMap::from([(Id::new(), s[1])]), "missing host phase"),
        (BTreeMap::from([(h[0], Id::new())]), "missing source phase"),
    ] {
        assert!(
            validate_project_link_phase_map(&host, &source, &mapping)
                .unwrap_err()
                .to_string()
                .contains(message)
        );
    }
}
