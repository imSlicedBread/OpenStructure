use os_core::Point2;
use os_document::Command;
use os_model::{
    Floor, FloorParams, Opening, OpeningDefinition, OpeningKind, OpeningParams,
    SectionViewSettings, ViewKind, Wall, WallParams,
};
use os_ui::Editor;

#[test]
fn cropped_roof_cut_skips_the_contour_of_a_stair_below_it() {
    use os_geometry::plan::PlanRole;
    use os_model::{Level, LevelParams, Roof, RoofParams, Stair, StairParams};

    let mut editor = Editor::new().unwrap();
    let ground = editor.document.model().levels.values().next().unwrap();
    let lower = ground.id();
    let upper = Level::new(
        "core.level",
        LevelParams {
            name: "Upper".into(),
            elevation: 2.0,
            building: ground.parameters.building,
        },
    );
    let stair = Stair::new(
        "core.stair",
        StairParams {
            name: "Lower stair".into(),
            lower_level: lower,
            upper_level: upper.id(),
            start: Point2::new(0.0, 0.0),
            end: Point2::new(4.0, 0.0),
            width: 1.0,
            riser_count: 8,
            structural_thickness: 0.2,
            material: None,
        },
    );
    let roof = Roof::new(
        "core.roof",
        RoofParams {
            name: "Lantern roof".into(),
            level: lower,
            material: None,
            boundary: vec![
                Point2::new(1.0, -1.0),
                Point2::new(3.0, -1.0),
                Point2::new(3.0, 1.0),
                Point2::new(1.0, 1.0),
            ],
            holes: Vec::new(),
            thickness: 0.2,
            top_offset: 16.0,
            slope_start: Point2::new(0.0, 0.0),
            slope_end: Point2::new(0.0, 1.0),
            rise_per_run: 0.2,
        },
    );
    let roof_id = roof.id();
    editor
        .commands(
            "Build roof and stair",
            vec![
                Command::AddLevel(upper),
                Command::AddStair(stair),
                Command::AddRoof(roof),
            ],
        )
        .unwrap();

    let start = Point2::new(2.0, -2.0);
    let end = Point2::new(2.0, 2.0);
    let roof_view = editor
        .create_section_view(
            "Roof crop",
            lower,
            SectionViewSettings::new(start, end, 14.6, 18.35),
        )
        .unwrap();
    let context = editor.native_section_context(roof_view).unwrap();
    let drawing = editor.native_drawing(roof_view).unwrap();
    let lines = drawing.provider_lines(context).unwrap();
    assert_eq!(lines.len(), 4);
    assert!(
        lines
            .iter()
            .all(|l| l.entity == roof_id && l.role == PlanRole::Cut)
    );
    let fills = drawing.section_fills(context).unwrap();
    assert!(!fills.is_empty());
    assert!(fills.iter().all(|f| f.entity == roof_id));

    let full_view = editor
        .create_section_view(
            "Roof and stair crop",
            lower,
            SectionViewSettings::new(start, end, -0.5, 18.35),
        )
        .unwrap();
    let error = editor.native_drawing(full_view).err().unwrap();
    assert!(
        error
            .to_string()
            .contains("open or non-manifold section contour")
    );
}

