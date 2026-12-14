use super::*;

pub(super) fn detail(title: &str) -> Option<Detail> {
    Some(match title {
        "Hearth Lane Bakehouse" => Detail {
            name: "Northlight and cooling trays",
            ends: [p(5.17, 6.74), p(5.17, 9.43)],
            heights: [-0.15, 5.39],
            build: bake_room,
        },
        "Spoke Yard Cycles" => Detail {
            name: "Wheel bench and repair aisle",
            ends: [p(14.2, 4.63), p(14.2, 8.15)],
            heights: [-0.14, 2.48],
            build: wheel_bench,
        },
        "Fern Court Offices" => Detail {
            name: "Materials room and focus desk",
            ends: [p(10.31, 9.94), p(16.24, 9.94)],
            heights: [-0.15, 3.35],
            build: focus_room,
        },
        _ => return None,
    })
}

fn bake_room(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let zinc = material(m, "Charcoal zinc")?;
    let bronze = material(m, "Dark bronze")?;
    let glass = material(m, "Clear shop glass")?;
    let oak = material(m, "Oiled oak")?;
    let steel = material(m, "Brushed steel")?;
    let host = m
        .roofs
        .values()
        .find(|r| r.parameters.name == "Bakehouse roof")
        .ok_or_else(|| Error::Invalid("Missing bakehouse roof".into()))?;
    let opening = rectangle(4.12, 7.20, 8.08, 8.96);
    let mut roof = host.parameters.clone();
    roof.holes.push(opening.clone());
    a.commands.push(Command::UpdateRoof {
        id: host.id(),
        parameters: roof,
    });
    let eave = rectangle(4., 7.08, 8.20, 9.08);
    a.layer(
        "Dough room / lightwell curb",
        level,
        eave.clone(),
        vec![opening],
        zinc,
        (4.03, 0.13),
    );
    let west = p(4.40, 8.63);
    let east = p(7.80, 8.63);
    let rise = 1.03;
    let plane = |origin, gradient| RoofPlane {
        level,
        origin,
        elevation: 4.13,
        gradient,
    };
    let south = plane(eave[0], p(0., rise / (west.y - eave[0].y)));
    south.polygon(
        a,
        "Dough room / zinc pitch",
        zinc,
        vec![eave[0], eave[1], east, west],
        vec![],
        (0., 0.10),
    );
    for (i, (a0, b0, ridge, dx)) in [
        (eave[1], eave[2], east, -0.40),
        (eave[3], eave[0], west, 0.40),
    ]
    .into_iter()
    .enumerate()
    {
        plane(a0, p(rise / dx, 0.)).polygon(
            a,
            &format!("Dough room / zinc hip {}", i + 1),
            zinc,
            vec![a0, b0, ridge],
            vec![],
            (0., 0.10),
        );
    }
    let lerp = |u: Point2, v: Point2, t: f64| p(u.x + (v.x - u.x) * t, u.y + (v.y - u.y) * t);
    for i in 1..7 {
        let t = f64::from(i) / 7.;
        south.polygon(
            a,
            &format!("Dough room / standing seam {i}"),
            zinc,
            vec![
                lerp(eave[0], eave[1], t - 0.003),
                lerp(eave[0], eave[1], t + 0.003),
                lerp(west, east, t + 0.003),
                lerp(west, east, t - 0.003),
            ],
            vec![],
            (0.025, 0.025),
        );
    }
    let north = plane(eave[3], p(0., -rise / (eave[3].y - west.y)));
    let pane_point =
        |along, down| lerp(lerp(west, east, along), lerp(eave[3], eave[2], along), down);
    let mut lights = Vec::new();
    for i in 0..4 {
        let left = f64::from(i) / 4. + 0.008;
        let right = f64::from(i + 1) / 4. - 0.008;
        let pane = vec![
            pane_point(left, 0.06),
            pane_point(right, 0.06),
            pane_point(right, 0.94),
            pane_point(left, 0.94),
        ];
        north.polygon(
            a,
            &format!("Dough room / north pane {}", i + 1),
            glass,
            pane.clone(),
            vec![],
            (-0.014, 0.030),
        );
        lights.push(pane);
    }
    north.polygon(
        a,
        "Dough room / north glazing frame",
        bronze,
        vec![eave[2], eave[3], west, east],
        lights,
        (0., 0.10),
    );

    let mut f = Fittings {
        a,
        level,
        bay: "Dough room",
    };
    f.members(
        "tray rack upright",
        steel,
        [0.045, 0.045, 0.84],
        &[
            [4.85, 7.62, 0.],
            [4.85, 8.48, 0.],
            [5.79, 7.62, 0.],
            [5.79, 8.48, 0.],
        ],
    );
    for (i, z) in [0.16, 0.39, 0.62].into_iter().enumerate() {
        let name = |s: &str| format!("tray {} {s}", i + 1);
        f.members(
            &name("runner"),
            steel,
            [0.060, 0.91, 0.027],
            &[[4.895, 8.05, z], [5.745, 8.05, z]],
        );
        f.members(
            &name("edge"),
            oak,
            [0.88, 0.045, 0.065],
            &[[5.32, 7.625, z + 0.027], [5.32, 8.475, z + 0.027]],
        );
        let slats: Vec<_> = (0..8)
            .map(|j| [4.935 + f64::from(j) * 0.11, 8.05, z + 0.045])
            .collect();
        f.members(&name("slat"), oak, [0.067, 0.805, 0.035], &slats);
        f.members(
            &name("pull"),
            steel,
            [0.17, 0.04, 0.022],
            &[[5.32, 7.584, z + 0.057]],
        );
    }
    Ok(())
}

