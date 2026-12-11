use super::*;

mod guards;

pub(crate) fn homes_coordination(a: &mut Assembly, m: &Model, ground: Id) -> Result<()> {
    let upper = m
        .levels
        .values()
        .find(|v| v.parameters.name == "Gallery")
        .ok_or_else(|| Error::Invalid("Missing gallery level".into()))?
        .id();
    let steel = material(m, "Pine green steel")?;
    let stone = material(m, "Honed aggregate")?;
    let wood = material(m, "Oiled chestnut")?;
    guards::refit(a, m, upper, steel);
    resize(a, m, "Garden screen / track standard", [0.08, 0.10, 2.59])?;
    resize(a, m, "Garden screen / carrier", [0.05, 0.05, 0.04])?;
    let mut brackets = Vec::new();
    for v in m.casework.values().filter(|v| {
        v.parameters
            .name
            .starts_with("Garden screen / track standard")
    }) {
        let center = v.parameters.center.x;
        let bay = if center > 7.2 { 10.8 } else { 0. };
        let x = bay + if center - bay < 1.8 { 0.18 } else { 3.42 };
        position(a, v, p(x, 9.53), 0.);
        brackets.push([x, 9.37, 2.59]);
    }
    brackets.sort_by(|a, b| a[0].total_cmp(&b[0]));
    Fittings {
        a,
        level: upper,
        bay: "Garden screen",
    }
    .members("track head bracket", steel, [0.10, 0.44, 0.06], &brackets);
    resize(a, m, "Service stack / access panel", [0.40, 0.045, 1.06])?;
    for v in m
        .casework
        .values()
        .filter(|v| v.parameters.name == "Service stack / access panel")
    {
        let x = |u| {
            if v.parameters.center.x > 7.2 {
                14.4 - u
            } else {
                u
            }
        };
        position(a, v, p(x(6.84), 2.74), 0.08);
        let mut f = Fittings {
            a,
            level: v.parameters.level,
            bay: "Service stack",
        };
        f.members(
            "panel stile",
            wood,
            [0.04, 0.045, 2.85],
            &[[x(6.62), 2.74, 0.], [x(7.06), 2.74, 0.]],
        );
        f.members(
            "panel sill",
            wood,
            [0.40, 0.045, 0.08],
            &[[x(6.84), 2.74, 0.]],
        );
        f.members(
            "chase front",
            wood,
            [0.40, 0.045, 1.71],
            &[[x(6.84), 2.74, 1.14]],
        );
        f.members(
            "chase return",
            wood,
            [0.04, 0.5975, 2.85],
            &[[x(6.62), 2.41875, 0.]],
        );
    }
    for top in m
        .floors
        .values()
        .filter(|v| v.parameters.name == "Service stack / sink worktop")
    {
        let mut parameters = top.parameters.clone();
        for pt in &mut parameters.boundary {
            pt.y = pt.y.min(1.88);
        }
        a.commands.push(Command::UpdateFloor {
            id: top.id(),
            parameters,
        });
    }
    for door in m.openings.values().filter(|v| {
        v.parameters.name.ends_with("east entry") || v.parameters.name.ends_with("west garden bay")
    }) {
        rehand(a, door);
    }
    // The sloping stair underside emerges from the forecourt at the end of the bearing.
    let slope = 3.06 / 5.40;
    let toe = 2.0 + (0.16 - 0.015) / slope;
    floor_voids(
        a,
        m,
        "Walk / common forecourt",
        vec![rectangle(1., -3.73, toe, -2.37)],
    )?;
    for (name, start, end, surface, grade) in [
        ("stair approach", 1., 2., -0.015, 0.015),
        ("stair foot bearing", 2., toe, -0.16, slope),
    ] {
        RoofPlane {
            level: ground,
            origin: p(start, -3.05),
            elevation: surface,
            gradient: p(grade, 0.),
        }
        .panel(
            a,
            &format!("Walk / {name}"),
            stone,
            [start, -3.73, end, -2.37],
            vec![],
            (0., 0.15),
        );
    }
    Ok(())
}
