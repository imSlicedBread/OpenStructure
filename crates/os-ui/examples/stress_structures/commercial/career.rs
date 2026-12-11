use super::*;

fn monitor(b: &mut Premises<'_>, n: usize, y: f64, zinc: Id) -> Result<()> {
    let (x0, x1, y1) = (2.2, 11.2, y + 1.6);
    let glass = FramedGlass::new(b.a, b.glass, b.steel);
    for (label, bounds) in [
        ("south back", [x0, y, x1, y + 0.12]),
        ("west cheek", [x0, y + 0.12, x0 + 0.12, y1]),
        ("east cheek", [x1 - 0.12, y + 0.12, x1, y1]),
    ] {
        b.slab(&format!("Monitor {n} / {label}"), bounds, 5.18, 1.26, zinc);
    }
    glass.screen(
        b.a,
        b.level,
        format!("Monitor {n} / north glazing"),
        [p(x0 + 0.12, y1 - 0.04), p(x1 - 0.12, y1 - 0.04)],
        3.92,
        1.26,
    )?;
    b.lid(
        &format!("Monitor {n} / cap"),
        rectangle(x0 - 0.15, y - 0.15, x1 + 0.15, y1 + 0.15),
        vec![],
        5.32,
        0.14,
        zinc,
    );
    Ok(())
}

pub(crate) fn printworks(a: &mut Assembly, l: Id) -> Result<()> {
    let mut b = Premises::new(
        a,
        l,
        ("Clay brick", 1840., [186, 126, 86]),
        ("Maple", [196, 161, 114]),
        ("Ink green steel", [54, 76, 69]),
    );
    let zinc = b.a.material("Patinated zinc", 7100., [105, 134, 128]);
    b.slab(
        "Workshop raft",
        [-0.12, -0.12, 18.12, 12.12],
        0.,
        0.22,
        b.stone,
    );
    b.slab(
        "Entry paving",
        [-0.12, -1.6, 18.12, -0.12],
        -0.015,
        0.12,
        b.stone,
    );
    b.wall(
        "Street gallery wall",
        [0., 0.],
        [18., 0.],
        3.72,
        b.shell,
        &[
            ("Gallery west", 1.0, b.display),
            ("Gallery door", 5.4, b.entry),
            ("Gallery east", 8.2, b.display),
            ("Pin-up window", 13.05, b.display),
        ],
    );
    b.wall(
        "Loading elevation",
        [0., 12.],
        [18., 12.],
        3.72,
        b.shell,
        &[
            ("Pressroom light", 3.0, b.sash),
            ("Paper delivery", 14.6, b.entry),
        ],
    );
    b.wall(
        "West wall",
        [0., 0.],
        [0., 12.],
        3.72,
        b.shell,
        &[("Press window", 6.4, b.sash)],
    );
    b.wall(
        "East wall",
        [18., 0.],
        [18., 12.],
        3.72,
        b.shell,
        &[("Paper store light", 8.3, b.sash)],
    );
    b.wall(
        "Gallery partition",
        [0., 3.8],
        [18., 3.8],
        3.72,
        b.lining,
        &[
            ("Observation glass", 2.8, b.display),
            ("Pressroom entry", 7.2, b.staff),
            ("Visitor WC", 15.5, b.staff),
        ],
    );
    b.wall(
        "Paper store partition",
        [12.8, 3.8],
        [12.8, 12.],
        3.72,
        b.lining,
        &[("Store access", 4.1, b.staff)],
    );
    b.wall(
        "Washroom return",
        [12.8, 6.5],
        [18., 6.5],
        3.72,
        b.lining,
        &[],
    );
    b.washroom(16.0, 5.9);
    let holes = [4.72, 8.82]
        .map(|y| rectangle(2.32, y + 0.12, 11.08, y + 1.48))
        .to_vec();
    b.lid(
        "Perforated workshop roof",
        rectangle(-0.23, -0.23, 18.23, 12.23),
        holes,
        3.92,
        0.20,
        zinc,
    );
    for (i, y) in [4.72, 8.82].into_iter().enumerate() {
        monitor(&mut b, i + 1, y, zinc)?;
    }
    b.lid(
        "Gallery entrance blade",
        rectangle(4.85, -1.5, 7.55, -0.08),
        vec![],
        2.87,
        0.11,
        b.steel,
    );
    for (i, x) in [4.3, 9.2].into_iter().enumerate() {
        b.parts(
            "Pressroom",
            "press plinth",
            b.steel,
            [1.32, 1.72, 0.75],
            &[[x, 6.65, 0.]],
        );
        b.parts(
            "Pressroom",
            "press bed",
            b.timber,
            [1.6, 2.05, 0.14],
            &[[x, 6.65, 0.75]],
        );
        for xx in [x - 0.68, x + 0.68] {
            b.parts(
                "Pressroom",
                "roller cheek",
                b.steel,
                [0.15, 0.50, 0.36],
                &[[xx, 6.85, 0.89]],
            );
        }
        b.parts(
            "Pressroom",
            &format!("roller housing {}", i + 1),
            b.steel,
            [1.24, 0.33, 0.24],
            &[[x, 6.85, 0.99]],
        );
    }
    b.parts(
        "Proofing",
        "maple worktop",
        b.timber,
        [8.8, 0.85, 0.10],
        &[[6.6, 10.75, 0.84]],
    );
    b.parts(
        "Proofing",
        "pedestal",
        b.steel,
        [0.5, 0.70, 0.84],
        &[[2.65, 10.75, 0.], [6.6, 10.75, 0.], [10.55, 10.75, 0.]],
    );
    b.parts(
        "Gallery",
        "print ledge",
        b.timber,
        [3.15, 0.27, 0.08],
        &[[10.5, 3.52, 0.96], [14.1, 3.52, 0.96]],
    );
    b.parts(
        "Store",
        "flat file cabinet",
        b.timber,
        [1.4, 0.85, 1.15],
        &[[14.15, 10.8, 0.], [16.0, 10.8, 0.]],
    );
    b.a.rooms(
        l,
        &[
            ("01", "Public gallery", 4., 2.),
            ("02", "Pressroom", 6., 8.),
            ("03", "Paper store", 14., 8.),
            ("04", "Washroom", 15., 5.),
        ],
    )
}

