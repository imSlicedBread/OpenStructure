use os_core::{Id, Point2};
use os_model::{
    ElementLifecycle, Model, Opening, OpeningDefinition, OpeningKind, OpeningParams, Wall,
    WallParams,
};

fn fixture() -> (Model, Id, [Id; 3]) {
    let mut model = Model::new("Temporal opening preflight");
    let future = os_model::new_phase("Future", 2);
    let phases = [
        model.existing_phase().unwrap(),
        model.latest_phase().unwrap(),
        future.id(),
    ];
    model.phases.insert(future.id(), future);
    let wall = Wall::new(
        "org.openstructure.walls.wall",
        WallParams {
            name: "Host".into(),
            level: *model.levels.keys().next().unwrap(),
            material: None,
            path: os_model::WallPath::Straight {
                start: Point2::new(0., 0.),
                end: Point2::new(12000., 0.),
            },
            thickness: 0.2,
            height: 3.,
        },
    );
    let host = wall.id();
    model.walls.insert(host, wall);
    (model, host, phases)
}
fn add(model: &mut Model, host: Id, offset: f64, width: f64, life: Option<(Id, Option<Id>)>) -> Id {
    let opening = Opening::new(
        "core.opening",
        OpeningParams {
            name: "Door".into(),
            host,
            offset,
            definition: OpeningDefinition::Legacy {
                kind: OpeningKind::Door,
                width,
                height: 2.,
                sill: 0.,
            },
            width_override: None,
            height_override: None,
            sill_override: None,
            pane_position_override: None,
            lite_side_override: None,
            hinge: Default::default(),
            swing: Default::default(),
            open_state: Default::default(),
        },
    );
    let id = opening.id();
    model.openings.insert(id, opening);
    if let Some((created_in, demolished_in)) = life {
        model.element_lifecycles.insert(
            id,
            ElementLifecycle {
                created_in,
                demolished_in,
            },
        );
    }
    id
}

#[test]
fn same_phase_replacement_passes_full_validation_when_lifetimes_do_not_coexist() {
    let (mut model, host, p) = fixture();
    let old = add(&mut model, host, 1., 1., Some((p[0], Some(p[1]))));
    let replacement = add(&mut model, host, 1., 1., Some((p[1], None)));
    assert_eq!(model.physical_phase_mask(old).unwrap(), 0b001);
    assert_eq!(model.physical_phase_mask(replacement).unwrap(), 0b110);
    let before = model.clone();
    model.validate_temporal_opening_conflicts().unwrap();
    model.validate().unwrap();
    assert_eq!(model, before);
    model
        .element_lifecycles
        .get_mut(&replacement)
        .unwrap()
        .created_in = p[0];
    assert!(
        model
            .validate()
            .unwrap_err()
            .to_string()
            .contains("at least 1 mm separation")
    );
}

#[test]
fn temporary_singleton_conflicts_with_new_occurrence_but_not_demolished_or_future() {
    let (mut model, host, p) = fixture();
    let temporary = add(&mut model, host, 1., 1., Some((p[1], Some(p[1]))));
    let next = add(&mut model, host, 1., 1., Some((p[2], None)));
    add(&mut model, host, 1., 1., Some((p[0], Some(p[1]))));
    assert_eq!(model.physical_phase_mask(temporary).unwrap(), 0b010);
    model.validate_temporal_opening_conflicts().unwrap();
    model.element_lifecycles.get_mut(&next).unwrap().created_in = p[1];
    let error = model
        .validate_temporal_opening_conflicts()
        .unwrap_err()
        .to_string();
    assert!(error.contains(&temporary.to_string()) && error.contains(&next.to_string()));
    assert!(error.contains(&p[1].to_string()));
}

#[test]
fn furthest_prior_end_detects_nested_nonadjacent_conflict_across_disjoint_middle_lifetime() {
    let (mut model, host, p) = fixture();
    let long = add(&mut model, host, 1., 5., Some((p[0], Some(p[1]))));
    let middle = add(&mut model, host, 2., 0.5, Some((p[1], None)));
    let tail = add(&mut model, host, 3., 0.5, Some((p[0], Some(p[1]))));
    let error = model
        .validate_temporal_opening_conflicts()
        .unwrap_err()
        .to_string();
    assert!(error.contains(&long.to_string()) && error.contains(&tail.to_string()));
    assert!(!error.contains(&middle.to_string()));
}

