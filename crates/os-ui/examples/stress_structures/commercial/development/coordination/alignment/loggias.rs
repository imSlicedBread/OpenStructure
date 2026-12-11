use super::*;

pub(crate) fn homes_alignment(a: &mut Assembly, m: &Model, _ground: Id) -> Result<()> {
    let steel = material(m, "Pine green steel")?;
    let wood = material(m, "Oiled chestnut")?;
    let bronze = a.material("Bearing bronze", 8750., [179, 143, 83]);
    let entry_stone = a.material("Flamed entry stone", 2640., [157, 162, 146]);
    thresholds(
        a,
        m,
        "Walk / common forecourt",
        &["Ground west entry", "Ground east entry"],
        0.60,
        entry_stone,
    )?;
    for (side, door) in [
        ("West", "Ground west garden bay"),
        ("East", "Ground east garden bay"),
    ] {
        thresholds(
            a,
            m,
            &format!("{side} loggia / terrace"),
            &[door],
            0.60,
            entry_stone,
        )?;
    }
    resize(a, m, "Garden screen / guide shoe", [0.050, 0.025, 0.111])?;
    resize(a, m, "Garden screen / carrier", [0.050, 0.024, 0.050])?;
    for v in m
        .casework
        .values()
        .filter(|v| v.parameters.name == "Garden screen / guide shoe")
    {
        position(a, v, v.parameters.center, -0.021);
    }
    let mut sliders = Vec::new();
    for v in m
        .casework
        .values()
        .filter(|v| v.parameters.name.starts_with("Garden screen / carrier"))
    {
        sliders.push([v.parameters.center.x, v.parameters.center.y, 2.50]);
    }
    sliders.sort_by(|u, v| u[0].total_cmp(&v[0]).then(u[1].total_cmp(&v[1])));
    let level = m
        .levels
        .values()
        .find(|v| v.parameters.name == "Gallery")
        .ok_or_else(|| Error::Invalid("Missing gallery".into()))?
        .id();
    Fittings {
        a,
        level,
        bay: "Garden screen",
    }
    .members(
        "bronze sliding block",
        bronze,
        [0.084, 0.050, 0.017],
        &sliders,
    );
    let mut centers = Vec::new();
    for side in ["West", "East"] {
        for track in [1, 2] {
            let head_name = format!("Garden screen / {side} head track {track}");
            let guide_name = format!("Garden screen / {side} sill guide {track}");
            let head = m
                .casework
                .values()
                .find(|v| v.parameters.name == head_name)
                .ok_or_else(|| Error::Invalid(head_name.clone()))?;
            let guide = m
                .casework
                .values()
                .find(|v| v.parameters.name == guide_name)
                .ok_or_else(|| Error::Invalid(guide_name.clone()))?;
            let center = head.parameters.center;
            centers.push(center);
            // Original head and sill members become the webs of their respective channels.
            resize(a, m, &head_name, [3.46, 0.066, 0.010])?;
            position(a, head, center, 2.58);
            resize(a, m, &guide_name, [3.42, 0.045, 0.012])?;
            position(a, guide, guide.parameters.center, -0.050);
        }
    }
    let paired = |dx: f64, dy: f64, z: f64| {
        centers
            .iter()
            .flat_map(|c| [[c.x - dx, c.y - dy, z], [c.x + dx, c.y + dy, z]])
            .collect::<Vec<_>>()
    };
    let mut f = Fittings {
        a,
        level,
        bay: "Garden screen",
    };
    f.members(
        "head channel wall",
        steel,
        [3.46, 0.006, 0.080],
        &paired(0., 0.030, 2.50),
    );
    f.members(
        "head running lip",
        steel,
        [3.46, 0.016, 0.010],
        &paired(0., 0.025, 2.49),
    );
    f.members(
        "sill channel wall",
        steel,
        [3.42, 0.006, 0.038],
        &paired(0., 0.0195, -0.038),
    );
    let bedding = centers
        .iter()
        .map(|c| [c.x, c.y, -0.160])
        .collect::<Vec<_>>();
    f.members("sill bedding", wood, [3.42, 0.045, 0.110], &bedding);
    // Both extremes of travel leave the end of the timber leaf clear of the side guard.
    f.members(
        "travel stop",
        bronze,
        [0.025, 0.050, 0.066],
        &paired(1.5855, 0., 2.50),
    );
    Ok(())
}
