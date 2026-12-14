use os_core::Point2;
use os_document::Command;
use os_model::*;
use os_ui::Editor;
use std::f64::consts::PI;

fn fixture() -> (Editor, os_core::Id, os_core::Id, os_core::Id) {
    let mut e = Editor::new().unwrap();
    let level = *e.document.model().levels.keys().next().unwrap();
    let view = e.create_floor_plan("Arcs", level).unwrap();
    let wall = Wall::new(
        "org.openstructure.walls.wall",
        WallParams {
            name: "Arc".into(),
            path: WallPath::CircularArc {
                center: Point2::default(),
                radius: 4.0,
                start_angle_rad: 0.0,
                signed_sweep_rad: PI,
            },
            thickness: 0.2,
            height: 3.0,
            level,
            material: None,
        },
    );
    let id = wall.id();
    e.command("Arc", Command::AddWall(wall)).unwrap();
    (e, level, view, id)
}

#[test]
fn arc_plan_pick_analytic_snaps_crop_range_visibility_and_section_sheet() {
    let (mut e, level, view, id) = fixture();
    let context = e.native_plan_context(view).unwrap();
    let drawing = e.native_wall_plan(view).unwrap();
    let camera = os_render::plan::PlanCamera {
        center: Point2::new(0.0, 2.0),
        pixels_per_metre: 50.0,
    };
    let viewport = [800.0, 600.0];
    let top = Point2::new(0.0, 4.0);
    assert_eq!(
        drawing
            .pick_screen(
                context,
                camera,
                viewport,
                camera.project(top, viewport).unwrap(),
                0.1
            )
            .unwrap(),
        Some(id)
    );
    assert_ne!(
        drawing
            .pick_screen(
                context,
                camera,
                viewport,
                camera.project(Point2::default(), viewport).unwrap(),
                0.1
            )
            .unwrap(),
        Some(id)
    );
    for (p, kind) in [
        (
            Point2::new(4.0, 0.0),
            os_render::snapping::SnapKind::Endpoint,
        ),
        (top, os_render::snapping::SnapKind::Midpoint),
        (
            Point2::new(2.0, 12.0f64.sqrt()),
            os_render::snapping::SnapKind::Nearest,
        ),
    ] {
        let q = os_render::snapping::SnapQuery {
            camera,
            viewport,
            pointer: camera.project(p, viewport).unwrap(),
            radius_pixels: 12.0,
            endpoints: kind == os_render::snapping::SnapKind::Endpoint,
            midpoints: kind == os_render::snapping::SnapKind::Midpoint,
            intersections: false,
            perpendicular_from: None,
            nearest: true,
            axis_extensions: false,
            exclude_entity: None,
        };
        let snap = drawing
            .snap(context, q)
            .unwrap()
            .candidate(context, q)
            .unwrap()
            .unwrap();
        assert_eq!(snap.kind, kind);
        assert!(snap.point.distance(p) < 1e-10);
    }
    let section = e
        .create_section_view(
            "Arc cut",
            level,
            SectionViewSettings::new(Point2::new(1.0, -1.0), Point2::new(1.0, 5.0), -0.5, 4.0),
        )
        .unwrap();
    let section_context = e.native_section_context(section).unwrap();
    let cut = e.native_drawing(section).unwrap();
    assert!(
        cut.provider_lines(section_context)
            .unwrap()
            .iter()
            .any(|l| l.entity == id)
    );
    // Regenerate plan context after the section-view transaction.
    let context = e.native_plan_context(view).unwrap();
    let drawing = e.native_wall_plan(view).unwrap();
    let page = os_render::sheet::compose_view_sheet(
        os_render::sheet::PaperSheetInfo {
            width_mm: 420.0,
            height_mm: 297.0,
            number: "A1",
            name: "Arc",
        },
        "Plan",
        os_render::sheet::PaperViewport {
            center_mm: Point2::new(210.0, 130.0),
            width_mm: 360.0,
            height_mm: 220.0,
            model_center_m: Point2::new(0.0, 2.0),
            scale_denominator: 100.0,
        },
        context,
        &drawing,
    )
    .unwrap();
    assert!(page.marks().len() > 20);
    assert!(page.to_pdf().unwrap().starts_with(b"%PDF"));
    let initial = e.document.model().views[&view].parameters.plan.unwrap();
    for mode in 0..3 {
        let mut settings = initial;
        match mode {
            0 => settings.visibility.walls = false,
            1 => {
                settings.crop = Some(PlanViewCrop {
                    min: Point2::new(-1.0, -1.0),
                    max: Point2::new(1.0, 1.0),
                })
            }
            _ => {
                settings.range.top = 8.0;
                settings.range.cut = 7.0;
                settings.range.bottom = 6.0;
                settings.range.depth = 5.0;
            }
        }
        e.update_floor_plan(view, "Arcs", level, settings).unwrap();
        let context = e.native_plan_context(view).unwrap();
        assert!(
            !e.native_wall_plan(view)
                .unwrap()
                .items(context)
                .unwrap()
                .iter()
                .any(|i| i.entity == id)
        );
    }
}

