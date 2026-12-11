use super::*;
use std::collections::BTreeSet;
use std::f64::consts::{FRAC_PI_4, PI};

fn turned(point: Point2, angle: f64) -> Point2 {
    let (s, c) = angle.sin_cos();
    p(c * point.x - s * point.y, s * point.x + c * point.y)
}

fn roof(
    a: &mut Assembly,
    level: Id,
    material: Id,
    params: (&str, Vec<Point2>, Point2, Point2, f64, f64),
) {
    let (name, boundary, slope_start, slope_end, top_offset, rise_per_run) = params;
    a.commands.push(Command::AddRoof(Roof::new(
        "core.roof",
        RoofParams {
            name: name.into(),
            level,
            material: Some(material),
            boundary,
            holes: Vec::new(),
            thickness: 0.16,
            slope_start,
            slope_end,
            top_offset,
            rise_per_run,
        },
    )));
}

fn court_shelter(a: &mut Assembly, level: Id, glass: Id, copper: Id, oak: Id) {
    for sign in [-1.0_f64, 1.0] {
        let plane = RoofPlane {
            level,
            origin: p(0.0, 0.0),
            elevation: 2.76,
            gradient: p(0.012, 0.16 * sign),
        };
        let span = |y0: f64, y1: f64| ((sign * y0).min(sign * y1), (sign * y0).max(sign * y1));
        let (lo, hi) = span(0.09, 1.90);
        for bay in 0..4 {
            let x = -2.60 + 1.30 * f64::from(bay);
            plane.panel(
                a,
                &format!("Court canopy / pane {sign} {}", bay + 1),
                glass,
                [x + 0.035, lo, x + 1.265, hi],
                vec![],
                (0.0, 0.032),
            );
        }
        for j in 0..=4 {
            let x = -2.60 + 1.30 * f64::from(j);
            plane.panel(
                a,
                &format!("Court canopy / copper rafter {sign} {j}"),
                copper,
                [x - 0.035, lo, x + 0.035, hi],
                vec![],
                (0.0, 0.105),
            );
        }
        let (lo, hi) = span(1.90, 1.99);
        plane.panel(
            a,
            "Court canopy / eave",
            copper,
            [-2.635, lo, 2.635, hi],
            vec![],
            (0.0, 0.11),
        );
        let (lo, hi) = span(1.55, 1.71);
        plane.panel(
            a,
            "Court canopy / oak bearing rail",
            oak,
            [-2.635, lo, 2.635, hi],
            vec![],
            (-0.105, 0.15),
        );
        for x in [-2.60, 2.60] {
            a.commands.push(Command::AddColumn(Column::new(
                "core.column",
                ColumnParams {
                    name: "Court canopy / oak post".into(),
                    level,
                    center: p(x, sign * 1.63),
                    base_offset: 0.0,
                    width: 0.16,
                    depth: 0.16,
                    height: plane.height(x, sign * 1.63) - 0.255,
                    material: Some(oak),
                },
            )));
        }
    }
    let valley = RoofPlane {
        level,
        origin: p(0.0, 0.0),
        elevation: 2.67,
        gradient: p(0.012, 0.0),
    };
    let chain_x = -3.04;
    let gutter_west = chain_x - 0.10;
    valley.panel(
        a,
        "Court canopy / valley outlet",
        copper,
        [gutter_west, -0.09, 2.635, 0.09],
        vec![rectangle(-3.085, -0.046, -2.995, 0.046)],
        (0.0, 0.025),
    );
    for y in [-0.10, 0.08] {
        valley.panel(
            a,
            "Court canopy / gutter upstand",
            copper,
            [gutter_west, y, 2.635, y + 0.02],
            vec![],
            (0.105, 0.13),
        );
    }
    for x in [gutter_west, 2.615] {
        valley.panel(
            a,
            "Court canopy / gutter stop end",
            copper,
            [x, -0.08, x + 0.02, 0.08],
            vec![],
            (0.105, 0.105),
        );
    }
    a.commands.push(Command::AddColumn(Column::new(
        "core.column",
        ColumnParams {
            name: "Court canopy / rain chain".into(),
            level,
            center: p(chain_x, 0.0),
            base_offset: 0.06,
            width: 0.018,
            depth: 0.018,
            height: valley.height(chain_x, 0.0) - 0.06,
            material: Some(copper),
        },
    )));
    let slots = (0..5)
        .map(|n| {
            let y = -0.20 + 0.09 * f64::from(n);
            rectangle(-3.29, y, -2.79, y + 0.04)
        })
        .collect();
    for (name, holes, top_offset) in [
        ("Court catch basin grate", slots, 0.0),
        ("Court catch basin invert", vec![], -0.17),
    ] {
        a.commands.push(Command::AddFloor(Floor::new(
            "core.floor",
            FloorParams {
                name: name.into(),
                level,
                material: Some(copper),
                boundary: rectangle(-3.38, -0.34, -2.70, 0.34),
                holes,
                top_offset,
                thickness: 0.03,
            },
        )));
    }
}

