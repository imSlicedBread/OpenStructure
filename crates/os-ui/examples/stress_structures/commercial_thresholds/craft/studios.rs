use super::*;

pub(super) fn fold(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    washstand(a, m)?;
    refit(a, m, |n, p, t| {
        if n.starts_with("Drying rack / tray bearer") {
            t.width = 1.47;
        }
        if n.starts_with("Inspection hatch / inside brackets") {
            p.center.y = 11.65;
            t.depth = 0.4;
        }
        if n.starts_with("Inspection hatch / outside brackets") {
            p.center.y = 12.395;
            t.depth = 0.49;
        }
        if n.starts_with("Pressroom / roller housing") {
            t.width = 1.21;
        }
    });
    let steel = material(m, "Ink green steel")?;
    let wood = material(m, "Maple")?;
    let mut f = Fittings {
        a,
        level,
        bay: "Gallery",
    };
    f.members(
        "print cleat",
        wood,
        [3.15, 0.025, 0.107],
        &[[10.5, 3.6675, 0.933], [14.1, 3.6675, 0.933]],
    );
    f.members(
        "print stop",
        steel,
        [3.15, 0.02, 0.032],
        &[[10.5, 3.409, 1.04], [14.1, 3.409, 1.04]],
    );
    let mut plates = Vec::new();
    for x in [9.35, 10.5, 11.65, 12.95, 14.1, 15.25] {
        plates.push([x, 3.6675, 0.746]);
    }
    f.members("wall plate", steel, [0.067, 0.025, 0.187], &plates);
    for v in &mut plates {
        v[1] = 3.5425;
        v[2] = 0.915;
    }
    f.members("print bracket", steel, [0.044, 0.225, 0.045], &plates);
    Ok(())
}

pub(super) fn stillwater(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let steel = material(m, "Graphite steel")?;
    let cherry = material(m, "Oiled cherry")?;
    let mut f = Fittings {
        a,
        level,
        bay: "Mix desk",
    };
    f.members(
        "cable tray",
        steel,
        [0.176, 1.0075, 0.025],
        &[[4.894, 2.60875, 0.602]],
    );
    f.members(
        "tray hanger",
        steel,
        [0.156, 0.03, 0.133],
        &[[4.894, 2.197, 0.627], [4.894, 3.033, 0.627]],
    );
    f.members(
        "retaining lip",
        cherry,
        [0.017, 1.0075, 0.058],
        &[[4.7975, 2.60875, 0.607]],
    );
    f.members(
        "rack pull",
        steel,
        [0.024, 0.18, 0.032],
        &[[4.468, 1.88, 0.553], [4.468, 1.88, 0.269]],
    );
    Ok(())
}

pub(super) fn cairn(a: &mut Assembly, m: &Model, _: Id) -> Result<()> {
    refit(a, m, |n, p, t| {
        if n.starts_with("Equipment / shelves") {
            t.width = 2.42;
        }
        if n.starts_with("Field terrace / end rail") {
            t.width = 2.845;
            p.center.x = 6.4075;
        }
        if n == "Porch guard / landing east" {
            t.depth = 2.4625;
            p.center.y = -1.24125;
        }
        if n == "Porch guard / porch east face" || n == "Porch guard / porch west face" {
            t.depth = 1.8225;
            p.center.y = 0.98875;
        }
    });
    for c in m.columns.values() {
        let mut parameters = c.parameters.clone();
        match parameters.name.as_str() {
            "landing east baluster 1" => parameters.center.y = -2.31,
            "porch west face baluster 1" | "porch east face baluster 1" => {
                parameters.center.y = 0.22
            }
            n if n.starts_with("Foundation pier ") && n.ends_with(" / 6.8") => {
                parameters.height -= 0.03
            }
            _ => continue,
        }
        a.commands.push(Command::UpdateColumn {
            id: c.id(),
            parameters,
        });
    }
    let mut f = Fittings {
        a,
        level: super::super::application::map_level(m)?,
        bay: "Equipment",
    };
    let metal = material(m, "Pine green enamel")?;
    let larch = material(m, "Larch boards")?;
    let slats: Vec<_> = (0..6)
        .map(|i| [17.1, 6.2675 + 0.085 * i as f64, 0.147])
        .collect();
    f.members("boot slat", larch, [2.42, 0.063, 0.043], &slats);
    f.members(
        "rack angle",
        metal,
        [0.042, 0.52, 0.041],
        &[[15.911, 6.48, 0.106], [18.289, 6.48, 0.106]],
    );
    f.members(
        "equipment divider",
        larch,
        [0.04, 0.52, 0.51],
        &[
            [16.68, 6.48, 0.49],
            [17.52, 6.48, 0.49],
            [16.68, 6.48, 1.09],
            [17.52, 6.48, 1.09],
        ],
    );
    Ok(())
}

