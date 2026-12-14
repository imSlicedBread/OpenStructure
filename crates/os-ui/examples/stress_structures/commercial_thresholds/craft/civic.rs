use super::*;

pub(super) fn rotunda(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let bronze = material(m, "Bronze")?;
    let enamel = material(m, "Ivory enamel")?;
    let strip = crate::original_workrooms::arc_strip;
    a.layer(
        "West reading bay / chart stop",
        level,
        strip(11.105, 11.135, 170., 190.),
        vec![],
        bronze,
        (0.944, 0.054),
    );
    // Align every second degree with a vertex on the original segmented shelf.
    for i in -4..=4 {
        let angle = 180. + 2. * f64::from(i);
        let r = if i % 2 == 0 { 11.006 } else { 11.05 };
        a.layer(
            &format!("West reading bay / bearing mark {angle}"),
            level,
            strip(r, 11.104, angle - 0.065, angle + 0.065),
            vec![],
            enamel,
            (0.897, 0.007),
        );
    }
    Ok(())
}

pub(super) fn works(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let steel = material(m, "Graphite steel")?;
    let mut slides = Vec::new();
    for bay in 0..3 {
        for x in [2.319, 3.706] {
            for tier in 0..4 {
                slides.push([x + 1.49 * bay as f64, 19.015, 0.102 + 0.185 * tier as f64]);
            }
        }
    }
    Fittings {
        a,
        level,
        bay: "Pattern archive",
    }
    .members("drawer runner", steel, [0.058, 0.684, 0.018], &slides);
    for w in m
        .walls
        .values()
        .filter(|w| w.parameters.name == "Pattern archive / larch back")
    {
        let mut parameters = w.parameters.clone();
        parameters.height = 2.28;
        a.commands.push(Command::UpdateWall {
            id: w.id(),
            parameters,
        });
    }
    a.layer(
        "Pattern archive / head infill",
        level,
        rectangle(1.86, 19.42, 7.27, 19.575),
        vec![],
        material(m, "Oiled larch")?,
        (2.48, 0.20),
    );
    let sill = floor(m, "North clerestory / sill beam")?;
    let mut parameters = sill.parameters.clone();
    parameters.boundary = rectangle(-8.955, 19.95, 8.955, 20.06);
    a.commands.push(Command::UpdateFloor {
        id: sill.id(),
        parameters,
    });
    Ok(())
}

pub(super) fn court(a: &mut Assembly, m: &Model, _: Id) -> Result<()> {
    let bronze = material(m, "Dark bronze steel")?;
    for pier in m.columns.values() {
        let mut parameters = pier.parameters.clone();
        let x = parameters.center.x;
        if (x.abs() - 6.25).abs() > 0.001 {
            continue;
        }
        let Some(index) =
            (1..=4).find(|i| parameters.name.starts_with(&format!("Gallery {i} pier ")))
        else {
            continue;
        };
        if (x > 0.) != (index % 2 == 1) {
            continue;
        }
        parameters.height -= 0.26;
        let y = parameters.center.y;
        a.layer(
            &format!("Lookout {} / bearing plate {y}", index + 1),
            parameters.level,
            rectangle(x - 0.17, y - 0.17, x + 0.17, y + 0.17),
            vec![],
            bronze,
            (parameters.base_offset + parameters.height + 0.04, 0.04),
        );
        a.commands.push(Command::UpdateColumn {
            id: pier.id(),
            parameters,
        });
    }
    refit(a, m, |n, p, t| {
        if n == "Arrival desk / low counter bearer" {
            p.center.x = 3.49125;
            t.width = 1.8375;
        }
    });
    Ok(())
}