#[test]
fn arc_snaps_follow_the_active_view_basis_and_disappear_with_the_source() {
    use os_render::snapping::{SnapKind, SnapQuery, SnapRequest};
    let (mut e, level, view, id) = fixture();
    let mut settings = e.document.model().views[&view].parameters.plan.unwrap();
    settings.basis.origin = Point2::new(12., -3.);
    settings.basis.rotation = 0.37;
    e.update_floor_plan(view, "Arcs", level, settings).unwrap();
    let c = e.native_plan_context(view).unwrap();
    let drawing = e.native_wall_plan(view).unwrap();
    let center = c.basis.world_to_plane(Point2::default()).unwrap();
    let camera = os_render::plan::PlanCamera {
        center,
        pixels_per_metre: 50.,
    };
    let viewport = [800., 600.];
    let anchor = c.basis.world_to_plane(Point2::new(5., 0.)).unwrap();
    let tangent = c.basis.world_to_plane(Point2::new(3.2, 2.4)).unwrap();
    let request = |p| SnapRequest {
        query: SnapQuery {
            camera,
            viewport,
            pointer: camera.project(p, viewport).unwrap(),
            radius_pixels: 12.,
            endpoints: true,
            midpoints: true,
            intersections: true,
            perpendicular_from: None,
            nearest: true,
            axis_extensions: false,
            exclude_entity: None,
        },
        centers: true,
        quadrants: true,
        tangent_from: Some(anchor),
    };
    for (p, kind) in [
        (center, SnapKind::Center),
        (Point2::new(center.x, center.y + 4.), SnapKind::Quadrant),
        (tangent, SnapKind::Tangent),
    ] {
        let q = request(p);
        let hit = drawing
            .snap(c, q)
            .unwrap()
            .candidate(c, q)
            .unwrap()
            .unwrap();
        assert_eq!((hit.entity, hit.kind), (id, kind));
        assert!(hit.point.distance(p) < 1e-10);
    }
    settings.visibility.walls = false;
    e.update_floor_plan(view, "Arcs", level, settings).unwrap();
    let new = e.native_plan_context(view).unwrap();
    let q = request(center);
    assert!(drawing.snap(new, q).is_err());
    let hidden = e.native_wall_plan(view).unwrap();
    assert!(
        hidden
            .snap(new, q)
            .unwrap()
            .candidate(new, q)
            .unwrap()
            .is_none()
    );
}

#[test]
fn arc_openings_are_hosted_while_joins_and_invalid_properties_fail_without_mutation() {
    let (mut e, level, view, id) = fixture();
    let second = Wall::new(
        "org.openstructure.walls.wall",
        WallParams {
            name: "Straight".into(),
            path: WallPath::Straight {
                start: Point2::new(4.0, 0.0),
                end: Point2::new(6.0, 0.0),
            },
            thickness: 0.2,
            height: 3.0,
            level,
            material: None,
        },
    );
    let second_id = second.id();
    e.command("Straight", Command::AddWall(second)).unwrap();
    let door = Opening::new(
        "core.opening",
        OpeningParams {
            open_state: Default::default(),
            name: "Door".into(),
            host: id,
            offset: 1.0,
            definition: OpeningDefinition::Legacy {
                kind: OpeningKind::Door,
                width: 0.9,
                height: 2.1,
                sill: 0.0,
            },
            hinge: Default::default(),
            swing: Default::default(),
            width_override: None,
            height_override: None,
            sill_override: None,
            pane_position_override: None,
            lite_side_override: None,
        },
    );
    let door_id = door.id();
    e.command("Curved door", Command::AddOpening(door)).unwrap();
    let window = Opening::new(
        "core.opening",
        OpeningParams {
            open_state: Default::default(),
            name: "Window".into(),
            host: id,
            offset: 3.0,
            definition: OpeningDefinition::Legacy {
                kind: OpeningKind::Window,
                width: 1.2,
                height: 1.2,
                sill: 0.9,
            },
            hinge: Default::default(),
            swing: Default::default(),
            width_override: None,
            height_override: None,
            sill_override: None,
            pane_position_override: None,
            lite_side_override: None,
        },
    );
    let window_id = window.id();
    e.command("Curved window", Command::AddOpening(window))
        .unwrap();

    let model = e.document.model();
    assert_eq!(model.openings.len(), 2);
    let native = os_geometry::walls::NativeWall::from_model(model, id).unwrap();
    let gross = model.walls[&id].parameters.length() * 0.25 * 3.0;
    assert!(native.net_volume().unwrap() < gross);
    assert!(native.mesh().unwrap().signed_volume() < gross);
    let context = e.native_plan_context(view).unwrap();
    let drawing = e.native_wall_plan(view).unwrap();
    let lines = drawing.provider_lines(context).unwrap();
    assert!(lines.iter().any(|line| line.entity == door_id));
    assert!(lines.iter().any(|line| line.entity == window_id));

    let before = e.document.model().clone();
    let history = e.document.history_stats();
    let join = WallJoin::new(
        "core.wall_join",
        WallJoinParams::Butt {
            a: WallAnchor {
                wall: id,
                endpoint: WallEndpoint::Start,
            },
            b: WallAnchor {
                wall: second_id,
                endpoint: WallEndpoint::Start,
            },
        },
    );
    assert!(
        e.command("Invalid join", Command::AddWallJoin(join))
            .unwrap_err()
            .to_string()
            .contains("straight")
    );
    let mut parameters = before.walls[&id].parameters.clone();
    if let WallPath::CircularArc { radius, .. } = &mut parameters.path {
        *radius = 0.05;
    }
    assert!(
        e.command("Invalid radius", Command::UpdateWall { id, parameters })
            .is_err()
    );
    assert_eq!(e.document.model(), &before);
    assert_eq!(e.document.history_stats(), history);
}
