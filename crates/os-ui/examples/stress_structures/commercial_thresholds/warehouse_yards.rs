use super::*;

pub(super) fn detail(title: &str) -> Option<Detail> {
    Some(match title {
        "Quayline Transfer Shed" => Detail {
            name: "Shipping canopy and downpipe",
            ends: [p(28.85, 15.72), p(28.85, 19.86)],
            heights: [-0.34, 5.53],
            build: shipping_canopy,
        },
        "Pomona Cold Store" => Detail {
            name: "Wash bench and grading aisle",
            ends: [p(2.70, 9.28), p(2.70, 13.64)],
            heights: [-0.32, 1.66],
            build: grading_bay,
        },
        "Rafter Row Timber Depot" => Detail {
            name: "Timber sample porch",
            ends: [p(20.78, -5.15), p(28.92, -5.15)],
            heights: [-0.27, 4.27],
            build: order_porch,
        },
        _ => return None,
    })
}

fn ring_at(x: f64, y: f64, r: f64) -> Vec<Point2> {
    buildings::ring(r)
        .into_iter()
        .map(|q| p(x + q.x, y + q.y))
        .collect()
}

fn floor_void(a: &mut Assembly, m: &Model, name: &str, hole: Vec<Point2>) -> Result<()> {
    let host = m
        .floors
        .values()
        .find(|f| f.parameters.name == name)
        .ok_or_else(|| Error::Invalid(format!("Missing {name}")))?;
    let mut floor = host.parameters.clone();
    floor.holes.push(hole);
    a.commands.push(Command::UpdateFloor {
        id: host.id(),
        parameters: floor,
    });
    Ok(())
}

fn shipping_canopy(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let steel = material(m, "Indigo steel")?;
    let aluminium = material(m, "Seamed aluminium")?;
    let ochre = material(m, "Signal ochre")?;
    let host = m
        .roofs
        .values()
        .find(|r| r.parameters.name == "Shipping canopy")
        .ok_or_else(|| Error::Invalid("Missing shipping canopy".into()))?;
    let mut roof = host.parameters.clone();
    roof.slope_start = p(0., 18.85);
    roof.slope_end = p(0., 17.85);
    roof.rise_per_run = 0.12;
    a.commands.push(Command::UpdateRoof {
        id: host.id(),
        parameters: roof,
    });
    for post in m
        .columns
        .values()
        .filter(|c| c.parameters.name.starts_with("Shipping canopy post "))
    {
        let mut q = post.parameters.clone();
        q.height -= 0.18;
        a.commands.push(Command::UpdateColumn {
            id: post.id(),
            parameters: q,
        });
    }
    let mut f = Fittings {
        a,
        level,
        bay: "Shipping eaves",
    };
    f.members(
        "edge beam",
        steel,
        [22.80, 0.17, 0.18],
        &[[17.8, 18.85, 4.63]],
    );
    f.members(
        "wall flashing",
        aluminium,
        [22.80, 0.08, 0.20],
        &[[17.8, 16.15, 5.28]],
    );
    // The two tray falls meet a flat, pierced sump at the last column.
    for (suffix, x0, x1, origin, fall) in [
        ("long run", 6.40, 28.70, 28.70, -0.006),
        ("end return", 29.00, 29.20, 29.00, 0.04),
    ] {
        let plane = RoofPlane {
            level,
            origin: p(origin, 19.35),
            elevation: 4.64,
            gradient: p(fall, 0.),
        };
        plane.panel(
            f.a,
            &format!("Shipping gutter / {suffix} bed"),
            aluminium,
            [x0, 19.15, x1, 19.51],
            vec![],
            (0., 0.04),
        );
        for (side, y0, y1, h) in [
            ("back", 19.15, 19.175, 0.125),
            ("front", 19.485, 19.51, 0.19),
        ] {
            plane.panel(
                f.a,
                &format!("Shipping gutter / {suffix} {side}"),
                aluminium,
                [x0, y0, x1, y1],
                vec![],
                (h, h),
            );
        }
    }
    let bore = ring_at(28.85, 19.35, 0.075);
    f.a.layer(
        "Shipping gutter / sump",
        level,
        rectangle(28.70, 19.15, 29.00, 19.51),
        vec![bore.clone()],
        aluminium,
        (4.64, 0.04),
    );
    f.members(
        "sump front",
        aluminium,
        [0.30, 0.025, 0.19],
        &[[28.85, 19.4975, 4.64]],
    );
    f.members(
        "sump back",
        aluminium,
        [0.30, 0.025, 0.125],
        &[[28.85, 19.1625, 4.64]],
    );
    f.members(
        "west end cap",
        aluminium,
        [0.024, 0.36, 0.18],
        &[[6.412, 19.33, 4.774]],
    );
    f.members(
        "east end cap",
        aluminium,
        [0.024, 0.36, 0.18],
        &[[29.188, 19.33, 4.648]],
    );
    floor_void(f.a, m, "Dispatch apron", ring_at(28.85, 19.35, 0.095))?;
    f.a.layer(
        "Shipping gutter / downpipe",
        level,
        ring_at(28.85, 19.35, 0.094),
        vec![bore],
        steel,
        (4.60, 4.90),
    );
    for (i, z) in [0.48, 2.22, 4.07].into_iter().enumerate() {
        f.a.layer(
            &format!("Shipping gutter / pipe band {}", i + 1),
            level,
            ring_at(28.85, 19.35, 0.109),
            vec![ring_at(28.85, 19.35, 0.094)],
            ochre,
            (z + 0.048, 0.048),
        );
        f.members(
            &format!("pipe stay {}", i + 1),
            steel,
            [0.052, 0.32, 0.043],
            &[[28.85, 19.09, z]],
        );
    }
    f.a.layer(
        "Shipping gutter / apron collar",
        level,
        ring_at(28.85, 19.35, 0.17),
        vec![ring_at(28.85, 19.35, 0.095)],
        aluminium,
        (-0.016, 0.009),
    );
    Ok(())
}

