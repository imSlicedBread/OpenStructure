use os_core::{Id, Point2};
use os_document::{Command, Document};
use os_model::*;
use os_storage::{StorageBackend, ZipJsonStorage, migrate};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn fixture() -> (Model, Id, Id) {
    let mut model = Model::new("Qualified room migration");
    let level = *model.levels.keys().next().unwrap();
    let link = ProjectLink::new(
        "core.project_link",
        ProjectLinkParams {
            relative_path: "../Structure.osb".into(),
            room_bounding: false,
            room_level_map: BTreeMap::new(),
            source_project: Id::new(),
            source_sha256: "ab".repeat(32),
            phase_map: BTreeMap::from([(model.latest_phase().unwrap(), Id::new())]),
            translation: [1., 2., 3.],
            yaw: 0.5,
        },
    );
    let link_id = link.id();
    model.project_links.insert(link_id, link);
    let room = Room::new(
        "core.room",
        RoomParams {
            number: "101".into(),
            name: "Office".into(),
            level,
            seed: Point2::new(1., 1.),
            floor_finish: None,
            wall_finish: None,
            ceiling_finish: None,
            floor_material: None,
            wall_material: None,
            ceiling_material: None,
            boundary_signature: host_room_boundary_signature(&[
                (Id::new(), true),
                (Id::new(), false),
                (Id::new(), true),
            ]),
        },
    );
    let room_id = room.id();
    model.rooms.insert(room_id, room);
    model.validate().unwrap();
    (model, link_id, room_id)
}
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
fn legacy() -> (Value, Id, Id) {
    let (model, link, room) = fixture();
    let mut value = serde_json::to_value(model).unwrap();
    headers(&mut value, 93);
    value["project_links"][link.to_string()]["parameters"]
        .as_object_mut()
        .unwrap()
        .remove("room_bounding");
    (value, link, room)
}

#[test]
fn schema93_migration_defaults_links_false_and_keeps_native_signature_uuid_wire_and_room_ids() {
    let (mut value, link, room) = legacy();
    value["project"]["header"]["properties"]["opaque"] =
        json!({"room_bounding":true,"boundary_signature":[[{"link":"opaque"},true]]});
    let before = value.clone();
    let mut expected = before.clone();
    headers(&mut expected, SCHEMA_VERSION);
    expected["project_links"][link.to_string()]["parameters"]["room_bounding"] = false.into();
    migrate(&mut value, 93).unwrap();
    assert_eq!(value, expected);
    assert_eq!(
        value["rooms"][room.to_string()]["parameters"],
        before["rooms"][room.to_string()]["parameters"]
    );
    let model: Model = serde_json::from_value(value).unwrap();
    assert!(!model.project_links[&link].parameters.room_bounding);
    assert_eq!(model.rooms[&room].id(), room);
    assert!(
        model.rooms[&room]
            .parameters
            .boundary_signature
            .iter()
            .all(|(source, _)| source.host_id().is_some())
    );
    model.validate().unwrap();
}

#[test]
fn pre94_new_fields_and_linked_sides_are_rejected_only_at_authored_fields_atomically() {
    let (base, link, room) = legacy();
    for field in [json!(false), json!(true), Value::Null] {
        let mut value = base.clone();
        value["project_links"][link.to_string()]["parameters"]["room_bounding"] = field;
        let before = value.clone();
        assert!(
            migrate(&mut value, 93)
                .unwrap_err()
                .to_string()
                .contains("room_bounding requires schema 94")
        );
        assert_eq!(value, before);
    }
    for version in [92, 93] {
        let mut value = base.clone();
        headers(&mut value, version);
        if version < 93 {
            value.as_object_mut().unwrap().remove("project_links");
        }
        value["rooms"][room.to_string()]["parameters"]["boundary_signature"][0][0] =
            json!({"link":link,"source_project":Id::new(),"source_entity":Id::new()});
        let before = value.clone();
        assert!(
            migrate(&mut value, version)
                .unwrap_err()
                .to_string()
                .contains("qualified linked room boundaries require schema 94")
        );
        assert_eq!(value, before);
    }
    let (model, link, _) = fixture();
    let base = serde_json::to_value(model).unwrap();
    for field in [None, Some(Value::Null), Some(json!("false"))] {
        let mut value = base.clone();
        let p = &mut value["project_links"][link.to_string()]["parameters"];
        if let Some(field) = field {
            p["room_bounding"] = field;
        } else {
            p.as_object_mut().unwrap().remove("room_bounding");
        }
        let before = value.clone();
        assert!(migrate(&mut value, SCHEMA_VERSION).is_err());
        assert_eq!(value, before);
    }
}

#[test]
fn qualified_room_signatures_roundtrip_and_remain_valid_after_link_detach() {
    let (mut model, link, room) = fixture();
    model
        .project_links
        .get_mut(&link)
        .unwrap()
        .parameters
        .room_bounding = true;
    let source_project = model.project_links[&link].parameters.source_project;
    model
        .rooms
        .get_mut(&room)
        .unwrap()
        .parameters
        .boundary_signature[0]
        .0 = RoomBoundarySource::Linked {
        link,
        source_project,
        source_entity: Id::new(),
    };
    let accepted = model.rooms[&room].clone();
    let mut document = Document::from_model(model).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("linked-room.osb");
    for detached in [false, true] {
        if detached {
            document
                .execute("Detach", vec![Command::RemoveProjectLink { id: link }])
                .unwrap();
        }
        ZipJsonStorage.save(&document, &path).unwrap();
        let opened = ZipJsonStorage.open(&path).unwrap();
        assert_eq!(opened.model(), document.model());
        assert_eq!(opened.model().rooms[&room], accepted);
        opened.model().validate().unwrap();
    }
}

