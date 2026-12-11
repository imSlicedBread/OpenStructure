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

    let rcp = app
        .editor
        .create_reflected_ceiling_plan("Linked room ceiling plan", level)
        .unwrap();
    set_phase(&mut app.editor, rcp, target, PhaseFilter::ShowNew);
    app.focus_plan(Some(rcp));
    settle(&mut app);
    app.select(Some(ids[1]));
    let before_ceiling = app.editor.document.model().clone();
    let history = app.editor.document.history_stats();
    app.begin_ceiling_from_selected_room(rcp);
    let ceiling = app
        .plans
        .ceiling_draft
        .as_ref()
        .expect("linked room ceiling draft")
        .id;
    assert_eq!(app.editor.document.model(), &before_ceiling);
    app.apply_ceiling();
    assert!(!app.status_error, "{}", app.status);
    assert_eq!(
        app.editor.document.history_stats().undo_entries,
        history.undo_entries + 1
    );
    let mut parameters = app.editor.document.model().ceilings[&ceiling]
        .parameters
        .clone();
    assert_eq!(parameters.boundary_room, Some(ids[1]));
    parameters.holes.push(vec![
        Point2::new(9., 1.),
        Point2::new(10., 1.),
        Point2::new(10., 2.),
        Point2::new(9., 2.),
    ]);
    app.editor
        .command(
            "Ceiling opening",
            Command::UpdateCeiling {
                id: ceiling,
                parameters,
            },
        )
        .unwrap();
    let ceiling_has_volume =
        |scene: &Scene| (scene[&ceiling].signed_volume() - 11. * 0.12).abs() < 1e-8;
    assert!(ceiling_has_volume(&app.editor.scene));
    let section = app
        .editor
        .create_section_view(
            "Linked room ceiling section",
            level,
            os_model::SectionViewSettings::new(Point2::new(7., 1.5), Point2::new(13., 1.5), 0., 3.),
        )
        .unwrap();
    let context = app.editor.native_plan_context(rcp).unwrap();
    let drawing = app.editor.native_drawing(rcp).unwrap();
    let graphic = drawing
        .ceilings(context)
        .unwrap()
        .iter()
        .find(|item| item.entity == ceiling)
        .unwrap();
    assert!((graphic.area_m2 - 11.).abs() < 1e-8);
    let section_context = app.editor.native_section_context(section).unwrap();
    assert!(
        app.editor
            .native_drawing(section)
            .unwrap()
            .provider_lines(section_context)
            .unwrap()
            .iter()
            .any(|line| line.entity == ceiling)
    );
    app.focus_plan(Some(view));
    app.plans.split = true;
    settle(&mut app);
    app.refresh_split_phase_scene();
    assert!(ceiling_has_volume(
        &app.split_phase_scene.as_ref().unwrap().scene
    ));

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
    assert!(!app.editor.scene.contains_key(&ceiling));
    assert!(
        !app.editor
            .native_drawing(rcp)
            .unwrap()
            .ceilings(app.editor.native_plan_context(rcp).unwrap())
            .unwrap()
            .iter()
            .any(|item| item.entity == ceiling)
    );
    app.refresh_split_phase_scene();
    assert!(
        !app.split_phase_scene
            .as_ref()
            .unwrap()
            .scene
            .contains_key(&ceiling)
    );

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

    assert!(ceiling_has_volume(&app.editor.scene));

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
    assert!(ceiling_has_volume(&app.editor.scene));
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