pub(crate) fn trailhead(a: &mut Assembly, ground: Id, building: Id) -> Result<()> {
    let upper = Level::new(
        "core.level",
        LevelParams {
            name: "Map porch".into(),
            elevation: 0.60,
            building,
        },
    );
    let l = upper.id();
    a.commands.push(Command::AddLevel(upper));
    let mut b = Premises::new(
        a,
        l,
        ("Larch boards", 600., [175, 142, 99]),
        ("Douglas fir", [159, 115, 76]),
        ("Pine green enamel", [57, 90, 78]),
    );
    let patina = b.a.material("Weathered copper", 8500., [107, 143, 125]);
    let rock = b.a.material("Granite", 2630., [177, 175, 161]);
    b.a.layer(
        "Trail arrival",
        ground,
        rectangle(-2.2, -2.55, 0., -0.45),
        vec![],
        rock,
        (0., 0.16),
    );
    b.a.commands.push(Command::AddRamp(Ramp::new(
        "core.ramp",
        RampParams {
            name: "Inclined boardwalk".into(),
            lower_level: ground,
            upper_level: l,
            start: p(0., -1.5),
            end: p(12., -1.5),
            width: 1.8,
            structural_thickness: 0.17,
            material: Some(b.timber),
        },
    )));
    let pitch = RoofPlane {
        level: ground,
        origin: p(0., 0.),
        elevation: 0.95,
        gradient: p(0.05, 0.),
    };
    for (side, y) in [("trail", -2.37), ("grove", -0.63)] {
        pitch.panel(
            b.a,
            &format!("{side} edge rail"),
            b.steel,
            [0., y - 0.03, 12., y + 0.03],
            vec![],
            (0., 0.055),
        );
        for i in 0..=8 {
            let x = 0.045 + f64::from(i) * 1.488;
            rectangular_post(
                b.a,
                ground,
                format!("{side} rail post {}", i + 1),
                p(x, y),
                [0.06, 0.06, 0.90],
                x * 0.05,
                b.steel,
            );
        }
    }
    b.slab(
        "Turning landing",
        [12., -2.55, 14.4, 0.],
        0.,
        0.19,
        b.timber,
    );
    b.slab("Map porch", [7.75, 0., 19.25, 1.88], 0., 0.19, b.timber);
    b.slab(
        "Visitor building",
        [7.88, 1.88, 19.12, 7.12],
        0.,
        0.22,
        b.stone,
    );
    for x in [8.15, 12.2, 14.2, 18.85] {
        for y in [0.26, 6.8] {
            rectangular_post(
                b.a,
                ground,
                format!("Foundation pier {x} / {y}"),
                p(x, y),
                [0.32, 0.36, 0.46],
                -0.05,
                rock,
            );
        }
    }
    for x in [12.25, 14.15] {
        rectangular_post(
            b.a,
            ground,
            format!("Turning landing pier {x}"),
            p(x, -2.3),
            [0.32, 0.36, 0.46],
            -0.05,
            rock,
        );
    }
    b.wall(
        "Porch elevation",
        [8., 2.],
        [19., 2.],
        3.06,
        b.shell,
        &[
            ("Map window", 0.75, b.display),
            ("Map room entrance", 4.32, b.entry),
            ("Store door", 9.06, b.staff),
        ],
    );
    b.wall(
        "Forest elevation",
        [8., 7.],
        [19., 7.],
        3.06,
        b.shell,
        &[
            ("Map desk daylight", 2.3, b.display),
            ("Equipment light", 8.75, b.sash),
        ],
    );
    b.wall(
        "West end",
        [8., 2.],
        [8., 7.],
        3.06,
        b.shell,
        &[("Trail view", 1.5, b.sash)],
    );
    b.wall("East end", [19., 2.], [19., 7.], 3.06, b.shell, &[]);
    b.wall(
        "Equipment partition",
        [15.5, 2.],
        [15.5, 7.],
        3.06,
        b.lining,
        &[("Staff link", 2.55, b.staff)],
    );
    b.lid(
        "Copper porch and map room roof",
        rectangle(7.48, -0.30, 19.52, 7.32),
        vec![],
        3.26,
        0.20,
        patina,
    );
    for x in [8.04, 11.62, 15.25, 18.96] {
        b.post(
            format!("Veranda post {x}"),
            [x, 0.22],
            [0.15, 0.15, 2.84],
            b.timber,
        );
    }
    b.parts(
        "Veranda",
        "edge beam",
        b.timber,
        [11.1, 0.17, 0.22],
        &[[13.5, 0.22, 2.84]],
    );
    b.parts(
        "Map room",
        "chart table",
        b.timber,
        [3.44, 0.98, 0.12],
        &[[11.8, 5.35, 0.80]],
    );
    b.parts(
        "Map room",
        "chart cabinet",
        b.steel,
        [0.78, 0.81, 0.80],
        &[[10.65, 5.35, 0.], [12.95, 5.35, 0.]],
    );
    b.parts(
        "Equipment",
        "shelves",
        b.timber,
        [2.65, 0.58, 0.09],
        &[[17.1, 6.48, 0.4], [17.1, 6.48, 1.0], [17.1, 6.48, 1.6]],
    );
    for x in [15.85, 18.35] {
        b.parts(
            "Equipment",
            "shelf upright",
            b.steel,
            [0.08, 0.55, 1.79],
            &[[x, 6.48, 0.]],
        );
    }
    for (name, x, y, w, d) in [
        ("landing south", 13.2, -2.51, 2.4, 0.075),
        ("landing east", 14.36, -1.26, 0.075, 2.5),
        ("porch west face", 7.79, 0.95, 0.075, 1.9),
        ("porch east face", 19.21, 0.95, 0.075, 1.9),
        ("porch west edge", 9.875, 0.04, 4.25, 0.075),
        ("porch east edge", 16.825, 0.04, 4.85, 0.075),
    ] {
        b.parts("Porch guard", name, b.steel, [w, d, 0.065], &[[x, y, 0.90]]);
        let count = (w.max(d) / 1.4).ceil() as u32;
        for i in 0..=count {
            let t = f64::from(i) / f64::from(count) - 0.5;
            let (dx, dy) = if w > d {
                (t * (w - 0.07), 0.)
            } else {
                (0., t * (d - 0.07))
            };
            b.post(
                format!("{name} baluster {}", i + 1),
                [x + dx, y + dy],
                [0.06, 0.06, 0.90],
                b.steel,
            );
        }
    }
    b.a.rooms(
        l,
        &[
            ("01", "Map room", 11.5, 4.),
            ("02", "Field equipment", 17., 4.),
        ],
    )
}