pub(super) fn market(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    for w in m.walls.values().filter(|w| {
        w.parameters.name.starts_with("Stall ") && w.parameters.name.contains(" counter ")
    }) {
        let mut parameters = w.parameters.clone();
        if let WallPath::Straight { start, .. } = &mut parameters.path {
            start.y = start.y.signum() * 5.53;
        }
        a.commands.push(Command::UpdateWall {
            id: w.id(),
            parameters,
        });
    }
    refit(a, m, |n, p, t| {
        if n.starts_with("Stall ") && n.contains(" / worktop ") {
            p.center.y = p.center.y.signum() * 4.2775;
            t.depth = 2.505;
        }
    });
    let mut f = Fittings {
        a,
        level,
        bay: "Packing shelf",
    };
    let mut rails = Vec::new();
    let mut sides = Vec::new();
    for x in [-4., 4.] {
        for sign in [-1., 1.] {
            rails.push([x, sign * 5.249, 1.32]);
            for dx in [-1.18, 1.18] {
                sides.push([x + dx, sign * 5.3985, 1.32]);
            }
        }
    }
    f.members(
        "brass lip",
        material(m, "Brushed brass")?,
        [2.4, 0.035, 0.033],
        &rails,
    );
    f.members(
        "oak cheek",
        material(m, "Oiled market oak")?,
        [0.04, 0.264, 0.14],
        &sides,
    );
    Ok(())
}

pub(super) fn atlas(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let ash = material(m, "Oiled ash")?;
    let bronze = material(m, "Patinated bronze")?;
    let mut f = Fittings {
        a,
        level,
        bay: "Map desk",
    };
    let mut stops = Vec::new();
    let mut ends = Vec::new();
    for x in [-7., 0., 7.] {
        stops.push([x, 4.801, 0.76]);
        for dx in [-1.739, 1.739] {
            ends.push([x + dx, 4.715, 0.76]);
        }
    }
    f.members("ash paper stop", ash, [3.52, 0.038, 0.078], &stops);
    f.members(
        "bronze pencil rail",
        bronze,
        [3.52, 0.026, 0.023],
        &[[-7., 4.635, 0.76], [0., 4.635, 0.76], [7., 4.635, 0.76]],
    );
    f.members("trough end", bronze, [0.042, 0.134, 0.035], &ends);
    Ok(())
}

pub(super) fn walk(a: &mut Assembly, m: &Model, _: Id) -> Result<()> {
    let level = floor(m, "Rest bay / limestone seat")?.parameters.level;
    let enamel = material(m, "Petrol blue enamel")?;
    let oak = material(m, "Weathered oak")?;
    for (index, y) in [-1.72, -0.54].into_iter().enumerate() {
        for (label, x0, x1, material, z, h) in [
            ("front socket", -11.66, -11.61, enamel, 0.64, 0.19),
            ("rear socket", -11.39, -11.34, enamel, 0.64, 0.19),
            ("oak arm", -11.704, -11.336, oak, 0.686, 0.046),
        ] {
            a.layer(
                &format!("Rest bay / {label} {}", index + 1),
                level,
                rectangle(x0, y - 0.037, x1, y + 0.037)
                    .into_iter()
                    .map(oblique)
                    .collect(),
                vec![],
                material,
                (z, h),
            );
        }
    }
    Ok(())
}

pub(super) fn mews(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    // Span the outlet between the two gutter cheeks while leaving both sides open.
    let chain = m
        .columns
        .values()
        .find(|c| c.parameters.name == "Court canopy / rain chain")
        .ok_or_else(|| Error::Invalid("Missing court rain chain".into()))?;
    let q = &chain.parameters;
    rectangular_post(
        a,
        level,
        "Court canopy / chain crossbar".into(),
        q.center,
        [0.024, 0.16, 0.024],
        q.base_offset + q.height,
        q.material
            .ok_or_else(|| Error::Invalid("Missing chain finish".into()))?,
    );
    let wood = material(m, "Smoked oak")?;
    let mut f = Fittings {
        a,
        level,
        bay: "Court table",
    };
    f.members(
        "folio shelf",
        wood,
        [1.74, 0.378, 0.041],
        &[[0., 0., 0.335]],
    );
    f.members(
        "drawing divider",
        wood,
        [0.027, 0.354, 0.304],
        &[[-0.562, 0., 0.376], [0., 0., 0.376], [0.562, 0., 0.376]],
    );
    f.members(
        "shelf cleat",
        wood,
        [0.048, 0.352, 0.046],
        &[[-0.846, 0., 0.289], [0.846, 0., 0.289]],
    );
    Ok(())
}

