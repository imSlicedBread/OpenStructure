use super::*;
use crate::plan::phase_tests::set_phase;
use os_model::{PhaseFilter, ProjectLink, ProjectLinkParams};
use std::time::{Duration, Instant};

const REFERENCE_COLOR: [u8; 3] = [122, 132, 145];

fn settle(app: &mut DesktopApp) {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        app.sync_project_links();
        app.plans.poll(&app.editor);
        if !app.restoring_project_links() && app.plans.ready() {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "linked plan sources did not settle for {:?}: {:?}",
            app.plans.active,
            app.plans.error
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn settle_section_error(app: &mut DesktopApp, message: &str) {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        app.sync_project_links();
        app.plans.poll(&app.editor);
        if !app.restoring_project_links()
            && app
                .plans
                .error
                .as_ref()
                .is_some_and(|error| error.contains(message))
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "missing link diagnostic: {:?}",
            app.plans.error
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn linked_plan_paints_read_only_and_two_sheet_views_use_their_own_mapping() {
    let directory = tempfile::tempdir().unwrap();
    let source_path = directory.path().join("source.osb");
    let (mut source, _, _, source_phases, _) = crate::viewport::split_phase_fixture();
    source.save(&source_path).unwrap();
    let source_bytes = std::fs::read(&source_path).unwrap();
    let (host, current, _, host_phases, _) = crate::viewport::split_phase_fixture();
    let mut app = DesktopApp::new().unwrap();
    app.editor = host;
    let level = app.editor.document.model().views[&current]
        .parameters
        .level
        .unwrap();
    app.active_level = level;
    let earlier = app.editor.create_floor_plan("Before", level).unwrap();
    set_phase(
        &mut app.editor,
        earlier,
        host_phases[0],
        PhaseFilter::ShowAll,
    );
    app.opened_path = Some(directory.path().join("host.osb"));
    let link = ProjectLink::new(
        "core.project_link",
        ProjectLinkParams {
            relative_path: "source.osb".into(),
            source_project: source.document.model().project.id(),
            source_sha256: os_model::sha256(&source_bytes),
            phase_map: BTreeMap::from([
                (host_phases[0], source_phases[0]),
                (host_phases[1], source_phases[1]),
            ]),
            translation: [8., 0., 0.],
            yaw: 0.,
            room_bounding: false,
            room_level_map: Default::default(),
        },
    );
    let link_id = link.id();
    app.editor
        .document
        .execute("Attach", vec![Command::AddProjectLink(link)])
        .unwrap();
    app.plans.poll(&app.editor);
    app.focus_plan(Some(current));
    app.plans.cameras.insert(
        current,
        PlanCamera {
            center: Point2::new(8., 5.),
            pixels_per_metre: 24.,
        },
    );
    settle(&mut app);
    let context = app.editor.native_plan_context(current).unwrap();
    let references = app.project_link_drawing(context).unwrap().unwrap();
    assert!(
        references.diagnostics.is_empty(),
        "{:?}",
        references.diagnostics
    );
    let point = references
        .lines
        .first()
        .expect("linked drawing lines")
        .start;
    let drawing = app.plans.drawing.as_ref().unwrap();
    assert_eq!(drawing.pick(context, point).unwrap(), None);
    let query = os_render::snapping::SnapQuery {
        camera: PlanCamera {
            center: point,
            pixels_per_metre: 24.,
        },
        viewport: [200., 200.],
        pointer: Point2::new(100., 100.),
        radius_pixels: 10.,
        endpoints: true,
        midpoints: false,
        intersections: false,
        perpendicular_from: None,
        nearest: true,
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
    let before = app.editor.document.model().clone();
    let stats = app.editor.document.history_stats();

    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let output = ctx.run(sheet_tests::raw_input(size, scale, 0., vec![]), |ctx| {
            app.plan_workspace(ctx);
        });
        assert!(
            output.shapes.iter().any(|shape| matches!(
                &shape.shape,
                egui::Shape::LineSegment { stroke, .. }
                    if stroke.color == egui::Color32::from_rgb(
                        REFERENCE_COLOR[0], REFERENCE_COLOR[1], REFERENCE_COLOR[2]
                    )
            )),
            "linked lines were not painted at scale {scale}"
        );
    }
    assert_eq!(app.editor.document.model(), &before);
    assert_eq!(app.editor.document.history_stats(), stats);

    let mut sheet = SheetParams::new("L-01", "Linked phase views");
    sheet.viewports = [earlier, current]
        .into_iter()
        .enumerate()
        .map(|(i, view)| SheetViewport {
            id: Id::new(),
            view,
            model_center_m: Point2::new(8., 5.),
            paper_center_mm: Point2::new(106. + i as f64 * 204., 112.),
            width_mm: 180.,
            height_mm: 130.,
            scale_denominator: 100.,
            detail_number: (i + 1).to_string(),
            title_override: None,
        })
        .collect();
    let record = Sheet::new("core.sheet", sheet.clone());
    app.plans.active_sheet = Some(record.id());
    app.editor
        .document
        .execute("Add sheet", vec![Command::AddSheet(record)])
        .unwrap();
    settle(&mut app);

    let page = app.sheet_page().unwrap();
    let mut left = 0;
    let mut right = 0;
    for mark in page.marks() {
        if let PaperMarkKind::Path {
            stroke: Some(stroke),
            ..
        } = &mark.kind
            && [stroke.color.red, stroke.color.green, stroke.color.blue] == REFERENCE_COLOR
        {
            let clip = mark.clip.expect("reference stroke clipped to its viewport");
            if clip.min_mm.x < 200. {
                left += 1;
            } else {
                right += 1;
            }
        }
    }
    assert!(
        left > 0 && right > 0 && left != right,
        "reference strokes: {left} / {right}"
    );
    assert!(page.to_pdf().unwrap().starts_with(b"%PDF"));
    assert_eq!(std::fs::read(&source_path).unwrap(), source_bytes);

    let mut parameters = app.editor.document.model().project_links[&link_id]
        .parameters
        .clone();
    parameters.phase_map.remove(&host_phases[0]);
    app.editor
        .document
        .execute(
            "Remove earlier mapping",
            vec![Command::UpdateProjectLink {
                id: link_id,
                parameters,
            }],
        )
        .unwrap();
    settle(&mut app);
    assert!(
        app.sheet_page_for(&sheet)
            .unwrap_err()
            .to_string()
            .contains("linked plan graphics")
    );

    // A second attachment of the same archive remains visible when this view
    // hides the first instance. Its sibling viewport keeps both instances.
    let mut copy_params = app.editor.document.model().project_links[&link_id]
        .parameters
        .clone();
    copy_params.translation[0] = 12.;
    copy_params
        .phase_map
        .insert(host_phases[0], source_phases[0]);
    let copy = ProjectLink::new("core.project_link", copy_params);
    app.editor
        .commands(
            "Hide the incomplete link instance in the earlier plan",
            vec![
                Command::AddProjectLink(copy),
                Command::SetPlanHiddenProjectLinks {
                    view: earlier,
                    hidden: [link_id].into_iter().collect(),
                },
            ],
        )
        .unwrap();
    settle(&mut app);
    let earlier_context = app.editor.native_plan_context(earlier).unwrap();
    let current_context = app.editor.native_plan_context(current).unwrap();
    let earlier_graphics = app.project_link_drawing(earlier_context).unwrap().unwrap();
    let current_graphics = app.project_link_drawing(current_context).unwrap().unwrap();
    assert!(earlier_graphics.diagnostics.is_empty());
    assert!(current_graphics.diagnostics.is_empty());
    assert!(!earlier_graphics.lines.is_empty());
    assert!(earlier_graphics.lines.iter().all(|line| line.start.x > 11.));
    assert!(current_graphics.lines.iter().any(|line| line.start.x < 11.));
    assert!(std::rc::Rc::ptr_eq(
        &earlier_graphics,
        &app.project_link_drawing(earlier_context).unwrap().unwrap(),
    ));
    assert!(
        app.sheet_page_for(&sheet)
            .unwrap()
            .to_pdf()
            .unwrap()
            .starts_with(b"%PDF")
    );

    app.editor.undo().unwrap();
    settle(&mut app);
    assert!(
        app.sheet_page_for(&sheet)
            .unwrap_err()
            .to_string()
            .contains("linked plan graphics")
    );
    app.editor.redo().unwrap();
    settle(&mut app);
    assert!(app.sheet_page_for(&sheet).is_ok());

    let mut missing_params = app.editor.document.model().project_links[&link_id]
        .parameters
        .clone();
    missing_params.relative_path = "absent.osb".into();
    let missing = ProjectLink::new("core.project_link", missing_params);
    let missing_id = missing.id();
    app.editor
        .commands(
            "Add an unavailable attachment",
            vec![
                Command::AddProjectLink(missing),
                Command::SetPlanHiddenProjectLinks {
                    view: earlier,
                    hidden: [link_id, missing_id].into_iter().collect(),
                },
            ],
        )
        .unwrap();
    settle(&mut app);
    assert!(
        app.sheet_page_for(&sheet)
            .unwrap_err()
            .to_string()
            .contains("absent.osb")
    );
    app.editor
        .command(
            "Hide the unavailable link in the other viewport",
            Command::SetPlanHiddenProjectLinks {
                view: current,
                hidden: [missing_id].into_iter().collect(),
            },
        )
        .unwrap();
    settle(&mut app);
    assert!(app.sheet_page_for(&sheet).unwrap().to_pdf().is_ok());
}

#[test]
fn linked_columns_share_cropped_plan_and_paper_without_host_picks() {
    let directory = tempfile::tempdir().unwrap();
    let source_path = directory.path().join("columns.osb");
    let mut source = crate::Editor::new().unwrap();
    let model = source.document.model();
    let level = *model.levels.keys().next().unwrap();
    let existing = model.existing_phase().unwrap();
    let renovation = model.latest_phase().unwrap();
    let column = |name: &str, x, base_offset| {
        os_model::Column::new(
            "core.column",
            os_model::ColumnParams {
                name: name.into(),
                level,
                center: Point2::new(x, 2.),
                width: 2.,
                depth: 1.,
                height: 3.,
                base_offset,
                material: None,
            },
        )
    };
    let standing = column("Standing", 1., 0.);
    let demolished = column("Demolished", 5., 0.);
    let demolished_id = demolished.id();
    source
        .document
        .execute(
            "Source columns",
            vec![
                Command::AddColumn(standing),
                Command::AddColumn(demolished),
                Command::AddColumn(column("Above host range", 8., 2.4)),
                Command::SetElementLifecycle {
                    element: demolished_id,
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

    let (mut app, view) = sheet_tests::app_with_plan();
    let target = app.editor.document.model().latest_phase().unwrap();
    let mut parameters = app.editor.document.model().views[&view].parameters.clone();
    let plan = parameters.plan.as_mut().unwrap();
    plan.target_phase = Some(target);
    plan.phase_filter = PhaseFilter::ShowComplete;
    plan.visibility.walls = false;
    plan.crop = Some(os_model::PlanViewCrop {
        min: Point2::new(8., 4.),
        max: Point2::new(12., 15.),
    });
    app.opened_path = Some(directory.path().join("host.osb"));
    let link = ProjectLink::new(
        "core.project_link",
        ProjectLinkParams {
            relative_path: "columns.osb".into(),
            source_project: source.document.model().project.id(),
            source_sha256: os_model::sha256(&source_bytes),
            phase_map: BTreeMap::from([(target, renovation)]),
            translation: [10., 5., 0.25],
            yaw: std::f64::consts::FRAC_PI_2,
            room_bounding: false,
            room_level_map: BTreeMap::new(),
        },
    );
    let link_id = link.id();
    app.editor
        .commands(
            "Place linked columns in a cropped plan",
            vec![
                Command::UpdateView {
                    id: view,
                    parameters,
                },
                Command::AddProjectLink(link),
            ],
        )
        .unwrap();
    settle(&mut app);

    let context = app.editor.native_plan_context(view).unwrap();
    let references = app.project_link_drawing(context).unwrap().unwrap();
    assert!(
        references.diagnostics.is_empty(),
        "{:?}",
        references.diagnostics
    );
    // Clip the real outline edges without drawing a new edge on the crop.
    assert_eq!(references.lines.len(), 3);
    assert!(
        references
            .lines
            .iter()
            .all(|line| line.role == os_geometry::plan::PlanRole::Cut)
    );
    let points = references
        .lines
        .iter()
        .flat_map(|line| [line.start, line.end]);
    for point in points.clone() {
        assert!((8. - 1e-8..=8.5 + 1e-8).contains(&point.x), "{point:?}");
        assert!((5. - 1e-8..=7. + 1e-8).contains(&point.y), "{point:?}");
    }
    for corner in [
        Point2::new(8., 5.),
        Point2::new(8., 7.),
        Point2::new(8.5, 5.),
        Point2::new(8.5, 7.),
    ] {
        assert!(points.clone().any(|point| point.distance(corner) < 1e-8));
    }
    let center = Point2::new(8.25, 6.);
    let drawing = app.plans.drawing.as_ref().unwrap();
    assert_eq!(drawing.pick_column(context, center).unwrap(), None);
    let query = os_render::snapping::SnapQuery {
        camera: PlanCamera {
            center,
            pixels_per_metre: 30.,
        },
        viewport: [200., 200.],
        pointer: Point2::new(100., 100.),
        radius_pixels: 10.,
        endpoints: true,
        midpoints: true,
        intersections: false,
        perpendicular_from: None,
        nearest: true,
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
    app.plans.cameras.insert(view, query.camera);
    for (size, dpi) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let output = ctx.run(sheet_tests::raw_input(size, dpi, 0., vec![]), |ctx| {
            app.plan_workspace(ctx);
        });
        assert!(output.shapes.iter().any(|shape| matches!(
            &shape.shape,
            egui::Shape::LineSegment { stroke, .. }
                if stroke.color.to_array()[..3] == REFERENCE_COLOR
        )));
    }

    let mut sheet = SheetParams::new("L-02", "Linked columns");
    sheet.viewports.push(SheetViewport {
        id: Id::new(),
        view,
        model_center_m: center,
        paper_center_mm: Point2::new(120., 110.),
        width_mm: 180.,
        height_mm: 130.,
        scale_denominator: 100.,
        detail_number: "1".into(),
        title_override: None,
    });
    let page = app.sheet_page_for(&sheet).unwrap();
    assert_eq!(
        page.marks()
            .iter()
            .filter(
                |mark| matches!(&mark.kind, PaperMarkKind::Path { stroke: Some(stroke), .. }
                if [stroke.color.red, stroke.color.green, stroke.color.blue] == REFERENCE_COLOR)
            )
            .count(),
        references.lines.len()
    );
    assert!(page.to_pdf().unwrap().starts_with(b"%PDF"));

    let mut parameters = app.editor.document.model().project_links[&link_id]
        .parameters
        .clone();
    parameters.phase_map.insert(target, existing);
    app.editor
        .command(
            "Map before demolition",
            Command::UpdateProjectLink {
                id: link_id,
                parameters,
            },
        )
        .unwrap();
    settle(&mut app);
    let context = app.editor.native_plan_context(view).unwrap();
    let prior = app.project_link_drawing(context).unwrap().unwrap();
    assert!(prior.diagnostics.is_empty(), "{:?}", prior.diagnostics);
    assert!(prior.lines.iter().any(|line| line.start.y > 8.));

    set_phase(&mut app.editor, view, target, PhaseFilter::ShowNew);
    settle(&mut app);
    let context = app.editor.native_plan_context(view).unwrap();
    let filtered = app.project_link_drawing(context).unwrap().unwrap();
    assert!(filtered.diagnostics.is_empty());
    assert!(filtered.lines.is_empty());
    assert_eq!(std::fs::read(source_path).unwrap(), source_bytes);
}

#[test]
fn linked_floor_edges_preserve_cropped_holes_and_follow_phase() {
    let directory = tempfile::tempdir().unwrap();
    let source_path = directory.path().join("slabs.osb");
    let mut source = crate::Editor::new().unwrap();
    let source_model = source.document.model();
    let level = *source_model.levels.keys().next().unwrap();
    let existing = source_model.existing_phase().unwrap();
    let renovation = source_model.latest_phase().unwrap();
    let ring = |min_x, min_y, max_x, max_y| {
        vec![
            Point2::new(min_x, min_y),
            Point2::new(max_x, min_y),
            Point2::new(max_x, max_y),
            Point2::new(min_x, max_y),
        ]
    };
    let floor = |name: &str, top_offset| {
        os_model::Floor::new(
            "core.floor",
            os_model::FloorParams {
                name: name.into(),
                level,
                material: None,
                boundary: ring(0., 0., 6., 4.),
                holes: vec![ring(2., 1., 4., 3.)],
                thickness: 0.2,
                top_offset,
            },
        )
    };
    let slab = floor("Slab with void", 0.1);
    let slab_id = slab.id();
    source
        .document
        .execute(
            "Source slabs",
            vec![
                Command::AddFloor(slab),
                Command::AddFloor(floor("Above plan range", 3.0)),
                Command::SetElementLifecycle {
                    element: slab_id,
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

    let (mut app, view) = sheet_tests::app_with_plan();
    let target = app.editor.document.model().latest_phase().unwrap();
    let mut parameters = app.editor.document.model().views[&view].parameters.clone();
    let plan = parameters.plan.as_mut().unwrap();
    plan.target_phase = Some(target);
    plan.phase_filter = PhaseFilter::ShowComplete;
    plan.visibility.walls = false;
    plan.crop = Some(os_model::PlanViewCrop {
        min: Point2::new(9.5, 2.),
        max: Point2::new(13., 10.),
    });
    let link = ProjectLink::new(
        "core.project_link",
        ProjectLinkParams {
            relative_path: "slabs.osb".into(),
            source_project: source.document.model().project.id(),
            source_sha256: os_model::sha256(&source_bytes),
            phase_map: BTreeMap::from([(target, existing)]),
            translation: [12., 3., 0.25],
            yaw: std::f64::consts::FRAC_PI_2,
            room_bounding: false,
            room_level_map: BTreeMap::new(),
        },
    );
    let link_id = link.id();
    app.opened_path = Some(directory.path().join("host.osb"));
    app.editor
        .commands(
            "Link cropped slab plan",
            vec![
                Command::UpdateView {
                    id: view,
                    parameters,
                },
                Command::AddProjectLink(link),
            ],
        )
        .unwrap();
    settle(&mut app);

    let context = app.editor.native_plan_context(view).unwrap();
    let references = app.project_link_drawing(context).unwrap().unwrap();
    assert!(
        references.diagnostics.is_empty(),
        "{:?}",
        references.diagnostics
    );
    let expected = [
        ((9.5, 3.), (12., 3.)),
        ((12., 3.), (12., 9.)),
        ((12., 9.), (9.5, 9.)),
        ((9.5, 5.), (11., 5.)),
        ((11., 5.), (11., 7.)),
        ((11., 7.), (9.5, 7.)),
    ];
    assert_eq!(references.lines.len(), expected.len());
    for ((ax, ay), (bx, by)) in expected {
        let a = Point2::new(ax, ay);
        let b = Point2::new(bx, by);
        assert!(
            references.lines.iter().any(|line| {
                line.role == os_geometry::plan::PlanRole::Projected
                    && (line.start.distance(a) < 1e-8 && line.end.distance(b) < 1e-8
                        || line.start.distance(b) < 1e-8 && line.end.distance(a) < 1e-8)
            }),
            "expected edge {a:?} to {b:?}"
        );
    }
    let drawing = app.plans.drawing.as_ref().unwrap();
    assert_eq!(
        drawing.pick_floor(context, Point2::new(10., 4.)).unwrap(),
        None
    );
    let query = os_render::snapping::SnapQuery {
        camera: PlanCamera {
            center: Point2::new(11., 5.),
            pixels_per_metre: 32.,
        },
        viewport: [200., 200.],
        pointer: Point2::new(100., 100.),
        radius_pixels: 10.,
        endpoints: true,
        midpoints: true,
        intersections: true,
        perpendicular_from: None,
        nearest: true,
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

    let mut sheet = SheetParams::new("L-03", "Linked slab openings");
    sheet.viewports.push(SheetViewport {
        id: Id::new(),
        view,
        model_center_m: Point2::new(11., 6.),
        paper_center_mm: Point2::new(120., 110.),
        width_mm: 180.,
        height_mm: 130.,
        scale_denominator: 100.,
        detail_number: "1".into(),
        title_override: None,
    });
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    app.plans.cameras.insert(view, query.camera);
    let output = ctx.run(
        sheet_tests::raw_input(egui::vec2(1000., 650.), 1.5, 0., vec![]),
        |ctx| app.plan_workspace(ctx),
    );
    assert_eq!(
        output.shapes.iter().filter(|shape| matches!(&shape.shape,
            egui::Shape::LineSegment { stroke, .. } if stroke.color.to_array()[..3] == REFERENCE_COLOR
        )).count(),
        expected.len()
    );
    let page = app.sheet_page_for(&sheet).unwrap();
    assert_eq!(
        page.marks()
            .iter()
            .filter(|mark| matches!(&mark.kind,
                PaperMarkKind::Path { stroke: Some(stroke), .. }
                    if [stroke.color.red, stroke.color.green, stroke.color.blue] == REFERENCE_COLOR
            ))
            .count(),
        expected.len()
    );
    assert!(page.to_pdf().unwrap().starts_with(b"%PDF"));

    let mut parameters = app.editor.document.model().project_links[&link_id]
        .parameters
        .clone();
    parameters.phase_map.insert(target, renovation);
    app.editor
        .command(
            "Map after slab demolition",
            Command::UpdateProjectLink {
                id: link_id,
                parameters,
            },
        )
        .unwrap();
    settle(&mut app);
    let context = app.editor.native_plan_context(view).unwrap();
    let after = app.project_link_drawing(context).unwrap().unwrap();
    assert!(after.diagnostics.is_empty());
    assert!(after.lines.is_empty());
    assert_eq!(std::fs::read(source_path).unwrap(), source_bytes);
}

#[test]
fn linked_rcp_resolves_source_rooms_and_preserves_manual_ceiling_openings() {
    let directory = tempfile::tempdir().unwrap();
    let source_path = directory.path().join("ceilings.osb");
    let mut source = crate::Editor::new().unwrap();
    let model = source.document.model();
    let level = *model.levels.keys().next().unwrap();
    let existing = model.existing_phase().unwrap();
    let renovation = model.latest_phase().unwrap();
    let ring = |x0, y0, x1, y1| {
        vec![
            Point2::new(x0, y0),
            Point2::new(x1, y0),
            Point2::new(x1, y1),
            Point2::new(x0, y1),
        ]
    };
    let outline = ring(0., 0., 4., 3.);
    let mut commands = Vec::new();
    for (i, (&start, &end)) in outline
        .iter()
        .zip(outline.iter().cycle().skip(1))
        .enumerate()
    {
        let line = os_model::RoomSeparationLine::new(
            "core.room_separation_line",
            os_model::RoomSeparationLineParams { level, start, end },
        );
        let id = line.id();
        commands.push(Command::AddRoomSeparationLine(line));
        commands.push(Command::SetElementLifecycle {
            element: id,
            lifecycle: os_model::ElementLifecycle {
                created_in: existing,
                demolished_in: (i == 0).then_some(renovation),
            },
        });
    }
    source.commands("Source room outline", commands).unwrap();
    let seed = Point2::new(2., 1.5);
    let paths = source
        .document
        .model()
        .room_boundary_paths_at_phase(level, existing)
        .unwrap();
    let faces = os_geometry::rooms::derive_path_faces(&paths).unwrap();
    let face = faces.assign_seed(seed).unwrap();
    let room = crate::room_tools::create_at_in_phase(
        &mut source,
        level,
        seed,
        face.key.host_signature(),
        Some(existing),
    )
    .unwrap();

    let ceiling = |name: &str, boundary_room, boundary, holes, elevation_offset| {
        os_model::Ceiling::new(
            "core.ceiling",
            os_model::CeilingParams {
                name: name.into(),
                level,
                material: None,
                boundary_room,
                boundary,
                holes,
                thickness: 0.12,
                elevation_offset,
            },
        )
    };
    let ceilings = [
        ceiling(
            "Live room ceiling",
            Some(room),
            ring(0., 0., 5., 3.),
            vec![],
            2.55,
        ),
        ceiling(
            "Manual ceiling",
            None,
            ring(6., 0., 10., 3.),
            vec![ring(7., 1., 9., 2.)],
            2.55,
        ),
        ceiling(
            "Out of range ceiling",
            None,
            ring(6., 0., 10., 3.),
            vec![],
            4.6,
        ),
    ];
    let commands = ceilings
        .into_iter()
        .flat_map(|ceiling| {
            let element = ceiling.id();
            [
                Command::AddCeiling(ceiling),
                Command::SetElementLifecycle {
                    element,
                    lifecycle: os_model::ElementLifecycle {
                        created_in: existing,
                        demolished_in: None,
                    },
                },
            ]
        })
        .collect();
    source
        .commands("Source ceiling outlines", commands)
        .unwrap();
    source.save(&source_path).unwrap();
    let source_bytes = std::fs::read(&source_path).unwrap();

    let (mut app, floor_view) = sheet_tests::app_with_plan();
    let view = app
        .editor
        .create_reflected_ceiling_plan("Linked RCP", app.active_level)
        .unwrap();
    app.focus_plan(Some(view));
    let target = app.editor.document.model().latest_phase().unwrap();
    let mut parameters = app.editor.document.model().views[&view].parameters.clone();
    let plan = parameters.plan.as_mut().unwrap();
    plan.target_phase = Some(target);
    plan.phase_filter = PhaseFilter::ShowComplete;
    plan.visibility.walls = false;
    plan.crop = Some(os_model::PlanViewCrop {
        min: Point2::new(9.5, 2.),
        max: Point2::new(14., 14.),
    });
    app.opened_path = Some(directory.path().join("host.osb"));
    let link = ProjectLink::new(
        "core.project_link",
        ProjectLinkParams {
            relative_path: "ceilings.osb".into(),
            source_project: source.document.model().project.id(),
            source_sha256: os_model::sha256(&source_bytes),
            phase_map: BTreeMap::from([(target, existing)]),
            translation: [12., 3., 0.2],
            yaw: std::f64::consts::FRAC_PI_2,
            room_bounding: false,
            room_level_map: BTreeMap::new(),
        },
    );
    let link_id = link.id();
    app.editor
        .commands(
            "Attach source ceilings",
            vec![
                Command::UpdateView {
                    id: view,
                    parameters,
                },
                Command::AddProjectLink(link),
            ],
        )
        .unwrap();
    settle(&mut app);

    let capture = |app: &DesktopApp, view| {
        let context = app.editor.native_plan_context(view).unwrap();
        app.project_link_drawing(context).unwrap()
    };
    let references = capture(&app, view).unwrap();
    assert!(
        references.diagnostics.is_empty(),
        "{:?}",
        references.diagnostics
    );
    assert_eq!(references.lines.len(), 10);
    let live = references
        .lines
        .iter()
        .filter(|line| line.start.y < 8.5)
        .collect::<Vec<_>>();
    assert_eq!(live.len(), 3);
    assert!(
        live.iter()
            .all(|line| line.start.y <= 7. + 1e-8 && line.end.y <= 7. + 1e-8)
    );
    assert!(
        references
            .lines
            .iter()
            .any(|line| line.start.distance(Point2::new(11., 10.)) < 1e-8
                || line.end.distance(Point2::new(11., 10.)) < 1e-8)
    );
    assert!(capture(&app, floor_view).is_none_or(|layer| layer.lines.is_empty()));
    let context = app.editor.native_plan_context(view).unwrap();
    assert_eq!(
        app.plans
            .drawing
            .as_ref()
            .unwrap()
            .pick_ceiling(context, Point2::new(11.5, 12.5))
            .unwrap(),
        None,
    );

    let mut sheet = SheetParams::new("L-04", "Linked ceilings");
    sheet.viewports.push(SheetViewport {
        id: Id::new(),
        view,
        model_center_m: Point2::new(11., 8.),
        paper_center_mm: Point2::new(120., 110.),
        width_mm: 180.,
        height_mm: 130.,
        scale_denominator: 100.,
        detail_number: "1".into(),
        title_override: None,
    });
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    app.plans.cameras.insert(
        view,
        PlanCamera {
            center: Point2::new(11., 8.),
            pixels_per_metre: 28.,
        },
    );
    let output = ctx.run(
        sheet_tests::raw_input(egui::vec2(1000., 650.), 1.5, 0., vec![]),
        |ctx| app.plan_workspace(ctx),
    );
    assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
        egui::Shape::LineSegment { stroke, .. } if stroke.color.to_array()[..3] == REFERENCE_COLOR
    )));
    let page = app.sheet_page_for(&sheet).unwrap();
    assert_eq!(
        page.marks()
            .iter()
            .filter(|mark| matches!(&mark.kind,
                PaperMarkKind::Path { stroke: Some(stroke), .. }
                    if [stroke.color.red, stroke.color.green, stroke.color.blue] == REFERENCE_COLOR
            ))
            .count(),
        references.lines.len()
    );
    assert!(page.to_pdf().unwrap().starts_with(b"%PDF"));

    let mut parameters = app.editor.document.model().project_links[&link_id]
        .parameters
        .clone();
    parameters.phase_map.insert(target, renovation);
    app.editor
        .command(
            "Map after source enclosure demolition",
            Command::UpdateProjectLink {
                id: link_id,
                parameters,
            },
        )
        .unwrap();
    settle(&mut app);
    let after = capture(&app, view).unwrap();
    assert!(after.diagnostics.is_empty());
    assert_eq!(after.lines.len(), 7);
    assert!(
        after
            .lines
            .iter()
            .all(|line| line.start.y > 8.5 && line.end.y > 8.5)
    );
    let mut parameters = app.editor.document.model().views[&view].parameters.clone();
    parameters.plan.as_mut().unwrap().visibility.ceilings = false;
    app.editor
        .command(
            "Hide linked ceiling graphics",
            Command::UpdateView {
                id: view,
                parameters,
            },
        )
        .unwrap();
    settle(&mut app);
    assert!(capture(&app, view).is_none_or(|layer| layer.lines.is_empty()));
    assert_eq!(std::fs::read(source_path).unwrap(), source_bytes);
}

#[test]
fn linked_stairs_and_railings_follow_native_strokes_and_host_phase_visibility() {
    let directory = tempfile::tempdir().unwrap();
    let source_path = directory.path().join("stairs.osb");
    let mut source = crate::Editor::new().unwrap();
    let model = source.document.model();
    let lower = *model.levels.keys().next().unwrap();
    let lower_z = model.levels[&lower].parameters.elevation;
    let building = model.levels[&lower].parameters.building;
    let existing = model.existing_phase().unwrap();
    let renovation = model.latest_phase().unwrap();
    let upper = os_model::Level::new(
        "core.level",
        os_model::LevelParams {
            name: "Upper".into(),
            elevation: 2.4,
            building,
        },
    );
    let stair = os_model::Stair::new(
        "core.stair",
        os_model::StairParams {
            name: "Linked stair".into(),
            lower_level: lower,
            upper_level: upper.id(),
            start: Point2::new(0., 0.),
            end: Point2::new(4., 0.),
            width: 1.2,
            riser_count: 10,
            structural_thickness: 0.2,
            material: None,
        },
    );
    let ty = os_model::StairRailingType::new(
        "core.railing_type",
        os_model::StairRailingTypeParams {
            name: "Linked rail type".into(),
            top_rail_height: 0.95,
            top_rail_width: 0.08,
            top_rail_depth: 0.05,
            post_width: 0.08,
            post_depth: 0.08,
            max_post_spacing: 0.6,
            material: None,
        },
    );
    let rail = os_model::StairRailing::new(
        "core.railing",
        os_model::StairRailingParams {
            name: "Left railing".into(),
            stair: stair.id(),
            railing_type: ty.id(),
            side: os_model::StairRailingSide::Left,
        },
    );
    source
        .commands(
            "Create source stair and railing",
            vec![
                Command::AddLevel(upper),
                Command::AddStair(stair.clone()),
                Command::AddRailingType(ty),
                Command::AddRailing(rail.clone()),
                Command::SetElementLifecycle {
                    element: stair.id(),
                    lifecycle: os_model::ElementLifecycle {
                        created_in: existing,
                        demolished_in: Some(renovation),
                    },
                },
                Command::SetElementLifecycle {
                    element: rail.id(),
                    lifecycle: os_model::ElementLifecycle {
                        created_in: existing,
                        demolished_in: None,
                    },
                },
            ],
        )
        .unwrap();
    source.save(&source_path).unwrap();
    let source_bytes = std::fs::read(&source_path).unwrap();

    let (mut app, view) = sheet_tests::app_with_plan();
    let target = app.editor.document.model().latest_phase().unwrap();
    let mut parameters = app.editor.document.model().views[&view].parameters.clone();
    let plan = parameters.plan.as_mut().unwrap();
    plan.target_phase = Some(target);
    plan.phase_filter = PhaseFilter::ShowComplete;
    plan.visibility.walls = false;
    plan.crop = Some(os_model::PlanViewCrop {
        min: Point2::new(9.2, 3.45),
        max: Point2::new(10.8, 6.6),
    });
    let link = ProjectLink::new(
        "core.project_link",
        ProjectLinkParams {
            relative_path: "stairs.osb".into(),
            source_project: source.document.model().project.id(),
            source_sha256: os_model::sha256(&source_bytes),
            phase_map: BTreeMap::from([(target, existing)]),
            translation: [10., 3., 0.26],
            yaw: std::f64::consts::FRAC_PI_2,
            room_bounding: false,
            room_level_map: BTreeMap::new(),
        },
    );
    let link_id = link.id();
    app.opened_path = Some(directory.path().join("host.osb"));
    app.editor
        .commands(
            "Link stair floor plan",
            vec![
                Command::UpdateView {
                    id: view,
                    parameters,
                },
                Command::AddProjectLink(link),
            ],
        )
        .unwrap();
    settle(&mut app);

    let context = app.editor.native_plan_context(view).unwrap();
    let references = app.project_link_drawing(context).unwrap().unwrap();
    assert!(
        references.diagnostics.is_empty(),
        "{:?}",
        references.diagnostics
    );
    // Derive a host-positioned stair to verify the reference transform, range
    // classification, native crop edges and crop-adjusted ascent arrow.
    let mut placed = stair.parameters.clone();
    placed.start = Point2::new(10., 3.);
    placed.end = Point2::new(10., 7.);
    let native =
        crate::plan::project_stair_for_plan(stair.id(), &placed, lower_z + 0.26, 2.66, context)
            .unwrap();
    assert_eq!(native.arrow.len(), 3);
    use os_geometry::plan::PlanRole;
    for role in [PlanRole::Projected, PlanRole::Cut, PlanRole::Overhead] {
        assert!(native.visible_strokes().any(|line| line.role == role));
    }
    for native_line in native.visible_strokes() {
        assert!(
            references.lines.iter().any(|line| {
                line.role == native_line.role
                    && (line.start.distance(native_line.start) < 1e-8
                        && line.end.distance(native_line.end) < 1e-8
                        || line.start.distance(native_line.end) < 1e-8
                            && line.end.distance(native_line.start) < 1e-8)
            }),
            "missing native stair stroke {native_line:?}"
        );
    }
    assert!(references.lines.len() > native.visible_strokes().count());
    assert!(
        references
            .lines
            .iter()
            .any(|line| line.role == PlanRole::Cut
                && (line.start.y - 4.9).abs() < 1e-8
                && (line.end.y - 4.9).abs() < 1e-8),
        "expected the native cut split within one tread"
    );
    assert!(
        references
            .lines
            .iter()
            .any(|line| (line.start.x - 9.44).abs() < 1e-8
                && (line.end.x - 9.44).abs() < 1e-8
                && line.start.distance(line.end) > 0.4),
        "missing hosted rail centerline"
    );
    let drawing = app.plans.drawing.as_ref().unwrap();
    assert_eq!(drawing.pick(context, Point2::new(10., 4.)).unwrap(), None);
    assert!(drawing.stairs(context).unwrap().is_empty());

    let mut sheet = SheetParams::new("L-05", "Linked stairs and railings");
    sheet.viewports.push(SheetViewport {
        id: Id::new(),
        view,
        model_center_m: Point2::new(10., 5.),
        paper_center_mm: Point2::new(120., 110.),
        width_mm: 180.,
        height_mm: 130.,
        scale_denominator: 100.,
        detail_number: "1".into(),
        title_override: None,
    });
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    app.plans.cameras.insert(
        view,
        PlanCamera {
            center: Point2::new(10., 5.),
            pixels_per_metre: 28.,
        },
    );
    let output = ctx.run(
        sheet_tests::raw_input(egui::vec2(1000., 650.), 1.5, 0., vec![]),
        |ctx| app.plan_workspace(ctx),
    );
    assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
        egui::Shape::LineSegment { stroke, .. } if stroke.color.to_array()[..3] == REFERENCE_COLOR
    )));
    let page = app.sheet_page_for(&sheet).unwrap();
    let paper_strokes: Vec<_> = page
        .marks()
        .iter()
        .filter_map(|mark| match &mark.kind {
            PaperMarkKind::Path {
                stroke: Some(stroke),
                ..
            } if [stroke.color.red, stroke.color.green, stroke.color.blue] == REFERENCE_COLOR => {
                Some(stroke)
            }
            _ => None,
        })
        .collect();
    assert_eq!(paper_strokes.len(), references.lines.len());
    assert!(paper_strokes.iter().any(|stroke| stroke.dashed));
    assert!(page.to_pdf().unwrap().starts_with(b"%PDF"));

    let mut parameters = app.editor.document.model().project_links[&link_id]
        .parameters
        .clone();
    parameters.phase_map.insert(target, renovation);
    app.editor
        .command(
            "Map after stair demolition",
            Command::UpdateProjectLink {
                id: link_id,
                parameters,
            },
        )
        .unwrap();
    settle(&mut app);
    let context = app.editor.native_plan_context(view).unwrap();
    let after = app.project_link_drawing(context).unwrap().unwrap();
    assert!(after.diagnostics.is_empty());
    assert!(after.lines.is_empty());
    assert_eq!(std::fs::read(source_path).unwrap(), source_bytes);
}

#[test]
fn linked_straight_ramp_matches_native_range_bands_and_arrow() {
    let directory = tempfile::tempdir().unwrap();
    let source_path = directory.path().join("ramp.osb");
    let mut source = crate::Editor::new().unwrap();
    let model = source.document.model();
    let lower = *model.levels.keys().next().unwrap();
    let mut level = model.levels[&lower].parameters.clone();
    let existing = model.existing_phase().unwrap();
    let renovation = model.latest_phase().unwrap();
    level.elevation = -0.4;
    let upper = os_model::Level::new(
        "core.level",
        os_model::LevelParams {
            name: "Ramp arrival".into(),
            elevation: 2.0,
            building: level.building,
        },
    );
    let ramp = os_model::Ramp::new(
        "core.ramp",
        os_model::RampParams {
            name: "Linked ramp".into(),
            lower_level: lower,
            upper_level: upper.id(),
            start: Point2::new(0., 0.),
            end: Point2::new(6., 0.),
            width: 1.5,
            structural_thickness: 0.2,
            material: None,
        },
    );
    source
        .commands(
            "Create source ramp",
            vec![
                Command::UpdateLevel {
                    id: lower,
                    parameters: level,
                },
                Command::AddLevel(upper),
                Command::AddRamp(ramp.clone()),
                Command::SetElementLifecycle {
                    element: ramp.id(),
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

    let (mut app, view) = sheet_tests::app_with_plan();
    let target = app.editor.document.model().latest_phase().unwrap();
    let mut parameters = app.editor.document.model().views[&view].parameters.clone();
    let plan = parameters.plan.as_mut().unwrap();
    plan.target_phase = Some(target);
    plan.phase_filter = PhaseFilter::ShowComplete;
    plan.visibility.walls = false;
    plan.crop = Some(os_model::PlanViewCrop {
        min: Point2::new(9.5, 3.3),
        max: Point2::new(11., 8.),
    });
    let link = ProjectLink::new(
        "core.project_link",
        ProjectLinkParams {
            relative_path: "ramp.osb".into(),
            source_project: source.document.model().project.id(),
            source_sha256: os_model::sha256(&source_bytes),
            phase_map: BTreeMap::from([(target, existing)]),
            translation: [10., 3., 0.2],
            yaw: std::f64::consts::FRAC_PI_2,
            room_bounding: false,
            room_level_map: BTreeMap::new(),
        },
    );
    let link_id = link.id();
    app.opened_path = Some(directory.path().join("host.osb"));
    app.editor
        .commands(
            "Attach ramp with cropped plan",
            vec![
                Command::UpdateView {
                    id: view,
                    parameters,
                },
                Command::AddProjectLink(link),
            ],
        )
        .unwrap();
    settle(&mut app);

    let context = app.editor.native_plan_context(view).unwrap();
    let references = app.project_link_drawing(context).unwrap().unwrap();
    assert!(
        references.diagnostics.is_empty(),
        "{:?}",
        references.diagnostics
    );
    let mut placed = ramp.parameters.clone();
    placed.start = Point2::new(10., 3.);
    placed.end = Point2::new(10., 9.);
    let native =
        os_render::plan::PlanRampItem::from_plan_data(ramp.id(), &placed, -0.2, 2.2, context)
            .unwrap()
            .unwrap();
    assert_eq!(native.arrow.len(), 3);
    assert_eq!(references.lines.len(), native.visible_strokes().count());
    use os_geometry::plan::PlanRole;
    for role in [
        PlanRole::Depth,
        PlanRole::Projected,
        PlanRole::Cut,
        PlanRole::Overhead,
    ] {
        assert!(references.lines.iter().any(|line| line.role == role));
    }
    for expected in native.visible_strokes() {
        assert!(
            references
                .lines
                .iter()
                .any(|line| line.role == expected.role
                    && (line.start.distance(expected.start) < 1e-8
                        && line.end.distance(expected.end) < 1e-8
                        || line.start.distance(expected.end) < 1e-8
                            && line.end.distance(expected.start) < 1e-8)),
            "missing native ramp stroke {expected:?}"
        );
    }
    let drawing = app.plans.drawing.as_ref().unwrap();
    assert_eq!(
        drawing.pick_ramp(context, Point2::new(10., 6.)).unwrap(),
        None
    );
    let query = os_render::snapping::SnapQuery {
        camera: PlanCamera {
            center: Point2::new(10.75, 6.),
            pixels_per_metre: 32.,
        },
        viewport: [200., 200.],
        pointer: Point2::new(100., 100.),
        radius_pixels: 10.,
        endpoints: true,
        midpoints: true,
        intersections: true,
        perpendicular_from: None,
        nearest: true,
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

    let mut sheet = SheetParams::new("L-06", "Linked ramp");
    sheet.viewports.push(SheetViewport {
        id: Id::new(),
        view,
        model_center_m: Point2::new(10., 6.),
        paper_center_mm: Point2::new(120., 110.),
        width_mm: 180.,
        height_mm: 130.,
        scale_denominator: 100.,
        detail_number: "1".into(),
        title_override: None,
    });
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    app.plans.cameras.insert(view, query.camera);
    let output = ctx.run(
        sheet_tests::raw_input(egui::vec2(1280., 800.), 1., 0., vec![]),
        |ctx| app.plan_workspace(ctx),
    );
    assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
        egui::Shape::LineSegment { stroke, .. } if stroke.color.to_array()[..3] == REFERENCE_COLOR
    )));
    let page = app.sheet_page_for(&sheet).unwrap();
    assert_eq!(
        page.marks()
            .iter()
            .filter(|mark| matches!(&mark.kind,
                PaperMarkKind::Path { stroke: Some(stroke), .. }
                    if [stroke.color.red, stroke.color.green, stroke.color.blue] == REFERENCE_COLOR
            ))
            .count(),
        references.lines.len()
    );
    assert!(page.to_pdf().unwrap().starts_with(b"%PDF"));

    let mut parameters = app.editor.document.model().project_links[&link_id]
        .parameters
        .clone();
    parameters.phase_map.insert(target, renovation);
    app.editor
        .command(
            "Map after ramp demolition",
            Command::UpdateProjectLink {
                id: link_id,
                parameters,
            },
        )
        .unwrap();
    settle(&mut app);
    let context = app.editor.native_plan_context(view).unwrap();
    let after = app.project_link_drawing(context).unwrap().unwrap();
    assert!(after.diagnostics.is_empty());
    assert!(after.lines.is_empty());
    assert_eq!(std::fs::read(source_path).unwrap(), source_bytes);
}

#[test]
fn linked_roof_and_casework_preserve_native_geometry_and_independent_phasing() {
    let directory = tempfile::tempdir().unwrap();
    let source_path = directory.path().join("roof-and-casework.osb");
    let mut source = crate::Editor::new().unwrap();
    let model = source.document.model();
    let level = *model.levels.keys().next().unwrap();
    let existing = model.existing_phase().unwrap();
    let renovation = model.latest_phase().unwrap();
    let ring = |x0, y0, x1, y1| {
        vec![
            Point2::new(x0, y0),
            Point2::new(x1, y0),
            Point2::new(x1, y1),
            Point2::new(x0, y1),
        ]
    };
    let roof = os_model::Roof::new(
        "core.roof",
        os_model::RoofParams {
            name: "Sloping roof with opening".into(),
            level,
            material: None,
            boundary: ring(0., 0., 6., 4.),
            holes: vec![ring(3., 1., 4., 2.)],
            thickness: 0.25,
            top_offset: 0.7,
            slope_start: Point2::new(0., 0.),
            slope_end: Point2::new(6., 0.),
            rise_per_run: 0.3,
        },
    );
    let ty = os_model::CaseworkType::new(
        "core.casework_type",
        os_model::CaseworkTypeParams {
            name: "Base cabinet".into(),
            width: 2.,
            depth: 1.,
            height: 1.3,
            material: None,
        },
    );
    let cabinet = os_model::Casework::new(
        "core.casework",
        os_model::CaseworkParams {
            name: "Rotated cabinet".into(),
            level,
            type_id: ty.id(),
            center: Point2::new(8., 2.),
            yaw: std::f64::consts::FRAC_PI_2,
            base_offset: 0.,
        },
    );
    let roof_id = roof.id();
    let cabinet_id = cabinet.id();
    source
        .commands(
            "Create source roof and casework",
            vec![
                Command::AddRoof(roof),
                Command::AddCaseworkType(ty),
                Command::AddCasework(cabinet),
                Command::SetElementLifecycle {
                    element: roof_id,
                    lifecycle: os_model::ElementLifecycle {
                        created_in: existing,
                        demolished_in: Some(renovation),
                    },
                },
                Command::SetElementLifecycle {
                    element: cabinet_id,
                    lifecycle: os_model::ElementLifecycle {
                        created_in: existing,
                        demolished_in: None,
                    },
                },
            ],
        )
        .unwrap();
    source.save(&source_path).unwrap();
    let source_bytes = std::fs::read(&source_path).unwrap();

    let (mut app, view) = sheet_tests::app_with_plan();
    let target = app.editor.document.model().latest_phase().unwrap();
    let mut parameters = app.editor.document.model().views[&view].parameters.clone();
    let plan = parameters.plan.as_mut().unwrap();
    plan.target_phase = Some(target);
    plan.phase_filter = PhaseFilter::ShowComplete;
    plan.visibility.walls = false;
    plan.crop = Some(os_model::PlanViewCrop {
        min: Point2::new(9.5, 2.),
        max: Point2::new(13., 12.),
    });
    let link = ProjectLink::new(
        "core.project_link",
        ProjectLinkParams {
            relative_path: "roof-and-casework.osb".into(),
            source_project: source.document.model().project.id(),
            source_sha256: os_model::sha256(&source_bytes),
            phase_map: BTreeMap::from([(target, existing)]),
            translation: [12., 3., 0.2],
            yaw: std::f64::consts::FRAC_PI_2,
            room_bounding: false,
            room_level_map: BTreeMap::new(),
        },
    );
    let link_id = link.id();
    app.opened_path = Some(directory.path().join("host.osb"));
    app.editor
        .commands(
            "Attach roof and cabinets",
            vec![
                Command::UpdateView {
                    id: view,
                    parameters,
                },
                Command::AddProjectLink(link),
            ],
        )
        .unwrap();
    settle(&mut app);

    use os_geometry::plan::PlanRole;
    let context = app.editor.native_plan_context(view).unwrap();
    let references = app.project_link_drawing(context).unwrap().unwrap();
    assert!(
        references.diagnostics.is_empty(),
        "{:?}",
        references.diagnostics
    );
    let (cabinet, roofing): (Vec<_>, Vec<_>) = references
        .lines
        .iter()
        .copied()
        .partition(|line| line.start.y > 10.);
    assert_eq!(cabinet.len(), 3);
    assert!(cabinet.iter().all(|line| line.role == PlanRole::Cut));
    for line in &cabinet {
        for p in [line.start, line.end] {
            assert!((9.5 - 1e-8..=11. + 1e-8).contains(&p.x));
            assert!((10.5 - 1e-8..=11.5 + 1e-8).contains(&p.y));
        }
    }
    assert!(
        cabinet
            .iter()
            .any(|line| (line.start.x - 11.).abs() < 1e-8 && (line.end.x - 11.).abs() < 1e-8)
    );
    for role in [PlanRole::Projected, PlanRole::Cut, PlanRole::Overhead] {
        assert!(roofing.iter().any(|line| line.role == role), "{role:?}");
    }
    assert!(
        roofing
            .iter()
            .all(|line| (line.start.x - line.end.x).abs() < 1e-8
                || (line.start.y - line.end.y).abs() < 1e-8),
        "roof tessellation seams became strokes"
    );
    assert!(
        roofing.iter().all(|line| line.start.x >= 9.5 - 1e-8
            && line.end.x >= 9.5 - 1e-8
            && !((line.start.x - 9.5).abs() < 1e-8 && (line.end.x - 9.5).abs() < 1e-8)),
        "linked roof crop should trim edges without adding a stroke at the crop"
    );
    for (a, b) in [
        ((10., 6.), (11., 6.)),
        ((11., 6.), (11., 7.)),
        ((11., 7.), (10., 7.)),
        ((10., 7.), (10., 6.)),
    ] {
        let a = Point2::new(a.0, a.1);
        let b = Point2::new(b.0, b.1);
        assert!(
            roofing.iter().any(|line| line.role == PlanRole::Overhead
                && (line.start.distance(a) < 1e-8 && line.end.distance(b) < 1e-8
                    || line.start.distance(b) < 1e-8 && line.end.distance(a) < 1e-8)),
            "missing overhead roof opening edge {a:?}–{b:?}"
        );
    }
    let drawing = app.plans.drawing.as_ref().unwrap();
    assert_eq!(drawing.pick(context, Point2::new(11., 4.5)).unwrap(), None);
    assert_eq!(
        drawing
            .pick_casework(context, Point2::new(10., 11.))
            .unwrap(),
        None
    );

    let query = os_render::snapping::SnapQuery {
        camera: PlanCamera {
            center: Point2::new(11., 11.),
            pixels_per_metre: 32.,
        },
        viewport: [200., 200.],
        pointer: Point2::new(100., 100.),
        radius_pixels: 10.,
        endpoints: true,
        midpoints: true,
        intersections: true,
        perpendicular_from: None,
        nearest: true,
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

    let mut sheet = SheetParams::new("L-07", "Linked roof and casework");
    sheet.viewports.push(SheetViewport {
        id: Id::new(),
        view,
        model_center_m: Point2::new(11., 7.),
        paper_center_mm: Point2::new(120., 110.),
        width_mm: 180.,
        height_mm: 130.,
        scale_denominator: 100.,
        detail_number: "1".into(),
        title_override: None,
    });
    app.plans.cameras.insert(
        view,
        PlanCamera {
            center: Point2::new(11., 7.),
            pixels_per_metre: 26.,
        },
    );
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    let output = ctx.run(
        sheet_tests::raw_input(egui::vec2(1280., 800.), 1., 0., vec![]),
        |ctx| app.plan_workspace(ctx),
    );
    assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
        egui::Shape::LineSegment { stroke, .. } if stroke.color.to_array()[..3] == REFERENCE_COLOR
    )));
    let page = app.sheet_page_for(&sheet).unwrap();
    assert_eq!(
        page.marks()
            .iter()
            .filter(|mark| matches!(&mark.kind,
                PaperMarkKind::Path { stroke: Some(stroke), .. }
                    if [stroke.color.red, stroke.color.green, stroke.color.blue] == REFERENCE_COLOR
            ))
            .count(),
        references.lines.len()
    );
    assert!(page.to_pdf().unwrap().starts_with(b"%PDF"));

    let mut parameters = app.editor.document.model().project_links[&link_id]
        .parameters
        .clone();
    parameters.phase_map.insert(target, renovation);
    app.editor
        .command(
            "Map after roof demolition",
            Command::UpdateProjectLink {
                id: link_id,
                parameters,
            },
        )
        .unwrap();
    settle(&mut app);
    let context = app.editor.native_plan_context(view).unwrap();
    let after = app.project_link_drawing(context).unwrap().unwrap();
    assert!(after.diagnostics.is_empty());
    assert_eq!(after.lines, cabinet);
    assert_eq!(std::fs::read(source_path).unwrap(), source_bytes);
}

#[test]
fn linked_curtain_components_share_native_clipped_roles_and_mapped_phases() {
    let directory = tempfile::tempdir().unwrap();
    let source_path = directory.path().join("curtain.osb");
    let (model, mut curtain) = crate::curtain_test_support::fixture();
    let existing = model.existing_phase().unwrap();
    let renovation = model.latest_phase().unwrap();
    let level_z = model.levels[&curtain.parameters.level].parameters.elevation;
    curtain.parameters.normal_flip = true;
    let curtain_id = curtain.id();
    let components = curtain.parameters.resolve(&model).unwrap();
    let mut source = crate::Editor::new().unwrap();
    source.document = os_document::Document::from_model(model).unwrap();
    source
        .commands(
            "Source curtain phases",
            vec![
                Command::AddCurtainSystem(curtain.clone()),
                Command::SetElementLifecycle {
                    element: curtain_id,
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

    let (mut app, view) = sheet_tests::app_with_plan();
    let target = app.editor.document.model().latest_phase().unwrap();
    let mut parameters = app.editor.document.model().views[&view].parameters.clone();
    let plan = parameters.plan.as_mut().unwrap();
    plan.target_phase = Some(target);
    plan.phase_filter = PhaseFilter::ShowComplete;
    plan.visibility.walls = false;
    plan.crop = Some(os_model::PlanViewCrop {
        min: Point2::new(9.92, 3.4),
        max: Point2::new(10.12, 6.7),
    });
    let link = ProjectLink::new(
        "core.project_link",
        ProjectLinkParams {
            relative_path: "curtain.osb".into(),
            source_project: source.document.model().project.id(),
            source_sha256: os_model::sha256(&source_bytes),
            phase_map: BTreeMap::from([(target, existing)]),
            translation: [10., 3., 0.25],
            yaw: std::f64::consts::FRAC_PI_2,
            room_bounding: false,
            room_level_map: BTreeMap::new(),
        },
    );
    let link_id = link.id();
    app.opened_path = Some(directory.path().join("host.osb"));
    app.editor
        .commands(
            "Attach curtain with clipped plan",
            vec![
                Command::UpdateView {
                    id: view,
                    parameters,
                },
                Command::AddProjectLink(link),
            ],
        )
        .unwrap();
    settle(&mut app);

    let context = app.editor.native_plan_context(view).unwrap();
    let references = app.project_link_drawing(context).unwrap().unwrap();
    assert!(
        references.diagnostics.is_empty(),
        "{:?}",
        references.diagnostics
    );
    let mut placed = curtain.parameters.clone();
    placed.start = Point2::new(10., 3.);
    placed.end = Point2::new(10., 7.);
    let native =
        crate::plan::curtain_plan_lines(curtain_id, &placed, &components, level_z + 0.25, context)
            .unwrap();
    let shapes: Vec<_> = native
        .iter()
        .filter_map(|line| {
            os_render::plan::clip_detail_line(context, line.start, line.end)
                .unwrap()
                .map(|(a, b)| (a, b, line.role))
        })
        .collect();
    assert!(shapes.len() < native.len());
    assert_eq!(references.lines.len(), shapes.len());
    for (a, b, role) in shapes {
        assert!(references.lines.iter().any(|line| line.role == role
            && line.start.distance(a) < 1e-8
            && line.end.distance(b) < 1e-8));
    }
    use os_geometry::plan::PlanRole;
    for role in [PlanRole::Projected, PlanRole::Cut, PlanRole::Overhead] {
        assert!(
            references.lines.iter().any(|line| line.role == role),
            "{role:?}"
        );
    }
    let drawing = app.plans.drawing.as_ref().unwrap();
    assert_eq!(drawing.pick(context, Point2::new(10., 5.)).unwrap(), None);
    assert!(drawing.provider_lines(context).unwrap().is_empty());

    let mut sheet = SheetParams::new("L-08", "Linked curtain");
    sheet.viewports.push(SheetViewport {
        id: Id::new(),
        view,
        model_center_m: Point2::new(10., 5.),
        paper_center_mm: Point2::new(120., 110.),
        width_mm: 180.,
        height_mm: 130.,
        scale_denominator: 100.,
        detail_number: "1".into(),
        title_override: None,
    });
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    app.plans.cameras.insert(
        view,
        PlanCamera {
            center: Point2::new(10., 5.),
            pixels_per_metre: 50.,
        },
    );
    let output = ctx.run(
        sheet_tests::raw_input(egui::vec2(1000., 650.), 1.5, 0., vec![]),
        |ctx| app.plan_workspace(ctx),
    );
    assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
        egui::Shape::LineSegment { stroke, .. } if stroke.color.to_array()[..3] == REFERENCE_COLOR
    )));
    let page = app.sheet_page_for(&sheet).unwrap();
    let reference_marks: Vec<_> = page
        .marks()
        .iter()
        .filter_map(|mark| match &mark.kind {
            PaperMarkKind::Path {
                stroke: Some(stroke),
                ..
            } if [stroke.color.red, stroke.color.green, stroke.color.blue] == REFERENCE_COLOR => {
                Some(stroke)
            }
            _ => None,
        })
        .collect();
    assert_eq!(reference_marks.len(), references.lines.len());
    assert!(reference_marks.iter().any(|stroke| stroke.dashed));
    assert!(page.to_pdf().unwrap().starts_with(b"%PDF"));

    let mut parameters = app.editor.document.model().project_links[&link_id]
        .parameters
        .clone();
    parameters.phase_map.insert(target, renovation);
    app.editor
        .command(
            "Map after curtain demolition",
            Command::UpdateProjectLink {
                id: link_id,
                parameters,
            },
        )
        .unwrap();
    settle(&mut app);
    let context = app.editor.native_plan_context(view).unwrap();
    let after = app.project_link_drawing(context).unwrap().unwrap();
    assert!(after.diagnostics.is_empty());
    assert!(after.lines.is_empty());
    assert_eq!(std::fs::read(source_path).unwrap(), source_bytes);
}

#[test]
fn linked_cut_section_uses_mapped_openings_and_clipped_slab_voids() {
    let directory = tempfile::tempdir().unwrap();
    let source_path = directory.path().join("section-source.osb");
    let mut source = crate::Editor::new().unwrap();
    let model = source.document.model();
    let level = *model.levels.keys().next().unwrap();
    let existing = model.existing_phase().unwrap();
    let renovation = model.latest_phase().unwrap();
    let ring = |x0, y0, x1, y1| {
        vec![
            Point2::new(x0, y0),
            Point2::new(x1, y0),
            Point2::new(x1, y1),
            Point2::new(x0, y1),
        ]
    };
    let wall = os_model::Wall::new(
        os_walls::WALL_TYPE,
        os_model::WallParams {
            name: "Section host".into(),
            level,
            height: 3.1,
            thickness: 0.2,
            material: None,
            path: os_model::WallPath::Straight {
                start: Point2::new(0., 0.),
                end: Point2::new(6., 0.),
            },
        },
    );
    let window = os_model::Opening::new(
        "core.opening",
        os_model::OpeningParams {
            name: "Demolished window".into(),
            host: wall.id(),
            offset: 1.5,
            definition: os_model::OpeningDefinition::Legacy {
                kind: os_model::OpeningKind::Window,
                width: 2.,
                height: 1.1,
                sill: 1.,
            },
            hinge: Default::default(),
            swing: Default::default(),
            open_state: Default::default(),
            width_override: None,
            height_override: None,
            sill_override: None,
            pane_position_override: None,
            lite_side_override: None,
        },
    );
    let floor = os_model::Floor::new(
        "core.floor",
        os_model::FloorParams {
            name: "Section slab with opening".into(),
            level,
            material: None,
            boundary: ring(0., -2., 6., 2.),
            holes: vec![ring(2., -1., 4., 1.)],
            thickness: 0.2,
            top_offset: 0.1,
        },
    );
    let lifecycle = |element, demolished_in| Command::SetElementLifecycle {
        element,
        lifecycle: os_model::ElementLifecycle {
            created_in: existing,
            demolished_in,
        },
    };
    let (wall_id, window_id, floor_id) = (wall.id(), window.id(), floor.id());
    source
        .commands(
            "Source section elements",
            vec![
                Command::AddWall(wall),
                Command::AddOpening(window),
                Command::AddFloor(floor),
                lifecycle(wall_id, None),
                lifecycle(window_id, Some(renovation)),
                lifecycle(floor_id, None),
            ],
        )
        .unwrap();
    source.save(&source_path).unwrap();
    let source_bytes = std::fs::read(&source_path).unwrap();

    let (mut app, _) = sheet_tests::app_with_plan();
    let target = app.editor.document.model().latest_phase().unwrap();
    let mut settings =
        os_model::SectionViewSettings::new(Point2::new(10., 2.), Point2::new(10., 10.), 0.2, 3.);
    settings.phase = os_model::SectionPhase::Pinned { phase: target };
    settings.min_station = 1.5;
    settings.max_station = 6.5;
    let view = app
        .editor
        .create_section_view("Linked cut", app.active_level, settings)
        .unwrap();
    app.focus_plan(Some(view));
    let link = ProjectLink::new(
        "core.project_link",
        ProjectLinkParams {
            relative_path: "section-source.osb".into(),
            source_project: source.document.model().project.id(),
            source_sha256: os_model::sha256(&source_bytes),
            phase_map: BTreeMap::from([(target, existing)]),
            translation: [10., 3., 0.4],
            yaw: std::f64::consts::FRAC_PI_2,
            room_bounding: false,
            room_level_map: BTreeMap::new(),
        },
    );
    let link_id = link.id();
    app.opened_path = Some(directory.path().join("host.osb"));
    app.editor
        .command(
            "Attach a building section source",
            Command::AddProjectLink(link),
        )
        .unwrap();
    settle(&mut app);

    let context = app.editor.native_section_context(view).unwrap();
    let drawing = app.plans.drawing.as_ref().unwrap();
    let lines = drawing.section_reference_lines(context).unwrap().to_vec();
    let at_elevation = |line: &os_render::sheet::PlanReferenceLine, elevation: f64| {
        (line.start.y - elevation).abs() < 1e-7 && (line.end.y - elevation).abs() < 1e-7
    };
    let spans = |line: &os_render::sheet::PlanReferenceLine, a: f64, b: f64| {
        (line.start.x.min(line.end.x) - a).abs() < 1e-7
            && (line.start.x.max(line.end.x) - b).abs() < 1e-7
    };
    for (a, b) in [(1.5, 3.), (5., 6.5)] {
        assert!(
            lines
                .iter()
                .any(|line| at_elevation(line, 0.5) && spans(line, a, b))
        );
    }
    assert!(
        lines
            .iter()
            .any(|line| at_elevation(line, 1.4) && spans(line, 2.5, 4.5))
    );
    assert!(
        lines
            .iter()
            .all(|line| line.role == os_geometry::plan::PlanRole::Cut && !at_elevation(line, 3.))
    );
    let drawing = app.plans.drawing.as_ref().unwrap();
    assert_eq!(drawing.pick(context, Point2::new(2., 0.5)).unwrap(), None);

    let mut sheet = SheetParams::new("L-09", "Linked section");
    sheet.viewports.push(SheetViewport {
        id: Id::new(),
        view,
        model_center_m: Point2::new(4., 1.6),
        paper_center_mm: Point2::new(120., 110.),
        width_mm: 180.,
        height_mm: 130.,
        scale_denominator: 100.,
        detail_number: "1".into(),
        title_override: None,
    });
    let canvas = egui::Context::default();
    theme::apply(&canvas);
    app.plans.cameras.insert(
        view,
        PlanCamera {
            center: Point2::new(4., 1.6),
            pixels_per_metre: 40.,
        },
    );
    let output = canvas.run(
        sheet_tests::raw_input(egui::vec2(1000., 650.), 1.5, 0., vec![]),
        |ctx| app.plan_workspace(ctx),
    );
    assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
        egui::Shape::LineSegment { stroke, .. } if stroke.color.to_array()[..3] == REFERENCE_COLOR
    )));
    let page = app.sheet_page_for(&sheet).unwrap();
    assert_eq!(
        page.marks()
            .iter()
            .filter(|mark| matches!(&mark.kind,
                PaperMarkKind::Path { stroke: Some(stroke), .. }
                    if [stroke.color.red, stroke.color.green, stroke.color.blue] == REFERENCE_COLOR
            ))
            .count(),
        lines.len()
    );
    assert!(page.to_pdf().unwrap().starts_with(b"%PDF"));

    let mut parameters = app.editor.document.model().project_links[&link_id]
        .parameters
        .clone();
    parameters.phase_map.insert(target, renovation);
    app.editor
        .command(
            "Map after window demolition",
            Command::UpdateProjectLink {
                id: link_id,
                parameters: parameters.clone(),
            },
        )
        .unwrap();
    settle(&mut app);
    let context = app.editor.native_section_context(view).unwrap();
    let after = app
        .plans
        .drawing
        .as_ref()
        .unwrap()
        .section_reference_lines(context)
        .unwrap();
    assert!(!after.iter().any(|line| at_elevation(line, 1.4)));
    assert!(after.iter().any(|line| at_elevation(line, 0.5)));

    parameters.phase_map.clear();
    app.editor
        .command(
            "Remove the section phase map",
            Command::UpdateProjectLink {
                id: link_id,
                parameters,
            },
        )
        .unwrap();
    settle_section_error(&mut app, "No source mapping");
    assert!(
        app.sheet_page_for(&sheet)
            .unwrap_err()
            .to_string()
            .contains("No source mapping")
    );
    app.editor.undo().unwrap();
    settle(&mut app);
    assert!(app.sheet_page_for(&sheet).is_ok());
    assert_eq!(std::fs::read(source_path).unwrap(), source_bytes);
}