pub(super) fn spindle(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let mut f = Fittings {
        a,
        level,
        bay: "Sample library",
    };
    let ash = material(m, "Reclaimed ash")?;
    let steel = material(m, "Bottle green steel")?;
    f.members(
        "review shelf",
        ash,
        [2., 0.494, 0.045],
        &[[9.88, 6.12, 0.24]],
    );
    f.members(
        "shelf cleat",
        steel,
        [0.045, 0.475, 0.047],
        &[[8.9025, 6.12, 0.193], [10.8575, 6.12, 0.193]],
    );
    f.members(
        "panel divider",
        ash,
        [0.031, 0.464, 0.555],
        &[
            [9.38, 6.12, 0.285],
            [9.88, 6.12, 0.285],
            [10.38, 6.12, 0.285],
        ],
    );
    f.members(
        "sample stack",
        material(m, "Returned floorboards")?,
        [0.39, 0.398, 0.073],
        &[[9.13, 6.12, 0.285], [10.13, 6.12, 0.285]],
    );
    f.members(
        "brick swatch",
        material(m, "Mill brick")?,
        [0.27, 0.205, 0.112],
        &[[9.63, 6.09, 0.285], [10.63, 6.09, 0.285]],
    );
    portfolio::apply_phase(a, 0, m.latest_phase().unwrap(), None);
    Ok(())
}

pub(super) fn rill(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let larch = material(m, "Larch")?;
    let bronze = material(m, "Patinated grate bronze")?;
    let ceramic = material(m, "White ceramic")?;
    let glass = material(m, "Clear shop glass")?;
    let mut cups = Vec::new();
    for (i, x) in [2.6, 6.8, 11.].into_iter().enumerate() {
        let mut openings = Vec::new();
        for j in -2..=2 {
            let center = x + 0.182 * j as f64;
            openings.push(rectangle(center - 0.067, 8.533, center + 0.067, 8.667));
            cups.push([center, 8.6, 0.842]);
        }
        a.layer(
            &format!("Classroom / sampling jig {}", i + 1),
            level,
            rectangle(x - 0.493, 8.473, x + 0.493, 8.727),
            openings,
            larch,
            (0.876, 0.034),
        );
    }
    let mut f = Fittings {
        a,
        level,
        bay: "Classroom",
    };
    f.members(
        "drip tray",
        bronze,
        [1.025, 0.29, 0.022],
        &[[2.6, 8.6, 0.82], [6.8, 8.6, 0.82], [11., 8.6, 0.82]],
    );
    f.members("sample vial", glass, [0.104, 0.104, 0.155], &cups);
    for v in &mut cups {
        v[2] = 0.997;
    }
    f.members("ceramic stopper", ceramic, [0.112, 0.112, 0.021], &cups);
    Ok(())
}

pub(super) fn juniper(a: &mut Assembly, m: &Model, _: Id) -> Result<()> {
    let chestnut = material(m, "Oiled chestnut")?;
    let bronze = material(m, "Bearing bronze")?;
    for level in m.levels.keys() {
        let mut f = Fittings {
            a,
            level: *level,
            bay: "Bedroom",
        };
        f.members(
            "window shelf",
            chestnut,
            [2.08, 0.252, 0.051],
            &[[5.52, 8.154, 0.744], [8.88, 8.154, 0.744]],
        );
        f.members(
            "head panel",
            chestnut,
            [1.48, 0.046, 0.744],
            &[[5.52, 8.051, 0.], [8.88, 8.051, 0.]],
        );
        let mut ends = Vec::new();
        let mut rails = Vec::new();
        for x in [5.52, 8.88] {
            for dx in [-0.905, 0.905] {
                ends.push([x + dx, 8.154, 0.]);
            }
            rails.push([x, 8.239, 0.795]);
        }
        f.members("nightstand end", chestnut, [0.047, 0.252, 0.744], &ends);
        f.members("bronze book stop", bronze, [2.08, 0.022, 0.047], &rails);
    }
    Ok(())
}
