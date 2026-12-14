use super::*;

pub(super) fn detail(title: &str) -> Option<Detail> {
    let (name, endpoints, heights, build): (_, _, _, Builder) = match title {
        "Loomlight House" => (
            "Dye trough and cutting table",
            [p(-0.30, 5.85), p(3.54, 5.85)],
            [-0.16, 2.48],
            dye_bench,
        ),
        "Corbel Garden House" => (
            "Rooflight over the bedroom passage",
            [p(-0.32, 4.48), p(6.70, 4.48)],
            [-0.18, 3.52],
            passage_light,
        ),
        "Copper Kite House" => (
            "Pantry beneath the gallery stair",
            [p(5.84, 2.27), p(5.84, 7.36)],
            [-0.18, 3.32],
            stair_pantry,
        ),
        _ => return None,
    };
    Some(Detail {
        name,
        level: "Ground",
        endpoints,
        heights,
        build,
    })
}

fn dye_bench(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let ash = material(m, "Waxed ash")?;
    let stone = material(m, "Honed limestone")?;
    let ceramic = material(m, "Ivory ceramic")?;
    let metal = material(m, "Graphite joinery")?;
    let window = m
        .openings
        .values()
        .find(|o| o.parameters.name == "Dye table light")
        .ok_or_else(|| Error::Invalid("Missing dye table light".into()))?;
    let mut sash = window.parameters.clone();
    sash.sill_override = Some(1.07);
    sash.height_override = Some(1.17);
    a.commands.push(Command::UpdateOpening {
        id: window.id(),
        parameters: sash,
    });
    let table = m
        .casework
        .values()
        .find(|o| o.parameters.name == "Studio / cutting bench")
        .ok_or_else(|| Error::Invalid("Missing studio cutting bench".into()))?;
    let mut top = table.parameters.clone();
    top.type_id = fittings::joinery_type(a, "Dye bench / cutting top", [2.86, 0.90, 0.07], ash);
    top.center = p(2.64, 6.23);
    top.yaw = std::f64::consts::FRAC_PI_2;
    top.base_offset = 0.81;
    a.commands.push(Command::UpdateCasework {
        id: table.id(),
        parameters: top,
    });

    let bowl = rectangle(0.225, 5.36, 0.72, 6.36);
    a.layer(
        "Dye bench / limestone counter",
        level,
        rectangle(0.14, 4.70, 0.82, 7.65),
        vec![bowl.clone()],
        stone,
        (0.90, 0.06),
    );
    a.layer(
        "Dye bench / trough lining",
        level,
        bowl,
        vec![rectangle(0.25, 5.385, 0.695, 6.335)],
        ceramic,
        (0.90, 0.32),
    );
    a.layer(
        "Dye bench / trough bottom",
        level,
        rectangle(0.225, 5.36, 0.72, 6.36),
        vec![],
        ceramic,
        (0.58, 0.035),
    );
    let mut f = Fittings {
        a,
        level,
        bay: "Dye bench",
    };
    f.members(
        "stone support",
        stone,
        [0.62, 0.11, 0.84],
        &[[0.465, 4.80, 0.0], [0.465, 7.55, 0.0]],
    );
    f.members(
        "front apron",
        ash,
        [0.055, 2.64, 0.11],
        &[[0.77, 6.175, 0.73]],
    );
    f.members(
        "rear ledger",
        ash,
        [0.06, 2.64, 0.10],
        &[[0.17, 6.175, 0.74]],
    );
    f.members(
        "draining slat",
        ash,
        [0.53, 0.065, 0.024],
        &[0, 1, 2, 3, 4, 5, 6, 7].map(|i| [0.48, 6.48 + f64::from(i) * 0.14, 0.90]),
    );
    f.members(
        "tap riser",
        metal,
        [0.036, 0.036, 0.29],
        &[[0.19, 6.12, 0.90]],
    );
    f.members(
        "tap spout",
        metal,
        [0.26, 0.036, 0.036],
        &[[0.302, 6.12, 1.19]],
    );
    f.members(
        "tap outlet",
        metal,
        [0.036, 0.036, 0.045],
        &[[0.414, 6.12, 1.145]],
    );
    f.members(
        "trestle upright",
        ash,
        [0.09, 0.10, 0.68],
        &[
            [2.34, 5.12, 0.07],
            [2.94, 5.12, 0.07],
            [2.34, 7.34, 0.07],
            [2.94, 7.34, 0.07],
        ],
    );
    f.members(
        "trestle foot",
        ash,
        [0.84, 0.14, 0.07],
        &[[2.64, 5.12, 0.0], [2.64, 7.34, 0.0]],
    );
    f.members(
        "trestle head",
        ash,
        [0.84, 0.12, 0.06],
        &[[2.64, 5.12, 0.75], [2.64, 7.34, 0.75]],
    );
    f.members(
        "trestle stretcher",
        ash,
        [0.07, 2.12, 0.10],
        &[[2.34, 6.23, 0.25], [2.94, 6.23, 0.25]],
    );
    Ok(())
}

