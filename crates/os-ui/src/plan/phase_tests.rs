//! Phase snapshot acceptance, shared with real desktop input tests.
use super::*;
use os_document::{Command, Document};
use os_model::*;

pub(crate) fn fixture() -> (Editor, Id, [Id; 6], [Id; 3]) {
    let mut editor = Editor::new().unwrap();
    let mut model = editor.document.model().clone();
    let level = *model.levels.keys().next().unwrap();
    let future = new_phase("Future work", 2);
    let phases = [
        model.existing_phase().unwrap(),
        model.latest_phase().unwrap(),
        future.id(),
    ];
    model.phases.insert(future.id(), future);
    let lifetimes = [
        (0, None),
        (1, None),
        (0, Some(1)),
        (1, Some(1)),
        (2, None),
        (0, Some(0)),
    ];
    let walls = std::array::from_fn(|i| {
        let wall = Wall::new(
            os_walls::WALL_TYPE,
            WallParams {
                name: format!("Phase wall {i}"),
                level,
                path: os_model::WallPath::Straight {
                    start: Point2::new(0., i as f64 * 2.),
                    end: Point2::new(6., i as f64 * 2.),
                },
                thickness: 0.2,
                height: 3.,
                material: None,
            },
        );
        let id = wall.id();
        model.walls.insert(id, wall);
        model.element_lifecycles.insert(
            id,
            ElementLifecycle {
                created_in: phases[lifetimes[i].0],
                demolished_in: lifetimes[i].1.map(|i| phases[i]),
            },
        );
        id
    });
    editor.document = Document::from_model(model).unwrap();
    let view = editor.create_floor_plan("Phase plan", level).unwrap();
    set_phase(&mut editor, view, phases[1], PhaseFilter::ShowAll);
    (editor, view, walls, phases)
}

pub(crate) fn set_phase(editor: &mut Editor, view: Id, phase: Id, filter: PhaseFilter) {
    let mut p = editor.document.model().views[&view].parameters.clone();
    let plan = p.plan.as_mut().unwrap();
    plan.target_phase = Some(phase);
    plan.phase_filter = filter;
    editor
        .command(
            "Plan phase",
            Command::UpdateView {
                id: view,
                parameters: p,
            },
        )
        .unwrap();
}

#[test]
fn phase_status_filter_matrix_excludes_geometry_and_picks_and_keeps_views_independent() {
    let (mut editor, view, walls, phases) = fixture();
    let level = editor.document.model().views[&view]
        .parameters
        .level
        .unwrap();
    let other = editor.create_floor_plan("Existing survey", level).unwrap();
    set_phase(&mut editor, other, phases[0], PhaseFilter::ShowAll);
    let other_settings = editor.document.model().views[&other].parameters.clone();
    let expected = [
        &[0, 1, 2, 3][..],
        &[0],
        &[1],
        &[2],
        &[3],
        &[0, 1],
        &[0, 2],
        &[1, 2],
    ];
    for (filter, indices) in [
        PhaseFilter::ShowAll,
        PhaseFilter::ShowExisting,
        PhaseFilter::ShowNew,
        PhaseFilter::ShowDemolished,
        PhaseFilter::ShowTemporary,
        PhaseFilter::ShowComplete,
        PhaseFilter::ShowExistingAndDemolished,
        PhaseFilter::ShowNewAndDemolished,
    ]
    .into_iter()
    .zip(expected)
    {
        let old = editor.plan_snapshot(view).unwrap();
        set_phase(&mut editor, view, phases[1], filter);
        let context = editor.native_plan_context(view).unwrap();
        let drawing = editor.native_drawing(view).unwrap();
        if old.context != context {
            assert!(old.derive().unwrap().items(context).is_err());
        }
        for (i, id) in walls.iter().enumerate() {
            let visible = indices.contains(&i);
            assert_eq!(
                drawing
                    .items(context)
                    .unwrap()
                    .iter()
                    .any(|item| item.entity == *id),
                visible,
                "{filter:?} / {i}"
            );
            assert_eq!(
                drawing
                    .pick(context, Point2::new(3., i as f64 * 2.))
                    .unwrap(),
                visible.then_some(*id)
            );
            let camera = os_render::plan::PlanCamera::default();
            let size = [800., 600.];
            let query = os_render::snapping::SnapQuery {
                camera,
                viewport: size,
                pointer: camera
                    .project(Point2::new(0., i as f64 * 2.), size)
                    .unwrap(),
                radius_pixels: 5.,
                endpoints: true,
                midpoints: false,
                intersections: false,
                perpendicular_from: None,
                nearest: false,
                axis_extensions: false,
                exclude_entity: None,
            };
            let hit = drawing
                .snap(context, query)
                .unwrap()
                .candidate(context, query)
                .unwrap();
            assert_eq!(hit.is_some_and(|hit| hit.entity == *id), visible);
        }
        assert_eq!(
            editor.document.model().views[&other].parameters,
            other_settings
        );
        let c = editor.native_plan_context(other).unwrap();
        let d = editor.native_drawing(other).unwrap();
        assert!(
            !d.items(c)
                .unwrap()
                .iter()
                .any(|item| item.entity == walls[1])
        );
    }
}

