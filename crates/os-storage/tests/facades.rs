mod common;
use os_core::Point2;
use os_document::{Command, Document};
use os_model::*;
use os_storage::{StorageBackend, ZipJsonStorage, migrate};
use serde_json::Value;
fn headers(value: &mut Value, version: u32) {
    for view in value["views"].as_object_mut().unwrap().values_mut() {
        let parameters = view["parameters"].as_object_mut().unwrap();
        if version < 91 {
            parameters.remove("perspective");
        } else if parameters.get("kind").and_then(Value::as_str) == Some("Perspective") {
            parameters
                .entry("perspective")
                .or_insert_with(|| serde_json::json!({"phase":{"mode":"legacy_unphased"}}));
        }
    }

    value["schema_version"] = version.into();
    for (key, data) in value.as_object_mut().unwrap() {
        if key == "project" {
            data["header"]["schema_version"] = version.into();
        } else if key != "extensions"
            && let Some(map) = data.as_object_mut()
        {
            for entity in map.values_mut().filter(|v| v.get("header").is_some()) {
                entity["header"]["schema_version"] = version.into();
            }
        }
    }
}
#[test]
fn schema_65_facade_migration_preserves_identity_metadata_and_rejects_smuggled_fields() {
    let mut old: Value =
        serde_json::from_str(include_str!("fixtures/schema-64-elevation-dimensions.json")).unwrap();
    headers(&mut old, 65);
    old["project"]["header"]["properties"]["opaque_facade"] =
        serde_json::json!({"kind":"Facade","facade":{"schema_version":123}});
    let mut expected = old.clone();
    common::current_native_headers(&mut expected);
    expected["material_patterns"] = serde_json::json!({});
    expected["sheet_sets"] = serde_json::json!({});
    expected["drawing_issues"] = serde_json::json!({});
    expected["plan_callouts"] = serde_json::json!({});
    expected["section_callouts"] = serde_json::json!({});
    expected["text_notes"] = serde_json::json!({});
    expected["plan_hidden_openings"] = serde_json::json!({});
    expected["plan_element_graphics_overrides"] = serde_json::json!({});
    expected["plan_graphics_rules"] = serde_json::json!({});
    expected["group_definitions"] = serde_json::json!({});
    expected["group_instances"] = serde_json::json!({});
    for ty in expected["opening_types"]
        .as_object_mut()
        .unwrap()
        .values_mut()
    {
        ty["parameters"]["family"]["version"] = 11.into();
        ty["parameters"]["family"]["extrusions"] = serde_json::json!([]);
    }
    let mut actual = old.clone();
    migrate(&mut actual, 65).unwrap();
    assert_eq!(actual, expected);
    let model: Model = serde_json::from_value(actual).unwrap();
    model.validate().unwrap();
    for field in [false, true] {
        let mut bad = old.clone();
        let view = bad["views"]
            .as_object_mut()
            .unwrap()
            .values_mut()
            .next()
            .unwrap();
        if field {
            view["parameters"]["facade"] = Value::Null;
        } else {
            view["parameters"]["kind"] = "Facade".into();
        }
        let before = bad.clone();
        assert!(migrate(&mut bad, 65).is_err());
        assert_eq!(bad, before);
    }
}
#[test]
fn facade_world_definition_round_trips_without_meshes_or_host_links() {
    let mut doc = Document::new("Facade").unwrap();
    let level = *doc.model().levels.keys().next().unwrap();
    let view = View::new(
        "core.view",
        ViewParams {
            perspective: None,
            drafting: None,
            name: "North".into(),
            kind: ViewKind::Facade,
            level: Some(level),
            settings_revision: 0,
            plan: None,
            section: None,
            elevation: None,
            facade: Some(
                FacadeViewSettings::new(Point2::new(3., 7.), Point2::new(9., 15.), -1., 20.)
                    .unwrap(),
            ),
        },
    );
    let id = view.id();
    doc.execute("Facade", vec![Command::AddView(view)]).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("facade.osb");
    ZipJsonStorage.save(&doc, &path).unwrap();
    let loaded = ZipJsonStorage.open(&path).unwrap();
    assert_eq!(loaded.model(), doc.model());
    let json = serde_json::to_value(&loaded.model().views[&id].parameters).unwrap();
    assert!(json["facade"].get("host").is_none());
    assert!(json["facade"].get("meshes").is_none());
}

fn phase_document() -> (Document, os_core::Id) {
    let mut doc = Document::new("Persisted Facade phase").unwrap();
    let level = *doc.model().levels.keys().next().unwrap();
    let mut p = ViewParams::floor_plan("Facade", level);
    p.kind = ViewKind::Facade;
    p.plan = None;
    p.facade =
        Some(FacadeViewSettings::new(Point2::new(3., 7.), Point2::new(9., 15.), -1., 20.).unwrap());
    let view = View::new("core.view", p);
    let id = view.id();
    doc.execute("Add facade", vec![Command::AddView(view)])
        .unwrap();
    (doc, id)
}