fn circle(center: Point2, r: f64, y_scale: f64) -> Vec<Point2> {
    (0..32)
        .map(|i| {
            let t = f64::from(i) * std::f64::consts::TAU / 32.;
            p(center.x + r * t.cos(), center.y + r * t.sin() * y_scale)
        })
        .collect()
}

fn wheel_bench(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let birch = material(m, "Birch plywood")?;
    let metal = material(m, "Graphite steel")?;
    let yellow = material(m, "Ochre enamel")?;
    let zinc = material(m, "Galvanized sheet")?;
    for c in m
        .casework
        .values()
        .filter(|c| c.parameters.name.starts_with("Repair shop / stand 2 "))
    {
        move_casework(a, c, 0., -0.50);
    }
    let mut f = Fittings {
        a,
        level,
        bay: "Wheel bench",
    };
    f.members(
        "birch worktop",
        birch,
        [3.65, 0.86, 0.065],
        &[[12.82, 7.41, 0.845]],
    );
    f.members(
        "portal leg",
        metal,
        [0.055, 0.055, 0.785],
        &[
            [11.12, 7.09, 0.],
            [11.12, 7.72, 0.],
            [12.83, 7.09, 0.],
            [12.83, 7.72, 0.],
            [14.48, 7.09, 0.],
            [14.48, 7.72, 0.],
        ],
    );
    f.members(
        "portal head",
        metal,
        [0.072, 0.76, 0.060],
        &[
            [11.12, 7.405, 0.785],
            [12.83, 7.405, 0.785],
            [14.48, 7.405, 0.785],
        ],
    );
    f.members(
        "lower shelf",
        birch,
        [1.65, 0.70, 0.045],
        &[[11.975, 7.41, 0.185]],
    );
    f.members(
        "shelf bearer",
        metal,
        [1.66, 0.044, 0.05],
        &[[11.975, 7.09, 0.135], [11.975, 7.72, 0.135]],
    );
    f.members(
        "spoke bin",
        yellow,
        [0.38, 0.46, 0.16],
        &[
            [11.48, 7.38, 0.23],
            [11.97, 7.38, 0.23],
            [12.46, 7.38, 0.23],
        ],
    );
    f.members(
        "rim rail",
        yellow,
        [3.58, 0.085, 0.095],
        &[[12.82, 7.82, 2.095]],
    );
    let scale_y = 0.32;
    let inclination = (1.0_f64 - scale_y * scale_y).sqrt() / scale_y;
    for (i, x) in [11.45, 12.83, 14.20].into_iter().enumerate() {
        let c = p(x, 7.62);
        let plane = RoofPlane {
            level,
            origin: c,
            elevation: 1.853,
            gradient: p(0., inclination),
        };
        plane.polygon(
            f.a,
            &format!("Wheel bench / hanging rim {}", i + 1),
            zinc,
            circle(c, 0.335, scale_y),
            vec![circle(c, 0.307, scale_y)],
            (0., 0.053),
        );
        f.members(
            &format!("rim peg {}", i + 1),
            metal,
            [0.035, 0.17, 0.040],
            &[[x, 7.725, 2.09]],
        );
    }
    let c = p(14.20, 7.40);
    f.members(
        "lacing jig base",
        yellow,
        [0.36, 0.36, 0.04],
        &[[c.x, c.y, 0.91]],
    );
    f.members(
        "jig spindle",
        metal,
        [0.04, 0.04, 0.128],
        &[[c.x, c.y, 0.95]],
    );
    let rest_radius = 318.0 / 1_000.0;
    for i in 0..3 {
        let t = f64::from(i) * std::f64::consts::TAU / 3.;
        f.members(
            &format!("rim rest {}", i + 1),
            yellow,
            [0.075, 0.075, 0.16],
            &[[
                c.x + rest_radius * t.cos(),
                c.y + rest_radius * t.sin(),
                0.91,
            ]],
        );
    }
    f.a.layer(
        "Wheel bench / jig rim",
        level,
        circle(c, 0.337, 1.),
        vec![circle(c, 0.307, 1.)],
        zinc,
        (1.095, 0.025),
    );
    f.a.layer(
        "Wheel bench / hub flange",
        level,
        circle(c, 0.052, 1.),
        vec![],
        metal,
        (1.102, 0.028),
    );
    let offset = std::f64::consts::TAU / 6.;
    let len = (0.316_f64.powi(2) + 0.046_f64.powi(2) - 2. * 0.316 * 0.046 * offset.cos()).sqrt();
    let spoke = joinery_type(
        f.a,
        "Wheel bench / lacing spoke",
        [len, 0.004, 0.004],
        metal,
    );
    for i in 0..24 {
        let angle = f64::from(i) * std::f64::consts::TAU / 24.;
        let skew = if i % 2 == 0 { offset } else { -offset };
        let inner = p(
            c.x + 0.046 * (angle + skew).cos(),
            c.y + 0.046 * (angle + skew).sin(),
        );
        let outer = p(c.x + 0.316 * angle.cos(), c.y + 0.316 * angle.sin());
        joinery(
            f.a,
            &format!("Wheel bench / spoke {}", i + 1),
            level,
            spoke,
            p((inner.x + outer.x) / 2., (inner.y + outer.y) / 2.),
            1.081 + f64::from(i % 2) * 0.006,
            (outer.y - inner.y).atan2(outer.x - inner.x),
        );
    }
    Ok(())
}

