use super::*;

pub(crate) fn school_coordination(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let steel = material(m, "Oxide red steel")?;
    let wood = material(m, "Larch")?;
    let stone = material(m, "Honed aggregate")?;
    let copper = material(m, "Copper collector")?;
    let door = m
        .openings
        .values()
        .find(|v| v.parameters.name == "Studio WC")
        .ok_or_else(|| Error::Invalid("Missing studio WC door".into()))?;
    rehand(a, door);
    pedestal(a, m, level, 1.465, 1.005)?;
    resize(a, m, "Field station / sample counter", [2.29, 0.64, 0.085])?;
    resize(
        a,
        m,
        "Field station / counter standard",
        [0.10, 0.50, 0.905],
    )?;
    let inlet = m
        .roofs
        .values()
        .find(|v| v.parameters.name == "Rain garden / stone inlet")
        .ok_or_else(|| Error::Invalid("Missing stone inlet".into()))?;
    let mut parameters = inlet.parameters.clone();
    let pad = [12.94, 2.86, 13.14, 2.96];
    parameters
        .holes
        .push(rectangle(pad[0], pad[1], pad[2], pad[3]));
    a.commands.push(Command::UpdateRoof {
        id: inlet.id(),
        parameters,
    });
    plate(
        a,
        level,
        "Field station / gauge footing",
        pad,
        -0.17,
        0.13,
        stone,
    );
    let gauge = m
        .casework
        .values()
        .find(|v| v.parameters.name == "Field station / staff gauge")
        .ok_or_else(|| Error::Invalid("Missing staff gauge".into()))?;
    resize(a, m, "Field station / staff gauge", [0.16, 0.06, 1.39])?;
    position(a, gauge, gauge.parameters.center, -0.17);
    let invert = RoofPlane {
        level,
        origin: p(5.30, 2.70),
        elevation: 2.99,
        gradient: p(-0.018, 0.),
    };
    for (name, x1, lo, hi) in [
        ("trough", 12.83, 2.59, 2.81),
        ("south lip", 12.83, 2.59, 2.625),
        ("north lip", 12.83, 2.775, 2.81),
        ("head closure", 5.31, 2.625, 2.775),
    ] {
        let name = format!("Rain valley / {name}");
        let roof = m
            .roofs
            .values()
            .find(|v| v.parameters.name == name)
            .ok_or_else(|| Error::Invalid(name.clone()))?;
        let mut parameters = roof.parameters.clone();
        parameters.boundary = rectangle(5.28, lo, x1, hi);
        a.commands.push(Command::UpdateRoof {
            id: roof.id(),
            parameters,
        });
    }
    for (index, x) in [5.72, 8.86, 12.06].into_iter().enumerate() {
        invert.panel(
            a,
            &format!("Rain valley / trough saddle {}", index + 1),
            steel,
            [x - 0.05, 2.59, x + 0.05, 2.81],
            vec![],
            (-0.028, 0.055),
        );
    }
    let hanger_base = invert.height(12.83, 2.70) + 0.075;
    resize(
        a,
        m,
        "Rain valley / chain spine",
        [0.026, 0.026, hanger_base - 0.12],
    )?;
    let mut f = Fittings {
        a,
        level,
        bay: "Rain valley",
    };
    f.members(
        "outlet crosshead",
        steel,
        [0.06, 0.22, 0.025],
        &[[12.86, 2.70, hanger_base]],
    );
    let mut tabs = Vec::new();
    for i in 0..10 {
        for y in [2.6685, 2.7315] {
            tabs.push([12.85, y, 0.22 + 0.27 * i as f64 - 0.034]);
        }
    }
    f.members("cup suspension tab", copper, [0.018, 0.037, 0.012], &tabs);
    floor_voids(
        a,
        m,
        "Rain garden / planting mix",
        vec![rectangle(11.89, 1.07, 12.23, 1.41)],
    )?;
    for blade in m
        .roofs
        .values()
        .filter(|v| v.parameters.name.starts_with("Rain garden / sedge 4 blade"))
    {
        let mut parameters = blade.parameters.clone();
        for pt in parameters
            .boundary
            .iter_mut()
            .chain([&mut parameters.slope_start, &mut parameters.slope_end])
        {
            pt.x -= 0.42;
            pt.y -= 0.45;
        }
        a.commands.push(Command::UpdateRoof {
            id: blade.id(),
            parameters,
        });
    }
    resize(a, m, "Rain garden / crossing bearer", [0.60, 0.06, 0.07])?;
    for (side, lo, hi) in [("west", 12.55, 12.61), ("east", 13.09, 13.15)] {
        plate(
            a,
            level,
            &format!("Rain garden / {side} crossing ledge"),
            [lo, 1.99, hi, 2.49],
            -0.135,
            0.04,
            stone,
        );
    }
    for (side, y, outer, sign) in [
        ("south", 2.59_f64, 0.56_f64, -1.),
        ("north", 2.81, 5.23, 1.),
    ] {
        let sy = y + sign * 1.35;
        let pitch = RoofPlane {
            level,
            origin: p(5.30, y),
            elevation: 3.12,
            gradient: p(-0.018, sign * 0.18),
        };
        let beam_top = pitch.height(5.30, sy) - 0.29;
        let soffit = RoofPlane {
            level,
            origin: p(5.30, sy),
            elevation: beam_top - 0.20,
            gradient: p(-0.018, 0.),
        };
        for col in m.columns.values().filter(|v| {
            v.parameters
                .name
                .starts_with(&format!("Catchment / {side} post"))
        }) {
            collar(a, col, &soffit, [0.24, 0.18], steel);
        }
        // Square the rafter seat across the bearer; retain the full pitched depth either side.
        for x in [5.72, 8.86, 12.06] {
            let name = format!("Catchment / {side} rafter {x}");
            let r = m
                .roofs
                .values()
                .find(|v| v.parameters.name == name)
                .ok_or_else(|| Error::Invalid(name.clone()))?;
            let mut params = r.parameters.clone();
            params.boundary = rectangle(x - 0.07, y.min(outer), x + 0.07, sy - 0.09);
            a.commands.push(Command::UpdateRoof {
                id: r.id(),
                parameters: params,
            });
            pitch.panel(
                a,
                &format!("{name} extension"),
                wood,
                [x - 0.07, sy + 0.09, x + 0.07, y.max(outer)],
                vec![],
                (-0.10, 0.19),
            );
            let seat_depth = 0.19 - 0.09 * 0.18;
            RoofPlane {
                level,
                origin: p(5.30, sy),
                elevation: beam_top + seat_depth,
                gradient: p(-0.018, 0.),
            }
            .panel(
                a,
                &format!("{name} bearing block"),
                wood,
                [x - 0.07, sy - 0.09, x + 0.07, sy + 0.09],
                vec![],
                (0., seat_depth),
            );
        }
    }
    Ok(())
}