#[test]
fn show_new_tee_keeps_existing_host_trim_and_draws_the_exposed_branch_end() {
    let (mut editor, view, walls, phases) = fixture();
    let (host, branch) = (walls[0], walls[1]);
    let mut parameters = editor.document.model().walls[&branch].parameters.clone();
    parameters.path = WallPath::Straight {
        start: Point2::new(3., 0.),
        end: Point2::new(3., 3.),
    };
    editor
        .command(
            "Position branch",
            Command::UpdateWall {
                id: branch,
                parameters,
            },
        )
        .unwrap();
    editor
        .join_walls(WallJoinParams::Tee {
            host,
            station: 3.,
            branch: WallAnchor {
                wall: branch,
                endpoint: WallEndpoint::Start,
            },
        })
        .unwrap();
    set_phase(&mut editor, view, phases[1], PhaseFilter::ShowNew);

    for (created_in, demolished_in, cap_y) in [
        (phases[0], None, 0.1), // Existing host has a 0.2 m thickness.
        (phases[2], None, 0.0),
        (phases[0], Some(phases[0]), 0.0),
        (phases[0], Some(phases[1]), 0.0),
        (phases[1], Some(phases[1]), 0.0),
    ] {
        editor
            .command(
                "Host lifecycle",
                Command::SetElementLifecycle {
                    element: host,
                    lifecycle: ElementLifecycle {
                        created_in,
                        demolished_in,
                    },
                },
            )
            .unwrap();
        let context = editor.native_plan_context(view).unwrap();
        let drawing = editor.native_drawing(view).unwrap();
        let items = drawing.items(context).unwrap();
        assert!(items.iter().all(|item| item.entity != host));
        let cap_width: f64 = items
            .iter()
            .filter(|item| item.entity == branch)
            .flat_map(|item| item.outline())
            .filter(|(a, b)| (a.y - cap_y).abs() < 1e-8 && (b.y - cap_y).abs() < 1e-8)
            .map(|(a, b)| a.distance(b))
            .sum();
        assert!(
            (cap_width - 0.2).abs() < 1e-8,
            "branch cap at y={cap_y}: {cap_width}"
        );
        assert_eq!(drawing.pick(context, Point2::new(1., 0.)).unwrap(), None);
        assert_eq!(
            drawing.pick(context, Point2::new(3., 0.05)).unwrap(),
            (cap_y == 0.).then_some(branch)
        );
        assert!(
            !drawing
                .provider_lines(context)
                .unwrap()
                .iter()
                .any(|line| line.entity == host)
        );
        let camera = os_render::plan::PlanCamera::default();
        let viewport = [800., 600.];
        let query = os_render::snapping::SnapQuery {
            camera,
            viewport,
            pointer: camera.project(Point2::new(0., 0.), viewport).unwrap(),
            radius_pixels: 5.,
            endpoints: true,
            midpoints: false,
            intersections: false,
            perpendicular_from: None,
            nearest: false,
            axis_extensions: false,
            exclude_entity: None,
        };
        assert!(
            drawing
                .snap(context, query)
                .unwrap()
                .candidate(context, query)
                .unwrap()
                .is_none()
        );
    }
}

