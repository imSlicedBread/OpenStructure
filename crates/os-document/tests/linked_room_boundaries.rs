use os_core::{Id, Point2};
use os_document::{Command, Document};
use os_model::*;
use std::collections::BTreeMap;

#[test]
fn bounding_toggle_detach_and_signature_repairs_preserve_room_identity_through_history() {
    let mut document = Document::new("Linked room intent").unwrap();
    let level = *document.model().levels.keys().next().unwrap();
    let link = ProjectLink::new(
        "core.project_link",
        ProjectLinkParams {
            relative_path: "../Structure.osb".into(),
            room_bounding: false,
            room_level_map: BTreeMap::new(),
            source_project: Id::new(),
            source_sha256: "ab".repeat(32),
            phase_map: BTreeMap::new(),
            translation: [0.; 3],
            yaw: 0.,
        },
    );
    let link_id = link.id();
    let room = Room::new(
        "core.room",
        RoomParams {
            number: "101".into(),
            name: "Office".into(),
            level,
            seed: Point2::new(1., 2.),
            floor_finish: Some("Retain finish".into()),
            wall_finish: None,
            ceiling_finish: None,
            floor_material: None,
            wall_material: None,
            ceiling_material: None,
            boundary_signature: vec![
                (
                    RoomBoundarySource::Linked {
                        link: link_id,
                        source_project: link.parameters.source_project,
                        source_entity: Id::new(),
                    },
                    true,
                ),
                (Id::new().into(), false),
                (Id::new().into(), true),
            ],
        },
    );
    let room_id = room.id();
    document
        .execute(
            "Attach and accept room",
            vec![
                Command::AddProjectLink(link.clone()),
                Command::AddRoom(room.clone()),
            ],
        )
        .unwrap();
    document.drain_events();
    let original = document.model().clone();
    let mut parameters = link.parameters.clone();
    parameters.room_bounding = true;
    let commands = vec![Command::UpdateProjectLink {
        id: link_id,
        parameters,
    }];
    let preview = document.preview_commands(commands.clone()).unwrap();
    assert_eq!(document.model(), &original);
    assert_eq!(preview.rooms[&room_id], room);
    document.execute("Bound rooms", commands).unwrap();
    let bounding = document.model().clone();
    assert!(
        document
            .drain_events()
            .pop()
            .unwrap()
            .invalidated
            .contains(&room_id)
    );
    document
        .execute("Detach", vec![Command::RemoveProjectLink { id: link_id }])
        .unwrap();
    assert_eq!(document.model().rooms[&room_id], room);
    document.model().validate().unwrap();
    assert!(document.undo());
    assert_eq!(document.model(), &bounding);
    assert!(document.undo());
    assert_eq!(document.model(), &original);
    assert!(document.redo());
    assert!(document.redo());
    assert_eq!(document.model().rooms[&room_id], room);
    let detached = document.model().clone();
    let mut parameters = room.parameters.clone();
    parameters.boundary_signature =
        host_room_boundary_signature(&[(Id::new(), true), (Id::new(), false), (Id::new(), true)]);
    document
        .execute(
            "Repair same room",
            vec![Command::UpdateRoom {
                id: room_id,
                parameters,
            }],
        )
        .unwrap();
    assert_eq!(document.model().rooms[&room_id].id(), room_id);
    assert_eq!(
        document.model().rooms[&room_id].parameters.seed,
        room.parameters.seed
    );
    assert_eq!(
        document.model().rooms[&room_id].parameters.floor_finish,
        room.parameters.floor_finish
    );
    assert!(document.undo());
    assert_eq!(document.model(), &detached);
    let before = document.model().clone();
    let history = document.history_stats();
    let revision = document.revision();
    document.drain_events();
    let mut parameters = room.parameters.clone();
    parameters.boundary_signature[0].0 = RoomBoundarySource::Linked {
        link: Id(Default::default()),
        source_project: Id::new(),
        source_entity: Id::new(),
    };
    assert!(
        document
            .execute(
                "Invalid",
                vec![Command::UpdateRoom {
                    id: room_id,
                    parameters
                }]
            )
            .is_err()
    );
    assert_eq!(document.model(), &before);
    assert_eq!(document.history_stats(), history);
    assert_eq!(document.revision(), revision);
    assert!(document.drain_events().is_empty());
}
