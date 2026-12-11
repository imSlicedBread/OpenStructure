use os_core::Id;
use os_document::{Command, Document};
use os_model::{Model, SCHEMA_VERSION, SectionPhase};
use os_storage::{StorageBackend, ZipJsonStorage, migrate};
use serde_json::{Value, json};

const VIEW: &str = "00000000-0000-4000-8000-000000000168";
fn current() -> Value {
    let mut value: Value =
        serde_json::from_str(include_str!("fixtures/schema-67-sections.json")).unwrap();
    migrate(&mut value, 67).unwrap();
    value
}
fn legacy() -> Value {
    let mut value = current();
    value["schema_version"] = 87.into();
    for (name, data) in value.as_object_mut().unwrap() {
        if name == "project" {
            data["header"]["schema_version"] = 87.into();
        } else if name != "extensions"
            && let Some(map) = data.as_object_mut()
        {
            for entity in map
                .values_mut()
                .filter(|entity| entity.get("header").is_some())
            {
                entity["header"]["schema_version"] = 87.into();
            }
        }
    }
    for view in value["views"].as_object_mut().unwrap().values_mut() {
        view["parameters"]
            .as_object_mut()
            .unwrap()
            .remove("perspective");
        if let Some(section) = view["parameters"]
            .get_mut("section")
            .filter(|section| !section.is_null())
        {
            section["schema_version"] = 2.into();
            section.as_object_mut().unwrap().remove("phase");
        }
    }
    value
}

#[test]
fn section_schema87_upgrade_preserves_legacy_settings_rows_and_opaque_values() {
    let mut old = legacy();
    old["views"][VIEW]["header"]["properties"]["opaque"] = json!({"phase":{"mode":"future"}});
    let before = old.clone();
    migrate(&mut old, 87).unwrap();
    assert_eq!(old["schema_version"], SCHEMA_VERSION);
    let old_section = &before["views"][VIEW]["parameters"]["section"];
    let new_section = &old["views"][VIEW]["parameters"]["section"];
    for (key, value) in old_section.as_object().unwrap() {
        if key != "schema_version" {
            assert_eq!(&new_section[key], value, "{key}");
        }
    }
    assert_eq!(new_section["schema_version"], 3);
    assert_eq!(new_section["phase"], json!({"mode":"legacy_unphased"}));
    assert_eq!(
        old["views"][VIEW]["header"]["properties"],
        before["views"][VIEW]["header"]["properties"]
    );
    assert_eq!(old["extensions"], before["extensions"]);
    for (id, schedule) in before["schedules"].as_object().unwrap() {
        assert_eq!(old["schedules"][id]["parameters"], schedule["parameters"]);
    }
    let model: Model = serde_json::from_value(old).unwrap();
    model.validate().unwrap();
    assert_eq!(
        model.views[&serde_json::from_value::<Id>(json!(VIEW)).unwrap()]
            .parameters
            .section
            .unwrap()
            .phase,
        SectionPhase::LegacyUnphased
    );
}

#[test]
fn premature_or_invalid_section_phase_wire_is_rejected_atomically() {
    for phase in [
        json!(null),
        json!({"mode":"legacy_unphased"}),
        json!({"mode":"latest"}),
    ] {
        let mut value = legacy();
        value["views"][VIEW]["parameters"]["section"]["phase"] = phase;
        let before = value.clone();
        assert!(migrate(&mut value, 87).is_err());
        assert_eq!(value, before);
    }
    for (key, invalid) in [
        ("unknown", json!(true)),
        ("mode", json!("BadMode")),
        ("far_depth", json!(0)),
    ] {
        let mut value = legacy();
        value["views"][VIEW]["parameters"]["section"][key] = invalid;
        let before = value.clone();
        assert!(migrate(&mut value, 87).is_err());
        assert_eq!(value, before);
    }
    let mut premature = legacy();
    premature["views"][VIEW]["parameters"]["section"]["schema_version"] = 3.into();
    let before = premature.clone();
    assert!(migrate(&mut premature, 87).is_err());
    assert_eq!(premature, before);
    for phase in [
        None,
        Some(json!(null)),
        Some(json!({"mode":"latest","phase":VIEW})),
        Some(json!({"mode":"pinned"})),
        Some(json!({"mode":"pinned","phase":Id::new()})),
    ] {
        let mut value = current();
        let section = &mut value["views"][VIEW]["parameters"]["section"];
        if let Some(phase) = phase {
            section["phase"] = phase;
        } else {
            section.as_object_mut().unwrap().remove("phase");
        }
        let before = value.clone();
        assert!(migrate(&mut value, SCHEMA_VERSION).is_err());
        assert_eq!(value, before);
    }
}

#[test]
fn section_phase_roundtrip_and_pinned_deletion_are_atomic_and_dynamic_latest_rebinds() {
    let model: Model = serde_json::from_value(current()).unwrap();
    let mut document = Document::from_model(model).unwrap();
    let phase = os_model::new_phase("Section-only phase", document.model().phases.len() as u32);
    let phase_id = phase.id();
    document
        .execute("Add phase", vec![Command::AddPhase(phase)])
        .unwrap();
    let view: Id = serde_json::from_value(json!(VIEW)).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("section-phases.osb");
    for mode in [
        SectionPhase::LegacyUnphased,
        SectionPhase::Latest,
        SectionPhase::Pinned { phase: phase_id },
    ] {
        let mut parameters = document.model().views[&view].parameters.clone();
        parameters.section.as_mut().unwrap().phase = mode;
        document
            .execute(
                "Section phase",
                vec![Command::UpdateView {
                    id: view,
                    parameters,
                }],
            )
            .unwrap();
        ZipJsonStorage.save(&document, &path).unwrap();
        let opened = ZipJsonStorage.open(&path).unwrap();
        assert_eq!(opened.model(), document.model());
        assert_eq!(
            opened.model().views[&view]
                .parameters
                .section
                .unwrap()
                .phase,
            mode
        );
    }
    let before = document.model().clone();
    let revision = document.revision();
    let history = document.history_stats();
    assert!(
        document
            .execute("Delete pinned phase", vec![Command::RemovePhase(phase_id)])
            .unwrap_err()
            .to_string()
            .contains("section target phase is missing")
    );
    assert_eq!(document.model(), &before);
    assert_eq!(document.revision(), revision);
    assert_eq!(document.history_stats(), history);
    document.undo();
    assert_eq!(
        document.model().views[&view]
            .parameters
            .section
            .unwrap()
            .phase,
        SectionPhase::Latest
    );
    document.redo();
    assert_eq!(
        document.model().views[&view]
            .parameters
            .section
            .unwrap()
            .phase,
        SectionPhase::Pinned { phase: phase_id }
    );
    let mut parameters = document.model().views[&view].parameters.clone();
    parameters.section.as_mut().unwrap().phase = SectionPhase::Latest;
    document
        .execute(
            "Follow latest",
            vec![Command::UpdateView {
                id: view,
                parameters,
            }],
        )
        .unwrap();
    document
        .execute(
            "Delete unpinned phase",
            vec![Command::RemovePhase(phase_id)],
        )
        .unwrap();
    assert_eq!(
        SectionPhase::Latest.resolve(document.model()).unwrap(),
        document.model().latest_phase()
    );
}