#[test]
fn linked_room_separator_closes_native_walls_and_follows_mapped_demolition() {
    let directory = tempfile::tempdir().unwrap();
    let source_path = directory.path().join("separators.osb");
    let mut source = Editor::new().unwrap();
    let source_model = source.document.model();
    let source_level = *source_model.levels.keys().next().unwrap();
    let existing = source_model.existing_phase().unwrap();
    let renovation = source_model.latest_phase().unwrap();
    let separator = os_model::RoomSeparationLine::new(
        "core.room_separation_line",
        os_model::RoomSeparationLineParams {
            level: source_level,
            start: Point2::new(0., 0.),
            end: Point2::new(0., 4.),
        },
    );
    let separator_id = separator.id();
    source
        .document
        .execute(
            "Source separator",
            vec![
                Command::AddRoomSeparationLine(separator),
                Command::SetElementLifecycle {
                    element: separator_id,
                    lifecycle: os_model::ElementLifecycle {
                        created_in: existing,
                        demolished_in: Some(renovation),
                    },
                },
            ],
        )
        .unwrap();
    source.save(&source_path).unwrap();
    let source_bytes = std::fs::read(&source_path).unwrap();
    let source_project = source.document.model().project.id();

    let (mut app, view) = sheet_tests::app_with_plan();
    let level = app.active_level;
    let target = app.editor.document.model().latest_phase().unwrap();
    let mut walls = Vec::new();
    for (start, end) in [
        ((0., 3.), (0., 0.)),
        ((0., 0.), (4., 0.)),
        ((4., 0.), (4., 3.)),
    ] {
        walls.push(Command::AddWall(os_model::Wall::new(
            os_walls::WALL_TYPE,
            os_model::WallParams {
                name: "Host wall".into(),
                level,
                path: os_model::WallPath::Straight {
                    start: Point2::new(start.0, start.1),
                    end: Point2::new(end.0, end.1),
                },
                thickness: 0.2,
                height: 3.,
                material: None,
            },
        )));
    }
    app.editor.commands("Three native walls", walls).unwrap();
    set_phase(&mut app.editor, view, target, PhaseFilter::ShowComplete);
    let mut view_params = app.editor.document.model().views[&view].parameters.clone();
    view_params.plan.as_mut().unwrap().visibility.walls = false;
    app.editor
        .command(
            "Hide wall graphics",
            Command::UpdateView {
                id: view,
                parameters: view_params,
            },
        )
        .unwrap();
    app.opened_path = Some(directory.path().join("host.osb"));
    let link = ProjectLink::new(
        "core.project_link",
        ProjectLinkParams {
            relative_path: "separators.osb".into(),
            source_project,
            source_sha256: os_model::sha256(&source_bytes),
            phase_map: BTreeMap::from([(target, existing)]),
            translation: [0., 3., 0.],
            yaw: -std::f64::consts::FRAC_PI_2,
            room_bounding: true,
            room_level_map: BTreeMap::new(),
        },
    );
    let link_id = link.id();
    app.editor
        .command("Attach room separator", Command::AddProjectLink(link))
        .unwrap();
    settle(&mut app);

    let context = app.editor.native_plan_context(view).unwrap();
    let drawing = app.plans.drawing.as_ref().unwrap();
    let seed = Point2::new(2., 1.5);
    let plan_seed = context.basis.world_to_plane(seed).unwrap();
    let face = drawing.room_face_at(context, plan_seed).unwrap().unwrap();
    assert_eq!(face.area_m2, 12.);
    let signature = face.boundary_signature.clone();
    assert!(signature.iter().any(|(side, _)| *side
        == RoomBoundarySource::Linked {
            link: link_id,
            source_project,
            source_entity: separator_id,
        }));
    let midpoint = context.basis.world_to_plane(Point2::new(2., 3.)).unwrap();
    assert_eq!(drawing.pick(context, midpoint).unwrap(), None);
    let references = app.project_link_drawing(context).unwrap().unwrap();
    assert!(
        references.diagnostics.is_empty(),
        "{:?}",
        references.diagnostics
    );
    assert_eq!(references.lines.len(), 1);
    let segment = references.lines[0];
    assert!((segment.start.distance(segment.end) - 4.).abs() < 1e-8);

    let room = crate::room_tools::create_at_in_phase(
        &mut app.editor,
        level,
        seed,
        signature,
        Some(target),
    )
    .unwrap();
    let rcp = app
        .editor
        .create_reflected_ceiling_plan("Separator ceiling", level)
        .unwrap();
    app.focus_plan(Some(rcp));
    settle(&mut app);
    app.select(Some(room));
    app.begin_ceiling_from_selected_room(rcp);
    let ceiling = app.plans.ceiling_draft.as_ref().unwrap().id;
    app.apply_ceiling();
    assert!(!app.status_error, "{}", app.status);
    assert!((app.editor.scene[&ceiling].signed_volume() - 12. * 0.12).abs() < 1e-8);

    let mut schedule =
        os_model::ScheduleParams::new("Room areas", os_model::ScheduleCategory::RoomFinish);
    schedule.phase = os_model::SchedulePhase::PhaseAware {
        target: Some(target),
        filter: PhaseFilter::ShowComplete,
    };
    let schedule = os_model::Schedule::new("core.schedule", schedule);
    let schedule_id = schedule.id();
    app.editor
        .command("Schedule room", Command::AddSchedule(schedule))
        .unwrap();
    let footer = |app: &DesktopApp| {
        crate::opening_schedule::paper_table_for_editor(&app.editor, schedule_id)
            .unwrap()
            .footer
    };
    assert!(footer(&app).iter().any(|line| line.contains("12.00")));

    app.editor
        .command(
            "Hide the room-bounding attachment in this reflected plan",
            Command::SetPlanHiddenProjectLinks {
                view: rcp,
                hidden: [link_id].into_iter().collect(),
            },
        )
        .unwrap();
    settle(&mut app);
    let context = app.editor.native_plan_context(rcp).unwrap();
    assert!(app.project_link_drawing(context).unwrap().is_none());
    assert!(
        app.plans
            .drawing
            .as_ref()
            .unwrap()
            .ceilings(context)
            .unwrap()
            .iter()
            .any(|outline| outline.entity == ceiling)
    );
    assert!(app.editor.scene.contains_key(&ceiling));
    assert!(footer(&app).iter().any(|line| line.contains("12.00")));

    let original = app.editor.document.model().rooms[&room].clone();
    let mut params = app.editor.document.model().project_links[&link_id]
        .parameters
        .clone();
    params.phase_map.insert(target, renovation);
    app.editor
        .command(
            "Map after separator demolition",
            Command::UpdateProjectLink {
                id: link_id,
                parameters: params,
            },
        )
        .unwrap();
    settle(&mut app);
    assert_eq!(app.editor.document.model().rooms[&room], original);
    assert!(!app.editor.scene.contains_key(&ceiling));
    assert!(
        footer(&app)
            .iter()
            .any(|line| line.contains("without a resolved area"))
    );
    let context = app.editor.native_plan_context(view).unwrap();
    assert!(
        app.project_link_drawing(context)
            .unwrap()
            .is_none_or(|layer| layer.lines.is_empty())
    );

    app.editor.undo().unwrap();
    settle(&mut app);
    assert!(app.editor.scene.contains_key(&ceiling));
    assert!(footer(&app).iter().any(|line| line.contains("12.00")));
    assert_eq!(std::fs::read(&source_path).unwrap(), source_bytes);
}

