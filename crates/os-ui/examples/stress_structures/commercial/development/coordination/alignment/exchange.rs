use super::*;

pub(crate) fn mill_alignment(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let steel = material(m, "Bottle green steel")?;
    let stone = material(m, "Honed aggregate")?;
    let granite = a.material("Reclaimed threshold granite", 2680., [147, 151, 137]);
    thresholds(
        a,
        m,
        "Public porch / threshold",
        &["Public entrance"],
        0.40,
        granite,
    )?;
    thresholds(
        a,
        m,
        "Returns yard / sorting apron",
        &["Goods entrance"],
        0.60,
        granite,
    )?;
    // Use the same spring line and transom datum at the rear and west end as at the street.
    let old = "Mill frontage / lower sash bar";
    resize(a, m, old, [0.055, 0.06, 1.525])?;
    for bar in m
        .casework
        .values()
        .filter(|v| v.parameters.name.starts_with(old))
    {
        position(a, bar, bar.parameters.center, 0.555);
    }
    let mut types = std::collections::BTreeMap::new();
    for (prefix, normal) in [
        ("Street", p(0., -1.)),
        ("Yard", p(0., 1.)),
        ("West", p(-1., 0.)),
    ] {
        for suffix in ["A", "B", "C"] {
            if prefix == "West" && suffix == "C" {
                continue;
            }
            let name = format!("{prefix} arch {suffix}");
            let op = opening(m, &name)?;
            let q = m.resolve_opening(&op.parameters)?;
            let wall = &m.walls[&op.parameters.host].parameters;
            let center = wall.path.point(op.parameters.offset + q.width / 2.);
            let axis = wall.path.tangent(op.parameters.offset);
            let at = |u: f64, d: f64| {
                p(
                    center.x + u * axis.x + d * normal.x,
                    center.y + u * axis.y + d * normal.y,
                )
            };
            let half = q.width / 2.;
            for (label, mat, near, far) in [
                ("outer sill", stone, 0.0125, 0.155),
                ("inner glazing bead", steel, -0.0545, -0.0125),
            ] {
                a.layer(
                    &format!("{name} / {label}"),
                    level,
                    vec![
                        at(-half, near),
                        at(half, near),
                        at(half, far),
                        at(-half, far),
                    ],
                    vec![],
                    mat,
                    (0.555, 0.035),
                );
            }
            if prefix == "Street" {
                continue;
            }
            let crown =
                q.sill + q.height - 0.0275 * (1.298 / 1.175) * (std::f64::consts::PI / 32.).tan();
            for (label, span, base, top) in [
                ("lower bar", 0.055, 0.555, 2.08),
                ("transom", q.width, 2.08, 2.132),
                ("crown bar", 0.055, 2.132, crown),
            ] {
                let size = if axis.x.abs() > 0.5 {
                    [span, 0.06, top - base]
                } else {
                    [0.06, span, top - base]
                };
                let ty = *types
                    .entry((prefix, label, size.map(f64::to_bits)))
                    .or_insert_with(|| {
                        joinery_type(a, &format!("{prefix} sash / {label}"), size, steel)
                    });
                joinery(
                    a,
                    &format!("{name} / {label}"),
                    level,
                    ty,
                    at(0., 0.0425),
                    base,
                    0.,
                );
            }
        }
    }
    portfolio::apply_phase(a, 0, m.latest_phase().unwrap(), None);
    Ok(())
}