#[test]
fn temporal_gap_comparison_matches_existing_exact_millimetre_boundary() {
    let (mut model, host, _) = fixture();
    add(&mut model, host, 1., 1., None);
    let other = add(&mut model, host, 2. + 0.001, 1., None);
    model.validate_temporal_opening_conflicts().unwrap();
    model.validate().unwrap();
    model.openings.get_mut(&other).unwrap().parameters.offset -= 1e-9;
    assert!(model.validate_temporal_opening_conflicts().is_err());
    assert!(model.validate().is_err());
}

#[test]
fn implicit_earliest_masks_and_host_intersection_preserve_legacy_semantics() {
    let (mut model, host, p) = fixture();
    let implicit = add(&mut model, host, 1., 1., None);
    assert_eq!(model.physical_phase_mask(implicit).unwrap(), 0b111);
    assert!(!model.element_lifecycles.contains_key(&implicit));
    model.element_lifecycles.insert(
        host,
        ElementLifecycle {
            created_in: p[0],
            demolished_in: Some(p[1]),
        },
    );
    // The temporary filling has no physical host at its only phase.
    let temporary = add(&mut model, host, 1., 1., Some((p[1], Some(p[1]))));
    assert_eq!(model.physical_phase_mask(temporary).unwrap(), 0b010);
    assert_eq!(model.physical_phase_mask(host).unwrap(), 0b001);
    model.validate_temporal_opening_conflicts().unwrap();
    assert!(!model.element_lifecycles.contains_key(&implicit));
}

#[test]
fn reordered_phase_identities_change_masks_and_conflicts_without_stale_ordinals() {
    let (mut model, host, p) = fixture();
    let a = add(&mut model, host, 1., 1., Some((p[0], Some(p[2]))));
    let b = add(&mut model, host, 1., 1., Some((p[1], None)));
    assert_eq!(model.physical_phase_mask(a).unwrap(), 0b011);
    assert!(model.validate_temporal_opening_conflicts().is_err());
    model.phases.get_mut(&p[1]).unwrap().parameters.order = 2;
    model.phases.get_mut(&p[2]).unwrap().parameters.order = 1;
    assert_eq!(model.physical_phase_mask(a).unwrap(), 0b001);
    assert_eq!(model.physical_phase_mask(b).unwrap(), 0b100);
    model.validate_temporal_opening_conflicts().unwrap();
    model.element_lifecycles.get_mut(&b).unwrap().demolished_in = Some(p[2]);
    assert!(
        model
            .physical_phase_mask(b)
            .unwrap_err()
            .to_string()
            .contains("before it is created")
    );
    assert!(
        model
            .validate_temporal_opening_conflicts()
            .unwrap_err()
            .to_string()
            .contains("before it is created")
    );
}

#[test]
fn masks_cover_all_64_bits_and_noncoexisting_same_station_temporaries() {
    let (mut model, host, p) = fixture();
    for order in 3..64 {
        let phase = os_model::new_phase(format!("Phase {order}"), order);
        model.phases.insert(phase.id(), phase);
    }
    assert_eq!(model.physical_phase_mask(host).unwrap(), u64::MAX);
    let phases = model
        .ordered_phases()
        .into_iter()
        .map(|phase| phase.id())
        .collect::<Vec<_>>();
    for phase in &phases {
        let id = add(&mut model, host, 1., 1., Some((*phase, Some(*phase))));
        assert_eq!(
            model.physical_phase_mask(id).unwrap(),
            1u64 << model.phases[phase].parameters.order
        );
    }
    model.validate_temporal_opening_conflicts().unwrap();
    let last = add(&mut model, host, 3., 1., Some((phases[63], None)));
    assert_eq!(model.physical_phase_mask(last).unwrap(), 1u64 << 63);
    model.element_lifecycles.get_mut(&last).unwrap().created_in = phases[62];
    model
        .element_lifecycles
        .get_mut(&last)
        .unwrap()
        .demolished_in = Some(phases[63]);
    assert_eq!(model.physical_phase_mask(last).unwrap(), 1u64 << 62);
    let implicit = add(&mut model, host, 5., 1., None);
    model.phases.get_mut(&p[0]).unwrap().parameters.order = 1;
    model.phases.get_mut(&p[1]).unwrap().parameters.order = 0;
    assert_eq!(model.physical_phase_mask(implicit).unwrap(), u64::MAX);
    assert_eq!(model.element_lifecycle(implicit).unwrap().created_in, p[1]);
}

