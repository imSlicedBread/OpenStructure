use os_core::{Id, Point2};
use os_model::*;
use serde_json::json;

#[test]
fn perspective_constructor_and_required_strict_wire_preserve_all_default() {
    let model = Model::new("Saved 3D");
    let parameters = ViewParams::perspective("3D");
    parameters.validate_edit().unwrap();
    assert_eq!(parameters.kind, ViewKind::Perspective);
    assert_eq!(parameters.level, None);
    let settings = parameters.perspective.unwrap();
    assert_eq!(settings.phase, SectionPhase::LegacyUnphased);
    assert_eq!(settings.resolve_phase(&model).unwrap(), None);
    assert_eq!(
        serde_json::to_value(settings).unwrap(),
        json!({"phase":{"mode":"legacy_unphased"}})
    );
    assert!(
        model
            .views
            .values()
            .all(|view| view.parameters.perspective == Some(settings))
    );
    for wire in [
        json!({}),
        json!({"phase":null}),
        json!({"phase":{"mode":"latest","extra":true}}),
        json!({"phase":{"mode":"pinned"}}),
        json!({"phase":{"mode":"Latest"}}),
        json!({"phase":{"mode":"legacy_unphased"},"schema_version":1}),
    ] {
        assert!(serde_json::from_value::<PerspectiveViewSettings>(wire).is_err());
    }
    for omitted in [false, true] {
        let mut wire = serde_json::to_value(&parameters).unwrap();
        if omitted {
            wire.as_object_mut().unwrap().remove("perspective");
        } else {
            wire["perspective"] = json!(null);
        }
        let invalid: ViewParams = serde_json::from_value(wire).unwrap();
        assert!(invalid.validate().is_err());
    }
}

#[test]
fn typed_perspective_rules_reject_cross_kind_settings_and_levels() {
    let valid = ViewParams::perspective("3D");
    for kind in [
        ViewKind::Plan,
        ViewKind::Section,
        ViewKind::Elevation,
        ViewKind::Facade,
        ViewKind::Drafting,
    ] {
        let mut bad = valid.clone();
        bad.kind = kind;
        assert!(
            bad.validate()
                .unwrap_err()
                .to_string()
                .contains("perspective settings require")
        );
    }
    for case in 0..6 {
        let mut bad = valid.clone();
        match case {
            0 => bad.level = Some(Id::new()),
            1 => bad.plan = Some(PlanSettings::default()),
            2 => {
                bad.section = Some(SectionViewSettings::new(
                    Point2::new(0., 0.),
                    Point2::new(5., 0.),
                    -1.,
                    5.,
                ))
            }
            3 => {
                bad.elevation = Some(ElevationViewSettings::new(
                    Id::new(),
                    ElevationSide::Left,
                    0.,
                    5.,
                    -1.,
                    5.,
                ))
            }
            4 => {
                bad.facade = Some(
                    FacadeViewSettings::new(Point2::new(0., 0.), Point2::new(5., 0.), -1., 5.)
                        .unwrap(),
                )
            }
            _ => bad.drafting = Some(DraftingViewSettings::default()),
        }
        assert!(bad.validate().is_err());
    }
    assert_eq!(ViewParams::floor_plan("Plan", Id::new()).perspective, None);
    assert_eq!(ViewParams::drafting("Details").perspective, None);
}

#[test]
fn latest_rebinds_pins_remain_stable_and_model_rejects_missing_pins() {
    let mut model = Model::new("3D phase resolution");
    let old_latest = model.latest_phase().unwrap();
    let latest = PerspectiveViewSettings {
        phase: SectionPhase::Latest,
    };
    let pinned = PerspectiveViewSettings {
        phase: SectionPhase::Pinned { phase: old_latest },
    };
    let next = new_phase("Handover", model.phases.len() as u32);
    let id = next.id();
    model.phases.insert(id, next);
    assert_eq!(latest.resolve_phase(&model).unwrap(), Some(id));
    assert_eq!(pinned.resolve_phase(&model).unwrap(), Some(old_latest));
    for missing in [Id::new(), Id(Default::default())] {
        let settings = PerspectiveViewSettings {
            phase: SectionPhase::Pinned { phase: missing },
        };
        assert!(
            settings
                .resolve_phase(&model)
                .unwrap_err()
                .to_string()
                .contains("perspective target phase")
        );
    }
    let view = *model.views.keys().next().unwrap();
    model.views.get_mut(&view).unwrap().parameters.perspective = Some(PerspectiveViewSettings {
        phase: SectionPhase::Pinned { phase: id },
    });
    model.validate().unwrap();
    model.phases.remove(&id);
    assert!(
        model
            .validate()
            .unwrap_err()
            .to_string()
            .contains("perspective target phase")
    );
    model.phases.clear();
    assert!(latest.resolve_phase(&model).is_err());
}