#[test]
fn linked_projected_section_solves_host_and_attachment_occlusion_together() {
    let directory = tempfile::tempdir().unwrap();
    let source_path = directory.path().join("projection-source.osb");
    let mut source = crate::Editor::new().unwrap();
    let source_model = source.document.model();
    let source_level = *source_model.levels.keys().next().unwrap();
    let source_phase = source_model.latest_phase().unwrap();
    let wall = |level, name: &str, a, b, y, height| {
        os_model::Wall::new(
            os_walls::WALL_TYPE,
            os_model::WallParams {
                name: name.into(),
                level,
                height,
                thickness: 0.2,
                material: None,
                path: os_model::WallPath::Straight {
                    start: Point2::new(a, y),
                    end: Point2::new(b, y),
                },
            },
        )
    };
    let clear_bay = wall(source_level, "Cut wall with open door", 13., 17., 0., 3.);
    let door = os_model::Opening::new(
        "core.opening",
        os_model::OpeningParams {
            name: "Open passage".into(),
            host: clear_bay.id(),
            offset: 1.,
            definition: os_model::OpeningDefinition::Legacy {
                kind: os_model::OpeningKind::Door,
                width: 2.,
                height: 2.2,
                sill: 0.,
            },
            hinge: Default::default(),
            swing: Default::default(),
            open_state: os_model::OpeningState::DoorAngle(90.),
            width_override: None,
            height_override: None,
            sill_override: None,
            pane_position_override: None,
            lite_side_override: None,
        },
    );
    source
        .commands(
            "Source projection geometry",
            vec![
                Command::AddWall(wall(
                    source_level,
                    "Behind host foreground",
                    1.,
                    3.,
                    -4.,
                    2.4,
                )),
                Command::AddWall(wall(
                    source_level,
                    "In front of host background",
                    5.,
                    7.,
                    -2.,
                    3.,
                )),
                Command::AddWall(wall(
                    source_level,
                    "Shared attachment identity",
                    9.,
                    11.,
                    -2.,
                    2.8,
                )),
                Command::AddWall(clear_bay),
                Command::AddOpening(door),
            ],
        )
        .unwrap();
    source.save(&source_path).unwrap();
    let source_bytes = std::fs::read(&source_path).unwrap();

    let (mut app, _) = sheet_tests::app_with_plan();
    let level = app.active_level;
    let target = app.editor.document.model().latest_phase().unwrap();
    let foreground = wall(level, "Host foreground", 0.9, 3.1, -2., 3.);
    let background = wall(level, "Host background", 5.1, 6.9, -4., 2.4);
    let through_door = wall(level, "Host visible through door", 13., 17., -3., 1.4);
    let (foreground_id, background_id, through_door_id) =
        (foreground.id(), background.id(), through_door.id());
    let mut settings =
        os_model::SectionViewSettings::new(Point2::new(0., 0.), Point2::new(18., 0.), -0.5, 4.);
    settings.mode = os_model::SectionDisplayMode::CutAndProjection;
    settings.phase = os_model::SectionPhase::Pinned { phase: target };
    settings.far_depth = 5.;
    let view = app
        .editor
        .create_section_view("Joint section projection", level, settings)
        .unwrap();
    app.focus_plan(Some(view));
    let attach = |translation| {
        ProjectLink::new(
            "core.project_link",
            ProjectLinkParams {
                relative_path: "projection-source.osb".into(),
                source_project: source.document.model().project.id(),
                source_sha256: os_model::sha256(&source_bytes),
                phase_map: BTreeMap::from([(target, source_phase)]),
                translation,
                yaw: 0.,
                room_bounding: false,
                room_level_map: BTreeMap::new(),
            },
        )
    };
    let first = attach([0., 0., 0.]);
    let second = attach([0., -0.75, 0.45]);
    let second_id = second.id();
    app.opened_path = Some(directory.path().join("host.osb"));
    app.editor
        .commands(
            "Host projection geometry and placed links",
            vec![
                Command::AddWall(foreground),
                Command::AddWall(background),
                Command::AddWall(through_door),
                Command::AddProjectLink(first),
                Command::AddProjectLink(second),
            ],
        )
        .unwrap();
    settle(&mut app);

    let context = app.editor.native_section_context(view).unwrap();
    let drawing = app
        .plans
        .drawing
        .as_ref()
        .expect("combined drawing should be ready");
    let host = drawing.provider_lines(context).unwrap();
    let references = drawing.section_reference_lines(context).unwrap();
    use os_geometry::plan::PlanRole;
    assert!(
        host.iter()
            .any(|line| line.entity == foreground_id && line.role == PlanRole::Projected)
    );
    assert!(!host.iter().any(|line| line.entity == background_id));
    assert!(
        !references
            .iter()
            .any(|line| line.role == PlanRole::Projected && line.start.x < 4.),
        "host foreground should obscure the linked background"
    );
    assert!(
        references
            .iter()
            .any(|line| line.role == PlanRole::Projected
                && (5. - 1e-7..=7. + 1e-7).contains(&line.start.x))
    );
    assert!(
        references
            .iter()
            .any(|line| line.role == PlanRole::Projected
                && (line.start.x - 9.).abs() < 1e-7
                && (line.start.y - 3.25).abs() < 1e-7
                && (line.end.y - 3.25).abs() < 1e-7)
    );
    assert!(
        !references
            .iter()
            .any(|line| line.role == PlanRole::Projected
                && (line.start.x - 9.).abs() < 1e-7
                && (line.end.x - 9.).abs() < 1e-7
                && (line.start.y.min(line.end.y) - 0.45).abs() < 1e-7)
    );
    let visible_through_door: Vec<_> = host
        .iter()
        .filter(|line| {
            line.entity == through_door_id
                && (line.start.y - 1.4).abs() < 1e-7
                && (line.end.y - 1.4).abs() < 1e-7
        })
        .collect();
    assert!(
        !visible_through_door.is_empty(),
        "door should reveal the host behind it"
    );
    assert!(visible_through_door.iter().all(|line| {
        line.start.x.min(line.end.x) >= 14. - 1e-7 && line.start.x.max(line.end.x) <= 16. + 1e-7
    }));
    assert!(references.iter().any(|line| line.role == PlanRole::Cut));
    assert!(!drawing.section_fills(context).unwrap().is_empty());
    assert_eq!(drawing.pick(context, Point2::new(10., 2.8)).unwrap(), None);
    let reference_count = references.len();

    let mut sheet = SheetParams::new("L-10", "Joint section projection");
    sheet.viewports.push(SheetViewport {
        id: Id::new(),
        view,
        model_center_m: Point2::new(9., 1.5),
        paper_center_mm: Point2::new(120., 110.),
        width_mm: 200.,
        height_mm: 130.,
        scale_denominator: 100.,
        detail_number: "1".into(),
        title_override: None,
    });
    let canvas = egui::Context::default();
    theme::apply(&canvas);
    app.plans.cameras.insert(
        view,
        PlanCamera {
            center: Point2::new(9., 1.5),
            pixels_per_metre: 26.,
        },
    );
    let output = canvas.run(
        sheet_tests::raw_input(egui::vec2(1000., 650.), 1.5, 0., vec![]),
        |ctx| app.plan_workspace(ctx),
    );
    assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
        egui::Shape::LineSegment { stroke, .. } if stroke.color.to_array()[..3] == REFERENCE_COLOR
    )));
    let page = app.sheet_page_for(&sheet).unwrap();
    assert_eq!(
        page.marks()
            .iter()
            .filter(|mark| matches!(&mark.kind,
                PaperMarkKind::Path { stroke: Some(stroke), .. }
                    if [stroke.color.red, stroke.color.green, stroke.color.blue] == REFERENCE_COLOR
            ))
            .count(),
        reference_count
    );
    assert!(page.to_pdf().unwrap().starts_with(b"%PDF"));

    let mut parameters = app.editor.document.model().project_links[&second_id]
        .parameters
        .clone();
    parameters.relative_path = "missing-projection-source.osb".into();
    app.editor
        .command(
            "Lose a projection source",
            Command::UpdateProjectLink {
                id: second_id,
                parameters,
            },
        )
        .unwrap();
    settle_section_error(&mut app, "missing-projection-source.osb");
    assert!(
        app.sheet_page_for(&sheet)
            .unwrap_err()
            .to_string()
            .contains("missing-projection-source.osb")
    );
    app.editor.undo().unwrap();
    settle(&mut app);
    assert!(app.sheet_page_for(&sheet).is_ok());
    assert_eq!(std::fs::read(source_path).unwrap(), source_bytes);
}

