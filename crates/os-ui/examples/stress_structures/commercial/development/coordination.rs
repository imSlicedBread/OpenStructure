use super::*;

mod alignment;
mod homes;
mod mill;
mod school;
mod water;
pub(crate) use alignment::*;
pub(crate) use homes::homes_coordination;
pub(crate) use mill::mill_coordination;
pub(crate) use school::school_coordination;
pub(crate) use water::{classroom_water, homes_water, mill_water};

fn resize(a: &mut Assembly, m: &Model, name: &str, size: [f64; 3]) -> Result<()> {
    let mut found = false;
    for ty in m
        .casework_types
        .values()
        .filter(|v| v.parameters.name == name)
    {
        let mut parameters = ty.parameters.clone();
        [parameters.width, parameters.depth, parameters.height] = size;
        a.commands.push(Command::UpdateCaseworkType {
            id: ty.id(),
            parameters,
        });
        found = true;
    }
    if !found {
        return Err(Error::Invalid(format!("Missing casework family {name}")));
    }
    Ok(())
}

fn position(a: &mut Assembly, member: &Casework, center: Point2, base: f64) {
    let mut parameters = member.parameters.clone();
    parameters.center = center;
    parameters.base_offset = base;
    a.commands.push(Command::UpdateCasework {
        id: member.id(),
        parameters,
    });
}

fn pedestal(a: &mut Assembly, m: &Model, level: Id, x: f64, y: f64) -> Result<()> {
    Fittings {
        a,
        level,
        bay: "Washroom",
    }
    .members(
        "basin pedestal",
        material(m, "White ceramic")?,
        [0.48, 0.38, 0.70],
        &[[x, y, 0.]],
    );
    Ok(())
}

// A collar bears against the underside of the pitch and welds to the post on all four faces.
fn collar(a: &mut Assembly, column: &Column, soffit: &RoofPlane, outer: [f64; 2], steel: Id) {
    let mut parameters = column.parameters.clone();
    let (x, y) = (parameters.center.x, parameters.center.y);
    let (hw, hd) = (parameters.width * 0.5, parameters.depth * 0.5);
    parameters.height = soffit.height(x, y)
        - soffit.gradient.x.abs() * hw
        - soffit.gradient.y.abs() * hd
        - parameters.base_offset;
    soffit.panel(
        a,
        &format!("{} head collar", parameters.name),
        steel,
        [
            x - outer[0] / 2.,
            y - outer[1] / 2.,
            x + outer[0] / 2.,
            y + outer[1] / 2.,
        ],
        vec![rectangle(x - hw, y - hd, x + hw, y + hd)],
        (0., 0.065),
    );
    a.commands.push(Command::UpdateColumn {
        id: column.id(),
        parameters,
    });
}

fn rehand(a: &mut Assembly, opening: &Opening) {
    let mut parameters = opening.parameters.clone();
    parameters.swing = DoorSwing::Right;
    a.commands.push(Command::UpdateOpening {
        id: opening.id(),
        parameters,
    });
}