pub(super) fn mews(a: &mut Assembly, level: Id) {
    let chalk = a.material("Pale board-formed concrete", 2320.0, [221, 207, 179]);
    let copper = a.material("Verdigris standing seam", 8900.0, [86, 144, 129]);
    let wood = a.material("Smoked oak", 690.0, [116, 79, 55]);
    let glass = a.material("Water green glazing", 2490.0, [153, 192, 184]);
    let pavers = a.material("Clay court pavers", 1920.0, [180, 141, 108]);
    let octagon = |apothem: f64| {
        let r = apothem / (PI / 8.0).cos();
        (0..8)
            .map(|i| turned(p(r, 0.0), PI / 8.0 + f64::from(i) * FRAC_PI_4))
            .collect()
    };
    a.slab(
        "Eight-sided court walk",
        level,
        octagon(13.2),
        vec![octagon(4.85)],
        chalk,
    );
    a.slab(
        "Flush clay-paved work court",
        level,
        octagon(4.85),
        vec![rectangle(-3.38, -0.34, -2.70, 0.34)],
        pavers,
    );
    // The approach meets the two faces on either side of the octagon vertex.
    let turn = PI / 8.0;
    let vertex = 13.2 / turn.cos();
    let shoulder = vertex - 1.1 * turn.tan();
    let apron = [
        p(-1.1, -shoulder),
        p(-1.1, -vertex - 2.6),
        p(1.1, -vertex - 2.6),
        p(1.1, -shoulder),
        p(0.0, -vertex),
    ];
    a.slab(
        "Arrival apron",
        level,
        apron.map(|v| turned(v, turn)).to_vec(),
        vec![],
        pavers,
    );
    let tabletop = joinery_type(a, "Oak worktop", [3.0, 1.05, 0.08], wood);
    court_shelter(a, level, glass, copper, wood);
    let trestle = joinery_type(a, "Worktable trestle", [0.14, 0.72, 0.68], chalk);
    joinery(
        a,
        "Shared court worktable",
        level,
        tabletop,
        p(0.0, 0.0),
        0.68,
        0.0,
    );
    for x in [-0.94, 0.94] {
        joinery(
            a,
            "Court table trestle",
            level,
            trestle,
            p(x, 0.0),
            0.0,
            0.0,
        );
    }
    let seat = joinery_type(a, "Oak seat", [2.8, 0.46, 0.09], wood);
    let foot = joinery_type(a, "Stone bench foot", [0.22, 0.35, 0.36], chalk);
    for y in [-0.96, 0.96] {
        joinery(a, "Court bench seat", level, seat, p(0.0, y), 0.36, 0.0);
        for x in [-0.95, 0.95] {
            joinery(a, "Court bench foot", level, foot, p(x, y), 0.0, 0.0);
        }
    }
    let mut surround = OpeningFamily {
        frame_material: Some(wood),
        panel_material: Some(glass),
        frame_width: 0.055,
        ..Default::default()
    };
    for (name, z, depth) in [
        ("Projecting oak sill", 0.0, 0.34),
        ("Oak window hood", 0.955, 0.50),
    ] {
        let mut member = OpeningExtrusion::new(name);
        member.attachment = OpeningAttachment::OpeningFixed;
        member.profile = rectangle(0.0, z, 1.0, z + 0.045);
        member.normal_offset = -0.11 - depth / 2.0;
        member.depth = depth;
        member.material = Some(wood);
        surround.extrusions.push(member);
    }
    let window = OpeningType::new(
        "core.opening_type",
        OpeningTypeParams {
            name: "Studio sliding work light".into(),
            kind: OpeningKind::Window,
            width: 3.45,
            height: 1.48,
            sill: 0.83,
            window_operation: WindowOperation::Sliding,
            pane_position: WindowPanePosition::Center,
            family: surround,
        },
    );
    let work_light = window.id();
    a.commands.push(Command::AddOpeningType(window));
    let door = a.opening_type(
        "Court entry",
        OpeningKind::Door,
        [1.15, 2.32, 0.0],
        WindowOperation::Fixed,
        wood,
        chalk,
    );
    let corners = rectangle(-2.4, -12.55, 2.4, -8.3);
    let mut roots = Vec::new();
    for j in 0..4 {
        roots.push(a.wall(
            &format!("Studio wall {}", j + 1),
            level,
            straight(corners[j], corners[(j + 1) % 4]),
            2.96,
            chalk,
        ));
    }
    a.opening(
        "Court door",
        roots[2],
        0.58,
        door,
        OpeningState::DoorAngle(32.0),
    );
    a.opening(
        "Work light",
        roots[0],
        0.675,
        work_light,
        OpeningState::SlidingFraction(0.32),
    );
    let side = a.opening_type(
        "Return light",
        OpeningKind::Window,
        [1.8, 1.25, 1.05],
        WindowOperation::Casement,
        glass,
        wood,
    );
    a.opening(
        "Return light",
        roots[1],
        1.25,
        side,
        OpeningState::CasementAngle(14.0),
    );
    let bench = joinery_type(a, "Studio drawing bench", [3.26, 0.74, 0.06], wood);
    let pedestal = joinery_type(a, "Flat-file pedestal", [0.76, 0.63, 0.70], chalk);
    let tray = joinery_type(a, "Flat-file drawer face", [0.69, 0.022, 0.135], wood);
    for i in 0..8 {
        let angle = f64::from(i) * FRAC_PI_4;
        let at = |x, y| turned(p(x, y), angle);
        joinery(
            a,
            &format!("Studio {} drawing bench", i + 1),
            level,
            bench,
            at(0.0, -12.05),
            0.70,
            angle,
        );
        for x in [-1.2, 1.2] {
            joinery(
                a,
                "Studio flat-file pedestal",
                level,
                pedestal,
                at(x, -12.05),
                0.0,
                angle,
            );
            for n in 0..4 {
                joinery(
                    a,
                    "Studio flat-file drawer",
                    level,
                    tray,
                    at(x, -11.724),
                    0.06 + 0.16 * f64::from(n),
                    angle,
                );
            }
        }
        roof(
            a,
            level,
            chalk,
            (
                &format!("Studio {} ceiling deck", i + 1),
                corners.iter().map(|pt| at(pt.x, pt.y)).collect(),
                at(0.0, -10.0),
                at(0.0, -9.0),
                3.12,
                0.0,
            ),
        );
        for sign in [-1.0, 1.0] {
            let eave = 2.72 * sign;
            roof(
                a,
                level,
                copper,
                (
                    &format!("Studio {} roof {sign:+}", i + 1),
                    vec![
                        at(0.0, -12.92),
                        at(eave, -12.92),
                        at(eave, -6.85),
                        at(0.0, -6.85),
                    ],
                    at(eave, -9.0),
                    at(0.0, -9.0),
                    3.12,
                    0.43,
                ),
            );
            a.column(
                &format!("Studio {} porch post {sign:+}", i + 1),
                level,
                at(1.8 * sign, -7.17),
                2.96 + (2.72 - 1.8) * 0.43,
                wood,
            );
        }
    }
}