fn focus_room(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let ash = material(m, "Thermally treated ash")?;
    let steel = material(m, "Deep green steel")?;
    let lining = material(m, "Warm plaster")?;
    let glass = material(m, "Clear shop glass")?;
    let felt = a.material("Moss wool felt", 180., [114, 133, 112]);
    let old_room = m
        .rooms
        .values()
        .find(|r| r.parameters.name == "Project room")
        .ok_or_else(|| Error::Invalid("Missing project room".into()))?;
    let window = opening(m, "East garden light")?;
    let mut q = window.parameters.clone();
    q.offset = 1.0;
    a.commands.push(Command::UpdateOpening {
        id: window.id(),
        parameters: q,
    });
    let door = opening(m, "East inner door")?;
    let OpeningDefinition::Typed { type_id } = door.parameters.definition else {
        return Err(Error::Invalid("Expected a typed studio door".into()));
    };
    a.opening(
        "Materials room door",
        door.parameters.host,
        0.80,
        type_id,
        OpeningState::Default,
    );
    let partition = Wall::new(
        os_walls::WALL_TYPE,
        WallParams {
            name: "Focus room partition".into(),
            level,
            path: straight(p(13.72, 8.16), p(13.72, 11.40)),
            height: 3.24,
            thickness: 0.14,
            material: Some(lining),
        },
    );
    let host = partition.id();
    let mut paths: Vec<_> = m
        .walls
        .values()
        .filter(|w| w.parameters.level == level)
        .map(|w| (w.id(), w.parameters.path))
        .collect();
    paths.extend(
        m.room_separation_lines
            .values()
            .filter(|s| s.parameters.level == level)
            .map(|s| (s.id(), straight(s.parameters.start, s.parameters.end))),
    );
    paths.push((host, partition.parameters.path));
    a.commands.push(Command::AddWall(partition));
    let light = a.opening_type(
        "Focus room / clerestory",
        OpeningKind::Window,
        [1.40, 0.70, 1.73],
        WindowOperation::Fixed,
        glass,
        steel,
    );
    a.opening(
        "Focus room / high light",
        host,
        0.92,
        light,
        OpeningState::Default,
    );
    let faces = os_geometry::rooms::derive_path_faces(&paths)
        .map_err(|e| Error::Invalid(format!("Studio subdivision: {e:?}")))?;
    for (name, number, seed) in [
        ("Materials room", "05", p(12.25, 9.48)),
        ("Focus room", "07", p(14.78, 9.52)),
    ] {
        let face = faces
            .assign_seed(seed)
            .map_err(|e| Error::Invalid(format!("{name}: {e:?}")))?;
        let mut room = old_room.parameters.clone();
        room.name = name.into();
        room.seed = seed;
        room.number = number.into();
        room.boundary_signature = face.key.host_signature();
        if number == "05" {
            a.commands.push(Command::UpdateRoom {
                id: old_room.id(),
                parameters: room,
            });
        } else {
            a.commands
                .push(Command::AddRoom(Room::new("core.room", room)));
        }
    }
    let cabinet = m
        .casework
        .values()
        .find(|c| c.parameters.name == "Project room / samples island")
        .ok_or_else(|| Error::Invalid("Missing sample island".into()))?;
    let mut base = cabinet.parameters.clone();
    base.center = p(12.11, 10.82);
    base.name = "Materials room / flat files".into();
    a.commands.push(Command::UpdateCasework {
        id: cabinet.id(),
        parameters: base,
    });
    let mut f = Fittings {
        a,
        level,
        bay: "Materials room",
    };
    f.members(
        "sample counter",
        ash,
        [2.40, 0.92, 0.045],
        &[[12.11, 10.82, 0.90]],
    );
    for i in 0..4 {
        let z = 0.10 + f64::from(i) * 0.185;
        f.members(
            &format!("drawer {}", i + 1),
            ash,
            [2.20, 0.035, 0.158],
            &[[12.11, 10.3625, z]],
        );
        f.members(
            &format!("drawer {} pulls", i + 1),
            steel,
            [0.13, 0.036, 0.025],
            &[[11.62, 10.327, z + 0.085], [12.60, 10.327, z + 0.085]],
        );
    }
    f.bay = "Focus room";
    f.members(
        "window desk",
        ash,
        [0.66, 1.70, 0.055],
        &[[15.55, 10.15, 0.705]],
    );
    f.members(
        "desk end",
        ash,
        [0.57, 0.055, 0.705],
        &[[15.56, 9.37, 0.0], [15.56, 10.93, 0.0]],
    );
    f.members(
        "chair base",
        steel,
        [0.37, 0.39, 0.405],
        &[[14.86, 10.13, 0.]],
    );
    f.members(
        "chair seat",
        felt,
        [0.49, 0.48, 0.065],
        &[[14.86, 10.13, 0.405]],
    );
    f.members(
        "chair back",
        felt,
        [0.062, 0.48, 0.38],
        &[[14.646, 10.13, 0.47]],
    );
    let panels: Vec<_> = (0..5)
        .map(|i| [13.8125, 8.62 + f64::from(i) * 0.60, 0.53])
        .collect();
    f.members("felt panel", felt, [0.045, 0.56, 1.08], &panels);
    Ok(())
}