fn grading_bay(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let ss = a.material("Brushed stainless steel", 8000., [166, 184, 183]);
    let frame = material(m, "Pine green steel")?;
    let dark = material(m, "Fan grille graphite")?;
    let enamel = material(m, "Persimmon enamel")?;
    for c in m
        .casework
        .values()
        .filter(|c| c.parameters.name.starts_with("Grading bench / "))
    {
        move_casework(a, c, 0., 0.655);
    }
    let mut wells = Vec::new();
    for (i, (x, width, depth)) in [(1.45, 0.92, 0.34), (2.70, 0.92, 0.34), (3.94, 1.00, 0.13)]
        .into_iter()
        .enumerate()
    {
        let outer = rectangle(x - width / 2., 9.87, x + width / 2., 10.52);
        let inside = rectangle(
            x - width / 2. + 0.025,
            9.895,
            x + width / 2. - 0.025,
            10.495,
        );
        let z = 0.855 - depth;
        a.layer(
            &format!("Wash station / well {} sides", i + 1),
            level,
            outer.clone(),
            vec![inside],
            ss,
            (0.855, depth),
        );
        let hole = ring_at(x, 10.195, 0.044);
        a.layer(
            &format!("Wash station / well {} base", i + 1),
            level,
            outer.clone(),
            vec![hole.clone()],
            ss,
            (z, 0.024),
        );
        a.layer(
            &format!("Wash station / well {} tailpiece", i + 1),
            level,
            ring_at(x, 10.195, 0.057),
            vec![hole],
            dark,
            (z - 0.024, z - 0.024),
        );
        wells.push(outer);
    }
    a.layer(
        "Wash station / stainless top",
        level,
        rectangle(0.70, 9.68, 4.70, 10.68),
        wells,
        ss,
        (0.91, 0.055),
    );
    let mut f = Fittings {
        a,
        level,
        bay: "Wash station",
    };
    for (name, size, z) in [
        ("end bearer", [0.095, 0.93, 0.095], 0.76),
        ("cross tie", [0.060, 0.84, 0.060], 0.20),
    ] {
        f.members(name, frame, size, &[[0.85, 10.18, z], [4.55, 10.18, z]]);
    }
    f.members(
        "leg",
        frame,
        [0.065, 0.065, 0.76],
        &[
            [0.85, 9.79, 0.],
            [0.85, 10.57, 0.],
            [4.55, 9.79, 0.],
            [4.55, 10.57, 0.],
        ],
    );
    f.members(
        "rear stretcher",
        frame,
        [3.75, 0.07, 0.085],
        &[[2.70, 9.79, 0.19]],
    );
    f.members(
        "splash lip",
        ss,
        [4.0, 0.035, 0.115],
        &[[2.70, 9.6975, 0.91]],
    );
    f.members(
        "tap riser",
        ss,
        [0.052, 0.052, 0.47],
        &[[1.45, 9.78, 0.91], [2.70, 9.78, 0.91]],
    );
    f.members(
        "tap arm",
        ss,
        [0.052, 0.34, 0.05],
        &[[1.45, 9.924, 1.38], [2.70, 9.924, 1.38]],
    );
    f.members(
        "tap nozzle",
        ss,
        [0.052, 0.052, 0.075],
        &[[1.45, 10.068, 1.305], [2.70, 10.068, 1.305]],
    );
    f.members(
        "tap lever",
        enamel,
        [0.14, 0.035, 0.026],
        &[[1.493, 9.78, 1.21], [2.743, 9.78, 1.21]],
    );
    let ribs: Vec<_> = (0..10)
        .map(|i| [3.505 + 0.096 * f64::from(i), 10.195, 0.855])
        .collect();
    f.members("drainboard slat", ss, [0.054, 0.65, 0.055], &ribs);
    let channel = rectangle(1.10, 11.10, 4.34, 11.28);
    floor_void(f.a, m, "Cold store slab", channel.clone())?;
    let inside = rectangle(1.125, 11.125, 4.315, 11.255);
    f.a.layer(
        "Grading drain / channel",
        level,
        channel.clone(),
        vec![inside],
        dark,
        (-0.032, 0.138),
    );
    let outlet = ring_at(4.23, 11.19, 0.045);
    f.a.layer(
        "Grading drain / invert",
        level,
        channel,
        vec![outlet.clone()],
        ss,
        (-0.17, 0.025),
    );
    f.a.layer(
        "Grading drain / outlet sleeve",
        level,
        ring_at(4.23, 11.19, 0.058),
        vec![outlet],
        dark,
        (-0.195, 0.125),
    );
    let grate: Vec<_> = (0..72)
        .map(|i| [1.1225 + 0.045 * f64::from(i), 11.19, -0.032])
        .collect();
    f.members("grate bar", ss, [0.036, 0.180, 0.032], &grate);
    Ok(())
}

