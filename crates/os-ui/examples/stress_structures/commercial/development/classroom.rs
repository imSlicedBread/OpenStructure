use super::*;

pub(crate) fn school(a: &mut Assembly, l: Id) -> Result<()> {
    let mut b = Premises::new(
        a,
        l,
        ("Limewashed masonry", 1670., [218, 205, 172]),
        ("Larch", [177, 133, 85]),
        ("Oxide red steel", [154, 76, 55]),
    );
    let zinc = b.a.material("Blue grey zinc", 7100., [100, 126, 133]);
    b.a.material("Washed river gravel", 1770., [170, 158, 132]);
    b.a.material("Planted filter surface", 1200., [115, 137, 90]);
    b.slab(
        "Teaching raft",
        [-0.12, 5.90, 14.12, 10.92],
        0.,
        0.22,
        b.stone,
    );
    b.slab("Studio raft", [-0.12, -0.12, 4.90, 5.90], 0., 0.22, b.stone);
    b.slab(
        "Court paving",
        [4.90, -0.12, 14.12, 5.90],
        -0.015,
        0.20,
        b.stone,
    );
    b.wall(
        "North classroom wall",
        [0., 10.8],
        [14., 10.8],
        4.10,
        b.shell,
        &[
            ("North light A", 1.2, b.display),
            ("North light B", 5.4, b.display),
            ("North light C", 9.8, b.display),
        ],
    );
    b.wall(
        "East classroom end",
        [14., 6.],
        [14., 10.8],
        4.10,
        b.shell,
        &[("Classroom east door", 1.75, b.staff)],
    );
    b.wall(
        "West classroom end",
        [0., 6.],
        [0., 10.8],
        4.10,
        b.shell,
        &[("West classroom light", 1.35, b.sash)],
    );
    b.wall(
        "Classroom gallery wall",
        [4.8, 6.],
        [14., 6.],
        4.10,
        b.shell,
        &[
            ("Court doors", 0.70, b.entry),
            ("Court window", 3.25, b.sash),
        ],
    );
    let high_light = b.a.opening_type(
        "Studio roof clerestory",
        OpeningKind::Window,
        [1.74, 0.47, 3.42],
        WindowOperation::Fixed,
        b.glass,
        b.steel,
    );
    b.wall(
        "Studio link",
        [0., 6.],
        [4.8, 6.],
        4.10,
        b.shell,
        &[
            ("Clerestory above studio", 0.52, high_light),
            ("Studio link door", 2.8, b.staff),
        ],
    );
    b.wall(
        "Studio court edge",
        [4.8, 0.],
        [4.8, 6.],
        3.15,
        b.shell,
        &[
            ("Studio door", 1.55, b.staff),
            ("Wet bench light", 3.55, b.sash),
        ],
    );
    b.wall(
        "West studio wall",
        [0., 0.],
        [0., 6.],
        3.15,
        b.shell,
        &[("Sink light", 3.6, b.sash)],
    );
    b.wall(
        "Studio gable",
        [0., 0.],
        [4.8, 0.],
        3.15,
        b.shell,
        &[("Studio south sash", 2.55, b.sash)],
    );
    b.wall(
        "WC side",
        [1.95, 0.],
        [1.95, 2.7],
        3.15,
        b.lining,
        &[("Studio WC", 0.8, b.staff)],
    );
    b.wall("WC back", [0., 2.7], [1.95, 2.7], 3.15, b.lining, &[]);
    b.washroom(0.55, 1.0);
    b.lid(
        "High classroom roof",
        rectangle(-0.23, 5.80, 14.28, 11.02),
        vec![],
        4.32,
        0.22,
        zinc,
    );
    b.lid(
        "Low studio roof",
        rectangle(-0.22, -0.23, 4.99, 5.92),
        vec![],
        3.35,
        0.20,
        zinc,
    );
    for x in [2.6, 6.8, 11.0] {
        b.parts(
            "Classroom",
            "work table",
            b.timber,
            [2.25, 0.86, 0.08],
            &[[x, 8.6, 0.74]],
        );
        b.parts(
            "Classroom",
            "table leg",
            b.steel,
            [0.12, 0.70, 0.74],
            &[[x - 0.91, 8.6, 0.], [x + 0.91, 8.6, 0.]],
        );
    }
    b.parts(
        "Wet studio",
        "preparation counter",
        b.timber,
        [0.63, 2.50, 0.88],
        &[[0.49, 4.35, 0.]],
    );
    b.a.rooms(
        l,
        &[
            ("01", "Field classroom", 8., 8.),
            ("02", "Wet studio", 3., 3.),
            ("03", "Washroom", 1., 1.),
        ],
    )
}

