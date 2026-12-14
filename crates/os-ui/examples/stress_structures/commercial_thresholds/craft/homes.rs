use super::*;

pub(super) fn reedbank(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let gravel = floor(m, "Gravel beneath the house")?;
    let mut parameters = gravel.parameters.clone();
    // These two pads cross the west edge, so form open rebates in the perimeter.
    parameters.boundary.extend([
        p(-0.44, -0.13),
        p(-0.19, -0.13),
        p(-0.19, -0.49),
        p(-0.44, -0.49),
        p(-0.44, -1.83),
        p(-0.19, -1.83),
        p(-0.19, -2.19),
        p(-0.44, -2.19),
    ]);
    a.commands.push(Command::UpdateFloor {
        id: gravel.id(),
        parameters,
    });
    let mut shoes = Vec::new();
    for v in m
        .columns
        .values()
        .filter(|v| v.parameters.name.starts_with("Stair canopy / standard"))
    {
        let mut parameters = v.parameters.clone();
        shoes.push([
            parameters.center.x,
            parameters.center.y,
            parameters.base_offset,
        ]);
        parameters.base_offset += 0.045;
        parameters.height -= 0.045;
        a.commands.push(Command::UpdateColumn {
            id: v.id(),
            parameters,
        });
    }
    ensure(shoes.len() == 4, "Missing stair standards")?;
    let steel = material(m, "Oxide steel")?;
    let mut f = Fittings {
        a,
        level,
        bay: "Stair canopy",
    };
    f.members("post shoe", steel, [0.21, 0.21, 0.045], &shoes);
    let mut bolts = Vec::new();
    for [x, y, z] in shoes {
        for dx in [-0.076, 0.076] {
            for dy in [-0.076, 0.076] {
                bolts.push([x + dx, y + dy, z + 0.045]);
            }
        }
    }
    f.members("anchor cap", steel, [0.027, 0.027, 0.022], &bolts);
    Ok(())
}

pub(super) fn lantern(a: &mut Assembly, m: &Model, _: Id) -> Result<()> {
    let level = m
        .levels
        .values()
        .find(|l| l.parameters.name == "Bedroom floor")
        .ok_or_else(|| Error::Invalid("Missing library level".into()))?
        .id();
    let mut f = Fittings {
        a,
        level,
        bay: "Landing library",
    };
    let oak = material(m, "White oak")?;
    let steel = material(m, "Blackened steel")?;
    let mut rails = Vec::new();
    let mut bookends = Vec::new();
    for (i, x) in [1.08, 1.87, 1.34, 1.72].into_iter().enumerate() {
        let z = 0.114 + 0.355 * i as f64;
        rails.push([1.485, 10.14, z]);
        bookends.push([x, 9.999, z]);
    }
    f.members("rear stop", oak, [1.322, 0.025, 0.069], &rails);
    f.members("sliding bookend", steel, [0.018, 0.216, 0.194], &bookends);
    Ok(())
}

pub(super) fn lime(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let post = m
        .columns
        .values()
        .find(|v| v.parameters.name == "Pergola post 9.6")
        .ok_or_else(|| Error::Invalid("Missing kitchen post".into()))?;
    let mut parameters = post.parameters.clone();
    parameters.center.x = 8.73;
    parameters.name = "Pergola post 8.73".into();
    parameters.height -= 0.06;
    parameters.base_offset += 0.06;
    a.commands.push(Command::UpdateColumn {
        id: post.id(),
        parameters,
    });
    let bronze = material(m, "Bronze joinery")?;
    let mut f = Fittings {
        a,
        level,
        bay: "Kitchen pergola",
    };
    f.members(
        "raised post foot",
        bronze,
        [0.198, 0.182, 0.06],
        &[[8.73, 3.63, -0.015]],
    );
    f.members(
        "ledger cheek",
        bronze,
        [0.036, 0.124, 0.22],
        &[[8.647, 3.63, 2.12], [8.813, 3.63, 2.12]],
    );
    refit(a, m, |n, p, t| {
        if n.contains("shutter / wall bracket") {
            let outer = if p.base_offset > 1. { 0.288 } else { 0.298 };
            t.width = outer - 0.12;
            p.center.x = -(outer + 0.12) * 0.5;
        }
    });
    Ok(())
}