pub(super) fn place_studios(e: &mut Editor) -> Result<()> {
    let model = e.document.model();
    let view = model
        .views
        .values()
        .find(|v| v.parameters.kind == ViewKind::Plan)
        .unwrap()
        .id();
    e.command(
        "Group the prototype studio",
        Command::CreateWallGroup {
            walls: model.walls.keys().copied().collect(),
            view,
            name: "Courtyard studio".into(),
        },
    )?;
    let source = e.document.model().group_instances.values().next().unwrap();
    let mut copies = Vec::new();
    for i in 1..8 {
        let id = Id::new();
        copies.push(Command::DuplicateGroupInstancePrepared {
            id: source.id(),
            translation: p(0.0, 0.0),
            instance: id,
            members: source
                .parameters
                .members
                .keys()
                .map(|&slot| (slot, Id::new()))
                .collect(),
        });
        copies.push(Command::SetGroupInstanceTransform {
            id,
            transform: GroupTransform {
                rotation_radians: f64::from(i) * FRAC_PI_4,
                ..Default::default()
            },
        });
    }
    e.commands("Place seven studios around the court", copies)?;
    Ok(())
}

pub(super) fn check_shared_edit(e: &mut Editor) -> Result<()> {
    let before = e.document.model().clone();
    let scene = e.scene.clone();
    ensure(
        before.group_definitions.len() == 1
            && before.group_instances.len() == 8
            && before.walls.len() == 32
            && before.openings.len() == 24,
        "studio group count mismatch",
    )?;
    let def = before.group_definitions.values().next().unwrap();
    let mut parameters = def.parameters.clone();
    for wall in parameters.template.walls.values_mut() {
        wall.parameters.height += 0.2;
    }
    e.command(
        "Raise all studio wall plates",
        Command::UpdateGroupDefinition {
            id: def.id(),
            parameters,
        },
    )?;
    for (id, wall) in &before.walls {
        ensure(
            e.document.model().walls[id].parameters.height == wall.parameters.height + 0.2
                && e.scene[id] != scene[id],
            "shared edit missed studio geometry",
        )?;
    }
    e.undo()?;
    ensure(
        e.document.model() == &before && e.scene == scene,
        "shared edit undo changed studios",
    )
}

pub(super) fn apply_phase(
    a: &mut Assembly,
    first: usize,
    created_in: Id,
    demolished_in: Option<Id>,
) {
    let ids: Vec<_> = a.commands[first..]
        .iter()
        .filter_map(|command| match command {
            Command::AddWall(e) => Some(e.id()),
            Command::AddOpening(e) => Some(e.id()),
            Command::AddColumn(e) => Some(e.id()),
            Command::AddRoof(e) => Some(e.id()),
            Command::AddFloor(e) => Some(e.id()),
            Command::AddCasework(e) => Some(e.id()),
            Command::AddRoom(e) => Some(e.id()),
            _ => None,
        })
        .collect();
    a.commands
        .extend(ids.into_iter().map(|element| Command::SetElementLifecycle {
            element,
            lifecycle: ElementLifecycle {
                created_in,
                demolished_in,
            },
        }));
}

