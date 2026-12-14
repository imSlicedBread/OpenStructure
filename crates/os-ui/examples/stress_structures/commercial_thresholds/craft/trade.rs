use super::*;

pub(super) fn hearth(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    washstand(a, m)?;
    refit(a, m, |n, p, t| {
        if n.starts_with("Dough room / tray ") {
            if n.contains(" runner ") {
                let side = (p.center.x - 5.32).signum();
                p.center.x = 5.32 + side * 0.4175;
            } else if n.ends_with(" pull") {
                p.center.y = 7.5825;
            }
        }
        if n.starts_with("Flour store / rack upright") {
            t.width = 0.55;
            t.depth = 0.05;
        }
        if n.starts_with("Flour store / rack shelf") {
            t.depth = 3.01;
        }
        if n.starts_with("Bake room / oven face") {
            p.center.y = 8.8275;
        }
        if n.starts_with("Bread hatch / valance") {
            p.center.y = -1.4765;
        }
        if n == "Bread hatch / oak apron" {
            t.height = 0.495;
        }
        if n == "Bread hatch / sash track 2" {
            p.base_offset = 1.957;
            t.height = 0.023;
        }
        if n.starts_with("Shopfront / arch mullion") && p.base_offset < 1. {
            t.height = 1.7;
        }
    });
    let mut f = Fittings {
        a,
        level,
        bay: "Dough room",
    };
    f.members(
        "cooling rack rear stop",
        material(m, "Brushed steel")?,
        [0.895, 0.022, 0.076],
        &[
            [5.32, 8.5085, 0.187],
            [5.32, 8.5085, 0.417],
            [5.32, 8.5085, 0.647],
        ],
    );
    let bronze = material(m, "Dark bronze")?;
    f.bay = "Shopfront";
    for x in [2.05, 5.55] {
        f.members(
            &format!("upper arch mullion {x}"),
            bronze,
            [0.047, 0.07, 1.293],
            &[[x, -0.045, 2.027]],
        );
    }
    Ok(())
}

pub(super) fn spoke(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    washstand(a, m)?;
    let steel = material(m, "Petrol-blue steel")?;
    let mut f = Fittings {
        a,
        level,
        bay: "Wheel bench",
    };
    f.members(
        "rim gantry",
        steel,
        [0.052, 0.065, 1.185],
        &[[11.12, 7.805, 0.91], [14.48, 7.805, 0.91]],
    );
    refit(f.a, m, |n, p, t| {
        if n.starts_with("Wheel bench / rim peg") {
            p.center.y = 7.70875;
            t.depth = 0.1375;
        }
        if n.starts_with("Wheel bench / shelf bearer") {
            t.width = 1.655;
        }
        if n == "Wash bay / tap" {
            p.center.y = -1.245;
            t.depth = 0.146;
        }
        if n.starts_with("Parts store / shelf ") && !n.contains("upright") {
            p.center.x = 12.61;
            t.width = 2.715;
        }
    });
    f.bay = "Parts store";
    f.members(
        "east parts shelf",
        material(m, "Birch plywood")?,
        [2.715, 0.61, 0.04],
        &[
            [15.39, 10.39, 0.2],
            [15.39, 10.39, 0.79],
            [15.39, 10.39, 1.4],
        ],
    );
    Ok(())
}

pub(super) fn fern(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    washstand(a, m)?;
    refit(a, m, |n, p, t| {
        if n == "Pin-up terrace / pin-up ledge" {
            t.width = 0.2875;
            p.center.x = 0.53125;
        }
        if n.starts_with("Pin-up terrace / ledge bracket") {
            t.width = 0.2575;
            p.center.x = 0.51625;
        }
    });
    let mut f = Fittings {
        a,
        level,
        bay: "Pin-up terrace",
    };
    let steel = material(m, "Deep green steel")?;
    let ash = material(m, "Thermally treated ash")?;
    f.members(
        "chalk rail",
        steel,
        [0.018, 2.68, 0.024],
        &[[0.659, 13.16, 0.91]],
    );
    f.members(
        "chalk stop",
        ash,
        [0.021, 2.68, 0.019],
        &[[0.5575, 13.16, 0.91]],
    );
    f.members(
        "tray divider",
        ash,
        [0.082, 0.024, 0.021],
        &[
            [0.609, 11.853, 0.91],
            [0.609, 13.16, 0.91],
            [0.609, 14.467, 0.91],
        ],
    );
    Ok(())
}

pub(super) fn quay(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    washstand(a, m)?;
    refit(a, m, |n, p, t| {
        if n.starts_with("Cross-dock / lane marking") {
            p.base_offset = 0.;
            t.height = 0.003;
        }
    });
    let mut f = Fittings {
        a,
        level,
        bay: "Dispatch",
    };
    let steel = material(m, "Indigo steel")?;
    let yellow = material(m, "Signal ochre")?;
    f.members(
        "low rub rail",
        steel,
        [0.074, 8.9, 0.155],
        &[[7.18, 5.52, 0.085]],
    );
    f.members(
        "ochre rub strip",
        yellow,
        [0.021, 8.9, 0.074],
        &[[7.2275, 5.52, 0.128]],
    );
    f.members(
        "rub rail clip",
        steel,
        [0.003, 0.085, 0.134],
        &[
            [7.1415, 1.16, 0.094],
            [7.1415, 3.34, 0.094],
            [7.1415, 5.52, 0.094],
            [7.1415, 7.7, 0.094],
            [7.1415, 9.88, 0.094],
        ],
    );
    Ok(())
}

pub(super) fn pomona(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    washstand(a, m)?;
    refit(a, m, |n, p, t| {
        if n.starts_with("Wash station / cross tie") {
            t.depth = 0.715;
        }
        if n == "Wash station / rear stretcher" {
            t.width = 3.635;
        }
        if n.starts_with("Wash station / tap lever") {
            t.width = 0.087;
            p.center.x += 0.0265;
        }
    });
    let steel = material(m, "Brushed stainless steel")?;
    let mut f = Fittings {
        a,
        level,
        bay: "Wash station",
    };
    let slats: Vec<_> = (0..7)
        .map(|i| [2.7, 9.9 + i as f64 * 0.093, 0.26])
        .collect();
    f.members("draining crate shelf", steel, [3.76, 0.059, 0.034], &slats);
    f.members(
        "shelf crosspiece",
        steel,
        [0.069, 0.694, 0.052],
        &[[2.7, 10.18, 0.208]],
    );
    Ok(())
}

pub(super) fn rafter(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    washstand(a, m)?;
    let steel = material(m, "Blackened steel")?;
    let mut stops = Vec::new();
    for v in m.casework.values().filter(|v| {
        v.parameters
            .name
            .starts_with("Timber packs / cross sticker")
            && v.parameters.center.y < 0.
    }) {
        let c = &v.parameters;
        stops.push([c.center.x, -0.606, c.base_offset + 0.10]);
    }
    ensure(stops.len() == 12, "Missing timber rack stickers")?;
    refit(a, m, |n, p, t| {
        if n.starts_with("Timber packs / cross sticker") && p.center.y < 0. {
            p.center.y = -1.265;
            t.depth = 1.37;
        }
    });
    Fittings {
        a,
        level,
        bay: "Picking rack",
    }
    .members("rear stop", steel, [0.126, 0.052, 0.097], &stops);
    Ok(())
}
