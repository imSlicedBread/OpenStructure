use super::*;
use crate::plan::phase_tests::set_phase;
use os_model::{PhaseFilter, ProjectLink, ProjectLinkParams, RoomBoundarySource};
use std::time::{Duration, Instant};

fn settle(app: &mut DesktopApp) {
    let deadline = Instant::now() + Duration::from_secs(25);
    loop {
        app.sync_project_links();
        app.plans.poll(&app.editor);
        if !app.restoring_project_links() && app.plans.ready() {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "linked room inputs did not settle"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn linked_rooms_keep_instance_boundaries_through_level_mapping_demolition_and_undo() {
    let directory = tempfile::tempdir().unwrap();
    let source_path = directory.path().join("rooms.osb");
    let mut source = Editor::new().unwrap();
    let source_model = source.document.model();
    let source_level = *source_model.levels.keys().next().unwrap();
    let [earlier, later] = [
        source_model.existing_phase().unwrap(),
        source_model.latest_phase().unwrap(),
    ];
    let mut source_walls = Vec::new();
    let corners = [(0., 0.), (4., 0.), (4., 3.), (0., 3.)];
    for i in 0..corners.len() {
        let (x, y) = corners[i];
        let (end_x, end_y) = corners[(i + 1) % corners.len()];
        let wall = os_model::Wall::new(
            os_walls::WALL_TYPE,
            os_model::WallParams {
                name: format!("Source room wall {i}"),
                level: source_level,
                path: os_model::WallPath::Straight {
                    start: Point2::new(x, y),
                    end: Point2::new(end_x, end_y),
                },
                thickness: 0.2,
                height: 3.,
                material: None,
            },
        );
        source_walls.push(wall.id());
        source
            .document
            .execute(
                "Source room wall",
                vec![
                    Command::AddWall(wall),
                    Command::SetElementLifecycle {
                        element: source_walls[i],
                        lifecycle: os_model::ElementLifecycle {
                            created_in: earlier,
                            demolished_in: (i == 0).then_some(later),
                        },
                    },
                ],
            )
            .unwrap();
    }
    let mut parameters = source.document.model().levels[&source_level]
        .parameters
        .clone();
    parameters.elevation = 2.;
    source
        .command(
            "Raise source level",
            Command::UpdateLevel {
                id: source_level,
                parameters,
            },
        )
        .unwrap();
    source.save(&source_path).unwrap();
    let source_bytes = std::fs::read(&source_path).unwrap();
    let source_project = source.document.model().project.id();

    let (mut app, view) = sheet_tests::app_with_plan();
    let target = app.editor.document.model().latest_phase().unwrap();
    set_phase(&mut app.editor, view, target, PhaseFilter::ShowNew);
    app.opened_path = Some(directory.path().join("host.osb"));
    let mut instances = Vec::new();
    for (translation, yaw) in [([0., 0., -2.], 0.), ([12., 3., 0.], std::f64::consts::PI)] {
        let link = ProjectLink::new(
            "core.project_link",
            ProjectLinkParams {
                relative_path: "rooms.osb".into(),
                source_project,
                source_sha256: os_model::sha256(&source_bytes),
                phase_map: BTreeMap::from([(target, earlier)]),
                translation,
                yaw,
                room_bounding: false,
                room_level_map: BTreeMap::new(),
            },
        );
        instances.push(link.id());
        app.editor
            .command(
                "Attach without room bounding",
                Command::AddProjectLink(link),
            )
            .unwrap();
    }
    settle(&mut app);
    let context = app.editor.native_plan_context(view).unwrap();
    assert!(
        app.plans
            .drawing
            .as_ref()
            .unwrap()
            .room_faces(context)
            .unwrap()
            .is_empty()
    );

    for &id in &instances {
        let mut parameters = app.editor.document.model().project_links[&id]
            .parameters
            .clone();
        parameters.room_bounding = true;
        app.editor
            .command(
                "Room Bounding",
                Command::UpdateProjectLink { id, parameters },
            )
            .unwrap();
    }
    settle(&mut app);
    let context = app.editor.native_plan_context(view).unwrap();
    let drawing = app.plans.drawing.as_ref().unwrap();
    assert!(
        drawing
            .room_face_at(context, Point2::new(2., 1.5))
            .unwrap()
            .is_some()
    );
    assert!(
        drawing
            .room_face_at(context, Point2::new(10., 1.5))
            .unwrap()
            .is_none()
    );

    let level = app.active_level;
    let id = instances[1];
    let mut parameters = app.editor.document.model().project_links[&id]
        .parameters
        .clone();
    parameters.room_level_map.insert(level, Some(source_level));
    app.editor
        .command(
            "Map nonaligned room level",
            Command::UpdateProjectLink { id, parameters },
        )
        .unwrap();
    settle(&mut app);
    let context = app.editor.native_plan_context(view).unwrap();
    let mut ids = Vec::new();
    for (i, x) in [2., 10.].into_iter().enumerate() {
        let seed = Point2::new(x, 1.5);
        let face = app
            .plans
            .drawing
            .as_ref()
            .unwrap()
            .room_face_at(context, seed)
            .unwrap()
            .unwrap();
        assert_eq!(face.area_m2, 12.);
        assert!(face.boundary_signature.iter().all(|(side, _)| matches!(
            side, RoomBoundarySource::Linked { link, source_project: project, source_entity }
                if *link == instances[i] && *project == source_project && source_walls.contains(source_entity)
        )));
        let signature = face.boundary_signature.clone();
        let id = crate::room_tools::create_at_in_phase(
            &mut app.editor,
            app.active_level,
            seed,
            signature,
            Some(target),
        )
        .unwrap();
        ids.push(id);
    }
    settle(&mut app);
    let context = app.editor.native_plan_context(view).unwrap();
    let rooms = app.plans.drawing.as_ref().unwrap().rooms(context).unwrap();
    assert_eq!(rooms.len(), 2);
    assert!(
        rooms
            .iter()
            .all(|item| item.area_m2 == 12. && item.diagnostic.is_none())
    );

    let mut schedule_parameters =
        os_model::ScheduleParams::new("Linked room areas", os_model::ScheduleCategory::RoomFinish);
    schedule_parameters.phase = os_model::SchedulePhase::PhaseAware {
        target: Some(target),
        filter: PhaseFilter::ShowAll,
    };
    let schedule = os_model::Schedule::new("core.schedule", schedule_parameters);
    let schedule_id = schedule.id();
    app.editor
        .command("Schedule linked rooms", Command::AddSchedule(schedule))
        .unwrap();
    let table = crate::opening_schedule::paper_table_for_editor(&app.editor, schedule_id).unwrap();
    assert!(table.footer.iter().any(|line| line.contains("24.00")));
    let before = app.editor.document.model().rooms.clone();

    let excluded = instances[0];
    let mut parameters = app.editor.document.model().project_links[&excluded]
        .parameters
        .clone();
    parameters.room_level_map.insert(level, None);
    app.editor
        .command(
            "Exclude aligned room level",
            Command::UpdateProjectLink {
                id: excluded,
                parameters,
            },
        )
        .unwrap();
    settle(&mut app);
    let context = app.editor.native_plan_context(view).unwrap();
    let rooms = app.plans.drawing.as_ref().unwrap().rooms(context).unwrap();
    assert!(
        rooms
            .iter()
            .any(|room| room.entity == ids[0] && room.diagnostic.is_some())
    );
    assert!(
        rooms
            .iter()
            .any(|room| room.entity == ids[1] && room.area_m2 == 12.)
    );
    assert_eq!(app.editor.document.model().rooms, before);
    app.editor.undo().unwrap();
    settle(&mut app);
    let context = app.editor.native_plan_context(view).unwrap();
    assert!(
        app.plans
            .drawing
            .as_ref()
            .unwrap()
            .rooms(context)
            .unwrap()
            .iter()
            .all(|item| item.diagnostic.is_none())
    );

    let id = instances[1];
    let mut parameters = app.editor.document.model().project_links[&id]
        .parameters
        .clone();
    parameters.phase_map.insert(target, later);
    app.editor
        .command(
            "Map to demolition",
            Command::UpdateProjectLink { id, parameters },
        )
        .unwrap();
    settle(&mut app);
    let context = app.editor.native_plan_context(view).unwrap();
    let rooms = app.plans.drawing.as_ref().unwrap().rooms(context).unwrap();
    assert!(
        rooms
            .iter()
            .any(|room| room.entity == ids[0] && room.diagnostic.is_none())
    );
    assert!(
        rooms
            .iter()
            .any(|room| room.entity == ids[1] && room.diagnostic.is_some())
    );
    assert_eq!(app.editor.document.model().rooms, before);
    let table = crate::opening_schedule::paper_table_for_editor(&app.editor, schedule_id).unwrap();
    assert!(table.footer.iter().any(|line| line.contains("12.00")));

    app.editor.undo().unwrap();
    settle(&mut app);
    let context = app.editor.native_plan_context(view).unwrap();
    assert!(
        app.plans
            .drawing
            .as_ref()
            .unwrap()
            .rooms(context)
            .unwrap()
            .iter()
            .all(|item| item.diagnostic.is_none())
    );
    assert_eq!(app.editor.document.model().rooms, before);

    let host_path = app.opened_path.clone().unwrap();
    app.editor.save(&host_path).unwrap();
    app.editor.open(&host_path).unwrap();
    app.plans.poll(&app.editor);
    app.focus_plan(Some(view));
    settle(&mut app);
    assert_eq!(
        app.editor.document.model().project_links[&id]
            .parameters
            .room_level_map[&level],
        Some(source_level)
    );
    let context = app.editor.native_plan_context(view).unwrap();
    assert!(
        app.plans
            .drawing
            .as_ref()
            .unwrap()
            .rooms(context)
            .unwrap()
            .iter()
            .all(|item| item.area_m2 == 12. && item.diagnostic.is_none())
    );
    assert_eq!(app.editor.document.model().rooms, before);
    assert_eq!(std::fs::read(source_path).unwrap(), source_bytes);
}

#[test]
fn linked_rooms_excluded_level_does_not_require_a_source_snapshot() {
    let (mut app, _) = sheet_tests::app_with_plan();
    let level = app.active_level;
    let phase = app.editor.document.model().latest_phase().unwrap();
    let link = ProjectLink::new(
        "core.project_link",
        ProjectLinkParams {
            relative_path: "unavailable.osb".into(),
            source_project: Id::new(),
            source_sha256: "0".repeat(64),
            phase_map: BTreeMap::from([(phase, Id::new())]),
            translation: [0.; 3],
            yaw: 0.,
            room_bounding: true,
            room_level_map: BTreeMap::from([(level, None)]),
        },
    );
    let id = link.id();
    let mut automatic = link.parameters.clone();
    automatic.room_level_map.clear();
    app.editor
        .command("Attach excluded level", Command::AddProjectLink(link))
        .unwrap();

    let excluded = app.editor.room_boundary_inputs(level, Some(phase)).unwrap();
    assert!(excluded.paths.is_empty());
    assert!(excluded.diagnostic.is_none());

    app.editor
        .command(
            "Use automatic level",
            Command::UpdateProjectLink {
                id,
                parameters: automatic,
            },
        )
        .unwrap();
    let unavailable = app.editor.room_boundary_inputs(level, Some(phase)).unwrap();
    assert!(
        unavailable
            .diagnostic
            .unwrap()
            .contains("source is unavailable")
    );
}