pub(crate) fn school_canopy(a: &mut Assembly, m: &Model, l: Id) -> Result<()> {
    let wood = material(m, "Larch")?;
    let zinc = material(m, "Blue grey zinc")?;
    let steel = material(m, "Oxide red steel")?;
    for (name, y, outer, sign) in [("south", 2.59, 0.56, -1.), ("north", 2.81, 5.23, 1.)] {
        let plane = RoofPlane {
            level: l,
            origin: p(5.30, y),
            elevation: 3.12,
            gradient: p(-0.018, sign * 0.18),
        };
        plane.panel(
            a,
            &format!("Catchment / {name} wing"),
            zinc,
            [5.30, y.min(outer), 12.48, y.max(outer)],
            vec![],
            (0., 0.10),
        );
        for x in [5.72, 8.86, 12.06] {
            plane.panel(
                a,
                &format!("Catchment / {name} rafter {x}"),
                wood,
                [x - 0.07, y.min(outer), x + 0.07, y.max(outer)],
                vec![],
                (-0.10, 0.19),
            );
        }
        let support_y = y + sign * 1.35;
        let beam = RoofPlane {
            level: l,
            origin: p(5.30, support_y),
            elevation: plane.height(5.30, support_y) - 0.29,
            gradient: p(-0.018, 0.),
        };
        beam.panel(
            a,
            &format!("Catchment / {name} bearer"),
            wood,
            [5.44, support_y - 0.09, 12.30, support_y + 0.09],
            vec![],
            (0., 0.20),
        );
        for x in [5.72, 12.06] {
            rectangular_post(
                a,
                l,
                format!("Catchment / {name} post {x}"),
                p(x, support_y),
                [0.14, 0.14, beam.height(x, support_y) - 0.20 + 0.015],
                -0.015,
                steel,
            );
        }
    }
    Ok(())
}

pub(crate) fn school_valley(a: &mut Assembly, m: &Model, l: Id) -> Result<()> {
    let zinc = material(m, "Blue grey zinc")?;
    let steel = material(m, "Oxide red steel")?;
    let invert = RoofPlane {
        level: l,
        origin: p(5.30, 2.70),
        elevation: 2.99,
        gradient: p(-0.018, 0.),
    };
    for (name, b, section) in [
        ("trough", [5.28, 2.54, 12.83, 2.86], (0., 0.028)),
        ("south lip", [5.28, 2.54, 12.83, 2.575], (0.112, 0.112)),
        ("north lip", [5.28, 2.825, 12.83, 2.86], (0.112, 0.112)),
        ("head closure", [5.28, 2.575, 5.31, 2.825], (0.112, 0.112)),
    ] {
        invert.panel(
            a,
            &format!("Rain valley / {name}"),
            zinc,
            b,
            vec![],
            section,
        );
    }
    // The outlet is open at its low end. Closely spaced copper cups mark the fall to the stone channel.
    let copper = a.material("Copper collector", 8900., [185, 116, 69]);
    let mut f = Fittings {
        a,
        level: l,
        bay: "Rain valley",
    };
    f.members(
        "chain spine",
        steel,
        [0.026, 0.026, 2.70],
        &[[12.85, 2.70, 0.12]],
    );
    for i in 0..10 {
        let z = 0.22 + f64::from(i) * 0.27;
        f.a.layer(
            &format!("Rain valley / collector cup {}", i + 1),
            l,
            rectangle(12.775, 2.625, 12.925, 2.775),
            vec![rectangle(12.80, 2.65, 12.90, 2.75)],
            copper,
            (z, 0.065),
        );
    }
    Ok(())
}

