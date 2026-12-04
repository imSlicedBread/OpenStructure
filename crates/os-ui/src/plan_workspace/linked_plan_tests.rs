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
            "linked plan sources did not settle"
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
    let references = app.project_link_plan(context).unwrap().unwrap();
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
}
