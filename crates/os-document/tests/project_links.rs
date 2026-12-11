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

#[test]
fn hidden_placements_copy_independently_clear_prune_and_undo() {
    use std::collections::BTreeSet;
    for reflected in [false, true] {
        let mut doc = Document::new("Visibility").unwrap();
        let level = *doc.model().levels.keys().next().unwrap();
        let plan = View::new(
            "core.view",
            if reflected {
                ViewParams::reflected_ceiling_plan("RCP", level)
            } else {
                ViewParams::floor_plan("Floor", level)
            },
        );
        let view = plan.id();
        let instance = link(doc.model());
        let id = instance.id();
        let sibling = ProjectLink::new("core.project_link", instance.parameters.clone());
        let sibling_id = sibling.id();
        let hide = |view, hidden| Command::SetPlanHiddenProjectLinks { view, hidden };
        doc.execute(
            "Attach and hide",
            vec![
                Command::AddView(plan),
                Command::AddProjectLink(instance),
                Command::AddProjectLink(sibling),
                hide(view, BTreeSet::from([id])),
            ],
        )
        .unwrap();
        assert!(!doc.model().plan_hidden_project_links[&view].contains(&sibling_id));
        rejected(&mut doc, vec![hide(view, BTreeSet::from([Id::new()]))]);
        rejected(&mut doc, vec![hide(Id::new(), BTreeSet::new())]);
        let draft = doc
            .prepare_plan_duplicate(view, "Copy".into(), os_document::PlanDuplicateMode::Plain)
            .unwrap();
        let target = doc.apply_plan_duplicate(draft).unwrap();
        let copied = doc.model().clone();
        assert_eq!(
            copied.plan_hidden_project_links[&target],
            BTreeSet::from([id])
        );
        assert!(doc.undo());
        assert!(!doc.model().views.contains_key(&target));
        assert!(doc.redo());
        doc.execute("Show all on copy", vec![hide(target, BTreeSet::new())])
            .unwrap();
        assert!(!doc.model().plan_hidden_project_links.contains_key(&target));
        assert_eq!(
            doc.model().plan_hidden_project_links[&view],
            BTreeSet::from([id])
        );
        assert!(doc.undo());
        doc.execute("Remove copy", vec![Command::RemoveView(target)])
            .unwrap();
        assert!(!doc.model().plan_hidden_project_links.contains_key(&target));
        assert!(doc.undo());
        doc.execute(
            "Detach hidden instance",
            vec![Command::RemoveProjectLink { id }],
        )
        .unwrap();
        assert!(doc.model().plan_hidden_project_links.is_empty());
        assert!(doc.undo());
        assert_eq!(doc.model(), &copied);
    }
}

#[test]
fn attachment_mode_is_per_instance_and_restored_on_undo() {
    let mut doc = Document::new("Reference types").unwrap();
    let first = link(doc.model());
    let second = ProjectLink::new("core.project_link", first.parameters.clone());
    let id = first.id();
    let sibling = second.id();
    let set = |id, attachment| Command::SetProjectLinkAttachment { id, attachment };
    doc.execute(
        "Place overlays",
        vec![
            Command::AddProjectLink(first),
            Command::AddProjectLink(second),
        ],
    )
    .unwrap();
    let overlays = doc.model().clone();
    doc.execute("Set attachment", vec![set(id, true)]).unwrap();
    assert!(!doc.model().project_link_attachments.contains(&sibling));
    assert_eq!(doc.model().project_links, overlays.project_links);
    let attached = doc.model().clone();
    assert!(attached.project_link_attachments.contains(&id));
    let stats = doc.history_stats();
    doc.execute("Already attached", vec![set(id, true)])
        .unwrap();
    assert_eq!(doc.history_stats(), stats);
    doc.execute("Set overlay", vec![set(id, false)]).unwrap();
    assert_eq!(doc.model(), &overlays);
    assert!(doc.undo());
    assert_eq!(doc.model(), &attached);
    doc.execute("Remove attachment", vec![Command::RemoveProjectLink { id }])
        .unwrap();
    assert!(doc.model().project_link_attachments.is_empty());
    assert!(doc.undo());
    assert_eq!(doc.model(), &attached);
    assert!(doc.redo());
    assert!(!doc.model().project_links.contains_key(&id));
    for attachment in [false, true] {
        rejected(&mut doc, vec![set(id, attachment)]);
    }
}

#[test]
fn schedule_link_exclusions_validate_roots_and_prune_on_detach() {
    let mut doc = Document::new("Schedule exclusions").unwrap();
    let first = link(doc.model());
    let second = link(doc.model());
    let (root, other) = (first.id(), second.id());
    let child = Id::new();
    let mut parameters = ScheduleParams::new("Scoped openings", ScheduleCategory::All);
    parameters.include_project_links = true;
    parameters
        .excluded_project_links
        .extend([vec![root], vec![root, child], vec![other]]);
    let schedule = Schedule::new("core.schedule", parameters.clone());
    let id = schedule.id();
    rejected(&mut doc, vec![Command::AddSchedule(schedule.clone())]);
    doc.execute(
        "Attach two roots and schedule",
        vec![
            Command::AddSchedule(schedule),
            Command::AddProjectLink(first),
            Command::AddProjectLink(second),
        ],
    )
    .unwrap();

    let mut invalid = parameters.clone();
    invalid.excluded_project_links.insert(vec![
        root,
        Id::new(),
        Id::new(),
        Id::new(),
        Id::new(),
        Id::new(),
    ]);
    rejected(
        &mut doc,
        vec![Command::UpdateSchedule {
            id,
            parameters: invalid,
        }],
    );
    let mut rooms = ScheduleParams::new("Rooms", ScheduleCategory::RoomFinish);
    rooms.excluded_project_links.insert(vec![root]);
    assert!(rooms.validate().is_err());

    doc.drain_events();
    doc.execute("Detach", vec![Command::RemoveProjectLink { id: root }])
        .unwrap();
    assert_eq!(
        doc.model().schedules[&id].parameters.excluded_project_links,
        std::collections::BTreeSet::from([vec![other]])
    );
    assert!(
        doc.drain_events()
            .iter()
            .any(|event| event.changed.contains(&id))
    );
    assert!(doc.undo());
    assert_eq!(doc.model().schedules[&id].parameters, parameters);
    assert!(doc.redo());
    assert!(!doc.model().project_links.contains_key(&root));
}