pub(crate) fn listening(a: &mut Assembly, l: Id) -> Result<()> {
    let mut b = Premises::new(
        a,
        l,
        ("Oxblood brick", 1850., [151, 82, 70]),
        ("Oiled cherry", [184, 134, 93]),
        ("Graphite steel", [67, 72, 75]),
    );
    let felt = b.a.material("Indigo felt", 240., [81, 105, 132]);
    let roof = b.a.material("Dark standing seam", 7100., [91, 102, 106]);
    b.slab(
        "Listening room floor",
        [-0.12, -0.12, 14.52, 10.92],
        0.,
        0.24,
        b.stone,
    );
    b.slab(
        "Foyer forecourt",
        [-0.12, -2., 4.3, -0.12],
        -0.015,
        0.14,
        b.stone,
    );
    b.wall(
        "Street elevation",
        [0., 0.],
        [14.4, 0.],
        4.58,
        b.shell,
        &[("Foyer doors", 0.65, b.entry)],
    );
    b.wall(
        "North wall",
        [0., 10.8],
        [14.4, 10.8],
        4.58,
        b.shell,
        &[
            ("Green room window", 0.8, b.sash),
            ("Hall side exit", 10.5, b.staff),
        ],
    );
    b.wall(
        "West wall",
        [0., 0.],
        [0., 10.8],
        4.58,
        b.shell,
        &[
            ("Foyer light", 0.6, b.sash),
            ("Artists' entry", 7.6, b.staff),
        ],
    );
    b.wall("Stage end", [14.4, 0.], [14.4, 10.8], 4.58, b.shell, &[]);
    b.wall(
        "Hall lining",
        [3.6, 0.],
        [3.6, 10.8],
        4.58,
        b.lining,
        &[
            ("Inner sound door", 4.8, b.staff),
            ("Green room to hall", 8.4, b.staff),
        ],
    );
    b.wall(
        "Foyer to sound lock",
        [0., 3.4],
        [3.6, 3.4],
        4.58,
        b.lining,
        &[("Outer sound door", 0.65, b.staff)],
    );
    b.wall(
        "Green room return",
        [0., 6.4],
        [3.6, 6.4],
        4.58,
        b.lining,
        &[],
    );
    b.lid(
        "Listening room roof",
        rectangle(-0.24, -0.24, 14.64, 11.04),
        vec![],
        4.82,
        0.24,
        roof,
    );
    b.lid(
        "Foyer canopy",
        rectangle(-0.25, -1.95, 3.88, -0.09),
        vec![],
        2.90,
        0.15,
        b.timber,
    );
    b.slab(
        "Performance platform",
        [12.05, 1.65, 14.25, 9.15],
        0.18,
        0.18,
        b.timber,
    );
    for x in [5.7, 7.3, 8.9, 10.5] {
        for y in [3.25, 7.55] {
            b.parts(
                "Audience",
                "seat",
                b.timber,
                [0.55, 2.7, 0.095],
                &[[x, y, 0.38]],
            );
            b.parts(
                "Audience",
                "upholstered back",
                felt,
                [0.11, 2.7, 0.43],
                &[[x - 0.22, y, 0.475]],
            );
            b.parts(
                "Audience",
                "seat supports",
                b.steel,
                [0.34, 0.12, 0.38],
                &[[x, y - 0.99, 0.], [x, y + 0.99, 0.]],
            );
        }
    }
    for (i, x) in [4.75, 6.15, 7.55, 8.95, 10.35, 11.75]
        .into_iter()
        .enumerate()
    {
        let h = if i % 2 == 0 { 0.58 } else { 0.82 };
        b.parts(
            "Overhead",
            &format!("felt fin {}", i + 1),
            felt,
            [0.13, 8.4, h],
            &[[x, 5.4, 4.14 - h]],
        );
        b.parts(
            "Overhead",
            "hanger",
            b.steel,
            [0.045, 0.045, 0.44],
            &[[x, 2.2, 4.14], [x, 8.6, 4.14]],
        );
    }
    for i in 0..18 {
        b.parts(
            "Stage",
            "cherry slat",
            b.timber,
            [0.10, 0.12, 3.1],
            &[[14.24, 1.85 + f64::from(i) * 0.42, 0.18]],
        );
    }
    b.parts(
        "Foyer",
        "ticket desk",
        b.timber,
        [1.22, 0.59, 0.96],
        &[[2.72, 2.66, 0.]],
    );
    b.parts(
        "Green room",
        "wardrobe",
        b.timber,
        [1.15, 0.62, 1.82],
        &[[1.9, 10.2, 0.]],
    );
    b.a.rooms(
        l,
        &[
            ("01", "Foyer", 1.6, 2.),
            ("02", "Sound lock", 2., 5.),
            ("03", "Green room", 2., 8.),
            ("04", "Listening hall", 7.7, 5.3),
        ],
    )
}