fn passage_light(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let oak = material(m, "Smoked oak")?;
    let plaster = material(m, "Chalk plaster")?;
    let bronze = material(m, "Dark bronze")?;
    let glass = material(m, "Clear window glass")?;
    let linen = material(m, "Woven linen")?;
    let host = m
        .roofs
        .values()
        .find(|r| r.parameters.name == "L-shaped main roof")
        .ok_or_else(|| Error::Invalid("Missing L-shaped roof".into()))?;
    let well = rectangle(0.98, 4.09, 6.18, 4.87);
    let curb_end_x = 6_280.0 / 1_000.0;
    let outer = rectangle(0.88, 3.99, curb_end_x, 4.97);
    let mut roof = host.parameters.clone();
    roof.holes.push(well.clone());
    a.commands.push(Command::UpdateRoof {
        id: host.id(),
        parameters: roof,
    });
    let plane = RoofPlane {
        level,
        origin: p(0.88, 3.99),
        elevation: 3.23,
        gradient: p(0.0, 0.10),
    };
    plane.polygon(
        a,
        "Passage light / plaster curb",
        plaster,
        outer.clone(),
        vec![well.clone()],
        (-0.04, 0.29),
    );
    plane.polygon(
        a,
        "Passage light / bronze capping",
        bronze,
        outer,
        vec![well],
        (0.0, 0.04),
    );
    for i in 0..4 {
        let left = 0.98 + 1.30 * f64::from(i);
        let right = left + 1.30;
        let start = if i == 0 { left } else { left + 0.025 };
        let end = if i == 3 { right } else { right - 0.025 };
        plane.panel(
            a,
            &format!("Passage light / pane {}", i + 1),
            glass,
            [start, 4.09, end, 4.87],
            vec![],
            (-0.008, 0.025),
        );
        if i < 3 {
            plane.panel(
                a,
                &format!("Passage light / glazing bar {}", i + 1),
                bronze,
                [end, 4.09, right + 0.025, 4.87],
                vec![],
                (0.0, 0.08),
            );
        }
    }
    let mut f = Fittings {
        a,
        level,
        bay: "Passage light",
    };
    f.members(
        "oak reveal",
        oak,
        [0.050, 0.69, 0.15],
        &[[2.28, 4.48, 2.81], [3.58, 4.48, 2.81], [4.88, 4.48, 2.81]],
    );
    f.members(
        "reveal rail",
        oak,
        [5.20, 0.045, 0.15],
        &[[3.58, 4.1125, 2.81], [3.58, 4.8475, 2.81]],
    );
    f.members(
        "seat cheek",
        oak,
        [0.55, 0.04, 0.355],
        &[[0.42, 3.90, 0.0], [0.42, 4.48, 0.0], [0.42, 5.06, 0.0]],
    );
    f.members(
        "shoe shelf",
        oak,
        [0.53, 0.54, 0.032],
        &[[0.42, 4.19, 0.08], [0.42, 4.77, 0.08]],
    );
    f.members(
        "seat deck",
        oak,
        [0.58, 1.24, 0.045],
        &[[0.43, 4.48, 0.355]],
    );
    f.members(
        "linen seat",
        linen,
        [0.54, 1.19, 0.055],
        &[[0.43, 4.48, 0.40]],
    );
    Ok(())
}

fn stair_pantry(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let larch = material(m, "Honey larch")?;
    let dark = material(m, "Carbon-stained timber")?;
    let metal = material(m, "Patinated steel")?;
    let stair = &m
        .stairs
        .values()
        .find(|s| s.parameters.name == "Gallery stair")
        .ok_or_else(|| Error::Invalid("Missing gallery stair".into()))?
        .parameters;
    let run = stair.end.y - stair.start.y;
    let rise =
        m.levels[&stair.upper_level].parameters.elevation - m.levels[&level].parameters.elevation;
    let mut f = Fittings {
        a,
        level,
        bay: "Stair pantry",
    };
    let start = stair.start.y + 1.02;
    let pitch = 0.68;
    let x = stair.start.x;
    f.members(
        "recessed plinth",
        dark,
        [0.71, 5.0 * pitch, 0.08],
        &[[x, start + 2.5 * pitch, 0.0]],
    );
    for i in 0..5 {
        let low = start + f64::from(i) * pitch;
        let center = low + pitch / 2.0;
        let cap = (low - stair.start.y) * rise / run - stair.structural_thickness - 0.055;
        let label = |part: &str| format!("bay {} {part}", i + 1);
        f.members(
            &label("gable"),
            larch,
            [0.82, 0.024, cap - 0.12],
            &[[x, low + 0.012, 0.10], [x, low + pitch - 0.012, 0.10]],
        );
        f.members(
            &label("cap"),
            larch,
            [0.82, pitch, 0.02],
            &[[x, center, cap - 0.02]],
        );
        f.members(
            &label("base"),
            larch,
            [0.82, pitch, 0.02],
            &[[x, center, 0.08]],
        );
        f.members(
            &label("back"),
            dark,
            [0.018, pitch - 0.048, cap - 0.12],
            &[[x + 0.401, center, 0.10]],
        );
        if i == 1 || i == 3 {
            let shelf_count = if i == 1 { 1 } else { 3 };
            for shelf in 1..=shelf_count {
                let z = 0.10 + (cap - 0.12) * f64::from(shelf) / f64::from(shelf_count + 1);
                f.members(
                    &label(&format!("shelf {shelf}")),
                    larch,
                    [0.77, pitch - 0.048, 0.025],
                    &[[x - 0.003, center, z]],
                );
            }
        } else {
            f.members(
                &label("door"),
                larch,
                [0.022, pitch - 0.055, cap - 0.13],
                &[[x - 0.399, center, 0.105]],
            );
            f.members(
                &label("pull"),
                metal,
                [0.031, 0.11, 0.025],
                &[[x - 0.4255, center + 0.18, (cap * 0.72).min(1.1)]],
            );
        }
    }
    Ok(())
}
