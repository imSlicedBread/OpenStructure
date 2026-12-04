use os_core::Id;
use os_document::{Command, Document, HistoryLimits};
use os_model::*;
use std::collections::BTreeMap;

fn link(model: &Model) -> ProjectLink {
    ProjectLink::new(
        "core.project_link",
        ProjectLinkParams {
            room_bounding: false,
            room_level_map: BTreeMap::new(),
            relative_path: "../Structure.osb".into(),
            source_project: Id::new(),
            source_sha256: "ab".repeat(32),
            phase_map: BTreeMap::from([(model.latest_phase().unwrap(), Id::new())]),
            translation: [0.; 3],
            yaw: 0.,
        },
    )
}

fn rejected(doc: &mut Document, commands: Vec<Command>) {
    doc.drain_events();
    let before = doc.model().clone();
    let revision = doc.revision();
    let stats = doc.history_stats();
    assert!(doc.execute("Rejected", commands).is_err());
    assert_eq!(doc.model(), &before);
    assert_eq!(doc.revision(), revision);
    assert_eq!(doc.history_stats(), stats);
    assert!(doc.drain_events().is_empty());
}

#[test]
fn link_add_update_remove_preserve_identity_history_and_composed_view_events() {
    let mut doc = Document::new("Links").unwrap();
    let original = doc.model().clone();
    let record = link(doc.model());
    let id = record.id();
    let commands = vec![Command::AddProjectLink(record.clone())];
    let preview = doc.preview_commands(commands.clone()).unwrap();
    assert_eq!(doc.model(), &original);
    doc.execute("Attach", commands).unwrap();
    assert_eq!(doc.model(), &preview);
    let event = doc.drain_events().pop().unwrap();
    assert!(event.changed.contains(&id));
    assert!(event.invalidated.contains(&id));
    assert!(
        doc.model()
            .views
            .keys()
            .all(|view| event.invalidated.contains(view))
    );
    let attached = doc.model().clone();
    let stats = doc.history_stats();
    doc.execute(
        "No-op",
        vec![Command::UpdateProjectLink {
            id,
            parameters: record.parameters.clone(),
        }],
    )
    .unwrap();
    assert_eq!(doc.history_stats(), stats);
    assert!(doc.drain_events().is_empty());
    let mut parameters = record.parameters.clone();
    parameters.relative_path = "../relocated/Structure.osb".into();
    parameters.translation = [4., 5., 6.];
    parameters.yaw = 1.;
    parameters.source_sha256 = "cd".repeat(32);
    doc.execute(
        "Reload placement",
        vec![Command::UpdateProjectLink {
            id,
            parameters: parameters.clone(),
        }],
    )
    .unwrap();
    assert_eq!(doc.model().project_links[&id].header, record.header);
    let updated = doc.model().clone();
    doc.execute("Detach", vec![Command::RemoveProjectLink { id }])
        .unwrap();
    assert!(doc.model().project_links.is_empty());
    let removed = doc.model().clone();
    let event = doc.drain_events().pop().unwrap();
    assert!(event.changed.contains(&id));
    assert!(event.invalidated.contains(&id));
    assert!(doc.undo());
    assert_eq!(doc.model(), &updated);
    assert!(doc.undo());
    assert_eq!(doc.model(), &attached);
    assert!(doc.undo());
    assert_eq!(doc.model(), &original);
    assert!(doc.redo());
    assert!(doc.redo());
    assert!(doc.redo());
    assert_eq!(doc.model(), &removed);
}

#[test]
fn link_commands_reject_identity_changes_invalid_fields_and_history_reservation_atomically() {
    let mut doc = Document::new("Atomic").unwrap();
    let record = link(doc.model());
    let id = record.id();
    doc.execute("Attach", vec![Command::AddProjectLink(record.clone())])
        .unwrap();
    rejected(&mut doc, vec![Command::AddProjectLink(record.clone())]);
    let mut parameters = record.parameters.clone();
    parameters.source_project = Id::new();
    rejected(
        &mut doc,
        vec![Command::UpdateProjectLink { id, parameters }],
    );
    let mut parameters = record.parameters.clone();
    parameters.relative_path = "C:/bad.osb".into();
    rejected(
        &mut doc,
        vec![Command::UpdateProjectLink { id, parameters }],
    );
    rejected(
        &mut doc,
        vec![Command::UpdateProjectLink {
            id: Id::new(),
            parameters: record.parameters.clone(),
        }],
    );
    rejected(&mut doc, vec![Command::RemoveProjectLink { id: Id::new() }]);
    let mut fresh = Document::new("Reservation").unwrap();
    fresh
        .set_history_limits(HistoryLimits {
            max_entries: 4,
            max_estimated_bytes: 1,
        })
        .unwrap();
    let record = link(fresh.model());
    rejected(&mut fresh, vec![Command::AddProjectLink(record)]);
}