pub(super) fn kiln(a: &mut Assembly, level: Id, existing: Id, works: Id) {
    let brick = a.material("Ironspot brick", 1900.0, [178, 96, 70]);
    let zinc = a.material("Graphite sheet zinc", 7100.0, [81, 95, 99]);
    let wood = a.material("Saw-cut larch", 560.0, [194, 148, 94]);
    let buff = a.material("Buff stone paving", 2350.0, [213, 201, 172]);
    let glass = a.material("Factory glazing", 2510.0, [141, 184, 185]);
    let w = a.opening_type(
        "Kiln sash",
        OpeningKind::Window,
        [1.42, 1.85, 0.95],
        WindowOperation::Fixed,
        glass,
        zinc,
    );
    let loading = OpeningType::new(
        "core.opening_type",
        OpeningTypeParams {
            name: "Loading door".into(),
            kind: OpeningKind::Door,
            width: 2.5,
            height: 2.9,
            sill: 0.0,
            window_operation: WindowOperation::Fixed,
            pane_position: WindowPanePosition::Center,
            family: OpeningFamily {
                door_leaves: DoorLeaves::Paired {
                    active_fraction: 0.5,
                },
                panel_material: Some(wood),
                frame_material: Some(zinc),
                frame_width: 0.06,
                ..Default::default()
            },
        },
    );
    let d = loading.id();
    a.commands.push(Command::AddOpeningType(loading));
    let survey = a.commands.len();
    a.slab(
        "Retained hall plinth",
        level,
        rectangle(-10.4, -2.4, 10.4, 5.4),
        vec![],
        buff,
    );
    for (tag, y) in [("Yard", -2.0), ("Lane", 5.0)] {
        let host = a.wall(
            &format!("Survey / {tag} arcade"),
            level,
            straight(p(-10.0, y), p(10.0, y)),
            4.0,
            brick,
        );
        for j in 0..8 {
            if j == 3 || j == 4 {
                continue;
            }
            a.opening(
                &format!("{tag}-{}", j + 1),
                host,
                0.54 + 2.5 * f64::from(j),
                w,
                OpeningState::Default,
            );
        }
        a.opening(
            &format!("{tag} entrance"),
            host,
            8.75,
            d,
            OpeningState::DoorPairAngles {
                active_degrees: 86.0,
                inactive_degrees: 86.0,
            },
        );
    }
    // Stepped brickwork closes each roof end. The zinc field terminates at its inner face.
    for x in [-10.0, 10.0] {
        for bay in 0..7 {
            let y = -2.0 + f64::from(bay);
            let crest = 1.5_f64.clamp(y, y + 1.0);
            let height = 4.16 + (3.82 - (crest - 1.5).abs()) * 0.36 + 0.12;
            a.wall(
                &format!("Survey / Stepped gable {x:+} bay {}", bay + 1),
                level,
                straight(p(x, y), p(x, y + 1.0)),
                height,
                brick,
            );
            a.commands.push(Command::AddFloor(Floor::new(
                "core.floor",
                FloorParams {
                    name: format!("Stepped gable coping {x:+} bay {}", bay + 1),
                    level,
                    material: Some(brick),
                    boundary: rectangle(x - 0.155, y, x + 0.155, y + 1.0),
                    holes: vec![],
                    thickness: 0.09,
                    top_offset: height + 0.09,
                },
            )));
        }
    }
    let flues = [(8.0, 9.8), (5.35, 7.1)];
    let light_starts = [-8.8, -5.7, -2.6];
    let north_pitch = RoofPlane {
        level,
        origin: p(0.0, 5.32),
        elevation: 4.16,
        gradient: p(0.0, -0.36),
    };
    for y in [-2.32_f64, 5.32] {
        let holes = if y > 1.5 {
            flues
                .iter()
                .map(|&(x, _)| rectangle(x - 0.86, 1.74, x + 0.86, 3.46))
                .chain(
                    light_starts
                        .iter()
                        .map(|&x| rectangle(x, 2.37, x + 2.46, 4.19)),
                )
                .collect()
        } else {
            vec![]
        };
        a.commands.push(Command::AddRoof(Roof::new(
            "core.roof",
            RoofParams {
                name: "Retained hall roof".into(),
                level,
                material: Some(zinc),
                boundary: rectangle(-9.88, y.min(1.5), 9.88, y.max(1.5)),
                holes,
                slope_start: p(0.0, y),
                slope_end: p(0.0, 1.5),
                top_offset: 4.16,
                thickness: 0.16,
                rise_per_run: 0.36,
            },
        )));
    }
    for (i, (x, height)) in flues.into_iter().enumerate() {
        let chimney = rectangle(x - 0.74, 1.86, x + 0.74, 3.34);
        for side in 0..4 {
            a.wall(
                &format!("Survey / Flue {} face {}", i + 1, side + 1),
                level,
                straight(chimney[side], chimney[(side + 1) % 4]),
                height,
                brick,
            );
        }
        a.commands.push(Command::AddFloor(Floor::new(
            "core.floor",
            FloorParams {
                name: format!("Flue {} coping", i + 1),
                level,
                material: Some(brick),
                boundary: rectangle(x - 0.98, 1.62, x + 0.98, 3.58),
                holes: vec![rectangle(x - 0.62, 1.98, x + 0.62, 3.22)],
                thickness: 0.18,
                top_offset: height + 0.18,
            },
        )));
    }
    apply_phase(a, survey, existing, None);
    let demo = a.commands.len();
    for (i, x) in light_starts.into_iter().enumerate() {
        north_pitch.panel(
            a,
            &format!("Survey roof infill {}", i + 1),
            zinc,
            [x, 2.37, x + 2.46, 4.19],
            vec![],
            (0.0, 0.16),
        );
    }
    for x in [-6.5, -2.5, 2.0] {
        a.wall(
            &format!("Remove / Drying partition {x}"),
            level,
            straight(p(x, -1.95), p(x, 4.5)),
            2.7,
            brick,
        );
    }
    apply_phase(a, demo, existing, Some(works));
    let construction = a.commands.len();
    for (i, x) in light_starts.into_iter().enumerate() {
        let center = x + 1.23;
        north_pitch.panel(
            a,
            &format!("North rooflight {} / zinc curb", i + 1),
            zinc,
            [x - 0.085, 2.285, x + 2.545, 4.275],
            vec![rectangle(x + 0.075, 2.445, x + 2.385, 4.115)],
            (0.11, 0.11),
        );
        for (bay, (left, right)) in [(x + 0.075, center - 0.035), (center + 0.035, x + 2.385)]
            .into_iter()
            .enumerate()
        {
            north_pitch.panel(
                a,
                &format!("North rooflight {} / pane {}", i + 1, bay + 1),
                glass,
                [left, 2.445, right, 4.115],
                vec![],
                (0.095, 0.032),
            );
        }
        north_pitch.panel(
            a,
            &format!("North rooflight {} / glazing bar", i + 1),
            zinc,
            [center - 0.035, 2.445, center + 0.035, 4.115],
            vec![],
            (0.11, 0.12),
        );
    }
    a.slab(
        "Public loggia deck",
        level,
        rectangle(-10.38, -6.9, 10.38, -2.4),
        vec![],
        buff,
    );
    // Retain the two post lines, leaving a double bay on the loading-door axis.
    for j in [0, 1, 2, 3, 5, 6, 7, 8] {
        let x = -9.6 + f64::from(j) * 2.4;
        a.column(
            &format!("Loggia post {}", j + 1),
            level,
            p(x, -6.53),
            2.69,
            wood,
        );
        a.column(
            &format!("Inner loggia post {}", j + 1),
            level,
            p(x, -2.65),
            3.3496,
            wood,
        );
    }
    for (name, left, right) in [("West loggia", -10.4, -2.4), ("East loggia", 2.4, 10.4)] {
        roof(
            a,
            level,
            wood,
            (
                name,
                rectangle(left, -6.9, right, -2.2),
                p(0.0, -6.53),
                p(0.0, -2.65),
                3.01,
                0.17,
            ),
        );
    }
    // Four panes share the fall of the timber wings. Bars occupy the gaps between panes.
    for bay in 0..4 {
        let x = -2.4 + 1.2 * f64::from(bay);
        a.commands.push(Command::AddRoof(Roof::new(
            "core.roof",
            RoofParams {
                name: format!("Entry rooflight pane {}", bay + 1),
                level,
                material: Some(glass),
                boundary: rectangle(x + 0.035, -6.9, x + 1.165, -2.2),
                holes: vec![],
                slope_start: p(0.0, -6.53),
                slope_end: p(0.0, -2.65),
                top_offset: 3.01,
                rise_per_run: 0.17,
                thickness: 0.032,
            },
        )));
    }
    for bar in 0..=4 {
        let x = -2.4 + 1.2 * f64::from(bar);
        let left = if bar == 0 { x } else { x - 0.035 };
        let right = if bar == 4 { x } else { x + 0.035 };
        roof(
            a,
            level,
            zinc,
            (
                &format!("Rooflight glazing bar {}", bar + 1),
                rectangle(left, -6.9, right, -2.2),
                p(0.0, -6.53),
                p(0.0, -2.65),
                3.01,
                0.17,
            ),
        );
    }
    for (name, y) in [("Yard eave fascia", -6.53), ("Hall-side fascia", -2.65)] {
        roof(
            a,
            level,
            wood,
            (
                name,
                rectangle(-9.77, y - 0.12, 9.77, y + 0.12),
                p(0.0, -6.53),
                p(0.0, -2.65),
                2.85,
                0.17,
            ),
        );
    }
    for x in [-9.6, 9.6] {
        a.wall(
            &format!("Build / Loggia wind screen {x}"),
            level,
            straight(p(x, -6.4), p(x, -3.6)),
            1.5,
            wood,
        );
    }
    let tile_green = a.material("Celadon glaze", 2450.0, [87, 145, 131]);
    let tile_blue = a.material("Cobalt glaze", 2450.0, [78, 102, 132]);
    let tile_cream = a.material("Chalk glaze", 2450.0, [224, 209, 169]);
    let top = joinery_type(a, "Larch display tray", [3.0, 0.90, 0.075], wood);
    let tiles = [tile_green, tile_blue, tile_cream]
        .map(|material| joinery_type(a, "Glazed sample tile", [0.30, 0.30, 0.027], material));
    for (station, cx, cy, height) in [
        ("West loggia", -5.6, -4.72, 0.76),
        ("East loggia", 5.6, -4.72, 0.76),
        ("Hall west", -5.6, 1.55, 0.91),
        ("Hall east", 5.6, -0.36, 0.91),
    ] {
        let base = joinery_type(
            a,
            &format!("{station} display base"),
            [0.30, 0.72, height - 0.075],
            brick,
        );
        for dx in [-1.02, 1.02] {
            joinery(
                a,
                &format!("{station} brick pedestal"),
                level,
                base,
                p(cx + dx, cy),
                0.0,
                0.0,
            );
        }
        joinery(
            a,
            &format!("{station} sample counter"),
            level,
            top,
            p(cx, cy),
            height - 0.075,
            0.0,
        );
        for row in 0..2 {
            for col in 0..6 {
                joinery(
                    a,
                    &format!("{station} glaze sample {}-{}", row + 1, col + 1),
                    level,
                    tiles[(row + col) % 3],
                    p(
                        cx + (col as f64 - 2.5) * 0.40,
                        cy + (row as f64 - 0.5) * 0.36,
                    ),
                    height,
                    0.0,
                );
            }
        }
    }
    apply_phase(a, construction, works, None);
    let temporary = a.commands.len();
    for x in [-4.0, 4.0] {
        a.wall(
            &format!("Temporary / Hoarding {x}"),
            level,
            straight(p(x - 2.8, -3.05), p(x + 2.8, -3.05)),
            2.35,
            zinc,
        );
    }
    apply_phase(a, temporary, works, Some(works));
    a.commands
        .push(Command::AddPhase(new_phase("Public opening", 2)));
}