#[test]
fn phase_opening_cutout_tags_dimensions_host_and_provider_precedence() {
    for kind in [OpeningKind::Door, OpeningKind::Window] {
        let (mut editor, view, walls, phases) = fixture();
        let opening = Opening::new(
            "core.opening",
            OpeningParams {
                open_state: Default::default(),
                name: "Future door".into(),
                host: walls[0],
                offset: 1.,
                definition: OpeningDefinition::Legacy {
                    kind,
                    width: 1.,
                    height: 2.1,
                    sill: 0.,
                },
                width_override: None,
                height_override: None,
                sill_override: None,
                pane_position_override: None,
                lite_side_override: None,
                hinge: Default::default(),
                swing: Default::default(),
            },
        );
        let id = opening.id();
        let tag = OpeningTag::new(
            "core.opening_tag",
            OpeningTagParams {
                view,
                opening: id,
                position: Point2::new(1.5, -1.),
                label_preset: Default::default(),
            },
        );
        let dimension = Dimension::new(
            "core.dimension",
            DimensionParams {
                view,
                first: DimensionReference::OpeningJamb {
                    opening: id,
                    jamb: DimensionJamb::Start,
                },
                second: DimensionReference::OpeningJamb {
                    opening: id,
                    jamb: DimensionJamb::End,
                },
                additional: vec![],
                layout: DimensionLayout::Aligned,
                baseline_spacing_m: 0.25,
                offset_m: 0.4,
                orphan_hint: Point2::new(1.5, -0.4),
            },
        );
        editor
            .document
            .execute(
                "Door and annotations",
                vec![
                    Command::AddOpening(opening),
                    Command::SetElementLifecycle {
                        element: id,
                        lifecycle: ElementLifecycle {
                            created_in: phases[1],
                            demolished_in: Some(phases[1]),
                        },
                    },
                    Command::AddOpeningTag(tag),
                    Command::AddDimension(dimension),
                ],
            )
            .unwrap();
        for (phase, filter, symbol, aperture, host) in [
            (phases[0], PhaseFilter::ShowAll, false, false, true),
            (phases[1], PhaseFilter::ShowAll, true, true, true),
            (phases[1], PhaseFilter::ShowExisting, false, true, true),
            (phases[1], PhaseFilter::ShowTemporary, false, false, false),
            (phases[2], PhaseFilter::ShowAll, false, false, true),
        ] {
            set_phase(&mut editor, view, phase, filter);
            let snapshot = editor.plan_snapshot(view).unwrap();
            let context = snapshot.context;
            let lines = BTreeMap::from([(
                id,
                vec![os_render::plan::PlanLine {
                    entity: id,
                    feature: 0,
                    start: Point2::new(1., 0.),
                    end: Point2::new(2., 0.),
                    role: os_geometry::plan::PlanRole::Projected,
                }],
            )]);
            let drawing = if symbol {
                assert!(
                    snapshot.derive_with_provider_lines(lines).is_err(),
                    "provider cannot replace native opening graphics"
                );
                editor.native_drawing(view).unwrap()
            } else {
                snapshot.derive_with_provider_lines(lines).unwrap()
            };
            assert_eq!(
                drawing
                    .provider_lines(context)
                    .unwrap()
                    .iter()
                    .any(|l| l.entity == id),
                symbol
            );
            assert_eq!(
                drawing.opening_tags(context).unwrap().len(),
                usize::from(symbol)
            );
            assert_eq!(
                drawing.dimensions(context).unwrap().len(),
                usize::from(symbol)
            );
            assert_eq!(
                drawing.pick(context, Point2::new(1.5, 0.)).unwrap(),
                (host && !aperture).then_some(walls[0])
            );
            if symbol {
                assert!(
                    drawing.is_native_line(id),
                    "native opening symbol wins over provider lines"
                );
            }
        }
    }
}

