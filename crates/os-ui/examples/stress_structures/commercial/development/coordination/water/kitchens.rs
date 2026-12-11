use super::*;

pub(super) fn recess_sinks(a: &mut Assembly, m: &Model) -> Result<()> {
    let oak = material(m, "Oiled chestnut")?;
    let steel = a.material("Brushed sink steel", 7900., [154, 164, 163]);
    let family = m
        .casework_types
        .values()
        .filter(|t| t.parameters.name == "Service stack / sink liner");
    for ty in family {
        let mut q = ty.parameters.clone();
        (q.width, q.depth, q.height) = (0.42, 0.008, 0.180);
        q.material = Some(steel);
        a.commands.push(Command::UpdateCaseworkType {
            id: ty.id(),
            parameters: q,
        });
    }
    resize(a, m, "Service stack / kitchen base", [2.01, 0.59, 0.085])?;
    for liner in m
        .casework
        .values()
        .filter(|v| v.parameters.name == "Service stack / sink liner")
    {
        let q = &liner.parameters;
        let (x, y, l) = (q.center.x, q.center.y, q.level);
        let cabinet = m
            .casework
            .values()
            .find(|v| {
                v.parameters.name == "Service stack / kitchen base"
                    && v.parameters.level == l
                    && (v.parameters.center.x - x).abs() < 1.
            })
            .ok_or_else(|| Error::Invalid("Missing kitchen below sink".into()))?;
        let cx = cabinet.parameters.center.x;
        let ring = |hx, hy| rectangle(x - hx, y - hy, x + hx, y + hy);
        a.layer(
            "Kitchen sink / cabinet surround",
            l,
            rectangle(cx - 1.005, 1.275, cx + 1.005, 1.865),
            vec![ring(0.24, 0.21)],
            oak,
            (0.82, 0.735),
        );
        a.layer(
            "Kitchen sink / mounting flange",
            l,
            ring(0.24, 0.21),
            vec![ring(0.21, 0.175)],
            steel,
            (0.82, 0.012),
        );
        position(a, liner, p(x, y + 0.171), 0.72);
        let mut fittings = Fittings {
            a,
            level: l,
            bay: "Kitchen sink",
        };
        fittings.members(
            "front bowl wall",
            steel,
            [0.420, 0.008, 0.180],
            &[[x, y - 0.171, 0.72]],
        );
        fittings.members(
            "side bowl wall",
            steel,
            [0.008, 0.334, 0.180],
            &[[x - 0.206, y, 0.72], [x + 0.206, y, 0.72]],
        );
        let waste = |radius: f64| {
            (0..20)
                .map(|i| {
                    let (dy, dx) = (f64::from(i) * std::f64::consts::TAU / 20.).sin_cos();
                    p(x + radius * dx, y + radius * dy)
                })
                .collect::<Vec<_>>()
        };
        // The four walls land on the pan. Its opening and the tailpiece have the same clear bore.
        a.layer(
            "Kitchen sink / bowl pan",
            l,
            ring(0.21, 0.175),
            vec![waste(0.022)],
            steel,
            (0.720, 0.006),
        );
        a.layer(
            "Kitchen sink / waste tailpiece",
            l,
            waste(0.026),
            vec![waste(0.022)],
            steel,
            (0.714, 0.134),
        );
    }
    Ok(())
}
