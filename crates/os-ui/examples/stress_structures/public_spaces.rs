use super::*;

/// Rotate a local plan by the 3:4:5 triangle so the ramp flights are oblique in IFC.
pub(super) fn oblique(point: Point2) -> Point2 {
    p(0.8 * point.x - 0.6 * point.y, 0.6 * point.x + 0.8 * point.y)
}

pub(super) fn contour(a: &mut Assembly, ground: Id, building: Id) {
    let deck = a.material("Limestone aggregate", 2380.0, [216, 204, 175]);
    let teal = a.material("Petrol blue enamel", 7800.0, [60, 127, 129]);
    let red = a.material("Oxide red concrete", 2350.0, [176, 93, 71]);
    let pane = a.material("Lookout glass", 2500.0, [163, 204, 209]);
    let lookout = a.opening_type(
        "View slot",
        OpeningKind::Window,
        [0.7, 0.85, 1.05],
        WindowOperation::Fixed,
        pane,
        teal,
    );
    let mut lower = ground;
    let lane = |i: i32| -5.4 + 3.6 * f64::from(i);
    for i in 0..=4 {
        let elevation = f64::from(i) * 1.2;
        let level = if i == 0 {
            ground
        } else {
            let level = Level::new(
                "core.level",
                LevelParams {
                    name: format!("Terrace {i}"),
                    elevation,
                    building,
                },
            );
            let id = level.id();
            a.commands.push(Command::AddLevel(level));
            id
        };
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let near = 7.0 * side;
        let far = 10.4 * side;
        let y0 = lane((i - 1).max(0)) - 1.7;
        let y1 = lane(i.min(3)) + 1.7;
        let landing: Vec<_> = rectangle(f64::min(near, far), y0, f64::max(near, far), y1)
            .into_iter()
            .map(oblique)
            .collect();
        a.slab(
            &format!("Turn deck {i}"),
            level,
            landing.clone(),
            vec![],
            deck,
        );
        let back = a.wall(
            &format!("Outer screen {i}"),
            level,
            straight(oblique(p(far, y0)), oblique(p(far, y1))),
            if i == 4 { 2.72 } else { 1.35 },
            red,
        );
        for edge in [y0, y1] {
            a.wall(
                &format!("Deck {i} return {edge:+.1}"),
                level,
                straight(oblique(p(near, edge)), oblique(p(far, edge))),
                1.05,
                teal,
            );
        }
        if i > 0 {
            let flight = Ramp::new(
                "core.ramp",
                RampParams {
                    name: format!("Incline {i}"),
                    lower_level: lower,
                    upper_level: level,
                    start: oblique(p(-near, lane(i - 1))),
                    end: oblique(p(near, lane(i - 1))),
                    width: 2.4,
                    structural_thickness: 0.22,
                    material: Some(teal),
                },
            );
            a.commands.push(Command::AddRamp(flight));
            for dx in [0.5, 2.9] {
                for y in [y0 + 0.45, y1 - 0.45] {
                    a.column(
                        &format!("Deck {i} pier {dx}/{y:.2}"),
                        ground,
                        oblique(p(near + side * dx, y)),
                        elevation - 0.28,
                        deck,
                    );
                }
            }
        }
        if i == 4 {
            for j in 0..3 {
                a.opening(
                    &format!("V-{}", j + 1),
                    back,
                    0.25 + f64::from(j) * 1.05,
                    lookout,
                    OpeningState::Default,
                );
            }
            for y in [y0 + 0.25, y1 - 0.25] {
                a.column(
                    "Lookout canopy post",
                    level,
                    oblique(p(near + side * 0.25, y)),
                    2.72,
                    teal,
                );
            }
            a.commands.push(Command::AddFloor(Floor::new(
                "core.floor",
                FloorParams {
                    name: "Lookout cover slab".into(),
                    level,
                    boundary: landing,
                    holes: vec![],
                    top_offset: 2.90,
                    thickness: 0.18,
                    material: Some(deck),
                },
            )));
        }
        lower = level;
    }
}

