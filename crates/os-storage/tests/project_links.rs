use os_core::Id;
use os_document::{Command, Document};
use os_model::*;
use os_storage::{StorageBackend, ZipJsonStorage, migrate};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn headers(value: &mut Value, version: u32) {
    value["schema_version"] = version.into();
    for (name, data) in value.as_object_mut().unwrap() {
        if name == "project" {
            data["header"]["schema_version"] = version.into();
        } else if name != "extensions"
            && let Some(map) = data.as_object_mut()
        {
            for entity in map.values_mut().filter(|v| v.get("header").is_some()) {
                entity["header"]["schema_version"] = version.into();
            }
        }
    }
}

#[test]
fn schema92_empty_link_default_preserves_old_wire_and_opaque_fields() {
    let model = Model::new("Legacy links");
    let mut old = serde_json::to_value(model).unwrap();
    headers(&mut old, 92);
    old["project"]["header"]["properties"]["opaque"] =
        json!({"project_links":{"source_project":"arbitrary","relative_path":"C:/opaque.osb"}});
    assert!(old.get("project_links").is_none());
    let mut expected = old.clone();
    headers(&mut expected, SCHEMA_VERSION);
    migrate(&mut old, 92).unwrap();
    assert_eq!(old, expected);
    let model: Model = serde_json::from_value(old).unwrap();
    assert!(model.project_links.is_empty());
    model.validate().unwrap();
    assert!(
        serde_json::to_value(model)
            .unwrap()
            .get("project_links")
            .is_none()
    );
}

#[test]
fn explicit_pre93_links_are_rejected_atomically_even_when_empty_or_null() {
    let original = serde_json::to_value(Model::new("Premature links")).unwrap();
    for version in [90, 91, 92] {
        for links in [json!({}), Value::Null, json!({"link":{}})] {
            let mut value = original.clone();
            headers(&mut value, version);
            value["project_links"] = links;
            let before = value.clone();
            assert!(
                migrate(&mut value, version)
                    .unwrap_err()
                    .to_string()
                    .contains("project links require schema 93")
            );
            assert_eq!(value, before);
        }
    }
    let mut current = original;
    current["project_links"] = Value::Null;
    let before = current.clone();
    assert!(migrate(&mut current, SCHEMA_VERSION).is_err());
    assert_eq!(current, before);
}

#[test]
fn link_metadata_roundtrips_source_phase_ids_without_loading_or_writing_the_source() {
    let mut document = Document::new("Persisted links").unwrap();
    let record = ProjectLink::new(
        "core.project_link",
        ProjectLinkParams {
            room_bounding: false,
            room_level_map: BTreeMap::new(),
            relative_path: "../not-present/Structure.osb".into(),
            source_project: Id::new(),
            source_sha256: "ab".repeat(32),
            phase_map: BTreeMap::from([(document.model().latest_phase().unwrap(), Id::new())]),
            translation: [1., 2., 3.],
            yaw: 0.7,
        },
    );
    let id = record.id();
    document
        .execute("Attach", vec![Command::AddProjectLink(record.clone())])
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("host.osb");
    ZipJsonStorage.save(&document, &path).unwrap();
    let opened = ZipJsonStorage.open(&path).unwrap();
    assert_eq!(opened.model(), document.model());
    assert_eq!(opened.model().project_links[&id], record);
    // A pre-98 direct instance migrates as an overlay, with its placement intact.
    let mut old = serde_json::to_value(document.model()).unwrap();
    headers(&mut old, 97);
    for authored in [json!([]), Value::Null, json!([id])] {
        let mut bad = old.clone();
        bad["project_link_attachments"] = authored;
        let before = bad.clone();
        assert!(
            migrate(&mut bad, 97)
                .unwrap_err()
                .to_string()
                .contains("schema 98")
        );
        assert_eq!(bad, before);
    }
    migrate(&mut old, 97).unwrap();
    assert_eq!(
        &serde_json::from_value::<Model>(old).unwrap(),
        document.model()
    );
    document
        .execute(
            "Set attachment",
            vec![Command::SetProjectLinkAttachment {
                id,
                attachment: true,
            }],
        )
        .unwrap();
    let attachment_path = dir.path().join("attachment.osb");
    ZipJsonStorage.save(&document, &attachment_path).unwrap();
    let restored = ZipJsonStorage.open(&attachment_path).unwrap();
    assert_eq!(restored.model(), document.model());
    assert!(restored.model().project_link_attachments.contains(&id));
    let mut bad = serde_json::to_value(document.model()).unwrap();
    bad["project_links"][id.to_string()]["parameters"]["unknown"] = true.into();
    let before = bad.clone();
    assert!(migrate(&mut bad, SCHEMA_VERSION).is_err());
    assert_eq!(bad, before);
    document
        .execute("Detach", vec![Command::RemoveProjectLink { id }])
        .unwrap();
    assert!(
        serde_json::to_value(document.model())
            .unwrap()
            .get("project_links")
            .is_none()
    );
}