pub(super) fn phase_plans(e: &mut Editor, level: Id) -> Result<()> {
    let phases: Vec<_> = e
        .document
        .model()
        .ordered_phases()
        .iter()
        .map(|s| s.id())
        .collect();
    for (name, phase, filter) in [
        ("Measured survey", phases[0], PhaseFilter::ShowAll),
        ("Removal plan", phases[1], PhaseFilter::ShowDemolished),
        ("Temporary works", phases[1], PhaseFilter::ShowTemporary),
        ("Loggia additions", phases[1], PhaseFilter::ShowNew),
    ] {
        let id = e.create_floor_plan(name, level)?;
        let mut settings = e.document.model().views[&id].parameters.plan.unwrap();
        settings.target_phase = Some(phase);
        settings.phase_filter = filter;
        e.update_floor_plan(id, name, level, settings)?;
    }
    for (name, phase) in [
        ("Survey roof plan", phases[0]),
        ("Completed roof plan", phases[2]),
    ] {
        let id = e.create_floor_plan(name, level)?;
        let mut settings = e.document.model().views[&id].parameters.plan.unwrap();
        settings.target_phase = Some(phase);
        settings.phase_filter = PhaseFilter::ShowAll;
        settings.range.top = 11.0;
        settings.range.cut = 6.0;
        settings.range.bottom = 3.85;
        settings.range.depth = 3.75;
        e.update_floor_plan(id, name, level, settings)?;
    }
    Ok(())
}