#[test]
fn schema94_room_level_map_defaults_empty_rejects_premature_fields_and_roundtrips() {
    let (mut model, link, room) = fixture();
    let original = serde_json::to_value(&model).unwrap();
    let mut old = original.clone();
    headers(&mut old, 94);
    old["project"]["header"]["properties"]["room_level_map"] = json!({"opaque":null});
    let mut expected = old.clone();
    headers(&mut expected, SCHEMA_VERSION);
    migrate(&mut old, 94).unwrap();
    assert_eq!(old, expected);
    assert_eq!(
        serde_json::from_value::<Model>(old).unwrap().rooms[&room],
        model.rooms[&room]
    );
    for version in [93, 94] {
        for field in [json!({}), Value::Null, json!({"invalid":null})] {
            let mut value = original.clone();
            headers(&mut value, version);
            if version == 93 {
                value["project_links"][link.to_string()]["parameters"]
                    .as_object_mut()
                    .unwrap()
                    .remove("room_bounding");
            }
            value["project_links"][link.to_string()]["parameters"]["room_level_map"] = field;
            let before = value.clone();
            assert!(
                migrate(&mut value, version)
                    .unwrap_err()
                    .to_string()
                    .contains("room_level_map requires schema 95")
            );
            assert_eq!(value, before);
        }
    }
    let level = *model.levels.keys().next().unwrap();
    let source = Id::new();
    model
        .project_links
        .get_mut(&link)
        .unwrap()
        .parameters
        .room_level_map
        .insert(level, Some(source));
    let mut doc = Document::from_model(model).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("room-levels.osb");
    for selected in [Some(source), None] {
        let mut parameters = doc.model().project_links[&link].parameters.clone();
        parameters.room_level_map.insert(level, selected);
        doc.execute(
            "Room level selection",
            vec![Command::UpdateProjectLink {
                id: link,
                parameters,
            }],
        )
        .unwrap();
        ZipJsonStorage.save(&doc, &path).unwrap();
        assert_eq!(ZipJsonStorage.open(&path).unwrap().model(), doc.model());
    }
    let mut invalid = serde_json::to_value(doc.model()).unwrap();
    invalid["project_links"][link.to_string()]["parameters"]["room_level_map"] = Value::Null;
    let before = invalid.clone();
    assert!(migrate(&mut invalid, SCHEMA_VERSION).is_err());
    assert_eq!(invalid, before);
}

#[test]
fn nested_room_signature_roundtrips_and_cannot_be_injected_into_schema_99() {
    let (mut model, root, room) = fixture();
    let source = RoomBoundarySource::NestedLinked {
        link_path: [Some(root), Some(Id::new()), None, None],
        source_entity: Id::new(),
        source_project: Id::new(),
    };
    model
        .rooms
        .get_mut(&room)
        .unwrap()
        .parameters
        .boundary_signature[0]
        .0 = source;
    let doc = Document::from_model(model.clone()).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested-room.osb");
    ZipJsonStorage.save(&doc, &path).unwrap();
    assert_eq!(ZipJsonStorage.open(&path).unwrap().model(), doc.model());

    let mut value = serde_json::to_value(model).unwrap();
    headers(&mut value, 99);
    let before = value.clone();
    assert!(
        migrate(&mut value, 99)
            .unwrap_err()
            .to_string()
            .contains("schema 100")
    );
    assert_eq!(value, before);

    let mut invalid = doc.model().clone();
    let original = &mut invalid
        .rooms
        .get_mut(&room)
        .unwrap()
        .parameters
        .boundary_signature[0]
        .0;
    if let RoomBoundarySource::NestedLinked { link_path, .. } = original {
        link_path.swap(1, 2);
    }
    assert!(invalid.validate().is_err());
}

#[test]
fn non_room_bounding_walls_roundtrip_and_are_illegal_in_schema_100() {
    let (mut model, _, _) = fixture();
    let level = *model.levels.keys().next().unwrap();
    let wall = Wall::new(
        "org.openstructure.walls.wall",
        WallParams {
            name: "Non-bounding wall".into(),
            level,
            path: WallPath::Straight {
                start: Point2::new(0., 0.),
                end: Point2::new(3., 0.),
            },
            thickness: 0.15,
            height: 3.,
            material: None,
        },
    );
    let id = wall.id();
    model.walls.insert(id, wall);
    let mut old = serde_json::to_value(&model).unwrap();
    headers(&mut old, 100);
    let mut injected = old.clone();
    injected["non_room_bounding_walls"] = json!([id]);
    let before = injected.clone();
    assert!(
        migrate(&mut injected, 100)
            .unwrap_err()
            .to_string()
            .contains("schema 101")
    );
    assert_eq!(injected, before);
    migrate(&mut old, 100).unwrap();
    let migrated: Model = serde_json::from_value(old).unwrap();
    assert!(migrated.wall_is_room_bounding(id));
    assert_eq!(migrated.room_boundary_paths(level).unwrap().len(), 1);

    let mut doc = Document::from_model(model).unwrap();
    doc.execute(
        "Exclude wall",
        vec![Command::SetWallRoomBounding { id, enabled: false }],
    )
    .unwrap();
    assert!(doc.model().room_boundary_paths(level).unwrap().is_empty());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rooms.osb");
    ZipJsonStorage.save(&doc, &path).unwrap();
    assert_eq!(ZipJsonStorage.open(&path).unwrap().model(), doc.model());
    doc.execute("Delete wall", vec![Command::RemoveWall(id)])
        .unwrap();
    assert!(doc.model().non_room_bounding_walls.is_empty());
    assert!(doc.undo());
    assert!(!doc.model().wall_is_room_bounding(id));
}
