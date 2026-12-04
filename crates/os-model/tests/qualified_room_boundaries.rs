use os_core::{Id, Point2};
use os_model::*;
use serde_json::json;

fn linked(link: Id, project: Id, entity: Id) -> RoomBoundarySource {
    RoomBoundarySource::Linked {
        link,
        source_project: project,
        source_entity: entity,
    }
}

#[test]
fn host_signature_preserves_uuid_wire_bytes_and_raw_geometry_validation() {
    let raw = vec![(Id::new(), true), (Id::new(), false), (Id::new(), true)];
    let typed = host_room_boundary_signature(&raw);
    assert_eq!(
        serde_json::to_vec(&typed).unwrap(),
        serde_json::to_vec(&raw).unwrap()
    );
    assert_eq!(
        serde_json::from_value::<RoomBoundarySignature>(serde_json::to_value(&raw).unwrap())
            .unwrap(),
        typed
    );
    for ((source, direction), (id, expected)) in typed.iter().zip(&raw) {
        assert_eq!(source.host_id(), Some(*id));
        assert_eq!(direction, expected);
        assert_eq!(*source, RoomBoundarySource::from(*id));
    }
    let a = raw[0];
    let b = raw[1];
    let c = raw[2];
    for sides in [
        vec![a, b, c],
        vec![a, b, a, c],
        vec![a, a, b, c],
        vec![a, b, c, a],
        vec![a, b, a, b],
        vec![(Id(Default::default()), true), b, c],
    ] {
        assert_eq!(
            is_valid_room_boundary_signature(&sides),
            is_valid_qualified_room_boundary_signature(&host_room_boundary_signature(&sides))
        );
    }
}

#[test]
fn qualified_signatures_distinguish_instances_and_validate_shape_without_resolving_sources() {
    let id = Id::new();
    let project = Id::new();
    let one = linked(Id::new(), project, id);
    let two = linked(Id::new(), project, id);
    assert_eq!(one.host_id(), None);
    let sides = vec![
        (RoomBoundarySource::Host(id), true),
        (one, true),
        (two, true),
    ];
    assert!(is_valid_qualified_room_boundary_signature(&sides));
    assert!(is_valid_qualified_room_boundary_signature(&[
        sides[0], sides[1], sides[0], sides[2]
    ]));
    assert!(!is_valid_qualified_room_boundary_signature(&[
        sides[0], sides[0], sides[1], sides[2]
    ]));
    assert!(!is_valid_qualified_room_boundary_signature(&[
        sides[0], sides[1], sides[2], sides[0]
    ]));
    assert!(!is_valid_qualified_room_boundary_signature(&[
        sides[0], sides[1], sides[0], sides[1]
    ]));
    for source in [
        RoomBoundarySource::Host(Id(Default::default())),
        linked(Id(Default::default()), project, id),
        linked(Id::new(), Id(Default::default()), id),
        linked(Id::new(), project, Id(Default::default())),
    ] {
        assert!(!is_valid_qualified_room_boundary_signature(&[
            (source, true),
            sides[1],
            sides[2]
        ]));
    }
    let mut oversized = [sides[0], sides[1], sides[0], sides[2]].repeat(256);
    assert!(is_valid_qualified_room_boundary_signature(&oversized));
    oversized.push(sides[1]);
    assert!(!is_valid_qualified_room_boundary_signature(&oversized));
}

#[test]
fn linked_wire_is_strict_but_detached_and_deleted_room_sources_remain_valid_intent() {
    let link = Id::new();
    let project = Id::new();
    let entity = Id::new();
    let source = linked(link, project, entity);
    let wire = json!({"link":link,"source_project":project,"source_entity":entity});
    assert_eq!(serde_json::to_value(source).unwrap(), wire);
    assert_eq!(
        serde_json::from_value::<RoomBoundarySource>(wire.clone()).unwrap(),
        source
    );
    for key in ["link", "source_project", "source_entity"] {
        let mut bad = wire.clone();
        bad.as_object_mut().unwrap().remove(key);
        assert!(serde_json::from_value::<RoomBoundarySource>(bad).is_err());
    }
    let mut bad = wire;
    bad["extra"] = true.into();
    assert!(serde_json::from_value::<RoomBoundarySource>(bad).is_err());
    assert!(serde_json::from_value::<RoomBoundarySource>(json!({"Host":entity})).is_err());
    let mut model = Model::new("Detached room");
    let level = *model.levels.keys().next().unwrap();
    let room = Room::new(
        "core.room",
        RoomParams {
            number: "101".into(),
            name: "Retained".into(),
            level,
            seed: Point2::new(1., 1.),
            floor_finish: None,
            wall_finish: None,
            ceiling_finish: None,
            floor_material: None,
            wall_material: None,
            ceiling_material: None,
            boundary_signature: vec![
                (source, true),
                (Id::new().into(), true),
                (Id::new().into(), false),
            ],
        },
    );
    let id = room.id();
    model.rooms.insert(id, room.clone());
    assert!(model.project_links.is_empty());
    model.validate().unwrap();
    let loaded: Model = serde_json::from_value(serde_json::to_value(&model).unwrap()).unwrap();
    loaded.validate().unwrap();
    assert_eq!(loaded.rooms[&id], room);
}