pub(crate) fn school_bed(a: &mut Assembly, m: &Model, l: Id) -> Result<()> {
    let gravel = material(m, "Washed river gravel")?;
    let plants = material(m, "Planted filter surface")?;
    let steel = material(m, "Oxide red steel")?;
    let wood = material(m, "Larch")?;
    let excavation = vec![
        p(9.45, 0.30),
        p(13.65, 0.30),
        p(13.65, 1.75),
        p(13.15, 1.75),
        p(13.15, 3.18),
        p(12.55, 3.18),
        p(12.55, 1.75),
        p(9.45, 1.75),
    ];
    floor_voids(a, m, "Court paving", vec![excavation])?;
    plate(
        a,
        l,
        "Rain garden / planting mix",
        [9.45, 0.30, 13.65, 1.75],
        -0.27,
        0.24,
        plants,
    );
    plate(
        a,
        l,
        "Rain garden / retained column footing",
        [11.89, 1.07, 12.23, 1.41],
        -0.015,
        0.495,
        material(m, "Honed aggregate")?,
    );
    RoofPlane {
        level: l,
        origin: p(12.85, 1.75),
        elevation: -0.25,
        gradient: p(0., 0.065),
    }
    .panel(
        a,
        "Rain garden / stone inlet",
        gravel,
        [12.55, 1.75, 13.15, 3.18],
        vec![],
        (0., 0.11),
    );
    let mut f = Fittings {
        a,
        level: l,
        bay: "Rain garden",
    };
    f.members(
        "crossing bearer",
        steel,
        [0.87, 0.06, 0.07],
        &[[12.85, 2.03, -0.135], [12.85, 2.45, -0.135]],
    );
    for i in 0..5 {
        f.members(
            &format!("crossing slat {}", i + 1),
            wood,
            [0.102, 0.55, 0.05],
            &[[12.61 + 0.12 * f64::from(i), 2.24, -0.065]],
        );
    }
    let leaf = f.a.material("Sedge leaf", 450., [90, 119, 72]);
    for (i, (x, y)) in [
        (9.96, 0.72),
        (10.42, 1.29),
        (11.14, 0.80),
        (12.07, 1.16),
        (13.11, 0.82),
    ]
    .into_iter()
    .enumerate()
    {
        for j in 0..7 {
            let angle = (j as f64 / 7.0) * std::f64::consts::TAU + i as f64 * 0.42;
            let (dy, dx) = angle.sin_cos();
            let reach = 0.15 + (j % 3) as f64 * 0.036;
            let rise = 0.29 + (j % 2) as f64 * 0.095;
            let blade = RoofPlane {
                level: l,
                origin: p(x, y),
                elevation: -0.27,
                gradient: p(dx * rise / reach, dy * rise / reach),
            };
            blade.polygon(
                f.a,
                &format!("Rain garden / sedge {} blade {}", i + 1, j + 1),
                leaf,
                vec![
                    p(x + dy * 0.032, y - dx * 0.032),
                    p(x + dx * reach, y + dy * reach),
                    p(x - dy * 0.032, y + dx * 0.032),
                ],
                vec![],
                (0.012, 0.012),
            );
        }
    }
    Ok(())
}

pub(crate) fn school_station(a: &mut Assembly, m: &Model, l: Id) -> Result<()> {
    let steel = material(m, "Oxide red steel")?;
    let wood = material(m, "Larch")?;
    let glass = material(m, "Clear shop glass")?;
    let white = material(m, "White ceramic")?;
    let wall = m
        .walls
        .values()
        .find(|w| w.parameters.name == "Classroom gallery wall")
        .unwrap();
    let ty = a.opening_type(
        "Field sample hatch",
        OpeningKind::Window,
        [1.90, 1.20, 0.99],
        WindowOperation::Sliding,
        glass,
        steel,
    );
    a.opening(
        "Field sample hatch",
        wall.id(),
        6.52,
        ty,
        OpeningState::Default,
    );
    let mut f = Fittings {
        a,
        level: l,
        bay: "Field station",
    };
    f.members(
        "sample counter",
        wood,
        [2.29, 0.67, 0.085],
        &[[12.27, 5.56, 0.89]],
    );
    f.members(
        "counter standard",
        steel,
        [0.10, 0.50, 0.91],
        &[[11.30, 5.58, -0.015], [13.24, 5.58, -0.015]],
    );
    f.members(
        "staff gauge",
        wood,
        [0.16, 0.06, 1.44],
        &[[13.04, 2.91, -0.22]],
    );
    for i in 0..13 {
        let width = if i % 5 == 0 { 0.13 } else { 0.075 };
        f.members(
            &format!("gauge mark {}", i + 1),
            white,
            [width, 0.01, 0.014],
            &[[13.04, 2.875, -0.17 + f64::from(i) * 0.10]],
        );
    }
    Ok(())
}