#[test]
fn linked_section_draws_native_wall_openings_floor_and_plan_marker() {
    let mut editor = Editor::new().unwrap();
    let level = *editor.document.model().levels.keys().next().unwrap();
    let plan = editor.create_floor_plan("Ground", level).unwrap();
    let wall = Wall::new(
        "org.openstructure.walls.wall",
        WallParams {
            name: "Section wall".into(),
            path: os_model::WallPath::Straight {
                start: Point2::new(0.0, 0.0),
                end: Point2::new(8.0, 0.0),
            },
            thickness: 0.2,
            height: 3.0,
            level,
            material: None,
        },
    );
    let wall_id = wall.id();
    let door = Opening::new(
        "core.opening",
        OpeningParams {
            open_state: Default::default(),
            width_override: None,
            height_override: None,
            sill_override: None,
            pane_position_override: None,
            lite_side_override: None,
            name: "Door".into(),
            host: wall_id,
            offset: 1.0,
            definition: OpeningDefinition::Legacy {
                kind: OpeningKind::Door,
                width: 0.9,
                height: 2.1,
                sill: 0.0,
            },
            hinge: Default::default(),
            swing: Default::default(),
        },
    );
    let window = Opening::new(
        "core.opening",
        OpeningParams {
            open_state: Default::default(),
            width_override: None,
            height_override: None,
            sill_override: None,
            pane_position_override: None,
            lite_side_override: None,
            name: "Window".into(),
            host: wall_id,
            offset: 4.0,
            definition: OpeningDefinition::Legacy {
                kind: OpeningKind::Window,
                width: 1.2,
                height: 1.2,
                sill: 1.0,
            },
            hinge: Default::default(),
            swing: Default::default(),
        },
    );
    let floor = Floor::new(
        "core.floor",
        FloorParams {
            name: "Section slab".into(),
            level,
            material: None,
            boundary: vec![
                Point2::new(0.0, -2.0),
                Point2::new(8.0, -2.0),
                Point2::new(8.0, 2.0),
                Point2::new(0.0, 2.0),
            ],
            holes: vec![vec![
                Point2::new(3.0, -1.0),
                Point2::new(5.0, -1.0),
                Point2::new(5.0, 1.0),
                Point2::new(3.0, 1.0),
            ]],
            thickness: 0.2,
            top_offset: 0.0,
        },
    );
    let floor_id = floor.id();
    let window_id = window.id();
    let door_id = door.id();
    editor
        .document
        .execute(
            "Author sectioned building elements",
            vec![
                Command::AddWall(wall),
                Command::AddOpening(door),
                Command::AddOpening(window),
                Command::AddFloor(floor),
            ],
        )
        .unwrap();

    let settings =
        SectionViewSettings::new(Point2::new(0.0, 0.0), Point2::new(8.0, 0.0), -0.5, 4.0);
    let section = editor.create_section_view("A", level, settings).unwrap();
    let model_before = editor.document.model().clone();
    let context = editor.native_section_context(section).unwrap();
    let drawing = editor.native_drawing(section).unwrap();
    let cut_lines = drawing.provider_lines(context).unwrap();
    assert!(cut_lines.iter().any(|line| line.entity == wall_id));
    assert!(cut_lines.iter().any(|line| line.entity == floor_id));
    assert!(cut_lines.iter().any(|line| line.entity == window_id));
    assert!(cut_lines.iter().any(|line| line.entity == door_id));
    assert!(
        cut_lines
            .iter()
            .all(|line| line.role == os_geometry::plan::PlanRole::Cut)
    );

    let wall_lines: Vec<_> = cut_lines
        .iter()
        .filter(|line| line.entity == wall_id)
        .collect();
    let has_vertical = |station: f64, bottom: f64, top: f64| {
        wall_lines.iter().any(|line| {
            (line.start.x - station).abs() < 1e-7
                && (line.end.x - station).abs() < 1e-7
                && (line.start.y.min(line.end.y) - bottom).abs() < 1e-7
                && (line.start.y.max(line.end.y) - top).abs() < 1e-7
        })
    };
    assert!(has_vertical(1.0, 0.0, 2.1), "door jamb contour missing");
    assert!(has_vertical(1.9, 0.0, 2.1), "door jamb contour missing");
    assert!(has_vertical(4.0, 1.0, 2.2), "window reveal contour missing");
    assert!(has_vertical(5.2, 1.0, 2.2), "window reveal contour missing");
    assert!(
        wall_lines
            .iter()
            .any(|line| { (line.start.y - 1.0).abs() < 1e-7 && (line.end.y - 1.0).abs() < 1e-7 })
    );
    assert!(
        wall_lines
            .iter()
            .any(|line| { (line.start.y - 2.2).abs() < 1e-7 && (line.end.y - 2.2).abs() < 1e-7 })
    );
    let floor_lines: Vec<_> = cut_lines
        .iter()
        .filter(|line| line.entity == floor_id)
        .collect();
    let on_elevation = |start: f64, end: f64, elevation: f64| {
        floor_lines.iter().any(|line| {
            (line.start.y - elevation).abs() < 1e-7
                && (line.end.y - elevation).abs() < 1e-7
                && (line.start.x.min(line.end.x) - start).abs() < 1e-7
                && (line.start.x.max(line.end.x) - end).abs() < 1e-7
        })
    };
    assert!(
        on_elevation(0.0, 3.0, 0.0),
        "slab cut should reach the void"
    );
    assert!(
        on_elevation(5.0, 8.0, 0.0),
        "slab cut should resume past the void"
    );
    assert!(!floor_lines.iter().any(|line| {
        (line.start.y - 0.0).abs() < 1e-7
            && (line.end.y - 0.0).abs() < 1e-7
            && line.start.x.min(line.end.x) < 3.0
            && line.start.x.max(line.end.x) > 5.0
    }));
    for x in [3.0, 5.0] {
        assert!(
            floor_lines.iter().any(|line| {
                (line.start.x - x).abs() < 1e-7
                    && (line.end.x - x).abs() < 1e-7
                    && (line.start.y.min(line.end.y) + 0.2).abs() < 1e-7
                    && line.start.y.max(line.end.y).abs() < 1e-7
            }),
            "opening side at station {x} must appear in section"
        );
    }
    assert_eq!(editor.document.model(), &model_before);

    let plan_context = editor.native_plan_context(plan).unwrap();
    let plan_drawing = editor.native_drawing(plan).unwrap();
    let marker: Vec<_> = plan_drawing
        .provider_lines(plan_context)
        .unwrap()
        .iter()
        .filter(|line| line.entity == section)
        .collect();
    assert_eq!(marker.len(), 6);
    assert!(editor.document.model().views[&section].parameters.kind == ViewKind::Section);

    // Transverse through the clear window aperture, away from the slab hole's
    // boundary. Section X is world Y + 1; the wall is 200 mm, pane 25 mm thick.
    let transverse = editor
        .create_section_view(
            "Window cut",
            level,
            SectionViewSettings::new(Point2::new(4.6, -1.), Point2::new(4.6, 1.), -0.5, 4.),
        )
        .unwrap();
    let context = editor.native_section_context(transverse).unwrap();
    let drawing = editor.native_drawing(transverse).unwrap();
    let lines = drawing.provider_lines(context).unwrap();
    let pane: Vec<_> = lines.iter().filter(|l| l.entity == window_id).collect();
    assert_eq!(pane.len(), 4);
    let expected = [
        Point2::new(0.9875, 1.),
        Point2::new(1.0125, 1.),
        Point2::new(1.0125, 2.2),
        Point2::new(0.9875, 2.2),
    ];
    for i in 0..4 {
        let (a, b) = (expected[i], expected[(i + 1) % 4]);
        assert!(
            pane.iter()
                .any(|l| (l.start.distance(a) < 1e-8 && l.end.distance(b) < 1e-8)
                    || (l.start.distance(b) < 1e-8 && l.end.distance(a) < 1e-8))
        );
    }
    let host: Vec<_> = lines.iter().filter(|l| l.entity == wall_id).collect();
    for elevation in [1., 2.2] {
        assert!(host.iter().any(|l| (l.start.y - elevation).abs() < 1e-8
            && (l.end.y - elevation).abs() < 1e-8
            && (l.start.x.min(l.end.x) - 0.9).abs() < 1e-8
            && (l.start.x.max(l.end.x) - 1.1).abs() < 1e-8));
    }
    assert!(
        host.iter()
            .all(|l| l.start.y.max(l.end.y) <= 1. + 1e-8 || l.start.y.min(l.end.y) >= 2.2 - 1e-8),
        "wall must remain absent through the filling"
    );
}
