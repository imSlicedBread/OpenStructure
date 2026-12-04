use super::*;
use os_model::{
    Ceiling, CeilingParams, Floor, FloorParams, Room, RoomParams, Stair, StairParams, StairRailing,
    StairRailingParams, StairRailingSide, StairRailingType, StairRailingTypeParams, Wall,
    WallParams,
};

#[test]
fn native_categories_filter_sources_and_require_physical_stair_host() {
    let (mut editor, view, walls, phases, _) = fixture();
    let mut model = editor.document.model().clone();
    let level = model.walls[&walls[0]].parameters.level;
    let boundary = vec![
        Point2::new(20., 0.),
        Point2::new(22., 0.),
        Point2::new(22., 2.),
        Point2::new(20., 2.),
    ];
    let floors: [Id; 6] = std::array::from_fn(|i| {
        let floor = Floor::new(
            "core.floor",
            FloorParams {
                name: format!("Floor {i}"),
                level,
                material: None,
                boundary: boundary.clone(),
                holes: vec![],
                thickness: 0.2,
                top_offset: 0.,
            },
        );
        let id = floor.id();
        model.floors.insert(id, floor);
        let (created_in, demolished_in) = match i {
            0 => (phases[0], None),
            1 => (phases[1], None),
            2 => (phases[0], Some(phases[1])),
            3 => (phases[1], Some(phases[1])),
            4 => (phases[2], None),
            _ => (phases[0], Some(phases[0])),
        };
        model.element_lifecycles.insert(
            id,
            ElementLifecycle {
                created_in,
                demolished_in,
            },
        );
        id
    });
    let mut upper = model.levels[&level].clone();
    upper.header.id = Id::new();
    upper.parameters.name = "Upper".into();
    upper.parameters.elevation = 3.;
    let upper_id = upper.id();
    model.levels.insert(upper_id, upper);
    let stair = Stair::new(
        "core.stair",
        StairParams {
            name: "Host".into(),
            lower_level: level,
            upper_level: upper_id,
            start: Point2::new(30., 0.),
            end: Point2::new(34., 0.),
            width: 1.,
            riser_count: 12,
            structural_thickness: 0.2,
            material: None,
        },
    );
    let stair_id = stair.id();
    model.stairs.insert(stair_id, stair);
    model.element_lifecycles.insert(
        stair_id,
        ElementLifecycle {
            created_in: phases[0],
            demolished_in: Some(phases[1]),
        },
    );
    let ty = StairRailingType::new(
        "core.railing_type",
        StairRailingTypeParams {
            name: "Rail".into(),
            top_rail_height: 1.,
            top_rail_width: 0.05,
            top_rail_depth: 0.05,
            post_width: 0.05,
            post_depth: 0.05,
            max_post_spacing: 1.,
            material: None,
        },
    );
    let railing = StairRailing::new(
        "core.railing",
        StairRailingParams {
            name: "Existing rail".into(),
            stair: stair_id,
            railing_type: ty.id(),
            side: StairRailingSide::Left,
        },
    );
    let rail_id = railing.id();
    model.railing_types.insert(ty.id(), ty);
    model.railings.insert(rail_id, railing);
    let ceiling = Ceiling::new(
        "core.ceiling",
        CeilingParams {
            name: "Explicit".into(),
            level,
            material: None,
            boundary_room: None,
            boundary,
            holes: vec![],
            thickness: 0.1,
            elevation_offset: 2.5,
        },
    );
    let ceiling_id = ceiling.id();
    model.ceilings.insert(ceiling_id, ceiling);
    editor.document = Document::from_model(model).unwrap();
    editor.pending_geometry.extend(floors);
    editor
        .pending_geometry
        .extend([stair_id, rail_id, ceiling_id]);
    editor.regenerate().unwrap();
    let committed = editor.scene.clone();
    let (before, diagnostics, _) = derive(&editor, phases[0]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert!(before.contains_key(&stair_id) && before.contains_key(&rail_id));
    let (target, diagnostics, reused) = derive(&editor, phases[1]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    for (i, id) in floors.iter().enumerate() {
        assert_eq!(target.contains_key(id), matches!(i, 0 | 1 | 3));
        if target.contains_key(id) {
            assert_eq!(target[id], committed[id]);
            assert!(reused.contains(id));
        }
    }
    assert!(!target.contains_key(&stair_id) && !target.contains_key(&rail_id));
    assert_eq!(target[&ceiling_id], committed[&ceiling_id]);
    assert!(reused.contains(&ceiling_id));
    assert_eq!(editor.scene, committed);
    let mut app = DesktopApp::new().unwrap();
    app.editor = editor;
    app.plans.active = Some(view);
    app.plans.split = true;
    app.refresh_split_phase_scene();
    let old = app.split_phase_scene.as_ref().unwrap().identity;
    app.editor.scene.get_mut(&floors[0]).unwrap().vertices[0].x += 0.01;
    app.refresh_split_phase_scene();
    assert_ne!(app.split_phase_scene.as_ref().unwrap().identity, old);
    assert_eq!(
        app.split_phase_scene.as_ref().unwrap().scene[&floors[0]],
        app.editor.scene[&floors[0]]
    );
    app.editor.scene.remove(&floors[0]);
    app.refresh_split_phase_scene();
    let cache = app.split_phase_scene.as_ref().unwrap();
    assert!(!cache.scene.contains_key(&floors[0]));
    assert!(
        cache
            .diagnostics
            .iter()
            .any(|d| d == &format!("Floor {}: native geometry unavailable", floors[0]))
    );
}

fn linked_fixture() -> (Editor, Id, Id, Id, Id) {
    let mut editor = Editor::new().unwrap();
    let mut model = editor.document.model().clone();
    let level = *model.levels.keys().next().unwrap();
    let existing = model.existing_phase().unwrap();
    let renovation = model.latest_phase().unwrap();
    let mut add_wall = |start, end| {
        let wall = Wall::new(
            os_walls::WALL_TYPE,
            WallParams {
                name: "Boundary".into(),
                level,
                path: os_model::WallPath::Straight { start, end },
                thickness: 0.2,
                height: 3.,
                material: None,
            },
        );
        let id = wall.id();
        model.walls.insert(id, wall);
        id
    };
    for (a, b) in [
        ((0., 0.), (8., 0.)),
        ((8., 0.), (8., 6.)),
        ((8., 6.), (0., 6.)),
        ((0., 6.), (0., 0.)),
    ] {
        add_wall(Point2::new(a.0, a.1), Point2::new(b.0, b.1));
    }
    let old = add_wall(Point2::new(4., 0.), Point2::new(4., 6.));
    let replacement = add_wall(Point2::new(6., 0.), Point2::new(6., 6.));
    model.element_lifecycles.insert(
        old,
        ElementLifecycle {
            created_in: existing,
            demolished_in: Some(renovation),
        },
    );
    model.element_lifecycles.insert(
        replacement,
        ElementLifecycle {
            created_in: renovation,
            demolished_in: None,
        },
    );
    let faces = os_geometry::rooms::derive_faces(
        &model
            .room_boundary_segments_at_phase(level, renovation)
            .unwrap(),
    )
    .unwrap();
    let seed = Point2::new(1., 1.);
    let face = faces.assign_seed(seed).unwrap();
    let room = Room::new(
        "core.room",
        RoomParams {
            number: "101".into(),
            name: "Office".into(),
            level,
            seed,
            boundary_signature: face.key.host_signature(),
            floor_finish: None,
            wall_finish: None,
            ceiling_finish: None,
            floor_material: None,
            wall_material: None,
            ceiling_material: None,
        },
    );
    let room_id = room.id();
    model.rooms.insert(room_id, room);
    let ceiling = Ceiling::new(
        "core.ceiling",
        CeilingParams {
            name: "Linked".into(),
            level,
            material: None,
            boundary_room: Some(room_id),
            boundary: face.boundary.clone(),
            holes: vec![],
            thickness: 0.12,
            elevation_offset: 2.55,
        },
    );
    let id = ceiling.id();
    model.ceilings.insert(id, ceiling);
    editor.document = Document::from_model(model).unwrap();
    editor
        .pending_geometry
        .extend(editor.document.model().walls.keys().copied());
    editor.pending_geometry.insert(id);
    editor.regenerate().unwrap();
    assert!(
        !editor.scene.contains_key(&id),
        "global association intentionally unresolved"
    );
    (editor, id, existing, renovation, old)
}

fn pin_perspective(app: &mut DesktopApp, phase: Id) {
    let id = app.standalone_view_id().unwrap();
    let mut parameters = app.editor.document.model().views[&id].parameters.clone();
    parameters.perspective.as_mut().unwrap().phase = os_model::SectionPhase::Pinned { phase };
    app.editor
        .document
        .execute(
            "Pin fixture view",
            vec![os_document::Command::UpdateView { id, parameters }],
        )
        .unwrap();
}

#[test]
fn linked_ceiling_resolves_at_phase_and_tracks_same_revision_pending_changes() {
    let (editor, ceiling, existing, renovation, old) = linked_fixture();
    let mut app = DesktopApp::new().unwrap();
    app.editor = editor;
    pin_perspective(&mut app, renovation);
    app.refresh_split_phase_scene();
    let cache = app.split_phase_scene.as_ref().unwrap();
    assert!(cache.diagnostics.is_empty(), "{:?}", cache.diagnostics);
    assert!((cache.scene[&ceiling].signed_volume() - 36. * 0.12).abs() < 1e-8);
    let identity = cache.identity;
    let revision = app.editor.document.revision();
    app.editor.pending_geometry.insert(ceiling);
    app.refresh_split_phase_scene();
    let cache = app.split_phase_scene.as_ref().unwrap();
    assert_ne!(cache.identity, identity);
    assert!(!cache.scene.contains_key(&ceiling));
    assert!(
        cache
            .diagnostics
            .iter()
            .any(|d| d.contains("native geometry unavailable"))
    );
    let identity = cache.identity;
    app.editor.pending_geometry.remove(&ceiling);
    app.refresh_split_phase_scene();
    assert_ne!(app.split_phase_scene.as_ref().unwrap().identity, identity);
    assert!(
        app.split_phase_scene
            .as_ref()
            .unwrap()
            .scene
            .contains_key(&ceiling)
    );
    assert_eq!(app.editor.document.revision(), revision);
    pin_perspective(&mut app, existing);
    app.refresh_split_phase_scene();
    let cache = app.split_phase_scene.as_ref().unwrap();
    assert!(!cache.scene.contains_key(&ceiling));
    assert!(
        cache
            .diagnostics
            .iter()
            .any(|d| d.contains("linked room boundary is unresolved"))
    );
    app.editor
        .command("Remove old partition", Command::RemoveWall(old))
        .unwrap();
    app.editor.pending_geometry.insert(ceiling);
    app.editor.regenerate().unwrap();
    assert!(app.editor.scene.contains_key(&ceiling));
    app.editor.scene.remove(&ceiling);
    pin_perspective(&mut app, renovation);
    app.refresh_split_phase_scene();
    let cache = app.split_phase_scene.as_ref().unwrap();
    assert!(!cache.scene.contains_key(&ceiling));
    assert!(
        cache
            .diagnostics
            .iter()
            .any(|d| d.contains("native geometry unavailable"))
    );
}

#[test]
fn standalone_target_never_overrides_active_plan_or_sheet() {
    let (editor, view, _, phases, _) = fixture();
    let mut app = DesktopApp::new().unwrap();
    app.editor = editor;
    pin_perspective(&mut app, phases[0]);
    app.refresh_split_phase_scene();
    assert_eq!(
        app.split_phase_scene.as_ref().unwrap().key.target,
        phases[0]
    );
    app.plans.active = Some(view);
    app.plans.split = true;
    app.refresh_split_phase_scene();
    assert_eq!(
        app.split_phase_scene.as_ref().unwrap().key.target,
        phases[1]
    );
    app.plans.active_sheet = Some(Id::new());
    app.refresh_split_phase_scene();
    assert!(app.split_phase_scene.is_none());
}