#[test]
fn demolished_opening_keeps_dashed_symbol_without_cutting_existing_host() {
    for kind in [OpeningKind::Door, OpeningKind::Window] {
        let (mut editor, view, walls, phases) = fixture();
        let wall = walls[0];
        let opening = Opening::new(
            "core.opening",
            OpeningParams {
                open_state: Default::default(),
                name: "Demolished opening".into(),
                host: wall,
                offset: 1.,
                definition: OpeningDefinition::Legacy {
                    kind,
                    width: 1.,
                    height: 2.1,
                    sill: 0.,
                },
                width_override: None,
                height_override: None,
                sill_override: None,
                pane_position_override: None,
                lite_side_override: None,
                hinge: Default::default(),
                swing: Default::default(),
            },
        );
        let id = opening.id();
        editor
            .document
            .execute(
                "Opening to demolish",
                vec![
                    Command::AddOpening(opening),
                    Command::SetElementLifecycle {
                        element: id,
                        lifecycle: ElementLifecycle {
                            created_in: phases[0],
                            demolished_in: Some(phases[1]),
                        },
                    },
                ],
            )
            .unwrap();

        for (phase, filter, symbol, host, cuts) in [
            (phases[0], PhaseFilter::ShowAll, true, true, true),
            (phases[1], PhaseFilter::ShowAll, true, true, false),
            (phases[1], PhaseFilter::ShowDemolished, true, false, false),
            (phases[1], PhaseFilter::ShowExisting, false, true, false),
            (phases[2], PhaseFilter::ShowAll, false, true, false),
        ] {
            set_phase(&mut editor, view, phase, filter);
            let snapshot = editor.plan_snapshot(view).unwrap();
            assert_eq!(
                snapshot
                    .walls
                    .iter()
                    .find(|entry| entry.entity == wall)
                    .map(|entry| entry.openings.len()),
                host.then_some(usize::from(cuts)),
                "{kind:?} {filter:?}"
            );
            let context = snapshot.context;
            let drawing = snapshot.derive().unwrap();
            let lines = drawing.provider_lines(context).unwrap();
            assert_eq!(lines.iter().any(|line| line.entity == id), symbol);
            if phase == phases[1] && symbol {
                assert!(drawing.is_native_line(id));
                assert!(lines.iter().filter(|line| line.entity == id).all(|line| {
                    let appearance = drawing.appearance(context, id, line.role).unwrap().unwrap();
                    appearance.dashed && appearance.color == [155, 82, 68]
                }));
            }
        }
    }
}

