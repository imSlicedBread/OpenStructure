use super::*;

mod exchange;
mod field;
mod loggias;
pub(crate) use exchange::mill_alignment;
pub(crate) use field::school_alignment;
pub(crate) use loggias::homes_alignment;

fn opening<'a>(m: &'a Model, name: &str) -> Result<&'a Opening> {
    m.openings
        .values()
        .find(|v| v.parameters.name == name)
        .ok_or_else(|| Error::Invalid(format!("Missing opening {name}")))
}

// Cut the actual paving edge. The two triangular cheeks return to the paving level
// along their outside edges, so there is no new transverse lip beside the doorway.
fn thresholds(
    a: &mut Assembly,
    m: &Model,
    slab: &str,
    doors: &[&str],
    run: f64,
    stone: Id,
) -> Result<()> {
    let floor = m
        .floors
        .values()
        .find(|v| v.parameters.name == slab)
        .ok_or_else(|| Error::Invalid(format!("Missing threshold slab {slab}")))?;
    let mut parameters = floor.parameters.clone();
    let ring = parameters.boundary.clone();
    let rise = -parameters.top_offset;
    let mut located = 0;
    parameters.boundary.clear();
    for (&start, &end) in ring
        .iter()
        .zip(ring.iter().cycle().skip(1))
        .take(ring.len())
    {
        parameters.boundary.push(start);
        let length = start.distance(end);
        let t = p((end.x - start.x) / length, (end.y - start.y) / length);
        let inward = p(-t.y, t.x);
        let mut cuts = Vec::new();
        for &name in doors {
            let op = opening(m, name)?;
            let resolved = m.resolve_opening(&op.parameters)?;
            let wall = &m.walls[&op.parameters.host].parameters;
            let station = op.parameters.offset + resolved.width / 2.;
            let mid = wall.path.point(station);
            let wall_axis = wall.path.tangent(station);
            let (dx, dy) = (mid.x - start.x, mid.y - start.y);
            let along = dx * t.x + dy * t.y;
            if (wall_axis.x * t.x + wall_axis.y * t.y).abs() > 0.99999
                && (dx * inward.x + dy * inward.y).abs() <= wall.thickness / 2. + 1e-7
                && along > resolved.width / 2. + 0.16
                && along < length - resolved.width / 2. - 0.16
            {
                cuts.push((along, resolved.width / 2., name));
            }
        }
        cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (along, half, name) in cuts {
            let point = |u: f64, v: f64| {
                p(
                    start.x + (along + u) * t.x + v * inward.x,
                    start.y + (along + u) * t.y + v * inward.y,
                )
            };
            let wide = half + 0.16;
            let (lb, lf, rf, rb) = (
                point(-wide, 0.),
                point(-wide, run),
                point(wide, run),
                point(wide, 0.),
            );
            parameters.boundary.extend([lb, lf, rf, rb]);
            for (label, polygon, origin, gradient) in [
                (
                    "central stone",
                    vec![point(-half, 0.), point(half, 0.), rf, lf],
                    point(0., 0.),
                    p(-rise / run * inward.x, -rise / run * inward.y),
                ),
                (
                    "first cheek",
                    vec![lb, point(-half, 0.), lf],
                    point(-half, 0.),
                    p(rise / 0.16 * t.x, rise / 0.16 * t.y),
                ),
                (
                    "second cheek",
                    vec![point(half, 0.), rb, rf],
                    point(half, 0.),
                    p(-rise / 0.16 * t.x, -rise / 0.16 * t.y),
                ),
            ] {
                RoofPlane {
                    level: parameters.level,
                    origin,
                    elevation: 0.,
                    gradient,
                }
                .polygon(
                    a,
                    &format!("{name} threshold / {label}"),
                    stone,
                    polygon,
                    vec![],
                    (0., parameters.thickness),
                );
            }
            located += 1;
        }
    }
    ensure(
        located == doors.len(),
        "Each threshold must meet one paving edge",
    )?;
    a.commands.push(Command::UpdateFloor {
        id: floor.id(),
        parameters,
    });
    Ok(())
}