#[test]
fn linked_section_materials_keep_placed_hatch_anchors_in_both_modes() {
    let directory = tempfile::tempdir().unwrap();
    let source_path = directory.path().join("patterned-source.osb");
    let mut source = crate::Editor::new().unwrap();
    let source_model = source.document.model();
    let source_level = *source_model.levels.keys().next().unwrap();
    let source_phase = source_model.latest_phase().unwrap();
    let pattern = os_model::MaterialPattern::new(
        "core.material_pattern",
        os_model::MaterialPatternParams {
            name: "Source diagonal".into(),
            angle_degrees: 30.,
            spacing: 0.35,
            origin: [0.15, -1_000_000.0, 0.4],
        },
    );
    let source_color = [40, 100, 150];
    let host_color = [155, 60, 35];
    let material = |name: &str, color, cut_pattern| {
        os_model::Material::new(
            "core.material",
            os_model::MaterialParams {
                name: name.into(),
                color,
                density_kg_m3: 2000.,
                cut_pattern,
            },
        )
    };
    let source_material = material("Source fill", source_color, Some(pattern.id()));
    let source_material_id = source_material.id();
    let wall = |level, name: &str, start, end, height, material| {
        os_model::Wall::new(
            os_walls::WALL_TYPE,
            os_model::WallParams {
                name: name.into(),
                level,
                path: os_model::WallPath::Straight { start, end },
                height,
                thickness: 0.2,
                material: Some(material),
            },
        )
    };
    source
        .commands(
            "Patterned source wall",
            vec![
                Command::AddMaterialPattern(pattern),
                Command::AddMaterial(source_material),
                Command::AddWall(wall(
                    source_level,
                    "Source cut",
                    Point2::new(0., 0.),
                    Point2::new(3., 0.),
                    2.,
                    source_material_id,
                )),
            ],
        )
        .unwrap();
    source.save(&source_path).unwrap();
    let source_bytes = std::fs::read(&source_path).unwrap();

    let (mut app, _) = sheet_tests::app_with_plan();
    let level = app.active_level;
    let target = app.editor.document.model().latest_phase().unwrap();
    let mut host_material = material("Host cut", host_color, None);
    host_material.header.id = source_material_id;
    let host_material_id = host_material.id();
    app.opened_path = Some(directory.path().join("host.osb"));
    let attach = |y, z| {
        ProjectLink::new(
            "core.project_link",
            ProjectLinkParams {
                relative_path: "patterned-source.osb".into(),
                source_project: source.document.model().project.id(),
                source_sha256: os_model::sha256(&source_bytes),
                phase_map: BTreeMap::from([(target, source_phase)]),
                translation: [10., y, z],
                yaw: std::f64::consts::FRAC_PI_2,
                room_bounding: false,
                room_level_map: BTreeMap::new(),
            },
        )
    };
    app.editor
        .commands(
            "Place two patterned link instances and host mask",
            vec![
                Command::AddMaterial(host_material),
                Command::AddWall(wall(
                    level,
                    "Host cut over linked pattern",
                    Point2::new(10., 3.),
                    Point2::new(10., 4.),
                    1.3,
                    host_material_id,
                )),
                Command::AddProjectLink(attach(2., 0.25)),
                Command::AddProjectLink(attach(8., 0.6)),
            ],
        )
        .unwrap();

    let modes = [
        os_model::SectionDisplayMode::CutOnly,
        os_model::SectionDisplayMode::CutAndProjection,
    ];
    for mode in modes {
        let mut settings =
            os_model::SectionViewSettings::new(Point2::new(10., 0.), Point2::new(10., 14.), 0., 4.);
        settings.phase = os_model::SectionPhase::Pinned { phase: target };
        settings.mode = mode;
        let reversed = mode == os_model::SectionDisplayMode::CutAndProjection;
        if reversed {
            std::mem::swap(&mut settings.start, &mut settings.end);
        }
        let view = app
            .editor
            .create_section_view("Patterned linked cuts", level, settings)
            .unwrap();
        app.focus_plan(Some(view));
        settle(&mut app);
        let context = app.editor.native_section_context(view).unwrap();
        let drawing = app.plans.drawing.as_ref().unwrap();
        let fills = drawing.section_fills(context).unwrap();
        let hatches = drawing.section_hatches(context).unwrap();
        let linked_materials: std::collections::BTreeSet<_> = fills
            .iter()
            .filter_map(|fill| {
                (drawing.surface_color(fill.surface) == Some(source_color))
                    .then_some(fill.surface.material)
                    .flatten()
            })
            .collect();
        assert_eq!(linked_materials.len(), 2);
        assert!(!linked_materials.contains(&source_material_id));
        assert!(
            fills
                .iter()
                .any(|fill| fill.surface.material == Some(host_material_id)
                    && drawing.surface_color(fill.surface) == Some(host_color))
        );
        assert_eq!(
            hatches
                .iter()
                .filter_map(|hatch| hatch.surface.material)
                .collect::<std::collections::BTreeSet<_>>(),
            linked_materials
        );
        let (sin, cos) = 30f64.to_radians().sin_cos();
        for hatch in hatches {
            let from_first = if reversed {
                hatch.start.x > 7.
            } else {
                hatch.start.x < 6.
            };
            let (station, elevation) = if from_first {
                (2.15, 0.65)
            } else {
                (8.15, 1.0)
            };
            let station = if reversed { 14.0 - station } else { station };
            for p in [hatch.start, hatch.end] {
                let band = (-(p.x - station) * sin + (p.y - elevation) * cos) / 0.35;
                assert!((band - band.round()).abs() < 1e-7, "{mode:?} {hatch:?}");
            }
            let mid = Point2::new(
                (hatch.start.x + hatch.end.x) * 0.5,
                (hatch.start.y + hatch.end.y) * 0.5,
            );
            let mask_station = if reversed { 14.0 - mid.x } else { mid.x };
            assert!(!(mask_station > 3. + 1e-8 && mask_station < 4. - 1e-8 && mid.y < 1.3 - 1e-8));
        }

        let mut sheet = SheetParams::new("L-11", "Linked material hatches");
        sheet.viewports.push(SheetViewport {
            id: Id::new(),
            view,
            model_center_m: Point2::new(7., 2.),
            paper_center_mm: Point2::new(120., 110.),
            width_mm: 180.,
            height_mm: 130.,
            scale_denominator: 100.,
            detail_number: "1".into(),
            title_override: None,
        });
        let page = app.sheet_page_for(&sheet).unwrap();
        assert!(page.marks().iter().any(|mark| matches!(&mark.kind,
            PaperMarkKind::Path { fill: Some(color), .. }
                if [color.red, color.green, color.blue] == source_color
        )));
        assert_eq!(
            page.marks()
                .iter()
                .filter(|mark| matches!(&mark.kind,
                    PaperMarkKind::Path { stroke: Some(stroke), .. }
                        if stroke.width_mm == os_render::plan::SECTION_HATCH_WEIGHT_MM
                ))
                .count(),
            hatches.len()
        );
        assert!(page.to_pdf().unwrap().starts_with(b"%PDF"));
    }
    assert_eq!(std::fs::read(source_path).unwrap(), source_bytes);
}