pub(super) fn check_phase_plan(
    model: &Model,
    view: &View,
    drawing: &os_render::plan::PlanDrawing,
    context: os_render::plan::PlanContext,
) -> Result<()> {
    if matches!(
        view.parameters.name.as_str(),
        "Survey roof plan" | "Completed roof plan"
    ) {
        let survey = view.parameters.name == "Survey roof plan";
        let ids: BTreeSet<_> = drawing
            .items(context)?
            .iter()
            .map(|item| item.entity)
            .collect();
        for roof in model.roofs.values() {
            let name = &roof.parameters.name;
            if name.starts_with("North rooflight") || name.starts_with("Survey roof infill") {
                ensure(
                    ids.contains(&roof.id()) == (name.starts_with("Survey roof infill") == survey),
                    format!(
                        "incorrect roof phase for {name} in {}",
                        view.parameters.name
                    ),
                )?;
            }
        }
        return Ok(());
    }
    let prefixes: &[&str] = match view.parameters.name.as_str() {
        "Measured survey" => &["Survey /", "Remove /"],
        "Removal plan" => &["Remove /"],
        "Temporary works" => &["Temporary /"],
        "Loggia additions" => &["Build /"],
        "Ground plan" => &["Survey /", "Build /"],
        _ => return Err(os_core::Error::Invalid("unexpected Kiln Yard plan".into())),
    };
    let expected: BTreeSet<_> = model
        .walls
        .values()
        .filter(|w| prefixes.iter().any(|s| w.parameters.name.starts_with(s)))
        .map(|w| w.id())
        .collect();
    let visible: BTreeSet<_> = drawing
        .items(context)?
        .iter()
        .map(|item| item.entity)
        .filter(|id| model.walls.contains_key(id))
        .collect();
    let furnishings: BTreeSet<_> = drawing
        .casework(context)?
        .iter()
        .map(|item| item.entity)
        .collect();
    let show_furnishings = matches!(
        view.parameters.name.as_str(),
        "Loggia additions" | "Ground plan"
    );
    let expected_furnishings = if show_furnishings {
        model.casework.keys().copied().collect()
    } else {
        BTreeSet::new()
    };
    ensure(
        furnishings == expected_furnishings,
        format!("incorrect display furniture in {}", view.parameters.name),
    )?;
    ensure(
        !expected.is_empty() && visible == expected,
        format!("incorrect visible walls in {}", view.parameters.name),
    )
}

// The north shaft sits beyond the three terrace edges, so the stair and its landings stay clear.
fn lift_landing(
    a: &mut Assembly,
    glazing: &FramedGlass,
    level: Id,
    storey: usize,
    deck_edge: f64,
    stone: Id,
    bronze: Id,
) -> Result<()> {
    let front = 7.48;
    let rear = 9.88;
    let w = 1.24;
    let stop = storey + 1;
    a.slab(
        &format!("Lift link {stop}"),
        level,
        rectangle(-1.17, deck_edge, 1.17, front + 0.12),
        vec![],
        stone,
    );
    if storey > 0 {
        for x in [-1.05, 1.05] {
            glazing.screen(
                a,
                level,
                format!("Lift link {stop} side {x}"),
                [p(x, deck_edge - 0.12), p(x, front - 0.12)],
                0.0,
                if storey == 2 && x < 0.0 { 2.74 } else { 1.1 },
            )?;
        }
    }
    a.wall(
        &format!("Lift {stop} back wall"),
        level,
        straight(p(-w, rear), p(w, rear)),
        3.4,
        stone,
    );
    for sign in [-1.0, 1.0] {
        a.wall(
            &format!("Lift {stop} landing jamb {sign}"),
            level,
            straight(p(sign * 0.60, front), p(sign * w, front)),
            3.4,
            bronze,
        );
        glazing.screen(
            a,
            level,
            format!("Lift {stop} shaft glazing {sign}"),
            [p(sign * w, front + 0.12), p(sign * w, rear - 0.12)],
            0.0,
            3.4,
        )?;
    }
    Ok(())
}

fn lift_canopy(a: &mut Assembly, level: Id, glass: Id, bronze: Id) {
    let plane = RoofPlane {
        level,
        origin: p(0.0, 3.30),
        elevation: 2.96,
        gradient: p(-0.055, -0.012),
    };
    let start = 3.30;
    let end = 7.36;
    let bay = (end - start) / 4.0;
    for i in 0..4 {
        let y = start + bay * f64::from(i);
        plane.panel(
            a,
            &format!("Lift canopy / pane {}", i + 1),
            glass,
            [-1.225, y + 0.034, 1.225, y + bay - 0.034],
            vec![],
            (0.0, 0.032),
        );
    }
    for i in 0..=4 {
        let y = start + bay * f64::from(i);
        let bottom = (y - 0.034).max(start);
        let top = (y + 0.034).min(end);
        plane.panel(
            a,
            "Lift canopy / glazing bar",
            bronze,
            [-1.225, bottom, 1.225, top],
            vec![],
            (0.0, 0.115),
        );
    }
    for x in [-1.30, 1.225] {
        plane.panel(
            a,
            "Lift canopy / edge beam",
            bronze,
            [x, start, x + 0.075, end],
            vec![],
            (0.0, 0.17),
        );
    }
    // The low side gathers runoff outside the link guard and falls toward the shaft.
    plane.panel(
        a,
        "Lift canopy / gutter sole",
        bronze,
        [1.30, start, 1.45, end],
        vec![rectangle(1.325, 7.18, 1.425, 7.28)],
        (-0.035, 0.025),
    );
    plane.panel(
        a,
        "Lift canopy / gutter lip",
        bronze,
        [1.45, start, 1.48, end],
        vec![],
        (0.022, 0.082),
    );
}