#[test]
fn coincident_replacement_jamb_prefers_physical_window_and_keeps_demolition_reachable() {
    let low = Id("00000000-0000-4000-8000-000000000001".parse().unwrap());
    let high = Id("00000000-0000-4000-8000-000000000002".parse().unwrap());
    for (old, new) in [(low, high), (high, low)] {
        let (mut editor, view, walls, phases) = fixture();
        let host = walls[0];
        let mut commands = Vec::new();
        for (id, width, created_in, demolished_in) in [
            (old, 1.5, phases[0], Some(phases[1])),
            (new, 1.0, phases[1], None),
        ] {
            let mut opening = Opening::new(
                "core.opening",
                OpeningParams {
                    name: format!("Window {id}"),
                    host,
                    offset: 1.0,
                    definition: OpeningDefinition::Legacy {
                        kind: OpeningKind::Window,
                        width,
                        height: 1.4,
                        sill: 0.6,
                    },
                    width_override: None,
                    height_override: None,
                    sill_override: None,
                    pane_position_override: None,
                    lite_side_override: None,
                    hinge: Default::default(),
                    swing: Default::default(),
                    open_state: Default::default(),
                },
            );
            opening.header.id = id;
            commands.push(Command::AddOpening(opening));
            commands.push(Command::SetElementLifecycle {
                element: id,
                lifecycle: ElementLifecycle {
                    created_in,
                    demolished_in,
                },
            });
        }
        editor
            .document
            .execute("Phase replacement windows", commands)
            .unwrap();
        // The fixture plan is pinned to the demolition/replacement phase, with Show All.
        let context = editor.native_plan_context(view).unwrap();
        let drawing = editor.native_drawing(view).unwrap();
        let camera = os_render::plan::PlanCamera {
            center: Point2::new(1.75, 0.),
            pixels_per_metre: 120.,
        };
        let viewport = [800., 600.];
        // Pane-line ends on the jamb, clear of wall-outline and wall-axis snap points.
        let y = editor.document.model().walls[&host].parameters.thickness * 0.25;
        for (x, expected) in [(1., new), (2.5, old)] {
            let point = context.basis.world_to_plane(Point2::new(x, y)).unwrap();
            let pointer = camera.project(point, viewport).unwrap();
            let lines = drawing.provider_lines(context).unwrap();
            for id in [old, new] {
                let has_endpoint = lines.iter().filter(|line| line.entity == id).any(|line| {
                    [line.start, line.end]
                        .iter()
                        .any(|p| (p.x - point.x).abs() < 1e-9 && (p.y - point.y).abs() < 1e-9)
                });
                assert_eq!(
                    has_endpoint,
                    id == old || expected == new,
                    "endpoint {id} at {point:?}"
                );
            }
            assert_eq!(
                drawing
                    .pick_screen(context, camera, viewport, pointer, 1.)
                    .unwrap(),
                Some(expected),
                "pick at {point:?}, old={old}"
            );
            let hits = drawing
                .hits_screen(context, camera, viewport, pointer, 1.)
                .unwrap();
            assert!(
                hits.contains(&old),
                "demolished window missing at {point:?}"
            );
            let query = os_render::snapping::SnapQuery {
                camera,
                viewport,
                pointer,
                radius_pixels: 1.,
                endpoints: true,
                midpoints: false,
                intersections: false,
                nearest: false,
                perpendicular_from: None,
                axis_extensions: false,
                exclude_entity: None,
            };
            let snap = drawing
                .snap(context, query)
                .unwrap()
                .candidate(context, query)
                .unwrap()
                .expect("jamb endpoint");
            assert_eq!(snap.entity, expected, "snap at {point:?}, old={old}");
        }
        for (filter, host_visible, old_visible, new_visible) in [
            (PhaseFilter::ShowComplete, true, false, true),
            (PhaseFilter::ShowExistingAndDemolished, true, true, false),
            (PhaseFilter::ShowNewAndDemolished, false, true, true),
        ] {
            set_phase(&mut editor, view, phases[1], filter);
            let snapshot = editor.plan_snapshot(view).unwrap();
            let captured = snapshot.walls.iter().find(|wall| wall.entity == host);
            assert_eq!(captured.is_some(), host_visible);
            if let Some(wall) = captured {
                assert_eq!(wall.openings.len(), 1, "{filter:?}");
                assert_eq!(wall.openings[0].width, 1., "{filter:?}");
            }
            let context = snapshot.context;
            let drawing = snapshot.derive().unwrap();
            let lines = drawing.provider_lines(context).unwrap();
            assert_eq!(lines.iter().any(|line| line.entity == old), old_visible);
            assert_eq!(lines.iter().any(|line| line.entity == new), new_visible);
        }
    }
}

#[test]
fn phase_reference_rejection_is_atomic_and_settings_are_undoable_and_persisted() {
    let (mut editor, view, _, phases) = fixture();
    let before = editor.document.model().clone();
    let history = editor.document.history_stats();
    let revision = editor.document.revision();
    let mut p = before.views[&view].parameters.clone();
    p.plan.as_mut().unwrap().target_phase = Some(Id::new());
    assert!(
        editor
            .document
            .execute(
                "Invalid phase",
                vec![Command::UpdateView {
                    id: view,
                    parameters: p
                }]
            )
            .is_err()
    );
    let mut pinned = before.clone();
    pinned.element_lifecycles.clear();
    let mut doc = Document::from_model(pinned).unwrap();
    assert!(
        doc.execute(
            "Delete referenced phase",
            vec![
                Command::RemovePhase(phases[1]),
                Command::UpdatePhase {
                    id: phases[2],
                    parameters: PhaseParams {
                        name: "Future work".into(),
                        order: 1
                    }
                }
            ]
        )
        .is_err()
    );
    assert_eq!(editor.document.model(), &before);
    assert_eq!(editor.document.history_stats(), history);
    assert_eq!(editor.document.revision(), revision);
    set_phase(&mut editor, view, phases[0], PhaseFilter::ShowExisting);
    let after = editor.document.model().clone();
    assert_eq!(
        editor.document.history_stats().undo_entries,
        history.undo_entries + 1
    );
    editor.undo().unwrap();
    assert_eq!(editor.document.model(), &before);
    editor.redo().unwrap();
    assert_eq!(editor.document.model(), &after);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("phased.osb");
    editor.save(&path).unwrap();
    editor.open(&path).unwrap();
    assert_eq!(editor.document.model(), &after);
}

