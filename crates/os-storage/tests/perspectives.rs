use os_core::Id;
use os_document::{Command, Document};
use os_model::*;
use os_storage::{StorageBackend, ZipJsonStorage, migrate};
use serde_json::{Value, json};

fn legacy90() -> (Value, Id, Id) {
    let mut model = Model::new("Legacy Perspective");
    let perspective = *model.views.keys().next().unwrap();
    let level = *model.levels.keys().next().unwrap();
    let plan = View::new("core.view", ViewParams::floor_plan("Plan", level));
    let plan_id = plan.id();
    model.views.insert(plan_id, plan);
    let mut value = serde_json::to_value(model).unwrap();
    value["schema_version"] = 90.into();
    for (key, data) in value.as_object_mut().unwrap() {
        if key == "project" {
            data["header"]["schema_version"] = 90.into();
        } else if key != "extensions"
            && let Some(map) = data.as_object_mut()
        {
            for entity in map.values_mut().filter(|v| v.get("header").is_some()) {
                entity["header"]["schema_version"] = 90.into();
            }
        }
    }
    for view in value["views"].as_object_mut().unwrap().values_mut() {
        view["parameters"]
            .as_object_mut()
            .unwrap()
            .remove("perspective");
    }
    (value, perspective, plan_id)
}

#[test]
fn schema90_migrates_only_actual_perspective_settings_and_preserves_opaque_data() {
    let (mut value, perspective, plan) = legacy90();
    value["project"]["header"]["properties"]["opaque"] =
        json!({"perspective":{"phase":{"mode":"future"}}});
    let before = value.clone();
    migrate(&mut value, 90).unwrap();
    assert_eq!(value["schema_version"], SCHEMA_VERSION);
    assert_eq!(
        value["views"][perspective.to_string()]["parameters"]["perspective"],
        json!({"phase":{"mode":"legacy_unphased"}})
    );
    assert!(
        value["views"][plan.to_string()]["parameters"]
            .get("perspective")
            .is_none()
    );
    for id in [perspective, plan] {
        let mut parameters = value["views"][id.to_string()]["parameters"].clone();
        parameters.as_object_mut().unwrap().remove("perspective");
        assert_eq!(parameters, before["views"][id.to_string()]["parameters"]);
    }
    assert_eq!(
        value["project"]["header"]["properties"],
        before["project"]["header"]["properties"]
    );
    assert_eq!(value["extensions"], before["extensions"]);
    let model: Model = serde_json::from_value(value).unwrap();
    model.validate().unwrap();
}

#[test]
fn premature_perspective_field_including_null_is_rejected_atomically_at_both_kinds() {
    let (original, perspective, plan) = legacy90();
    for from in [90, 89] {
        for id in [perspective, plan] {
            for settings in [
                json!(null),
                json!({"phase":{"mode":"legacy_unphased"}}),
                json!({"phase":{"mode":"latest"}}),
            ] {
                let mut value = original.clone();
                value["schema_version"] = from.into();
                value["views"][id.to_string()]["parameters"]["perspective"] = settings;
                let before = value.clone();
                assert!(
                    migrate(&mut value, from)
                        .unwrap_err()
                        .to_string()
                        .contains("perspective settings require schema 91")
                );
                assert_eq!(value, before);
            }
        }
    }
}

#[test]
fn current_perspective_settings_require_valid_typed_phase_and_pin() {
    let (mut original, perspective, plan) = legacy90();
    migrate(&mut original, 90).unwrap();
    for settings in [
        None,
        Some(json!(null)),
        Some(json!({})),
        Some(json!({"phase":null})),
        Some(json!({"phase":{"mode":"pinned","phase":Id::new()}})),
        Some(json!({"phase":{"mode":"latest","phase":Id::new()}})),
        Some(json!({"phase":{"mode":"legacy_unphased"},"unknown":true})),
    ] {
        let mut value = original.clone();
        let parameters = &mut value["views"][perspective.to_string()]["parameters"];
        if let Some(settings) = settings {
            parameters["perspective"] = settings;
        } else {
            parameters.as_object_mut().unwrap().remove("perspective");
        }
        let before = value.clone();
        assert!(migrate(&mut value, SCHEMA_VERSION).is_err());
        assert_eq!(value, before);
    }
    let mut value = original;
    value["views"][plan.to_string()]["parameters"]["perspective"] =
        json!({"phase":{"mode":"latest"}});
    let before = value.clone();
    assert!(migrate(&mut value, SCHEMA_VERSION).is_err());
    assert_eq!(value, before);
}

#[test]
fn perspective_modes_roundtrip_and_pin_deletion_is_atomic_with_final_graph_unpin() {
    let mut document = Document::new("Persisted 3D").unwrap();
    let view = *document.model().views.keys().next().unwrap();
    let phase = new_phase("3D pin", document.model().phases.len() as u32);
    let pin = phase.id();
    document
        .execute("Add phase", vec![Command::AddPhase(phase)])
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("perspective.osb");
    for phase in [
        SectionPhase::LegacyUnphased,
        SectionPhase::Latest,
        SectionPhase::Pinned { phase: pin },
    ] {
        let mut parameters = document.model().views[&view].parameters.clone();
        parameters.perspective = Some(PerspectiveViewSettings { phase });
        document
            .execute(
                "3D phase",
                vec![Command::UpdateView {
                    id: view,
                    parameters,
                }],
            )
            .unwrap();
        ZipJsonStorage.save(&document, &path).unwrap();
        assert_eq!(
            ZipJsonStorage.open(&path).unwrap().model(),
            document.model()
        );
    }
    let before = document.model().clone();
    let revision = document.revision();
    let history = document.history_stats();
    assert!(
        document
            .execute("Delete pin", vec![Command::RemovePhase(pin)])
            .unwrap_err()
            .to_string()
            .contains("perspective target phase")
    );
    assert_eq!(document.model(), &before);
    assert_eq!(document.revision(), revision);
    assert_eq!(document.history_stats(), history);
    document.undo();
    assert_eq!(
        document.model().views[&view]
            .parameters
            .perspective
            .unwrap()
            .phase,
        SectionPhase::Latest
    );
    document.redo();
    assert_eq!(document.model(), &before);
    let mut parameters = document.model().views[&view].parameters.clone();
    parameters.perspective.as_mut().unwrap().phase = SectionPhase::Latest;
    document
        .execute(
            "Unpin and delete",
            vec![
                Command::RemovePhase(pin),
                Command::UpdateView {
                    id: view,
                    parameters,
                },
            ],
        )
        .unwrap();
    assert_eq!(
        document.model().views[&view]
            .parameters
            .perspective
            .unwrap()
            .resolve_phase(document.model())
            .unwrap(),
        document.model().latest_phase()
    );
}