pub(super) fn strata(a: &mut Assembly, ground: Id, building: Id) -> Result<()> {
    let mut layers = Vec::new();
    for (name, thickness, density, color, angle, kind) in [
        (
            "Terracotta",
            0.105,
            2000.0,
            [182, 103, 76],
            0.0,
            LayerFunction::Finish,
        ),
        (
            "Limestone concrete",
            0.24,
            2400.0,
            [221, 208, 182],
            45.0,
            LayerFunction::Structure,
        ),
        (
            "Birch lining",
            0.036,
            650.0,
            [192, 155, 107],
            90.0,
            LayerFunction::Finish,
        ),
    ] {
        let pattern = MaterialPattern::new(
            "core.material_pattern",
            MaterialPatternParams {
                name: format!("{name} section hatch"),
                angle_degrees: angle,
                spacing: 0.105,
                origin: [0.0; 3],
            },
        );
        let pat = pattern.id();
        a.commands.push(Command::AddMaterialPattern(pattern));
        let mat = Material::new(
            "core.material",
            MaterialParams {
                name: name.into(),
                density_kg_m3: density,
                color,
                cut_pattern: Some(pat),
            },
        );
        let material = mat.id();
        a.commands.push(Command::AddMaterial(mat));
        layers.push(WallLayer {
            id: Id::new(),
            name: name.into(),
            thickness,
            material: Some(material),
            function: kind,
        });
    }
    let stone = layers[1].material.unwrap();
    let wall_type = WallType::new(
        "core.wall_type",
        WallTypeParams {
            name: "Ceramic envelope".into(),
            layers,
        },
    );
    let type_id = wall_type.id();
    a.commands.push(Command::AddWallType(wall_type));
    let bronze = a.material("Dark bronze", 8300.0, [100, 80, 64]);
    let glass = a.material("Amber-grey glass", 2500.0, [147, 167, 164]);
    let clear = a.material("Low-iron guard and lantern glass", 2500.0, [183, 207, 201]);
    let glazing = FramedGlass::new(a, clear, bronze);
    let rail = StairRailingType::new(
        "core.railing_type",
        StairRailingTypeParams {
            name: "Gallery bronze handrail".into(),
            top_rail_height: 1.0,
            top_rail_width: 0.052,
            top_rail_depth: 0.062,
            post_width: 0.036,
            post_depth: 0.036,
            max_post_spacing: 0.30,
            material: Some(bronze),
        },
    );
    let railing_type = rail.id();
    a.commands.push(Command::AddRailingType(rail));
    let slit = a.opening_type(
        "Deep vertical light",
        OpeningKind::Window,
        [0.58, 2.36, 0.48],
        WindowOperation::Fixed,
        glass,
        bronze,
    );
    let entry = a.opening_type(
        "Gallery door",
        OpeningKind::Door,
        [1.44, 2.5, 0.0],
        WindowOperation::Fixed,
        bronze,
        stone,
    );
    let leaf = joinery_type(a, "Lift landing door leaf", [0.60, 0.045, 2.15], bronze);
    let lintel = joinery_type(a, "Lift entrance transom", [1.20, 0.24, 1.25], stone);
    let mut lower = ground;
    let tiers = [(0.0, 7.9, 6.15), (0.15, 6.2, 4.65), (0.3, 4.55, 3.15)];
    for (i, (cx, half_x, half_y)) in tiers.into_iter().enumerate() {
        let level = if i == 0 {
            ground
        } else {
            let l = Level::new(
                "core.level",
                LevelParams {
                    name: format!("Gallery {}", i + 1),
                    building,
                    elevation: 3.4 * i as f64,
                },
            );
            let id = l.id();
            a.commands.push(Command::AddLevel(l));
            id
        };
        // At the top only the arriving flight needs a void. The recovered half is landing.
        let well_north = if i == 2 { -0.055 } else { 1.485 };
        let well = rectangle(-2.5, -1.485, 3.0, well_north);
        let (deck_x, deck_half_x, deck_half_y) = tiers[i.saturating_sub(1)];
        let eave = if i == 0 { 0.75 } else { 0.43 };
        a.slab(
            &format!("Terrace {}", i + 1),
            level,
            rectangle(
                deck_x - deck_half_x - eave,
                -deck_half_y - eave,
                deck_x + deck_half_x + eave,
                deck_half_y + eave,
            ),
            if i == 0 { vec![] } else { vec![well] },
            stone,
        );
        lift_landing(a, &glazing, level, i, deck_half_y + eave, stone, bronze)?;
        joinery(
            a,
            "Lift entrance transom",
            level,
            lintel,
            p(0.0, 7.48),
            2.15,
            0.0,
        );
        // Centre-parting doors are shown open beside the parked car and closed at the upper stops.
        let door_center = if i == 0 { 0.90 } else { 0.30 };
        for sign in [-1.0, 1.0] {
            joinery(
                a,
                &format!("Lift landing {} leaf {sign}", i + 1),
                level,
                leaf,
                p(sign * door_center, 7.615),
                0.0,
                0.0,
            );
        }
        if i == 0 {
            let floor = |name: &str, boundary, top_offset, thickness, material| {
                Floor::new(
                    "core.floor",
                    FloorParams {
                        name: name.into(),
                        level,
                        material: Some(material),
                        boundary,
                        holes: vec![],
                        thickness,
                        top_offset,
                    },
                )
            };
            a.commands.push(Command::AddFloor(floor(
                "Lift pit base",
                rectangle(-1.36, 7.36, 1.36, 10.00),
                -0.38,
                0.25,
                stone,
            )));
            a.commands.push(Command::AddFloor(floor(
                "Parked lift car floor",
                rectangle(-0.91, 7.62, 0.91, 9.59),
                0.0,
                0.12,
                bronze,
            )));
            a.commands.push(Command::AddFloor(floor(
                "Lift car ceiling",
                rectangle(-0.91, 7.62, 0.91, 9.59),
                2.33,
                0.07,
                bronze,
            )));
            let back = joinery_type(a, "Lift car back lining", [1.82, 0.06, 2.26], stone);
            let cheek = joinery_type(a, "Lift car side lining", [0.06, 1.91, 2.26], stone);
            joinery(a, "Lift car back", level, back, p(0.0, 9.56), 0.0, 0.0);
            for x in [-0.88, 0.88] {
                joinery(a, "Lift car side", level, cheek, p(x, 8.575), 0.0, 0.0);
            }
        } else if i == 2 {
            lift_canopy(a, level, clear, bronze);
            roof(
                a,
                level,
                bronze,
                (
                    "Lift tower cap",
                    rectangle(-1.49, 7.23, 1.49, 10.13),
                    p(0.0, 7.48),
                    p(0.0, 9.88),
                    3.56,
                    0.0,
                ),
            );
        }
        if i > 0 {
            let inset = eave - 0.12;
            let rim = rectangle(
                deck_x - deck_half_x - inset,
                -deck_half_y - inset,
                deck_x + deck_half_x + inset,
                deck_half_y + inset,
            );
            for side in 0..4 {
                if side == 2 {
                    let y = rim[2].y;
                    for (name, ends) in [
                        ("east", [rim[2], p(1.05, y)]),
                        ("west", [p(-1.05, y), rim[3]]),
                    ] {
                        glazing.screen(
                            a,
                            level,
                            format!("Terrace {} guard north {name}", i + 1),
                            ends,
                            0.0,
                            1.1,
                        )?;
                    }
                    continue;
                }
                glazing.screen(
                    a,
                    level,
                    format!("Terrace {} guard {}", i + 1, side + 1),
                    [rim[side], rim[(side + 1) % 4]],
                    0.0,
                    1.1,
                )?;
            }
            let end = if i == 1 { -2.53 } else { 3.03 };
            for (side, ends) in [
                ("south", [p(-2.5, -1.515), p(3.0, -1.515)]),
                (
                    "north",
                    [p(-2.5, well_north + 0.03), p(3.0, well_north + 0.03)],
                ),
                ("end", [p(end, -1.515), p(end, well_north + 0.03)]),
            ] {
                glazing.screen(
                    a,
                    level,
                    format!("Gallery {} well guard {side}", i + 1),
                    ends,
                    0.0,
                    1.1,
                )?;
            }
        }
        let corners = rectangle(cx - half_x, -half_y, cx + half_x, half_y);
        let mut walls = Vec::new();
        for side in 0..4 {
            let id = a.wall(
                &format!("Tier {} wall {}", i + 1, side + 1),
                level,
                straight(corners[side], corners[(side + 1) % 4]),
                3.12,
                stone,
            );
            a.commands.push(Command::AssignWallType {
                wall: id,
                assignment: Some(WallTypeAssignment {
                    type_id,
                    flipped: false,
                }),
            });
            walls.push(id);
            if i > 0 && side == 3 {
                a.opening(
                    &format!("Terrace door {}", i + 1),
                    id,
                    half_y - 2.43,
                    entry,
                    OpeningState::DoorAngle(28.0),
                );
            }
            if side % 2 == 0 {
                let count = 7 - 2 * i;
                for n in 0..count {
                    let mid = 2.0 * half_x * (n as f64 + 0.5) / count as f64;
                    if side == 2 && n == count / 2 {
                        a.opening(
                            &format!("Gallery {} lift lobby door", i + 1),
                            id,
                            cx + half_x - 0.72,
                            entry,
                            OpeningState::DoorAngle(82.0),
                        );
                    } else if i == 0 && side == 0 && n == 3 {
                        a.opening(
                            "Tower entrance",
                            id,
                            mid - 0.72,
                            entry,
                            OpeningState::DoorAngle(40.0),
                        );
                    } else {
                        a.opening(
                            &format!("T{}-{}-{}", i + 1, side + 1, n + 1),
                            id,
                            mid - 0.29,
                            slit,
                            OpeningState::Default,
                        );
                    }
                }
            }
        }
        for side in 0..4 {
            a.commands.push(Command::AddWallJoin(WallJoin::new(
                "core.wall_join",
                WallJoinParams::Corner {
                    a: WallAnchor {
                        wall: walls[side],
                        endpoint: WallEndpoint::End,
                    },
                    b: WallAnchor {
                        wall: walls[(side + 1) % 4],
                        endpoint: WallEndpoint::Start,
                    },
                    owner: walls[side],
                },
            )));
        }
        if i > 0 {
            let dir = if i == 1 { 1.0 } else { -1.0 };
            let stair = Stair::new(
                "core.stair",
                StairParams {
                    name: format!("Gallery flight {i}"),
                    lower_level: lower,
                    upper_level: level,
                    start: p(0.25 - 2.75 * dir, 0.77 * dir),
                    end: p(0.25 + 2.75 * dir, 0.77 * dir),
                    width: 1.36,
                    riser_count: 20,
                    structural_thickness: 0.16,
                    material: Some(stone),
                },
            );
            let host = stair.id();
            a.commands.push(Command::AddStair(stair));
            for side in [StairRailingSide::Left, StairRailingSide::Right] {
                a.commands.push(Command::AddRailing(StairRailing::new(
                    "core.railing",
                    StairRailingParams {
                        name: format!("Flight {i} {side:?} handrail"),
                        stair: host,
                        railing_type,
                        side,
                    },
                )));
            }
        }
        if i == 2 {
            a.commands.push(Command::AddFloor(Floor::new(
                "core.floor",
                FloorParams {
                    name: "Lantern soffit".into(),
                    level,
                    material: Some(stone),
                    boundary: rectangle(
                        cx - half_x - 0.5,
                        -half_y - 0.5,
                        cx + half_x + 0.5,
                        half_y + 0.5,
                    ),
                    holes: vec![rectangle(-1.0, -1.15, 2.4, 1.15)],
                    thickness: 0.28,
                    top_offset: 3.4,
                },
            )));
            for x in [-1.3, 2.7] {
                for y in [-1.55, 1.55] {
                    a.commands.push(Command::AddColumn(Column::new(
                        "core.column",
                        ColumnParams {
                            name: "Lantern upright".into(),
                            level,
                            center: p(x, y),
                            base_offset: 3.4,
                            width: 0.17,
                            depth: 0.17,
                            height: 1.32,
                            material: Some(bronze),
                        },
                    )));
                }
            }
            for y in [-1.55, 1.55] {
                glazing.screen(
                    a,
                    level,
                    format!("Lantern glazing at y {y}"),
                    [p(-1.215, y), p(2.615, y)],
                    3.4,
                    1.32,
                )?;
            }
            for x in [-1.3, 2.7] {
                glazing.screen(
                    a,
                    level,
                    format!("Lantern glazing at x {x}"),
                    [p(x, -1.465), p(x, 1.465)],
                    3.4,
                    1.32,
                )?;
            }
            roof(
                a,
                level,
                bronze,
                (
                    "Lantern cap",
                    rectangle(-1.7, -1.95, 3.1, 1.95),
                    p(0.0, 0.0),
                    p(0.0, 1.0),
                    4.88,
                    0.0,
                ),
            );
        }
        lower = level;
    }
    Ok(())
}
