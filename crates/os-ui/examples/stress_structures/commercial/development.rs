use super::*;
use early_studies::material;
use os_core::Error;

mod apartments;
mod classroom;
mod coordination;
mod exchange;
pub(crate) use apartments::*;
pub(crate) use classroom::*;
pub(crate) use coordination::*;
pub(crate) use exchange::*;

fn plate(a: &mut Assembly, l: Id, name: &str, bounds: [f64; 4], top: f64, depth: f64, mat: Id) {
    let [x0, y0, x1, y1] = bounds;
    a.layer(
        name,
        l,
        rectangle(x0, y0, x1, y1),
        vec![],
        mat,
        (top, depth),
    );
}

fn floor_voids(a: &mut Assembly, m: &Model, name: &str, voids: Vec<Vec<Point2>>) -> Result<()> {
    let floor = m
        .floors
        .values()
        .find(|v| v.parameters.name == name)
        .ok_or_else(|| Error::Invalid(format!("Missing {name}")))?;
    let mut parameters = floor.parameters.clone();
    parameters.holes.extend(voids);
    a.commands.push(Command::UpdateFloor {
        id: floor.id(),
        parameters,
    });
    Ok(())
}
