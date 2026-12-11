use super::*;

pub(crate) fn mill_coordination(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let steel = material(m, "Bottle green steel")?;
    let transom = "Mill frontage / transom";
    let upright = "Mill frontage / sash upright";
    // Retain the original glazing grid in the survey phase.
    for v in m
        .casework
        .values()
        .filter(|v| [upright, transom].contains(&v.parameters.name.as_str()))
    {
        exchange::retire(a, m, v.id());
    }
    // The faceted arch determines the height at the two edges of the upper steel bar.
    let crown = 3.47 - 0.0275 * (1.298 / 1.175) * (std::f64::consts::PI / 32.).tan();
    let mut f = Fittings {
        a,
        level,
        bay: "Mill frontage",
    };
    for (name, width, height, base) in [
        ("lower sash bar", 0.055, 1.56, 0.52),
        ("rebedded transom", 2.35, 0.052, 2.08),
        ("upper sash bar", 0.055, crown - 2.132, 2.132),
    ] {
        f.members(
            name,
            steel,
            [width, 0.06, height],
            &[2.375, 9.175, 12.675].map(|x| [x, -0.0425, base]),
        );
    }
    pedestal(a, m, level, 19.165, 1.205)?;
    resize(
        a,
        m,
        "Sample library / removable shelf",
        [1.855, 0.59, 0.06],
    )?;
    let mut seats = Vec::new();
    for center in [2.30, 4.50, 9.35, 11.55] {
        for end in [-0.94, 0.94] {
            for bottom in [0.18, 0.83, 1.48] {
                seats.push([center + end, 8.57, bottom - 0.045]);
            }
        }
    }
    Fittings {
        a,
        level,
        bay: "Sample library",
    }
    .members("shelf end rail", steel, [0.13, 0.455, 0.045], &seats);
    resize(a, m, "Returns yard / bench trestle", [0.71, 0.12, 0.835])?;
    let roof = exchange::north_pitch(level);
    for curb in m
        .roofs
        .values()
        .filter(|v| v.parameters.name.ends_with("/ upstand"))
    {
        let mut parameters = curb.parameters.clone();
        parameters.thickness = 0.12;
        a.commands.push(Command::UpdateRoof {
            id: curb.id(),
            parameters,
        });
    }
    for (i, x) in exchange::LIGHTS.into_iter().enumerate() {
        roof.panel(
            a,
            &format!("Daylight bay {} / glazing seat", i + 1),
            steel,
            [x - 0.87, 6.77, x + 0.87, 8.48],
            vec![rectangle(x - 0.82, 6.82, x + 0.82, 8.43)],
            (0.075, 0.035),
        );
    }
    for (prefix, y, z, slope, size) in [
        ("Public porch / column", -2.60, 2.92, 0.045, 0.25),
        ("Returns yard / post", 13.1, 3.10, -0.095, 0.29),
    ] {
        let soffit = RoofPlane {
            level,
            origin: p(0., y),
            elevation: z,
            gradient: p(0., slope),
        };
        for col in m
            .columns
            .values()
            .filter(|c| c.parameters.name.starts_with(prefix))
        {
            collar(a, col, &soffit, [size, size], steel);
        }
        let (name, bounds, ledger) = if prefix.starts_with("Public") {
            (
                "Public porch / folded canopy",
                [4.02, -2.66, 8.18, -0.12],
                [4.05, -0.23, 8.15, -0.12],
            )
        } else {
            (
                "Returns yard / shed roof",
                [14.35, 10.12, 20.15, 13.27],
                [14.45, 10.12, 19.99, 10.23],
            )
        };
        let cover = m
            .roofs
            .values()
            .find(|v| v.parameters.name == name)
            .ok_or_else(|| Error::Invalid(name.into()))?;
        let mut parameters = cover.parameters.clone();
        parameters.boundary = rectangle(bounds[0], bounds[1], bounds[2], bounds[3]);
        a.commands.push(Command::UpdateRoof {
            id: cover.id(),
            parameters,
        });
        soffit.panel(
            a,
            &format!("{name} wall cleat"),
            steel,
            ledger,
            vec![],
            (0., 0.055),
        );
    }
    portfolio::apply_phase(a, 0, m.latest_phase().unwrap(), None);
    Ok(())
}