fn order_porch(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let fir = material(m, "Honey Douglas fir")?;
    let steel = material(m, "Blackened steel")?;
    let glass = material(m, "Clear shop glass")?;
    let ash = a.material("Pale ash sample", 690., [214, 192, 147]);
    let cedar = a.material("Red cedar sample", 410., [161, 98, 72]);
    let paving = a.material("Sawn porch flagstone", 2500., [159, 151, 133]);
    let entry = opening(m, "Order office door")?;
    let window = a.opening_type(
        "Order porch / counter light",
        OpeningKind::Window,
        [2.18, 1.56, 0.96],
        WindowOperation::Fixed,
        glass,
        fir,
    );
    a.opening(
        "Order porch / display window",
        entry.parameters.host,
        21.80,
        window,
        OpeningState::Default,
    );
    for c in m
        .casework
        .values()
        .filter(|c| c.parameters.name.starts_with("Order counter / "))
    {
        move_casework(a, c, -0.76, -3.30);
    }
    // The flags run across the existing apron at its finished surface.
    for i in 0..6 {
        let y = -6.36 + 1.04 * f64::from(i);
        a.layer(
            &format!("Order porch / flag {}", i + 1),
            level,
            rectangle(24.10, y, 26.50, y + 1.032),
            vec![],
            paving,
            (-0.022, 0.003),
        );
    }
    let mut f = Fittings {
        a,
        level,
        bay: "Sample screen",
    };
    f.members(
        "entry jamb",
        fir,
        [0.13, 0.19, 2.695],
        &[[24.035, -5.15, -0.025], [26.565, -5.15, -0.025]],
    );
    f.members(
        "continuous head",
        fir,
        [7.22, 0.19, 0.14],
        &[[24.825, -5.15, 2.67]],
    );
    for (name, x0, x1) in [("west", 21.215, 23.97), ("east", 26.63, 28.435)] {
        f.members(
            &format!("{name} sample rail"),
            steel,
            [x1 - x0, 0.19, 0.09],
            &[[(x0 + x1) / 2., -5.15, 0.31]],
        );
    }
    let types = [("fir", fir), ("ash", ash), ("cedar", cedar)].map(|(name, mat)| {
        joinery_type(
            f.a,
            &format!("Sample screen / {name} board"),
            [0.34, 0.064, 2.27],
            mat,
        )
    });
    for (i, x) in [
        21.49, 21.90, 22.31, 22.72, 23.13, 23.54, 26.90, 27.31, 27.72, 28.13,
    ]
    .into_iter()
    .enumerate()
    {
        let yaw = if i < 6 { 0.44 } else { -0.44 };
        joinery(
            f.a,
            &format!("Sample screen / board {}", i + 1),
            level,
            types[i % 3],
            p(x, -5.15),
            0.40,
            yaw,
        );
    }
    Ok(())
}