pub(super) fn atlas(a: &mut Assembly, level: Id) -> Result<()> {
    let brick = a.material("Ivory glazed brick", 1920.0, [222, 211, 182]);
    let wood = a.material("Oiled ash", 670.0, [174, 133, 92]);
    let glass = a.material("Reading room glass", 2500.0, [160, 200, 205]);
    let verdigris = a.material("Oxidised copper", 8900.0, [96, 145, 125]);
    a.slab(
        "Library plinth",
        level,
        rectangle(-10.85, -5.35, 10.85, 5.35),
        vec![],
        brick,
    );
    let window = a.opening_type(
        "Picture window",
        OpeningKind::Window,
        [4.1, 1.65, 0.7],
        WindowOperation::Fixed,
        glass,
        wood,
    );
    let door = a.opening_type(
        "Library door",
        OpeningKind::Door,
        [1.05, 2.1, 0.0],
        WindowOperation::Fixed,
        wood,
        verdigris,
    );
    let cabinet = CaseworkType::new(
        "core.casework_type",
        CaseworkTypeParams {
            name: "Flat file cabinet".into(),
            width: 1.65,
            depth: 0.75,
            height: 0.92,
            material: Some(wood),
        },
    );
    let cabinet_type = cabinet.id();
    a.commands.push(Command::AddCaseworkType(cabinet));
    for col in 0..3 {
        let x = -10.5 + 7.0 * f64::from(col);
        for (side, y) in [("N", 5.0), ("S", -5.0)] {
            let host = a.wall(
                &format!("{side} facade {}", col + 1),
                level,
                straight(p(x, y), p(x + 7.0, y)),
                3.20 + f64::from(col) * 0.25,
                brick,
            );
            a.opening(
                &format!("{side}{}-W", col + 1),
                host,
                1.45,
                window,
                OpeningState::Default,
            );
        }
    }
    for i in 0..=3 {
        let x = -10.5 + 7.0 * f64::from(i);
        let host = a.wall(
            &format!("Cross wall {}", i + 1),
            level,
            straight(p(x, -5.0), p(x, 5.0)),
            3.20 + f64::from(i.min(2)) * 0.25,
            brick,
        );
        a.opening(
            &format!("D-{}", i + 1),
            host,
            4.475,
            door,
            OpeningState::DoorAngle(68.0),
        );
    }
    a.commands
        .push(Command::AddRoomSeparationLine(RoomSeparationLine::new(
            "core.room_separation_line",
            RoomSeparationLineParams {
                level,
                start: p(-10.5, 0.0),
                end: p(10.5, 0.0),
            },
        )));
    // Resolve this network once, including the shared separator and both T-junctions.
    let paths: Vec<_> = a
        .commands
        .iter()
        .filter_map(|cmd| match cmd {
            Command::AddWall(wall) => Some((wall.id(), wall.parameters.path)),
            Command::AddRoomSeparationLine(line) => Some((
                line.id(),
                straight(line.parameters.start, line.parameters.end),
            )),
            _ => None,
        })
        .collect();
    let faces = os_geometry::rooms::derive_path_faces(&paths)
        .map_err(|e| os_core::Error::Invalid(format!("reading room graph: {e:?}")))?;
    let names = [
        ["Tides", "Soundings"],
        ["Strata", "Contours"],
        ["Meridians", "Parallels"],
    ];
    for (col, pair) in names.iter().enumerate() {
        let x = -7.0 + 7.0 * col as f64;
        let mut wells = Vec::new();
        for (row, &name) in pair.iter().enumerate() {
            let y = if row == 0 { -2.5 } else { 2.5 };
            let seed = p(x, y);
            let face = faces
                .assign_seed(seed)
                .map_err(|e| os_core::Error::Invalid(format!("{name} room: {e:?}")))?;
            let room = Room::new(
                "core.room",
                RoomParams {
                    number: format!("1{}{}", col + 1, row + 1),
                    name: name.into(),
                    level,
                    seed,
                    floor_finish: Some("Ash parquet".into()),
                    wall_finish: None,
                    ceiling_finish: None,
                    floor_material: Some(wood),
                    wall_material: Some(brick),
                    ceiling_material: Some(wood),
                    boundary_signature: face.key.as_signature().to_vec(),
                },
            );
            let room_id = room.id();
            a.commands.push(Command::AddRoom(room));
            let well = rectangle(x - 1.0, y - 0.65, x + 1.0, y + 0.65);
            wells.push(well.clone());
            a.commands.push(Command::AddCeiling(Ceiling::new(
                "core.ceiling",
                CeilingParams {
                    name: format!("{name} ceiling"),
                    level,
                    material: Some(wood),
                    boundary_room: Some(room_id),
                    boundary: face.boundary.clone(),
                    holes: vec![well],
                    thickness: 0.12,
                    elevation_offset: 2.60 + 0.16 * col as f64,
                },
            )));
            for (j, dx) in [-2.1, 0.0, 2.1].into_iter().enumerate() {
                a.commands.push(Command::AddCasework(Casework::new(
                    "core.casework",
                    CaseworkParams {
                        name: format!("{name} file {}", j + 1),
                        level,
                        type_id: cabinet_type,
                        center: p(x + dx, y),
                        yaw: if row == 0 { 0.28 } else { -0.28 },
                        base_offset: 0.0,
                    },
                )));
            }
        }
        a.commands.push(Command::AddRoof(Roof::new(
            "core.roof",
            RoofParams {
                name: format!("Roof over {} and {}", pair[0], pair[1]),
                level,
                material: Some(verdigris),
                boundary: rectangle(x - 3.5, -5.28, x + 3.5, 5.28),
                holes: wells,
                thickness: 0.16,
                top_offset: 3.36 + 0.25 * col as f64,
                slope_start: p(x, -5.0),
                slope_end: p(x, 5.0),
                rise_per_run: 0.0,
            },
        )));
    }
    Ok(())
}