#[test]
fn nested_room_boundaries_follow_attachment_level_and_phase_chains() {
    let dir = tempfile::tempdir().unwrap();
    let leaf_path = dir.path().join("leaf.osb");
    let middle_path = dir.path().join("middle.osb");
    let host_path = dir.path().join("host.osb");
    let archive = |path: &Path| os_model::sha256(&std::fs::read(path).unwrap());
    let mut leaf = Editor::new().unwrap();
    let leaf_level = *leaf.document.model().levels.keys().next().unwrap();
    let leaf_before = leaf.document.model().existing_phase().unwrap();
    let leaf_after = leaf.document.model().latest_phase().unwrap();
    let corners = [
        Point2::new(0., 0.),
        Point2::new(4., 0.),
        Point2::new(4., 3.),
        Point2::new(0., 3.),
    ];
    let mut commands = Vec::new();
    for (i, edge) in corners.windows(2).enumerate() {
        let wall = os_model::Wall::new(
            os_walls::WALL_TYPE,
            os_model::WallParams {
                name: format!("Leaf wall {i}"),
                level: leaf_level,
                path: os_model::WallPath::Straight {
                    start: edge[0],
                    end: edge[1],
                },
                thickness: 0.2,
                height: 3.,
                material: None,
            },
        );
        let element = wall.id();
        commands.extend([
            Command::AddWall(wall),
            Command::SetElementLifecycle {
                element,
                lifecycle: os_model::ElementLifecycle {
                    created_in: leaf_before,
                    demolished_in: None,
                },
            },
        ]);
    }
    let separator = os_model::RoomSeparationLine::new(
        "core.room_separation_line",
        os_model::RoomSeparationLineParams {
            level: leaf_level,
            start: corners[3],
            end: corners[0],
        },
    );
    let separator_id = separator.id();
    commands.extend([
        Command::AddRoomSeparationLine(separator),
        Command::SetElementLifecycle {
            element: separator_id,
            lifecycle: os_model::ElementLifecycle {
                created_in: leaf_before,
                demolished_in: Some(leaf_after),
            },
        },
    ]);
    let mut elevation = leaf.document.model().levels[&leaf_level].parameters.clone();
    elevation.elevation = 5.;
    commands.push(Command::UpdateLevel {
        id: leaf_level,
        parameters: elevation,
    });
    let partition = os_model::Wall::new(
        os_walls::WALL_TYPE,
        os_model::WallParams {
            name: "Leaf non-room-bounding partition".into(),
            level: leaf_level,
            path: os_model::WallPath::Straight {
                start: Point2::new(2., 0.),
                end: Point2::new(2., 3.),
            },
            thickness: 0.1,
            height: 3.,
            material: None,
        },
    );
    let id = partition.id();
    commands.extend([
        Command::AddWall(partition),
        Command::SetWallRoomBounding { id, enabled: false },
        Command::SetElementLifecycle {
            element: id,
            lifecycle: os_model::ElementLifecycle {
                created_in: leaf_before,
                demolished_in: None,
            },
        },
    ]);
    leaf.commands("Nested enclosure", commands).unwrap();
    leaf.save(&leaf_path).unwrap();

    let mut middle = Editor::new().unwrap();
    let middle_level = *middle.document.model().levels.keys().next().unwrap();
    let middle_before = middle.document.model().existing_phase().unwrap();
    let middle_after = middle.document.model().latest_phase().unwrap();
    let child = ProjectLink::new(
        "core.project_link",
        ProjectLinkParams {
            relative_path: "leaf.osb".into(),
            source_project: leaf.document.model().project.id(),
            source_sha256: archive(&leaf_path),
            phase_map: BTreeMap::from([(middle_before, leaf_before), (middle_after, leaf_after)]),
            translation: [2., 0., 0.],
            yaw: -std::f64::consts::FRAC_PI_2,
            room_bounding: true,
            room_level_map: BTreeMap::from([(middle_level, Some(leaf_level))]),
        },
    );
    let child_id = child.id();
    let mut overlay_params = child.parameters.clone();
    overlay_params.relative_path = "unavailable-overlay.osb".into();
    let overlay = ProjectLink::new("core.project_link", overlay_params);
    middle
        .commands(
            "Attach leaf room boundaries",
            vec![
                Command::AddProjectLink(child.clone()),
                Command::SetProjectLinkAttachment {
                    id: child_id,
                    attachment: true,
                },
                Command::AddProjectLink(overlay),
            ],
        )
        .unwrap();
    middle.save(&middle_path).unwrap();

    let (mut app, floor) = sheet_tests::app_with_plan();
    let host_level = app.active_level;
    let phase = app.editor.document.model().latest_phase().unwrap();
    set_phase(&mut app.editor, floor, phase, PhaseFilter::ShowComplete);
    app.opened_path = Some(host_path.clone());
    let mut roots = Vec::new();
    for x in [10., 25.] {
        let link = ProjectLink::new(
            "core.project_link",
            ProjectLinkParams {
                relative_path: "middle.osb".into(),
                source_project: middle.document.model().project.id(),
                source_sha256: archive(&middle_path),
                phase_map: BTreeMap::from([(phase, middle_before)]),
                translation: [x, 1., 0.],
                yaw: std::f64::consts::FRAC_PI_2,
                room_bounding: true,
                room_level_map: BTreeMap::from([(host_level, Some(middle_level))]),
            },
        );
        roots.push(link.id());
        app.editor
            .command("Link parent", Command::AddProjectLink(link))
            .unwrap();
    }
    settle(&mut app);
    let mut rooms = Vec::new();
    for (root, x) in roots.iter().zip([12., 27.]) {
        let seed = Point2::new(x, 4.);
        let context = app.editor.native_plan_context(floor).unwrap();
        let face = app
            .plans
            .drawing
            .as_ref()
            .unwrap()
            .room_face_at(context, seed)
            .unwrap()
            .unwrap();
        assert!((face.area_m2 - 12.).abs() < 1e-8);
        assert!(face.boundary_signature.iter().all(|(source, _)| matches!(
            source,
            RoomBoundarySource::NestedLinked { link_path, source_project, .. }
                if *link_path == [Some(*root), Some(child_id), None, None]
                   && *source_project == leaf.document.model().project.id()
        )));
        let room = crate::room_tools::create_at_in_phase(
            &mut app.editor,
            host_level,
            seed,
            face.boundary_signature.clone(),
            Some(phase),
        )
        .unwrap();
        rooms.push(room);
        settle(&mut app);
    }
    let context = app.editor.native_plan_context(floor).unwrap();
    let references = app.project_link_drawing(context).unwrap().unwrap();
    assert!(
        references.diagnostics.is_empty(),
        "{:?}",
        references.diagnostics
    );
    assert_eq!(
        references.lines.iter().filter(|l| l.room_separator).count(),
        2
    );

    for (map, bound, point) in [
        (
            BTreeMap::from([(phase, middle_after)]),
            true,
            Point2::new(12., 4.),
        ),
        (
            BTreeMap::from([(phase, middle_before)]),
            false,
            Point2::new(12., 4.),
        ),
    ] {
        let id = roots[0];
        let mut params = app.editor.document.model().project_links[&id]
            .parameters
            .clone();
        params.phase_map = map;
        params.room_bounding = bound;
        app.editor
            .command(
                "Change source eligibility",
                Command::UpdateProjectLink {
                    id,
                    parameters: params,
                },
            )
            .unwrap();
        settle(&mut app);
        let context = app.editor.native_plan_context(floor).unwrap();
        let drawing = app.plans.drawing.as_ref().unwrap();
        assert!(drawing.room_face_at(context, point).unwrap().is_none());
        assert!(
            drawing
                .room_face_at(context, Point2::new(27., 4.))
                .unwrap()
                .is_some()
        );
        app.editor.undo().unwrap();
        settle(&mut app);
    }
    app.editor.save(&host_path).unwrap();
    app.editor.open(&host_path).unwrap();
    app.plans.poll(&app.editor);
    app.focus_plan(Some(floor));
    settle(&mut app);
    let context = app.editor.native_plan_context(floor).unwrap();
    let reopened = app.plans.drawing.as_ref().unwrap().rooms(context).unwrap();
    assert!(rooms.iter().all(|id| reopened.iter().any(|room| {
        room.entity == *id
            && (room.area_m2 - 12.).abs() < 1e-8
            && room
                .perimeter_m
                .is_some_and(|value| (value - 14.).abs() < 1e-8)
            && room.diagnostic.is_none()
    })));
    check_nested_room_ceiling_as_link(dir.path(), &mut app, &host_path, rooms[0], roots[0], phase);
    let original_leaf = std::fs::read(&leaf_path).unwrap();
    std::fs::remove_file(&leaf_path).unwrap();
    app.editor.open(&host_path).unwrap();
    app.plans.poll(&app.editor);
    app.focus_plan(Some(floor));
    settle(&mut app);
    let issue = app
        .editor
        .room_boundary_inputs(host_level, Some(phase))
        .unwrap()
        .diagnostic
        .expect("a required nested archive is unavailable");
    assert!(
        issue.contains("middle.osb") && issue.contains("leaf.osb"),
        "{issue}"
    );
    let context = app.editor.native_plan_context(floor).unwrap();
    assert!(
        app.plans
            .drawing
            .as_ref()
            .unwrap()
            .room_face_at(context, Point2::new(12., 4.))
            .unwrap()
            .is_none()
    );
    std::fs::write(&leaf_path, original_leaf).unwrap();
}

