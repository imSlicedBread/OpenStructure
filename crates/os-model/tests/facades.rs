use os_core::{Id, Point2};
use os_model::*;
#[test]
fn facade_settings_validate_world_basis_depth_version_and_strict_fields() {
    let s = FacadeViewSettings::new(Point2::new(2., 3.), Point2::new(8., 11.), -1., 12.).unwrap();
    assert_eq!(s.axis, Point2::new(0.6, 0.8));
    assert_eq!(s.marker_end(), Point2::new(8., 11.));
    assert_eq!(
        serde_json::from_str::<FacadeViewSettings>(&serde_json::to_string(&s).unwrap()).unwrap(),
        s
    );
    for case in 0..7 {
        let mut bad = s;
        match case {
            0 => bad.schema_version = 1,
            1 => bad.axis.x = 2.,
            2 => bad.near_depth = -1.,
            3 => bad.far_depth = bad.near_depth,
            4 => bad.max_station = bad.min_station,
            5 => bad.top_elevation = f64::NAN,
            _ => bad.marker_length = 0.,
        };
        assert!(bad.validate().is_err());
    }
    let mut value = serde_json::to_value(s).unwrap();
    value["origin"]["z"] = 1.into();
    assert!(serde_json::from_value::<FacadeViewSettings>(value).is_err());
    let mut p = ViewParams {
        perspective: None,
        drafting: None,
        name: "Facade".into(),
        kind: ViewKind::Facade,
        level: Some(Id::new()),
        settings_revision: 0,
        plan: None,
        section: None,
        elevation: None,
        facade: Some(s),
    };
    p.validate_edit().unwrap();
    p.level = None;
    assert!(p.validate_edit().is_err());
    p.level = Some(Id::new());
    p.kind = ViewKind::Elevation;
    assert!(p.validate().is_err());
}

#[test]
fn facade_phase_wire_is_required_strict_and_model_protects_pins() {
    use serde_json::json;
    let mut model = Model::new("Facade phases");
    let mut settings =
        FacadeViewSettings::new(Point2::new(0., 0.), Point2::new(10., 0.), -1., 12.).unwrap();
    assert_eq!(settings.phase, SectionPhase::LegacyUnphased);
    assert_eq!(settings.resolve_phase(&model).unwrap(), None);
    settings.phase = SectionPhase::Latest;
    let former = model.latest_phase().unwrap();
    assert_eq!(settings.resolve_phase(&model).unwrap(), Some(former));
    let phase = new_phase("Facade only", model.phases.len() as u32);
    let phase_id = phase.id();
    model.phases.insert(phase_id, phase);
    assert_eq!(settings.resolve_phase(&model).unwrap(), Some(phase_id));
    settings.phase = SectionPhase::Pinned { phase: former };
    assert_eq!(settings.resolve_phase(&model).unwrap(), Some(former));
    let wire = serde_json::to_value(settings).unwrap();
    for phase in [
        None,
        Some(json!(null)),
        Some(json!({"mode":"pinned"})),
        Some(json!({"mode":"legacy_unphased","extra":true})),
        Some(json!({"mode":"latest","phase":phase_id})),
        Some(json!({"mode":"pinned","phase":phase_id,"extra":true})),
        Some(json!({"mode":"Latest"})),
    ] {
        let mut bad = wire.clone();
        if let Some(phase) = phase {
            bad["phase"] = phase;
        } else {
            bad.as_object_mut().unwrap().remove("phase");
        }
        assert!(serde_json::from_value::<FacadeViewSettings>(bad).is_err());
    }
    for missing in [Id::new(), Id(Default::default())] {
        settings.phase = SectionPhase::Pinned { phase: missing };
        assert!(
            settings
                .resolve_phase(&model)
                .unwrap_err()
                .to_string()
                .contains("facade target phase")
        );
    }
    settings.phase = SectionPhase::Pinned { phase: phase_id };
    let level = *model.levels.keys().next().unwrap();
    let mut p = ViewParams::floor_plan("Facade", level);
    p.kind = ViewKind::Facade;
    p.plan = None;
    p.facade = Some(settings);
    let view = View::new("core.view", p);
    model.views.insert(view.id(), view);
    model.validate().unwrap();
    model.phases.remove(&phase_id);
    assert!(
        model
            .validate()
            .unwrap_err()
            .to_string()
            .contains("facade target phase")
    );
}