#[test]
fn phase_every_native_category_room_tags_and_stair_paper_strokes_follow_status() {
    let (mut editor, view, walls, phases) = fixture();
    let mut model = editor.document.model().clone();
    let level = model.views[&view].parameters.level.unwrap();
    let mut upper = model.levels[&level].clone();
    upper.header.id = Id::new();
    upper.parameters.elevation = 3.;
    upper.parameters.name = "Upper".into();
    let upper_id = upper.id();
    model.levels.insert(upper_id, upper);
    let boundary = vec![
        Point2::new(8., 0.),
        Point2::new(12., 0.),
        Point2::new(12., 4.),
        Point2::new(8., 4.),
    ];
    let floor = Floor::new(
        "core.floor",
        FloorParams {
            name: "Slab".into(),
            level,
            material: None,
            boundary: boundary.clone(),
            holes: vec![],
            thickness: 0.2,
            top_offset: 0.,
        },
    );
    let roof = Roof::new(
        "core.roof",
        RoofParams {
            name: "Roof".into(),
            level,
            material: None,
            boundary: boundary.clone(),
            holes: vec![],
            thickness: 0.2,
            top_offset: 1.,
            slope_start: Point2::new(8., 0.),
            slope_end: Point2::new(12., 0.),
            rise_per_run: 0.1,
        },
    );
    let ceiling = Ceiling::new(
        "core.ceiling",
        CeilingParams {
            name: "Ceiling".into(),
            level,
            material: None,
            boundary_room: None,
            boundary: boundary.clone(),
            holes: vec![],
            thickness: 0.1,
            elevation_offset: 2.5,
        },
    );
    let column = Column::new(
        "core.column",
        ColumnParams {
            name: "Column".into(),
            level,
            center: Point2::new(15., 0.),
            width: 0.4,
            depth: 0.4,
            height: 3.,
            base_offset: 0.,
            material: None,
        },
    );
    let stair = Stair::new(
        "core.stair",
        StairParams {
            name: "Stair".into(),
            lower_level: level,
            upper_level: upper_id,
            start: Point2::new(16., 0.),
            end: Point2::new(20., 0.),
            width: 1.,
            riser_count: 12,
            structural_thickness: 0.15,
            material: None,
        },
    );
    let separator = RoomSeparationLine::new(
        "core.room_separation_line",
        RoomSeparationLineParams {
            level,
            start: Point2::new(8., 6.),
            end: Point2::new(12., 6.),
        },
    );
    let room = Room::new(
        "core.room",
        RoomParams {
            number: "P1".into(),
            name: "Phase room".into(),
            level,
            seed: Point2::new(9., 1.),
            boundary_signature: vec![
                (walls[0].into(), true),
                (walls[2].into(), true),
                (walls[3].into(), true),
            ],
            floor_finish: None,
            wall_finish: None,
            ceiling_finish: None,
            floor_material: None,
            wall_material: None,
            ceiling_material: None,
        },
    );
    let tag = RoomTag::new(
        "core.room_tag",
        RoomTagParams {
            view,
            room: room.id(),
            position: Point2::new(9., 1.),
        },
    );
    let ids = [
        floor.id(),
        roof.id(),
        ceiling.id(),
        column.id(),
        stair.id(),
        separator.id(),
        room.id(),
    ];
    model.floors.insert(floor.id(), floor);
    model.roofs.insert(roof.id(), roof);
    model.ceilings.insert(ceiling.id(), ceiling);
    model.columns.insert(column.id(), column);
    model.stairs.insert(stair.id(), stair);
    model
        .room_separation_lines
        .insert(separator.id(), separator);
    model.rooms.insert(room.id(), room);
    model.room_tags.insert(tag.id(), tag);
    // Six lifetimes exercise every native category against each filter. Room
    // enclosure uses physical topology at the target phase, not graphic visibility.
    let lifetimes = [
        (0, None),
        (1, None),
        (0, Some(1)),
        (1, Some(1)),
        (2, None),
        (0, Some(0)),
    ];
    for (index, (created, demolished)) in lifetimes.into_iter().enumerate() {
        for id in ids {
            model.element_lifecycles.insert(
                id,
                ElementLifecycle {
                    created_in: phases[created],
                    demolished_in: demolished.map(|i| phases[i]),
                },
            );
        }
        editor.document = Document::from_model(model.clone()).unwrap();
        for (filter_index, filter) in [
            PhaseFilter::ShowAll,
            PhaseFilter::ShowExisting,
            PhaseFilter::ShowNew,
            PhaseFilter::ShowDemolished,
            PhaseFilter::ShowTemporary,
        ]
        .into_iter()
        .enumerate()
        {
            set_phase(&mut editor, view, phases[1], filter);
            let visible = index < 4 && (filter_index == 0 || index + 1 == filter_index);
            let s = editor.plan_snapshot(view).unwrap();
            for count in [
                s.floors.len(),
                s.roofs.len(),
                s.columns.len(),
                s.stairs.len(),
                s.rooms.len(),
                s.room_separation_lines.len(),
                s.room_tags.len(),
            ] {
                assert_eq!(count, usize::from(visible), "status {index}, {filter:?}");
            }
            let mut physical_boundary_ids: std::collections::BTreeSet<_> =
                [walls[0], walls[1], walls[3]].into_iter().collect();
            if matches!(index, 0 | 1 | 3) {
                physical_boundary_ids.insert(ids[5]);
            }
            let expected_room_paths = model
                .room_boundary_paths_at_phase(level, phases[1])
                .unwrap()
                .into_iter()
                .map(|(id, path)| (id.into(), path))
                .collect::<Vec<_>>();
            assert_eq!(
                s.room_inputs.paths, expected_room_paths,
                "physical room topology is independent of {filter:?} graphics"
            );
            assert_eq!(
                s.room_inputs
                    .paths
                    .iter()
                    .filter_map(|segment| segment.0.host_id())
                    .collect::<std::collections::BTreeSet<_>>(),
                physical_boundary_ids,
                "lifecycle case {index}"
            );
            let c = s.context;
            let d = s.derive().unwrap();
            assert_eq!(d.stairs(c).unwrap().len(), usize::from(visible));
            if visible {
                let stair = &d.stairs(c).unwrap()[0];
                assert!(!stair.footprints.is_empty() && !stair.lines.is_empty());
                for line in stair.visible_strokes() {
                    let appearance = d.appearance(c, stair.entity, line.role).unwrap().unwrap();
                    assert_eq!(appearance.dashed, index >= 2);
                }
                let paper = os_render::sheet::compose_view_sheet(
                    os_render::sheet::PaperSheetInfo {
                        width_mm: 420.,
                        height_mm: 297.,
                        number: "P1",
                        name: "Phases",
                    },
                    "Plan",
                    os_render::sheet::PaperViewport {
                        center_mm: Point2::new(210., 140.),
                        width_mm: 380.,
                        height_mm: 230.,
                        model_center_m: Point2::new(10., 3.),
                        scale_denominator: 100.,
                    },
                    c,
                    &d,
                )
                .unwrap();
                let projected = d
                    .appearance(c, stair.entity, os_geometry::plan::PlanRole::Projected)
                    .unwrap()
                    .unwrap();
                // Arrow endpoints prove these are stair marks, not nearby wall marks.
                let arrow = &stair.lines[0];
                let viewport = os_render::sheet::PaperViewport {
                    center_mm: Point2::new(210., 140.),
                    width_mm: 380.,
                    height_mm: 230.,
                    model_center_m: Point2::new(10., 3.),
                    scale_denominator: 100.,
                };
                let a = viewport.model_to_paper(arrow.start).unwrap();
                let b = viewport.model_to_paper(arrow.end).unwrap();
                assert!(paper.marks().iter().any(|m| matches!(&m.kind,os_render::sheet::PaperMarkKind::Path {points_mm,stroke:Some(s),..}
                    if points_mm==&vec![a,b] && [s.color.red,s.color.green,s.color.blue]==projected.color && s.dashed==projected.dashed)));
                paper.to_pdf().unwrap();
            }
            let mut p = editor.document.model().views[&view].parameters.clone();
            let old = p.plan.unwrap();
            let mut rcp = PlanSettings::reflected_ceiling();
            rcp.target_phase = old.target_phase;
            rcp.phase_filter = old.phase_filter;
            p.plan = Some(rcp);
            editor
                .command(
                    "RCP",
                    Command::UpdateView {
                        id: view,
                        parameters: p,
                    },
                )
                .unwrap();
            let s = editor.plan_snapshot(view).unwrap();
            assert_eq!(s.ceilings.len(), usize::from(visible));
            let c = s.context;
            let d = s.derive().unwrap();
            if visible {
                assert!(
                    d.appearance(c, ids[2], os_geometry::plan::PlanRole::Projected)
                        .unwrap()
                        .is_some()
                );
            }
            // Restore the floor range before the next filter.
            let mut p = editor.document.model().views[&view].parameters.clone();
            p.plan = Some(old);
            editor
                .command(
                    "Floor plan",
                    Command::UpdateView {
                        id: view,
                        parameters: p,
                    },
                )
                .unwrap();
        }
    }
}

