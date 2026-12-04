use os_core::Id;
use os_model::{Model, PhaseFilter, PhaseStatus, ScheduleCategory, ScheduleParams, SchedulePhase};

#[test]
fn schedule_phase_filters_cover_all_six_statuses_and_five_filters() {
    use PhaseStatus::*;
    let statuses = [
        Existing,
        New,
        Demolished,
        Temporary,
        Future,
        PreviouslyDemolished,
    ];
    for (filter, expected) in [
        (PhaseFilter::ShowAll, [true, true, true, true, false, false]),
        (
            PhaseFilter::ShowExisting,
            [true, false, false, false, false, false],
        ),
        (
            PhaseFilter::ShowNew,
            [false, true, false, false, false, false],
        ),
        (
            PhaseFilter::ShowDemolished,
            [false, false, true, false, false, false],
        ),
        (
            PhaseFilter::ShowTemporary,
            [false, false, false, true, false, false],
        ),
    ] {
        assert_eq!(statuses.map(|s| filter.includes(s)), expected);
    }
}

#[test]
fn schedule_phase_construction_strict_wire_and_uuid_references() {
    let mut model = Model::new("Schedules");
    for category in [
        ScheduleCategory::Door,
        ScheduleCategory::Window,
        ScheduleCategory::All,
        ScheduleCategory::RoomFinish,
    ] {
        let legacy = ScheduleParams::new("Legacy", category);
        assert_eq!(legacy.phase, SchedulePhase::LegacyUnphased);
        legacy.validate().unwrap();
        let mut params = ScheduleParams::new_for_model("New", category, &model).unwrap();
        assert_eq!(
            params.phase,
            SchedulePhase::PhaseAware {
                target: model.latest_phase(),
                filter: PhaseFilter::ShowAll,
            }
        );
        let mut wire = serde_json::to_value(&params).unwrap();
        wire.as_object_mut().unwrap().remove("phase");
        assert!(serde_json::from_value::<ScheduleParams>(wire).is_err());
        params.phase = SchedulePhase::PhaseAware {
            target: Some(Id::new()),
            filter: PhaseFilter::ShowNew,
        };
        assert!(params.phase.resolve(&model).is_err());
        params.validate().unwrap();
    }
    let pinned = ScheduleParams::new_for_model("Pinned", ScheduleCategory::All, &model)
        .unwrap()
        .phase;
    let latest = SchedulePhase::PhaseAware {
        target: None,
        filter: PhaseFilter::ShowAll,
    };
    let old = model.latest_phase().unwrap();
    let phase = os_model::new_phase("Later", 2);
    let added = phase.id();
    model.phases.insert(added, phase);
    assert_eq!(pinned.resolve(&model).unwrap().unwrap().0, old);
    assert_eq!(latest.resolve(&model).unwrap().unwrap().0, added);
    model.phases.get_mut(&old).unwrap().parameters.order = 2;
    model.phases.get_mut(&added).unwrap().parameters.order = 1;
    model.validate().unwrap();
    assert_eq!(pinned.resolve(&model).unwrap().unwrap().0, old);
    assert_eq!(latest.resolve(&model).unwrap().unwrap().0, old);
    model.phases.clear();
    assert!(
        ScheduleParams::new_for_model("Missing phases", ScheduleCategory::Door, &model).is_err()
    );
    assert!(latest.resolve(&model).is_err());
    assert!(ScheduleParams::new_for_model("Rooms", ScheduleCategory::RoomFinish, &model).is_err());
}

#[test]
fn opening_lifecycle_columns_sorts_and_filters_are_opt_in_and_category_checked() {
    use os_model::{ScheduleColumn, ScheduleFilter, ScheduleSort};
    let phase = Id::new();
    for category in [
        ScheduleCategory::Door,
        ScheduleCategory::Window,
        ScheduleCategory::All,
        ScheduleCategory::RoomFinish,
    ] {
        let default = ScheduleParams::new("Lifecycle", category);
        let opening = category != ScheduleCategory::RoomFinish;
        for (column, sort) in [
            (ScheduleColumn::CreatedIn, ScheduleSort::CreatedIn),
            (ScheduleColumn::DemolishedIn, ScheduleSort::DemolishedIn),
        ] {
            assert!(!default.columns.contains(&column));
            let mut p = default.clone();
            p.columns.push(column);
            assert_eq!(p.validate().is_ok(), opening);
            let mut p = default.clone();
            p.sort = sort;
            assert_eq!(p.validate().is_ok(), opening);
        }
        for filter in [
            ScheduleFilter::CreatedIn { phase },
            ScheduleFilter::DemolishedIn { phase: Some(phase) },
            ScheduleFilter::DemolishedIn { phase: None },
        ] {
            let mut p = default.clone();
            p.filters.push(filter);
            assert_eq!(p.validate().is_ok(), opening);
        }
    }
    for kind in ["created_in", "demolished_in"] {
        assert!(
            serde_json::from_value::<ScheduleFilter>(serde_json::json!({"kind":kind})).is_err()
        );
    }
}

#[test]
fn room_finish_phases_preserve_wire_shape_and_reporting_limits() {
    use os_model::{
        Schedule, ScheduleFilter, ScheduleGroupField, ScheduleTextField, ScheduleTextOperator,
    };

    let mut model = Model::new("Room finishes");
    let legacy = ScheduleParams::new("Rooms", ScheduleCategory::RoomFinish);
    let aware =
        ScheduleParams::new_for_model("Rooms", ScheduleCategory::RoomFinish, &model).unwrap();
    for params in [legacy, aware] {
        params.validate().unwrap();
        let wire = serde_json::to_value(&params).unwrap();
        assert_eq!(
            serde_json::from_value::<ScheduleParams>(wire).unwrap(),
            params
        );
        let mut grouped = params.clone();
        grouped.group_by.push(ScheduleGroupField::Level);
        assert!(grouped.validate().is_err());
        let mut filtered = params.clone();
        filtered.filters.push(ScheduleFilter::Text {
            field: ScheduleTextField::Name,
            operator: ScheduleTextOperator::Contains,
            value: "Office".into(),
        });
        assert!(filtered.validate().is_err());
        let schedule = Schedule::new("core.schedule", params);
        model.schedules.clear();
        model.schedules.insert(schedule.id(), schedule);
        model.validate().unwrap();
    }
    let schedule = model.schedules.values_mut().next().unwrap();
    schedule.parameters.phase = SchedulePhase::PhaseAware {
        target: Some(Id::new()),
        filter: PhaseFilter::ShowAll,
    };
    assert!(
        model.validate().is_err(),
        "RoomFinish pins are checked model references"
    );
}