pub(super) fn loom(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    refit(a, m, |n, _, t| {
        if n.starts_with("Studio / yarn shelf ") {
            t.depth = 2.945;
        }
    });
    for v in m
        .columns
        .values()
        .filter(|v| v.parameters.name.starts_with("Loom / castle upright"))
    {
        let mut parameters = v.parameters.clone();
        parameters.base_offset = 0.86;
        parameters.height = 0.70;
        a.commands.push(Command::UpdateColumn {
            id: v.id(),
            parameters,
        });
    }
    let mut f = Fittings {
        a,
        level,
        bay: "Studio",
    };
    let ash = material(m, "Waxed ash")?;
    let metal = material(m, "Graphite joinery")?;
    f.members(
        "lower yarn divider",
        ash,
        [0.43, 0.038, 0.63],
        &[[4.86, 5.11, 0.22], [4.86, 5.85, 0.22], [4.86, 6.59, 0.22]],
    );
    f.members(
        "upper yarn divider",
        ash,
        [0.43, 0.038, 0.64],
        &[[4.86, 5.11, 0.91], [4.86, 5.85, 0.91], [4.86, 6.59, 0.91]],
    );
    f.members(
        "yarn shelf lip",
        metal,
        [0.019, 2.945, 0.038],
        &[[4.63, 5.85, 0.22], [4.63, 5.85, 0.91]],
    );
    Ok(())
}

pub(super) fn corbel(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let soil = floor(m, "Garden table / east planter soil")?;
    let mut parameters = soil.parameters.clone();
    let bronze = material(m, "Dark bronze")?;
    for (i, y) in [-3.73, -1.27].into_iter().enumerate() {
        let pocket = rectangle(14.795, y - 0.055, 14.905, y + 0.055);
        parameters.holes.push(pocket.clone());
        a.layer(
            &format!("Garden table / espalier socket {}", i + 1),
            level,
            pocket,
            vec![rectangle(14.8175, y - 0.0325, 14.8825, y + 0.0325)],
            bronze,
            (0.455, 0.495),
        );
    }
    a.commands.push(Command::UpdateFloor {
        id: soil.id(),
        parameters,
    });
    refit(a, m, |n, _, t| {
        if n.starts_with("Garden table / espalier wire") {
            t.depth = 2.395;
        }
    });
    Fittings {
        a,
        level,
        bay: "Garden table",
    }
    .members(
        "trellis cap",
        bronze,
        [0.11, 0.11, 0.042],
        &[[14.85, -3.73, 1.62], [14.85, -1.27, 1.62]],
    );
    Ok(())
}

pub(super) fn kite(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    for wall in m
        .walls
        .values()
        .filter(|w| w.parameters.name == "Bath south")
    {
        let mut parameters = wall.parameters.clone();
        parameters.height = 2.78;
        a.commands.push(Command::UpdateWall {
            id: wall.id(),
            parameters,
        });
    }
    let steel = material(m, "Patinated steel")?;
    let mut leaves = Vec::new();
    for item in m.casework.values().filter(|e| {
        e.parameters.name.starts_with("Stair pantry / bay ") && e.parameters.name.ends_with(" door")
    }) {
        let panel = &item.parameters;
        let size = &m.casework_types[&panel.type_id].parameters;
        let y = panel.center.y - size.depth * 0.5 - 0.00175;
        for z in [
            panel.base_offset + 0.054,
            panel.base_offset + size.height - 0.144,
        ] {
            leaves.push([5.561, y, z]);
        }
        if size.height > 1.6 {
            leaves.push([5.561, y, panel.base_offset + size.height * 0.5 - 0.045]);
        }
    }
    ensure(leaves.len() == 7, "Unexpected pantry leaves")?;
    let mut f = Fittings {
        a,
        level,
        bay: "Stair pantry",
    };
    f.members("hinge leaf", steel, [0.022, 0.0035, 0.09], &leaves);
    for leaf in &mut leaves {
        leaf[0] = 5.543;
        leaf[2] -= 0.008;
    }
    f.members("hinge knuckle", steel, [0.014, 0.014, 0.106], &leaves);
    Ok(())
}