#[test]
fn malformed_catalogs_and_phase_references_return_errors_without_index_or_shift_panics() {
    let (model, host, p) = fixture();
    assert!(model.physical_phase_mask(Id::new()).is_err());
    assert!(model.physical_phase_mask(model.project.id()).is_err());
    for case in 0..6 {
        let mut bad = model.clone();
        match case {
            0 => bad.phases.clear(),
            1 => bad.phases.get_mut(&p[2]).unwrap().parameters.order = 0,
            2 => bad.phases.get_mut(&p[2]).unwrap().parameters.order = 4,
            3 => bad.phases.get_mut(&p[2]).unwrap().parameters.order = u32::MAX,
            4 => bad.phases.get_mut(&p[2]).unwrap().header.id = Id::new(),
            _ => {
                for order in 3..65 {
                    let phase = os_model::new_phase(format!("Phase {order}"), order);
                    bad.phases.insert(phase.id(), phase);
                }
            }
        }
        assert!(bad.physical_phase_mask(host).is_err(), "case {case}");
        assert!(
            bad.validate_temporal_opening_conflicts().is_err(),
            "case {case}"
        );
    }
    for lifecycle in [
        ElementLifecycle {
            created_in: Id::new(),
            demolished_in: None,
        },
        ElementLifecycle {
            created_in: p[0],
            demolished_in: Some(Id::new()),
        },
        ElementLifecycle {
            created_in: p[2],
            demolished_in: Some(p[1]),
        },
    ] {
        let mut bad = model.clone();
        bad.element_lifecycles.insert(host, lifecycle);
        assert!(bad.physical_phase_mask(host).is_err());
        assert!(bad.validate_temporal_opening_conflicts().is_err());
    }
}

#[test]
fn malformed_candidate_data_and_host_lifetimes_precede_temporal_conflicts() {
    let (mut model, host, p) = fixture();
    add(&mut model, host, 1., 1., None);
    add(&mut model, host, 1., 1., None);
    let invalid = add(&mut model, host, f64::NAN, 1., None);
    assert!(
        model
            .validate_temporal_opening_conflicts()
            .unwrap_err()
            .to_string()
            .contains("finite offset")
    );
    model.openings.get_mut(&invalid).unwrap().parameters.offset = 5.;
    model.element_lifecycles.insert(
        host,
        ElementLifecycle {
            created_in: p[1],
            demolished_in: None,
        },
    );
    model.element_lifecycles.insert(
        invalid,
        ElementLifecycle {
            created_in: p[0],
            demolished_in: None,
        },
    );
    assert!(
        model
            .validate_temporal_opening_conflicts()
            .unwrap_err()
            .to_string()
            .contains("before its wall")
    );
    for case in 0..4 {
        let (mut bad, host, _) = fixture();
        let id = add(&mut bad, host, 1., 1., None);
        match case {
            0 => {
                bad.walls.remove(&host);
            }
            1 => {
                bad.openings.get_mut(&id).unwrap().parameters.definition =
                    OpeningDefinition::Typed { type_id: Id::new() }
            }
            2 => bad.openings.get_mut(&id).unwrap().parameters.offset = f64::INFINITY,
            _ => {
                bad.openings.get_mut(&id).unwrap().parameters.definition =
                    OpeningDefinition::Legacy {
                        kind: OpeningKind::Door,
                        width: f64::NAN,
                        height: 2.,
                        sill: 0.,
                    }
            }
        }
        assert!(
            bad.validate_temporal_opening_conflicts().is_err(),
            "case {case}"
        );
    }
}

#[test]
fn many_separated_intervals_use_bounded_phase_frontiers() {
    let (mut model, host, _) = fixture();
    for i in 0..2048 {
        add(&mut model, host, 1. + i as f64 * 2., 1., None);
    }
    model.validate_temporal_opening_conflicts().unwrap();
}