fn frozen_facade_v1() -> Value {
    serde_json::json!({"schema_version":1,"origin":{"x":3.0,"y":7.0},
        "axis":{"x":0.6,"y":0.8},"side":"Left","marker_length":10.0,
        "min_station":0.0,"max_station":10.0,"bottom_elevation":-1.0,
        "top_elevation":20.0,"near_depth":0.0,"far_depth":30.0})
}

#[test]
fn schema89_facade_migration_is_frozen_legacy_and_rejects_premature_phase_atomically() {
    use serde_json::json;
    let (doc, view) = phase_document();
    let key = view.to_string();
    let mut old = serde_json::to_value(doc.model()).unwrap();
    headers(&mut old, 89);
    old["views"][&key]["parameters"]["facade"] = frozen_facade_v1();
    old["project"]["header"]["properties"]["opaque"] =
        json!({"phase":{"mode":"future"},"schema_version":1});
    let before = old.clone();
    migrate(&mut old, 89).unwrap();
    let mut expected = before.clone();
    headers(&mut expected, SCHEMA_VERSION);
    expected["views"][&key]["parameters"]["facade"]["schema_version"] = 2.into();
    expected["views"][&key]["parameters"]["facade"]["phase"] = json!({"mode":"legacy_unphased"});
    assert_eq!(old, expected);
    let model: Model = serde_json::from_value(old).unwrap();
    model.validate().unwrap();
    for (field, invalid) in [
        ("phase", json!(null)),
        ("phase", json!({"mode":"legacy_unphased"})),
        ("phase", json!({"mode":"latest"})),
        ("schema_version", json!(2)),
        ("unknown", json!(true)),
        ("far_depth", json!(0)),
    ] {
        let mut bad = before.clone();
        bad["views"][&key]["parameters"]["facade"][field] = invalid;
        let original = bad.clone();
        assert!(migrate(&mut bad, 89).is_err());
        assert_eq!(bad, original);
    }
    // Premature phase is rejected at the original version, before chain mutations.
    let mut earlier = before;
    headers(&mut earlier, 88);
    earlier["views"][&key]["parameters"]["facade"]["phase"] = json!({"mode":"latest"});
    let original = earlier.clone();
    assert!(migrate(&mut earlier, 88).is_err());
    assert_eq!(earlier, original);
}

#[test]
fn facade_phase_roundtrip_pin_deletion_and_final_graph_unpin_are_atomic() {
    let (mut doc, view) = phase_document();
    let phase = new_phase("Facade pin", doc.model().phases.len() as u32);
    let pin = phase.id();
    doc.execute("Add phase", vec![Command::AddPhase(phase)])
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("facade-phase.osb");
    for mode in [
        SectionPhase::LegacyUnphased,
        SectionPhase::Latest,
        SectionPhase::Pinned { phase: pin },
    ] {
        let mut p = doc.model().views[&view].parameters.clone();
        p.facade.as_mut().unwrap().phase = mode;
        doc.execute(
            "Set facade phase",
            vec![Command::UpdateView {
                id: view,
                parameters: p,
            }],
        )
        .unwrap();
        ZipJsonStorage.save(&doc, &path).unwrap();
        assert_eq!(ZipJsonStorage.open(&path).unwrap().model(), doc.model());
    }
    let before = doc.model().clone();
    let revision = doc.revision();
    let history = doc.history_stats();
    assert!(
        doc.execute("Delete pin", vec![Command::RemovePhase(pin)])
            .unwrap_err()
            .to_string()
            .contains("facade target phase")
    );
    assert_eq!(doc.model(), &before);
    assert_eq!(doc.revision(), revision);
    assert_eq!(doc.history_stats(), history);
    doc.undo();
    assert_eq!(
        doc.model().views[&view].parameters.facade.unwrap().phase,
        SectionPhase::Latest
    );
    doc.redo();
    assert_eq!(doc.model(), &before);
    let mut p = doc.model().views[&view].parameters.clone();
    p.facade.as_mut().unwrap().phase = SectionPhase::Latest;
    doc.execute(
        "Release pin",
        vec![
            Command::RemovePhase(pin),
            Command::UpdateView {
                id: view,
                parameters: p,
            },
        ],
    )
    .unwrap();
    assert_eq!(
        doc.model().views[&view]
            .parameters
            .facade
            .unwrap()
            .resolve_phase(doc.model())
            .unwrap(),
        doc.model().latest_phase()
    );
}

#[test]
fn current_facade_phase_wire_rejects_missing_unknown_and_invalid_pins_without_adoption() {
    use serde_json::json;
    let (doc, view) = phase_document();
    let key = view.to_string();
    let original = serde_json::to_value(doc.model()).unwrap();
    for phase in [
        None,
        Some(json!(null)),
        Some(json!({"mode":"pinned"})),
        Some(json!({"mode":"pinned","phase":os_core::Id::new()})),
        Some(json!({"mode":"latest","extra":true})),
    ] {
        let mut bad = original.clone();
        let facade = &mut bad["views"][&key]["parameters"]["facade"];
        if let Some(phase) = phase {
            facade["phase"] = phase;
        } else {
            facade.as_object_mut().unwrap().remove("phase");
        }
        let before = bad.clone();
        assert!(migrate(&mut bad, SCHEMA_VERSION).is_err());
        assert_eq!(bad, before);
    }
}
