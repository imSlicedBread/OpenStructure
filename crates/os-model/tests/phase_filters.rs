use os_model::{
    PhaseFilter, PhaseStatus, PlanSettings, ScheduleCategory, ScheduleParams, SchedulePhase,
};

#[test]
fn phase_filter_presets_have_stable_labels_and_exact_membership() {
    use PhaseFilter::*;
    use PhaseStatus::*;
    let expected = [
        (ShowAll, "Show all", [true, true, true, true, false, false]),
        (
            ShowExisting,
            "Existing",
            [true, false, false, false, false, false],
        ),
        (ShowNew, "New", [false, true, false, false, false, false]),
        (
            ShowDemolished,
            "Demolished",
            [false, false, true, false, false, false],
        ),
        (
            ShowTemporary,
            "Temporary",
            [false, false, false, true, false, false],
        ),
        (
            ShowComplete,
            "Complete",
            [true, true, false, false, false, false],
        ),
        (
            ShowExistingAndDemolished,
            "Existing + demolished",
            [true, false, true, false, false, false],
        ),
        (
            ShowNewAndDemolished,
            "New + demolished",
            [false, true, true, false, false, false],
        ),
    ];
    for (preset, (filter, label, membership)) in PhaseFilter::PRESETS.into_iter().zip(expected) {
        assert_eq!(preset, filter);
        assert_eq!(preset.label(), label);
        for (status, included) in [
            Existing,
            New,
            Demolished,
            Temporary,
            Future,
            PreviouslyDemolished,
        ]
        .into_iter()
        .zip(membership)
        {
            assert_eq!(filter.includes(status), included, "{filter:?}/{status:?}");
        }
        let wire = serde_json::to_value(filter).unwrap();
        assert_eq!(serde_json::from_value::<PhaseFilter>(wire).unwrap(), filter);
    }
    assert_eq!(PhaseFilter::default(), ShowAll);
    assert_eq!(PlanSettings::default().phase_filter, ShowAll);
    assert_eq!(
        ScheduleParams::new("Legacy", ScheduleCategory::All).phase,
        SchedulePhase::LegacyUnphased
    );
}
