use os_core::{Id, Point2};
use os_model::{Model, SectionPhase, SectionViewSettings};
use serde_json::json;

#[test]
fn section_phase_resolution_distinguishes_legacy_latest_and_pinned_identity() {
    let mut model = Model::new("Section phases");
    let earliest = model.existing_phase().unwrap();
    let latest = model.latest_phase().unwrap();
    assert_eq!(SectionPhase::LegacyUnphased.resolve(&model).unwrap(), None);
    assert_eq!(SectionPhase::Latest.resolve(&model).unwrap(), Some(latest));
    let pinned = SectionPhase::Pinned { phase: latest };
    let added = os_model::new_phase("Future", model.phases.len() as u32);
    let added_id = added.id();
    model.phases.insert(added_id, added);
    assert_eq!(
        SectionPhase::Latest.resolve(&model).unwrap(),
        Some(added_id)
    );
    assert_eq!(pinned.resolve(&model).unwrap(), Some(latest));
    model.phases.get_mut(&earliest).unwrap().parameters.order = 2;
    model.phases.get_mut(&added_id).unwrap().parameters.order = 0;
    assert_eq!(
        SectionPhase::Latest.resolve(&model).unwrap(),
        Some(earliest)
    );
    assert_eq!(pinned.resolve(&model).unwrap(), Some(latest));
    model.phases.remove(&latest);
    assert!(pinned.resolve(&model).is_err());
    assert!(
        SectionPhase::Pinned { phase: Id::new() }
            .resolve(&model)
            .is_err()
    );
    model.phases.clear();
    assert!(SectionPhase::Latest.resolve(&model).is_err());
    assert_eq!(SectionPhase::LegacyUnphased.resolve(&model).unwrap(), None);
}

#[test]
fn section_phase_wire_is_required_tagged_and_strict() {
    let settings = SectionViewSettings::new(Point2::new(0., 0.), Point2::new(5., 0.), 0., 3.);
    assert_eq!(settings.schema_version, 3);
    assert_eq!(settings.phase, SectionPhase::LegacyUnphased);
    let mut wire = serde_json::to_value(settings).unwrap();
    for phase in [
        SectionPhase::LegacyUnphased,
        SectionPhase::Latest,
        SectionPhase::Pinned { phase: Id::new() },
    ] {
        let value = serde_json::to_value(phase).unwrap();
        assert_eq!(
            serde_json::from_value::<SectionPhase>(value).unwrap(),
            phase
        );
    }
    assert_eq!(
        serde_json::to_value(SectionPhase::Latest).unwrap(),
        json!({"mode":"latest"})
    );
    wire.as_object_mut().unwrap().remove("phase");
    assert!(serde_json::from_value::<SectionViewSettings>(wire).is_err());
    for invalid in [
        json!(null),
        json!({}),
        json!({"mode":"unknown"}),
        json!({"mode":"pinned"}),
        json!({"mode":"pinned","phase":null}),
        json!({"mode":"pinned","phase":"bad-id"}),
        json!({"mode":"latest","phase":Id::new()}),
        json!({"mode":"legacy_unphased","unexpected":true}),
        json!({"mode":"pinned","phase":Id::new(),"extra":true}),
    ] {
        assert!(
            serde_json::from_value::<SectionPhase>(invalid.clone()).is_err(),
            "{invalid}"
        );
    }
}

#[test]
fn model_validation_rejects_missing_section_pin_without_affecting_legacy_views() {
    let mut model = Model::new("Section references");
    let level = *model.levels.keys().next().unwrap();
    let view = *model.views.keys().next().unwrap();
    let mut settings = SectionViewSettings::new(Point2::new(0., 0.), Point2::new(4., 0.), 0., 3.);
    let parameters = &mut model.views.get_mut(&view).unwrap().parameters;
    parameters.kind = os_model::ViewKind::Section;
    parameters.perspective = None;
    parameters.level = Some(level);
    parameters.plan = None;
    parameters.section = Some(settings);
    model.validate().unwrap();
    settings.phase = SectionPhase::Pinned { phase: Id::new() };
    model.views.get_mut(&view).unwrap().parameters.section = Some(settings);
    assert!(
        model
            .validate()
            .unwrap_err()
            .to_string()
            .contains("section target phase is missing")
    );
    settings.phase = SectionPhase::Latest;
    model.views.get_mut(&view).unwrap().parameters.section = Some(settings);
    model.validate().unwrap();
}
