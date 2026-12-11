use os_core::Id;
use os_document::Document;
use os_model::{Model, ProjectLink, ProjectLinkParams, View, ViewParams};
use os_storage::{StorageBackend, ZipJsonStorage, migrate};
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[test]
fn old_plan_visibility_defaults_visible_and_rejects_injection_atomically() {
    for schema in [93, 95, 96] {
        let mut original = serde_json::to_value(Model::new("Legacy visibility")).unwrap();
        original["schema_version"] = schema.into();
        for (field, data) in original.as_object_mut().unwrap() {
            if field == "project" {
                data["header"]["schema_version"] = schema.into();
            } else if let Some(entities) = data.as_object_mut() {
                for entity in entities.values_mut().filter(|v| v.get("header").is_some()) {
                    entity["header"]["schema_version"] = schema.into();
                }
            }
        }
        let mut migrated = original.clone();
        migrate(&mut migrated, schema).unwrap();
        assert!(
            serde_json::from_value::<Model>(migrated)
                .unwrap()
                .plan_hidden_project_links
                .is_empty()
        );
        for injected in [json!({}), Value::Null, json!({"invalid":[]})] {
            let mut bad = original.clone();
            bad["plan_hidden_project_links"] = injected;
            let before = bad.clone();
            assert!(
                migrate(&mut bad, schema)
                    .unwrap_err()
                    .to_string()
                    .contains("schema 97")
            );
            assert_eq!(bad, before);
        }
    }
}

#[test]
fn schema_97_archive_round_trips_a_hidden_instance() {
    let mut model = Model::new("Visibility");
    let level = *model.levels.keys().next().unwrap();
    let view = View::new(
        "core.view",
        ViewParams::reflected_ceiling_plan("Ceiling", level),
    );
    let link = ProjectLink::new(
        "core.project_link",
        ProjectLinkParams {
            relative_path: "Structure.osb".into(),
            source_project: Id::new(),
            source_sha256: "aa".repeat(32),
            phase_map: Default::default(),
            room_level_map: Default::default(),
            translation: [0.; 3],
            yaw: 0.,
            room_bounding: true,
        },
    );
    model
        .plan_hidden_project_links
        .insert(view.id(), BTreeSet::from([link.id()]));
    model.views.insert(view.id(), view);
    model.project_links.insert(link.id(), link);
    let document = Document::from_model(model).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("visibility.osb");
    ZipJsonStorage.save(&document, &path).unwrap();
    assert_eq!(
        ZipJsonStorage.open(&path).unwrap().model(),
        document.model()
    );
}