pub(super) fn oculus(a: &mut Assembly, level: Id) {
    let chalk = a.material("Chalk concrete", 2360.0, [220, 211, 187]);
    let rust = a.material("Weathering steel", 7800.0, [177, 94, 68]);
    let brass = a.material("Brushed brass", 8550.0, [197, 158, 86]);
    let blue = a.material("Blue tile", 2150.0, [80, 128, 156]);
    a.slab(
        "Market square",
        level,
        rectangle(-8.55, -8.55, 8.55, 8.55),
        vec![],
        chalk,
    );
    for (index, (cx, cy)) in [(-4.0, -4.0), (4.0, -4.0), (-4.0, 4.0), (4.0, 4.0)]
        .into_iter()
        .enumerate()
    {
        for (face, (dx, dy)) in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)]
            .into_iter()
            .enumerate()
        {
            let local =
                |run: f64, cross: f64| p(cx + run * dx - cross * dy, cy + run * dy + cross * dx);
            a.commands.push(Command::AddRoof(Roof::new(
                "core.roof",
                RoofParams {
                    name: format!("Canopy {} fold {}", index + 1, face + 1),
                    level,
                    material: Some(if (index + face) % 2 == 0 { rust } else { brass }),
                    boundary: vec![local(0.0, 0.0), local(4.0, -4.0), local(4.0, 4.0)],
                    holes: vec![vec![
                        local(1.25, 0.0),
                        local(3.15, 1.05),
                        local(3.15, -1.05),
                    ]],
                    thickness: 0.18,
                    top_offset: 3.1,
                    slope_start: local(0.0, 0.0),
                    slope_end: local(4.0, 0.0),
                    rise_per_run: 0.52,
                },
            )));
        }
        a.column(
            &format!("Umbrella mast {}", index + 1),
            level,
            p(cx, cy),
            2.92,
            chalk,
        );
        // Two low walls and a taller tiled display screen enclose each stall on three sides.
        let sy = cy.signum();
        a.wall(
            &format!("Stall {} display", index + 1),
            level,
            straight(p(cx - 1.65, cy + sy * 1.65), p(cx + 1.65, cy + sy * 1.65)),
            1.8,
            blue,
        );
        for sx in [-1.0, 1.0] {
            a.wall(
                &format!("Stall {} counter {sx:+}", index + 1),
                level,
                straight(
                    p(cx + sx * 1.65, cy + sy * 1.65),
                    p(cx + sx * 1.65, cy - sy * 0.85),
                ),
                0.96,
                blue,
            );
        }
    }
}