#[test]
fn nested_project_link_composes_plan_split_and_section_placements() {
    let directory = tempfile::tempdir().unwrap();
    let host_path = directory.path().join("host.osb");
    let parent_path = directory.path().join("parent/A.osb");
    let leaf_path = directory.path().join("parent/refs/B.osb");
    std::fs::create_dir_all(leaf_path.parent().unwrap()).unwrap();

    let wall = |model: &os_model::Model, name: &str, start, end| {
        os_model::Wall::new(
            os_walls::WALL_TYPE,
            os_model::WallParams {
                name: name.into(),
                level: *model.levels.keys().next().unwrap(),
                path: os_model::WallPath::Straight { start, end },
                height: 3.,
                thickness: 0.2,
                material: None,
            },
        )
    };
    let mut leaf = Editor::new().unwrap();
    let leaf_model = leaf.document.model();
    let leaf_early = leaf_model.ordered_phases()[0].id();
    let leaf_late = leaf_model.latest_phase().unwrap();
    let early = wall(
        leaf_model,
        "Existing",
        Point2::new(0., 0.),
        Point2::new(4., 0.),
    );
    let late = wall(leaf_model, "New", Point2::new(0., 2.), Point2::new(4., 2.));
    let (early_id, late_id) = (early.id(), late.id());
    leaf.commands(
        "Leaf walls",
        vec![
            Command::AddWall(early),
            Command::AddWall(late),
            Command::SetElementLifecycle {
                element: early_id,
                lifecycle: os_model::ElementLifecycle {
                    created_in: leaf_early,
                    demolished_in: Some(leaf_late),
                },
            },
        ],
    )
    .unwrap();
    leaf.save(&leaf_path).unwrap();
    let archive = |path: &Path| os_model::sha256(&std::fs::read(path).unwrap());
    let leaf_digest = archive(&leaf_path);
    let link = |relative_path: &str, source_project, source_sha256, phase_map, translation, yaw| {
        ProjectLink::new(
            "core.project_link",
            ProjectLinkParams {
                relative_path: relative_path.into(),
                source_project,
                source_sha256,
                phase_map,
                translation,
                yaw,
                room_bounding: false,
                room_level_map: Default::default(),
            },
        )
    };

    let mut parent = Editor::new().unwrap();
    let parent_model = parent.document.model();
    let parent_early = parent_model.ordered_phases()[0].id();
    let parent_late = parent_model.latest_phase().unwrap();
    let parent_wall = wall(
        parent_model,
        "Direct",
        Point2::new(0., 0.),
        Point2::new(0., -2.),
    );
    let parent_wall_id = parent_wall.id();
    let mut commands = vec![
        Command::AddWall(parent_wall),
        Command::SetElementLifecycle {
            element: parent_wall_id,
            lifecycle: os_model::ElementLifecycle {
                created_in: parent_early,
                demolished_in: None,
            },
        },
    ];
    for y in [1., 7.] {
        let child = link(
            "refs/B.osb",
            leaf.document.model().project.id(),
            leaf_digest.clone(),
            BTreeMap::from([(parent_early, leaf_early), (parent_late, leaf_late)]),
            [2., y, 0.25],
            -std::f64::consts::FRAC_PI_2,
        );
        let id = child.id();
        commands.extend([
            Command::AddProjectLink(child),
            Command::SetProjectLinkAttachment {
                id,
                attachment: true,
            },
        ]);
    }
    commands.push(Command::AddProjectLink(link(
        "refs/missing-overlay.osb",
        Id::new(),
        "0".repeat(64),
        BTreeMap::new(),
        [0.; 3],
        0.,
    )));
    parent
        .commands("Save direct and propagating references", commands)
        .unwrap();
    parent.save(&parent_path).unwrap();

    let (mut app, floor) = sheet_tests::app_with_plan();
    let target = app.editor.document.model().latest_phase().unwrap();
    set_phase(&mut app.editor, floor, target, PhaseFilter::ShowComplete);
    let root = link(
        "parent/A.osb",
        parent.document.model().project.id(),
        archive(&parent_path),
        BTreeMap::from([(target, parent_early)]),
        [10., 5., 0.5],
        std::f64::consts::FRAC_PI_2,
    );
    let root_id = root.id();
    let mut remapped = root.parameters.clone();
    remapped.phase_map.insert(target, parent_late);
    app.editor
        .commands("Link parent", vec![Command::AddProjectLink(root)])
        .unwrap();
    app.editor.save(&host_path).unwrap();
    app.opened_path = Some(host_path.clone());
    app.focus_plan(Some(floor));
    app.plans.split = true;
    settle(&mut app);

    let floor_drawing = |app: &mut DesktopApp| {
        let context = app.editor.native_plan_context(floor).unwrap();
        app.project_link_drawing(context).unwrap()
    };
    let spans = |drawing: &crate::project_links::LinkDrawingLayer, y: f64| {
        let segments = drawing.lines.iter().filter_map(|line| {
            ((line.start.y - y).abs() < 0.11 && (line.end.y - y).abs() < 0.11)
                .then_some((line.start.x.min(line.end.x), line.start.x.max(line.end.x)))
        });
        let covers = |x| segments.clone().any(|(left, right)| left < x && right > x);
        (covers(5.), covers(11.))
    };
    let drawing = floor_drawing(&mut app).unwrap();
    assert!(drawing.diagnostics.is_empty(), "{:?}", drawing.diagnostics);
    assert_eq!(spans(&drawing, 7.), (true, true));
    assert_eq!(spans(&drawing, 9.), (false, false));

    app.refresh_project_link_layer();
    let layer = app.links.layer.as_ref().unwrap();
    assert!(layer.diagnostics.is_empty(), "{:?}", layer.diagnostics);
    let instances = layer
        .picks
        .iter()
        .filter_map(|(mesh, (instance, entity))| {
            if *entity != early_id {
                return None;
            }
            let minimum_z = layer.scene[mesh]
                .vertices
                .iter()
                .map(|v| v.z)
                .fold(f64::INFINITY, f64::min);
            assert!((minimum_z - 0.75).abs() < 1e-8);
            Some(*instance)
        })
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(instances.len(), 2);
    assert!(!instances.contains(&root_id));
    assert!(!layer.picks.values().any(|&(_, entity)| entity == late_id));

    app.editor
        .commands(
            "Remap parent",
            vec![Command::UpdateProjectLink {
                id: root_id,
                parameters: remapped,
            }],
        )
        .unwrap();
    settle(&mut app);
    let drawing = floor_drawing(&mut app).unwrap();
    assert_eq!(spans(&drawing, 7.), (false, false));
    assert_eq!(spans(&drawing, 9.), (true, true));
    app.editor.undo().unwrap();
    settle(&mut app);

    let mut section =
        os_model::SectionViewSettings::new(Point2::new(0., 7.), Point2::new(15., 7.), 0., 4.);
    section.phase = os_model::SectionPhase::Pinned { phase: target };
    section.mode = os_model::SectionDisplayMode::CutAndProjection;
    let section = app
        .editor
        .create_section_view("Nested cuts", app.active_level, section)
        .unwrap();
    app.focus_plan(Some(section));
    settle(&mut app);
    let context = app.editor.native_section_context(section).unwrap();
    let references = app
        .plans
        .drawing
        .as_ref()
        .unwrap()
        .section_reference_lines(context)
        .unwrap();
    for (left, right) in [(3., 7.), (9., 13.)] {
        assert!(
            references.iter().any(|line| {
                (line.start.x.min(line.end.x) - left).abs() < 1e-8
                    && (line.start.x.max(line.end.x) - right).abs() < 1e-8
            }),
            "expected nested cut at {left}–{right}: {references:?}"
        );
    }

    leaf.commands(
        "Change accepted source",
        vec![Command::AddWall(wall(
            leaf.document.model(),
            "Unaccepted",
            Point2::new(0., 1.),
            Point2::new(4., 1.),
        ))],
    )
    .unwrap();
    leaf.save(&leaf_path).unwrap();
    assert_ne!(archive(&leaf_path), leaf_digest);
    app.editor.open(&host_path).unwrap();
    app.plans.poll(&app.editor);
    app.focus_plan(Some(floor));
    settle(&mut app);
    let drawing = floor_drawing(&mut app).unwrap();
    assert_eq!(spans(&drawing, 7.), (false, false));
    assert_eq!(drawing.diagnostics.len(), 2, "{:?}", drawing.diagnostics);
    assert!(
        drawing
            .diagnostics
            .iter()
            .all(|error| error.contains("parent/A.osb")
                && error.contains("refs/B.osb")
                && error.contains("digest changed"))
    );
    assert!(
        drawing
            .lines
            .iter()
            .any(|line| (line.start.y - 5.).abs() < 0.11)
    );
    let mut sheet = SheetParams::new("L-N", "Nested links");
    sheet.viewports.push(SheetViewport {
        id: Id::new(),
        view: floor,
        model_center_m: Point2::new(8., 5.),
        paper_center_mm: Point2::new(106., 112.),
        width_mm: 180.,
        height_mm: 130.,
        scale_denominator: 100.,
        detail_number: "1".into(),
        title_override: None,
    });
    assert!(
        app.sheet_page_for(&sheet)
            .err()
            .unwrap()
            .to_string()
            .contains("refs/B.osb")
    );
    app.editor
        .commands(
            "Hide root",
            vec![Command::SetPlanHiddenProjectLinks {
                view: floor,
                hidden: std::collections::BTreeSet::from([root_id]),
            }],
        )
        .unwrap();
    settle(&mut app);
    assert!(floor_drawing(&mut app).is_none());
    assert!(app.sheet_page_for(&sheet).unwrap().to_pdf().is_ok());
}
