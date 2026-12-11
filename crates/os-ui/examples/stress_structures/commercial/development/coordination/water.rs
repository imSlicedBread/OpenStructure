use super::*;

mod classroom;
mod homes;
mod kitchens;
pub(crate) use classroom::classroom_water;
pub(crate) use homes::homes_water;

fn roof<'a>(m: &'a Model, name: &str) -> Result<&'a Roof> {
    m.roofs
        .values()
        .find(|r| r.parameters.name == name)
        .ok_or_else(|| Error::Invalid(format!("Missing roof {name}")))
}

fn floor<'a>(m: &'a Model, name: &str) -> Result<&'a Floor> {
    m.floors
        .values()
        .find(|r| r.parameters.name == name)
        .ok_or_else(|| Error::Invalid(format!("Missing floor {name}")))
}

pub(crate) fn mill_water(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let zinc = material(m, "Weathered zinc")?;
    let apron = a.material("Folded sill zinc", 7100., [136, 151, 146]);
    let plane = exchange::north_pitch(level);
    for bay in 1..=exchange::LIGHTS.len() {
        let name = format!("Daylight bay {bay}");
        let curb = roof(m, &format!("{name} / upstand"))?;
        let glass = &roof(m, &format!("{name} / north glass"))?.parameters;
        let mut params = curb.parameters.clone();
        let [ol, _, or, _] = params.boundary[..] else {
            return Err(Error::Invalid(name));
        };
        let [il, _, ir, _] = glass.boundary[..] else {
            return Err(Error::Invalid(name));
        };
        // Retain the head and jambs. The fourth side is a separate, lower sill under the apron.
        params.boundary = vec![
            ol,
            p(or.x, ol.y),
            or,
            p(ir.x, or.y),
            p(ir.x, il.y),
            il,
            p(il.x, or.y),
            p(ol.x, or.y),
        ];
        params.holes.clear();
        a.commands.push(Command::UpdateRoof {
            id: curb.id(),
            parameters: params,
        });
        let offset = glass.top_offset - plane.elevation;
        let tip = or.y + 0.080;
        plane.panel(
            a,
            &format!("{name} / sill block"),
            zinc,
            [il.x, ir.y, ir.x, or.y],
            vec![],
            (offset - 0.012, offset - 0.012),
        );
        plane.panel(
            a,
            &format!("{name} / wash apron"),
            apron,
            [il.x, ir.y, ir.x, tip],
            vec![],
            (offset, 0.012),
        );
        plane.panel(
            a,
            &format!("{name} / folded drip"),
            apron,
            [il.x, tip - 0.006, ir.x, tip],
            vec![],
            (offset - 0.012, 0.022),
        );
    }
    portfolio::apply_phase(a, 0, m.latest_phase().unwrap(), None);
    Ok(())
}