pub(super) fn kiln(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    for w in m
        .walls
        .values()
        .filter(|w| w.parameters.name.starts_with("Build / Loggia wind screen"))
    {
        let mut parameters = w.parameters.clone();
        if let WallPath::Straight { start, .. } = &mut parameters.path {
            start.y = -6.36;
        }
        a.commands.push(Command::UpdateWall {
            id: w.id(),
            parameters,
        });
    }
    let wood = material(m, "Saw-cut larch")?;
    let mut f = Fittings {
        a,
        level,
        bay: "Loggia swatches",
    };
    let mut rows = Vec::new();
    let mut separators = Vec::new();
    for x in [-5.6, 5.6] {
        for y in [-5.085, -4.72, -4.355] {
            rows.push([x, y, 0.76]);
        }
        for i in -3..=3 {
            for y in [-4.9025, -4.5375] {
                separators.push([x + 0.4 * i as f64, y, 0.76]);
            }
        }
    }
    f.members("sample rail", wood, [2.43, 0.026, 0.018], &rows);
    f.members("tile divider", wood, [0.023, 0.339, 0.018], &separators);
    // The sample racks belong to the loggia build, before the public opening.
    let works = m.ordered_phases();
    let phase = works
        .get(1)
        .ok_or_else(|| Error::Invalid("Missing loggia construction phase".into()))?;
    portfolio::apply_phase(a, 0, phase.id(), None);
    Ok(())
}

pub(super) fn lookout(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let concrete = material(m, "Limestone concrete")?;
    let bronze = material(m, "Dark bronze")?;
    a.layer(
        "Lift pit / upstand",
        level,
        rectangle(-1.36, 7.36, 1.36, 10.),
        vec![rectangle(-1.166, 7.6, 1.166, 9.76)],
        concrete,
        (0., 0.38),
    );
    // Each bridge terminates on the landing face. Keep the sliding leaf behind the jamb.
    for link in m
        .floors
        .values()
        .filter(|v| v.parameters.name.starts_with("Lift link "))
    {
        let mut parameters = link.parameters.clone();
        for point in &mut parameters.boundary {
            point.y = point.y.min(7.36);
        }
        a.commands.push(Command::UpdateFloor {
            id: link.id(),
            parameters: parameters.clone(),
        });
        a.layer(
            &format!("{} / bronze sill", parameters.name),
            parameters.level,
            rectangle(-1.2075, 7.6, 1.2075, 7.65),
            vec![],
            bronze,
            (0., 0.06),
        );
    }
    for name in ["Parked lift car floor", "Lift car ceiling"] {
        let part = floor(m, name)?;
        let mut parameters = part.parameters.clone();
        parameters.boundary = rectangle(-0.91, 7.66, 0.91, 9.59);
        a.commands.push(Command::UpdateFloor {
            id: part.id(),
            parameters,
        });
    }
    Fittings {
        a,
        level,
        bay: "Lift pit",
    }
    .members(
        "car buffer",
        bronze,
        [0.22, 0.24, 0.26],
        &[[-0.61, 8.6, -0.38], [0.61, 8.6, -0.38]],
    );
    refit(a, m, |n, p, t| {
        if n.starts_with("Lift landing ") {
            p.center.y = 7.6225;
        }
        if n == "Lift car side" {
            p.center.y = 8.595;
            t.depth = 1.87;
        }
    });
    Ok(())
}