fn check_nested_room_ceiling_as_link(
    directory: &Path,
    author: &mut DesktopApp,
    rcp_host_path: &Path,
    source_room: Id,
    attached_source: Id,
    phase: Id,
) {
    let room_level = author.active_level;
    let rectangle = |x0, y0, x1, y1| {
        vec![
            Point2::new(x0, y0),
            Point2::new(x1, y0),
            Point2::new(x1, y1),
            Point2::new(x0, y1),
        ]
    };
    let ceiling = os_model::Ceiling::new(
        "core.ceiling",
        os_model::CeilingParams {
            name: "Ceiling published from nested room".into(),
            level: room_level,
            material: None,
            boundary_room: Some(source_room),
            boundary: rectangle(10., 3., 14., 6.),
            holes: vec![rectangle(11., 4., 12., 5.)],
            thickness: 0.12,
            elevation_offset: 2.55,
        },
    );
    let ceiling_id = ceiling.id();
    author
        .editor
        .commands(
            "Publish source ceiling with its attachment",
            vec![
                Command::SetProjectLinkAttachment {
                    id: attached_source,
                    attachment: true,
                },
                Command::AddCeiling(ceiling),
            ],
        )
        .unwrap();
    author.editor.save(rcp_host_path).unwrap();
    let source_bytes = std::fs::read(rcp_host_path).unwrap();

    let (mut outer, _) = sheet_tests::app_with_plan();
    let outer_level = outer.active_level;
    let target = outer.editor.document.model().latest_phase().unwrap();
    let rcp = outer
        .editor
        .create_reflected_ceiling_plan("Published source RCP", outer_level)
        .unwrap();
    let mut params = outer.editor.document.model().views[&rcp].parameters.clone();
    let plan = params.plan.as_mut().unwrap();
    plan.target_phase = Some(target);
    plan.phase_filter = PhaseFilter::ShowComplete;
    plan.visibility.walls = false;
    let reference = ProjectLink::new(
        "core.project_link",
        ProjectLinkParams {
            relative_path: rcp_host_path.file_name().unwrap().to_str().unwrap().into(),
            source_project: author.editor.document.model().project.id(),
            source_sha256: os_model::sha256(&source_bytes),
            phase_map: BTreeMap::from([(target, phase)]),
            translation: [5., 10., 0.2],
            yaw: 0.,
            room_bounding: false,
            room_level_map: Default::default(),
        },
    );
    let reference_id = reference.id();
    outer
        .editor
        .commands(
            "Reference published ceiling",
            vec![
                Command::UpdateView {
                    id: rcp,
                    parameters: params,
                },
                Command::AddProjectLink(reference),
            ],
        )
        .unwrap();
    let outer_path = directory.join("outer.osb");
    outer.opened_path = Some(outer_path.clone());
    outer.focus_plan(Some(rcp));
    settle(&mut outer);
    let context = outer.editor.native_plan_context(rcp).unwrap();
    let references = outer.project_link_drawing(context).unwrap().unwrap();
    assert!(
        references.diagnostics.is_empty(),
        "{:?}",
        references.diagnostics
    );
    assert_eq!(references.lines.len(), 8);
    assert!(
        references
            .lines
            .iter()
            .any(|line| line.start.distance(Point2::new(16., 14.)) < 1e-8)
    );
    let mut sheet = SheetParams::new("L-C", "Ceiling from linked room");
    sheet.viewports.push(SheetViewport {
        id: Id::new(),
        view: rcp,
        model_center_m: Point2::new(17., 14.5),
        paper_center_mm: Point2::new(110., 100.),
        width_mm: 180.,
        height_mm: 120.,
        scale_denominator: 100.,
        detail_number: "1".into(),
        title_override: None,
    });
    assert!(
        outer
            .sheet_page_for(&sheet)
            .unwrap()
            .to_pdf()
            .unwrap()
            .starts_with(b"%PDF")
    );

    let check_mesh = |app: &mut DesktopApp| {
        app.refresh_project_link_layer();
        let layer = app.links.layer.as_ref().unwrap();
        let token = layer
            .picks
            .iter()
            .find_map(|(&token, &owner)| (owner == (reference_id, ceiling_id)).then_some(token))
            .unwrap_or_else(|| panic!("published ceiling unavailable: {:?}", layer.diagnostics));
        let mesh = &layer.scene[&token];
        assert!((mesh.signed_volume() - 11. * 0.12).abs() < 1e-8);
        let lowest_z = mesh
            .vertices
            .iter()
            .map(|point| point.z)
            .fold(f64::INFINITY, f64::min);
        assert!((lowest_z - 2.75).abs() < 1e-8);
    };
    outer.plans.split = true;
    check_mesh(&mut outer);
    outer.focus_plan(None);
    check_mesh(&mut outer);

    let mut settings =
        os_model::SectionViewSettings::new(Point2::new(14., 14.5), Point2::new(20., 14.5), 0., 4.);
    settings.phase = os_model::SectionPhase::Pinned { phase: target };
    for mode in [
        os_model::SectionDisplayMode::CutOnly,
        os_model::SectionDisplayMode::CutAndProjection,
    ] {
        settings.mode = mode;
        let view = outer
            .editor
            .create_section_view("Published ceiling section", outer_level, settings)
            .unwrap();
        outer.focus_plan(Some(view));
        settle(&mut outer);
        let context = outer.editor.native_section_context(view).unwrap();
        let cut = outer
            .plans
            .drawing
            .as_ref()
            .unwrap()
            .section_reference_lines(context)
            .unwrap();
        assert!(
            cut.iter().any(|line| {
                (line.start.y - 2.75).abs() < 1e-8 && (line.end.y - 2.75).abs() < 1e-8
            }),
            "missing ceiling cut for {mode:?}: {cut:?}"
        );
        sheet.viewports[0].view = view;
        sheet.viewports[0].model_center_m = Point2::new(3., 2.);
        assert!(
            outer
                .sheet_page_for(&sheet)
                .unwrap()
                .to_pdf()
                .unwrap()
                .starts_with(b"%PDF")
        );
    }
    outer.editor.save(&outer_path).unwrap();
    let leaf_path = directory.join("leaf.osb");
    let leaf_backup = directory.join("leaf-unavailable.osb");
    std::fs::rename(&leaf_path, &leaf_backup).unwrap();
    outer.editor.open(&outer_path).unwrap();
    outer.plans.poll(&outer.editor);
    outer.focus_plan(Some(rcp));
    settle(&mut outer);
    let context = outer.editor.native_plan_context(rcp).unwrap();
    let unresolved = outer.project_link_drawing(context).unwrap().unwrap();
    assert!(unresolved.lines.is_empty());
    assert!(
        unresolved
            .diagnostics
            .iter()
            .any(|issue| issue.contains("leaf.osb"))
    );
    sheet.viewports[0].view = rcp;
    assert!(outer.sheet_page_for(&sheet).is_err());
    outer.focus_plan(None);
    outer.refresh_project_link_layer();
    let layer = outer.links.layer.as_ref().unwrap();
    assert!(
        !layer
            .picks
            .values()
            .any(|owner| *owner == (reference_id, ceiling_id))
    );
    std::fs::rename(&leaf_backup, &leaf_path).unwrap();
    assert_eq!(std::fs::read(rcp_host_path).unwrap(), source_bytes);
}