#[test]
fn link_phase_references_validate_the_final_graph_and_phase_events_invalidate_links() {
    let mut doc = Document::new("Phase references").unwrap();
    let phase = new_phase("Link-only phase", doc.model().phases.len() as u32);
    let phase_id = phase.id();
    let mut record = link(doc.model());
    record.parameters.phase_map = BTreeMap::from([(phase_id, Id::new())]);
    let id = record.id();
    doc.execute(
        "Attach and add phase",
        vec![
            Command::AddProjectLink(record.clone()),
            Command::AddPhase(phase),
        ],
    )
    .unwrap();
    rejected(&mut doc, vec![Command::RemovePhase(phase_id)]);
    let mut phase = doc.model().phases[&phase_id].parameters.clone();
    phase.name = "Renamed link phase".into();
    doc.execute(
        "Rename phase",
        vec![Command::UpdatePhase {
            id: phase_id,
            parameters: phase,
        }],
    )
    .unwrap();
    assert!(doc.drain_events().pop().unwrap().invalidated.contains(&id));
    let before = doc.model().clone();
    let mut parameters = record.parameters.clone();
    parameters.phase_map.clear();
    doc.execute(
        "Unmap and remove",
        vec![
            Command::RemovePhase(phase_id),
            Command::UpdateProjectLink { id, parameters },
        ],
    )
    .unwrap();
    assert!(!doc.model().phases.contains_key(&phase_id));
    assert!(doc.undo());
    assert_eq!(doc.model(), &before);
    doc.execute(
        "Detach and remove",
        vec![
            Command::RemovePhase(phase_id),
            Command::RemoveProjectLink { id },
        ],
    )
    .unwrap();
    assert!(!doc.model().phases.contains_key(&phase_id));
    assert!(doc.model().project_links.is_empty());
    assert!(doc.undo());
    assert_eq!(doc.model(), &before);
}

#[test]
fn room_level_references_guard_deletion_in_final_graph_and_roundtrip_history() {
    let mut doc = Document::new("Room levels").unwrap();
    let template = doc
        .model()
        .levels
        .values()
        .next()
        .unwrap()
        .parameters
        .clone();
    let level = Level::new(
        "core.level",
        LevelParams {
            name: "Link-only level".into(),
            elevation: 50.,
            ..template
        },
    );
    let level_id = level.id();
    let mut record = link(doc.model());
    record.parameters.room_level_map.insert(level_id, None);
    let id = record.id();
    doc.execute(
        "Attach and add level",
        vec![Command::AddProjectLink(record), Command::AddLevel(level)],
    )
    .unwrap();
    rejected(&mut doc, vec![Command::RemoveLevel(level_id)]);
    let mut parameters = doc.model().project_links[&id].parameters.clone();
    parameters.room_level_map.insert(level_id, Some(Id::new()));
    doc.execute(
        "Override level",
        vec![Command::UpdateProjectLink {
            id,
            parameters: parameters.clone(),
        }],
    )
    .unwrap();
    let before = doc.model().clone();
    parameters.room_level_map.clear();
    let commands = vec![
        Command::RemoveLevel(level_id),
        Command::UpdateProjectLink { id, parameters },
    ];
    let preview = doc.preview_commands(commands.clone()).unwrap();
    doc.execute("Unmap and remove", commands).unwrap();
    assert_eq!(doc.model(), &preview);
    assert!(!doc.model().levels.contains_key(&level_id));
    assert!(doc.undo());
    assert_eq!(doc.model(), &before);
    assert!(doc.redo());
    assert_eq!(doc.model(), &preview);
}
