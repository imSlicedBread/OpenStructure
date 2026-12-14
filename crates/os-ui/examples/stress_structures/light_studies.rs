//! Daylight studies for the architectural visualization portfolio.
mod folio;
use super::*;
use early_studies::rectangular_post;
use fittings::Fittings;
pub(super) use folio::{check_library, library};
use std::f64::consts::TAU;

fn opening(a: &mut Assembly, label: &str, host: Id, offset: f64, ty: Id) {
    a.opening(label, host, offset, ty, OpeningState::Default);
}

fn eye(y: f64, r: f64) -> Vec<Point2> {
    (0..64)
        .map(|i| {
            let t = TAU * f64::from(i) / 64.;
            p(r * t.cos(), y + r * t.sin())
        })
        .collect()
}

const EYES: [f64; 3] = [2.5, 7.5, 12.5];

pub(super) fn baths(a: &mut Assembly, l: Id) -> Result<()> {
    let stone = a.material("Honed shell limestone", 2380., [214, 189, 155]);
    let sand = a.material("Sand coloured lime plaster", 1750., [232, 213, 181]);
    let clay = a.material("Rose travertine", 2550., [191, 143, 109]);
    let oak = a.material("Thermally treated ash", 690., [166, 115, 72]);
    let brass = a.material("Patinated brass", 8500., [107, 85, 53]);
    let mosaic = a.material("Deep green mosaic", 2100., [43, 98, 96]);
    let water = a.material("Seawater", 1025., [82, 148, 151]);
    let glass = a.material("Reeded glass", 2500., [159, 199, 201]);
    let door = a.opening_type(
        "Changing door",
        OpeningKind::Door,
        [0.96, 2.22, 0.],
        WindowOperation::Fixed,
        oak,
        brass,
    );
    let light = a.opening_type(
        "High vent",
        OpeningKind::Window,
        [2.40, 0.63, 2.10],
        WindowOperation::Fixed,
        glass,
        brass,
    );
    let entry = a.opening_type(
        "Entry leaf",
        OpeningKind::Door,
        [1.26, 2.46, 0.],
        WindowOperation::Fixed,
        oak,
        brass,
    );
    let basin = rectangle(-2.35, 1., 2.35, 15.);
    a.layer(
        "Pool surround",
        l,
        rectangle(-7.32, -6.52, 7.32, 16.6),
        vec![basin.clone()],
        stone,
        (0., 0.26),
    );
    a.layer(
        "Arrival apron",
        l,
        rectangle(-2.55, -7.9, 2.55, -6.52),
        vec![],
        clay,
        (-0.02, 0.22),
    );
    a.layer(
        "Overflow lip",
        l,
        rectangle(-2.65, 0.70, 2.65, 15.30),
        vec![basin.clone()],
        sand,
        (0.034, 0.034),
    );
    a.layer(
        "Tank walls",
        l,
        rectangle(-2.61, 0.74, 2.61, 15.26),
        vec![basin.clone()],
        mosaic,
        (-0.26, 0.94),
    );
    a.layer(
        "Basin bed",
        l,
        rectangle(-2.61, 0.74, 2.61, 15.26),
        vec![],
        mosaic,
        (-1.20, 0.24),
    );
    // Seven treads end one riser above the tank bed. Model water only
    // above each tread so an actual section shows the stair profile.
    for i in 0..7 {
        let y = 1. + 0.36 * f64::from(i);
        let z = -0.15 * f64::from(i + 1);
        a.layer(
            &format!("Immersion step {}", i + 1),
            l,
            rectangle(-2.35, y, 2.35, y + 0.36),
            vec![],
            clay,
            (z, 1.20 + z),
        );
        a.layer(
            &format!("Shallows {}", i + 1),
            l,
            rectangle(-2.35, y, 2.35, y + 0.36),
            vec![],
            water,
            (-0.08, -0.08 - z),
        );
    }
    a.layer(
        "Swimming depth",
        l,
        rectangle(-2.35, 3.52, 2.35, 15.),
        vec![],
        water,
        (-0.08, 1.12),
    );
    let street = a.wall(
        "Landward elevation",
        l,
        straight(p(-7.2, -6.4), p(7.2, -6.4)),
        3.2,
        clay,
    );
    let inner = a.wall(
        "Pool threshold",
        l,
        straight(p(-7.2, -1.85), p(7.2, -1.85)),
        3.2,
        clay,
    );
    opening(a, "Arrival", street, 6.57, entry);
    opening(a, "Bath hall", inner, 6.57, entry);
    for (end, s) in [("West", -1.), ("East", 1.)] {
        let x = s * 7.2;
        a.wall(
            &format!("{end} end"),
            l,
            straight(p(x, -6.4), p(x, -1.85)),
            3.2,
            clay,
        );
        let jamb = a.wall(
            &format!("{end} changing room"),
            l,
            straight(p(s * 1.9, -6.4), p(s * 1.9, -1.85)),
            3.2,
            sand,
        );
        opening(a, &format!("{end} entrance"), jamb, 1.02, door);
        opening(a, &format!("{end} exit"), inner, 6.72 + s * 4.9, door);
        opening(a, &format!("{end} daylight"), street, 6. + s * 4.65, light);
        a.wall(
            &format!("{end} gallery"),
            l,
            straight(p(x, -1.85), p(x, 16.5)),
            4.5,
            clay,
        );
        let mut f = Fittings {
            a,
            level: l,
            bay: end,
        };
        f.members("lockers", oak, [0.52, 3.6, 2.08], &[[s * 6.72, -4.12, 0.]]);
        f.members(
            "locker front",
            stone,
            [0.035, 0.429, 1.95],
            &(0..8)
                .map(|j| [s * 6.4425, -5.695 + 0.45 * f64::from(j), 0.085])
                .collect::<Vec<_>>(),
        );
        f.members(
            "island bench",
            oak,
            [0.62, 2.55, 0.075],
            &[[4.4 * s, -4.3, 0.38]],
        );
        f.members(
            "bench block",
            stone,
            [0.52, 0.24, 0.38],
            &[[4.4 * s, -5.32, 0.], [4.4 * s, -3.28, 0.]],
        );
        for i in 0..6 {
            let y = -1.25 + 3.45 * f64::from(i);
            rectangular_post(
                f.a,
                l,
                format!("{end} gallery pier {}", i + 1),
                p(s * 4., y),
                [0.56, 0.70, 4.5],
                0.,
                stone,
            );
            rectangular_post(
                f.a,
                l,
                format!("{end} pier lamp {}", i + 1),
                p(s * 3.69, y),
                [0.06, 0.09, 0.8],
                1.20,
                brass,
            );
        }
        f.members(
            "rest plinth",
            clay,
            [1.0, 2.9, 0.33],
            &(0..5)
                .map(|i| [s * 6.32, 0.475 + 3.45 * f64::from(i), 0.])
                .collect::<Vec<_>>(),
        );
        f.members(
            "ash daybed",
            oak,
            [1.1, 2.96, 0.08],
            &(0..5)
                .map(|i| [s * 6.32, 0.475 + 3.45 * f64::from(i), 0.33])
                .collect::<Vec<_>>(),
        );
        f.members(
            "gallery shade",
            oak,
            [2.72, 0.116, 0.19],
            &(0..51)
                .map(|i| [s * 5.78, -1.54 + 0.355 * f64::from(i), 4.31])
                .collect::<Vec<_>>(),
        );
        f.members(
            "shade ledger",
            brass,
            [0.13, 18.25, 0.15],
            &[[s * 4.485, 7.52, 4.16], [s * 7.015, 7.52, 4.16]],
        );
        f.members(
            "pier corbel",
            stone,
            [0.32, 0.34, 0.28],
            &(0..6)
                .map(|j| [s * 4.44, -1.25 + 3.45 * f64::from(j), 3.88])
                .collect::<Vec<_>>(),
        );
    }
    a.rooms(
        l,
        &[
            ("01", "Arrival", 0., -4.),
            ("02", "West changing", -3., -5.),
            ("03", "East changing", 3., -5.),
        ],
    )?;
    a.layer(
        "Changing roof",
        l,
        rectangle(-7.32, -6.52, 7.32, -1.73),
        vec![],
        clay,
        (3.46, 0.26),
    );
    let fly = RoofPlane {
        level: l,
        origin: p(-4.42, -1.7),
        elevation: 5.02,
        gradient: p(0., 0.008),
    };
    fly.panel(
        a,
        "Three sky openings",
        sand,
        [-4.42, -1.73, 4.42, 16.62],
        EYES.map(|y| eye(y, 2.05)).to_vec(),
        (0., 0.36),
    );
    for side in [-1., 1.] {
        let x = side * 4.;
        fly.panel(
            a,
            &format!("Roof seat {side}"),
            stone,
            [x - 0.40, -1.73, x + 0.4, 16.62],
            vec![],
            (-0.36, 0.16),
        );
        for j in 0..6 {
            let y = -1.25 + 3.45 * f64::from(j);
            let h = fly.height(x, y) - 0.52 - 4.5;
            rectangular_post(
                a,
                l,
                format!("Pier capital {side} {}", j + 1),
                p(x, y),
                [0.78, 0.90, h],
                4.5,
                clay,
            );
        }
    }
    for (i, y) in EYES.into_iter().enumerate() {
        fly.polygon(
            a,
            &format!("Oculus {} curb", i + 1),
            clay,
            eye(y, 2.23),
            vec![eye(y, 2.05)],
            (0.15, 0.15),
        );
        fly.polygon(
            a,
            &format!("Oculus {} rim", i + 1),
            brass,
            eye(y, 2.25),
            vec![eye(y, 2.025)],
            (0.18, 0.03),
        );
    }
    Ok(())
}

pub(super) fn check_baths(m: &Model) -> Result<()> {
    ensure(
        m.rooms.len() == 3 && m.roofs.values().any(|r| r.parameters.holes.len() == 3),
        "Missing bath rooms or oculi",
    )
}