#[test]
fn reflected_ceiling_resolves_room_boundaries_at_the_view_phase() {
    let mut editor = Editor::new().unwrap();
    let mut model = editor.document.model().clone();
    let level = *model.levels.keys().next().unwrap();
    let existing = model.existing_phase().unwrap();
    let order = model.ordered_phases().last().unwrap().parameters.order + 1;
    let renovation = new_phase("Renovation", order);
    let target = renovation.id();
    model.phases.insert(target, renovation);

    let points = [
        Point2::new(0.0, 0.0),
        Point2::new(8.0, 0.0),
        Point2::new(8.0, 3.0),
        Point2::new(0.0, 3.0),
    ];
    let walls: Vec<_> = (0..4)
        .map(|index| {
            let wall = Wall::new(
                os_walls::WALL_TYPE,
                WallParams {
                    name: format!("Room boundary {index}"),
                    level,
                    path: WallPath::Straight {
                        start: points[index],
                        end: points[(index + 1) % points.len()],
                    },
                    thickness: 0.2,
                    height: 3.0,
                    material: None,
                },
            );
            model.element_lifecycles.insert(
                wall.id(),
                ElementLifecycle {
                    created_in: existing,
                    demolished_in: (index == 0).then_some(target),
                },
            );
            model.walls.insert(wall.id(), wall.clone());
            wall
        })
        .collect();
    let seed = Point2::new(2.0, 1.0);
    let room_faces =
        os_geometry::rooms::derive_faces(&model.room_boundary_segments(level).unwrap()).unwrap();
    let face = room_faces.assign_seed(seed).unwrap();
    let room = Room::new(
        "core.room",
        RoomParams {
            number: "1".into(),
            name: "Phase room".into(),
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
    model.element_lifecycles.insert(
        room_id,
        ElementLifecycle {
            created_in: existing,
            demolished_in: None,
        },
    );
    let ceiling = Ceiling::new(
        "core.ceiling",
        CeilingParams {
            name: "Room ceiling".into(),
            level,
            material: None,
            boundary_room: Some(room_id),
            boundary: face.boundary.clone(),
            holes: Vec::new(),
            thickness: 0.12,
            elevation_offset: 2.55,
        },
    );
    let ceiling_id = ceiling.id();
    model.ceilings.insert(ceiling_id, ceiling);
    model.element_lifecycles.insert(
        ceiling_id,
        ElementLifecycle {
            created_in: existing,
            demolished_in: None,
        },
    );

    editor.document = Document::from_model(model).unwrap();
    let view = editor.create_floor_plan("Phase RCP", level).unwrap();
    let mut parameters = editor.document.model().views[&view].parameters.clone();
    let mut settings = PlanSettings::reflected_ceiling();
    settings.target_phase = Some(existing);
    parameters.plan = Some(settings);
    editor
        .command(
            "Use existing phase",
            Command::UpdateView {
                id: view,
                parameters,
            },
        )
        .unwrap();
    assert_eq!(editor.plan_snapshot(view).unwrap().ceilings.len(), 1);

    let mut parameters = editor.document.model().views[&view].parameters.clone();
    parameters.plan.as_mut().unwrap().target_phase = Some(target);
    editor
        .command(
            "Use renovation phase",
            Command::UpdateView {
                id: view,
                parameters,
            },
        )
        .unwrap();
    assert!(editor.plan_snapshot(view).unwrap().ceilings.is_empty());
    assert!(
        walls
            .iter()
            .all(|wall| editor.document.model().walls.contains_key(&wall.id()))
    );
}
