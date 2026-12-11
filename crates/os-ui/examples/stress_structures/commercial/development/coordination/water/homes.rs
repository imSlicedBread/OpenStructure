use super::*;

const AXIS: f64 = 7.20;
const CROWN: f64 = 4.20;
const EAVES: [f64; 2] = [-0.24, 8.64];
const HALF_TRAY: f64 = 0.12;
const HALF_CUT: f64 = 0.24;
const FALL: f64 = 1. / 80.;

pub(crate) fn homes_water(a: &mut Assembly, m: &Model, ground: Id) -> Result<()> {
    let gallery = m
        .levels
        .values()
        .find(|l| l.parameters.name == "Gallery")
        .ok_or_else(|| Error::Invalid("Missing gallery".into()))?;
    let level = gallery.id();
    let zinc = a.material("Terne valley lining", 7500., [124, 145, 144]);
    let steel = material(m, "Pine green steel")?;
    let copper = material(m, "Services copper")?;
    for (bay, sign, rake) in [("West", -1., "east rake"), ("East", 1., "west rake")] {
        for facet in [rake, "street hip", "garden hip"] {
            let item = roof(m, &format!("{bay} roof / {facet}"))?;
            let mut q = item.parameters.clone();
            q.boundary = trim_to_bank(&q.boundary, AXIS + sign * HALF_CUT, sign);
            a.commands.push(Command::UpdateRoof {
                id: item.id(),
                parameters: q,
            });
        }
        // The incoming hip drops at either end. Each bank follows that actual cut
        // edge while its inner fold follows the longitudinal fall of the tray.
        let stations = [
            EAVES[0],
            EAVES[0] + HALF_CUT,
            CROWN,
            EAVES[1] - HALF_CUT,
            EAVES[1],
        ];
        for (i, edge) in stations.windows(2).enumerate() {
            let points = |y: f64| {
                let hip = HALF_CUT.min(y - EAVES[0]).min(EAVES[1] - y);
                (
                    [AXIS + sign * HALF_CUT, y, 3. + 0.30 * hip],
                    [AXIS + sign * HALF_TRAY, y, invert(y)],
                )
            };
            let (outer1, inner1) = points(edge[0]);
            let (outer2, inner2) = points(edge[1]);
            for (panel, tri) in [
                ("A", [outer1, outer2, inner2]),
                ("B", [outer1, inner2, inner1]),
            ] {
                folded_plate(
                    a,
                    level,
                    &format!("Valley / {bay} fold {}{panel}", i + 1),
                    tri,
                    zinc,
                );
            }
        }
    }
    for (side, eave, sign, braces, cy) in [
        ("street", EAVES[0], -1., [0.78, 2.75], -0.40),
        ("garden", EAVES[1], 1., [5.65, 7.62], 8.80),
    ] {
        let pitch = RoofPlane {
            level,
            origin: p(AXIS, CROWN),
            elevation: invert(CROWN),
            gradient: p(0., -sign * FALL),
        };
        let end = eave + sign * 0.14;
        pitch.panel(
            a,
            &format!("Valley / {side} tray"),
            zinc,
            [
                AXIS - HALF_TRAY,
                end.min(CROWN),
                AXIS + HALF_TRAY,
                end.max(CROWN),
            ],
            vec![],
            (0., 0.008),
        );
        for (n, y) in braces.into_iter().enumerate() {
            pitch.panel(
                a,
                &format!("Valley / {side} cross cleat {}", n + 1),
                steel,
                [AXIS - HALF_CUT, y - 0.04, AXIS + HALF_CUT, y + 0.04],
                vec![],
                (-0.008, 0.03),
            );
        }
        for (bank, x) in [
            ("west", AXIS - HALF_TRAY - 0.008),
            ("east", AXIS + HALF_TRAY),
        ] {
            pitch.panel(
                a,
                &format!("Valley / {side} {bank} spout return"),
                zinc,
                [x, eave.min(end), x + 0.008, eave.max(end)],
                vec![],
                (0.025, 0.033),
            );
        }
        let near_tip = end - sign * 0.006;
        pitch.panel(
            a,
            &format!("Valley / {side} drip"),
            zinc,
            [
                AXIS - HALF_TRAY,
                near_tip.min(end),
                AXIS + HALF_TRAY,
                near_tip.max(end),
            ],
            vec![],
            (-0.008, 0.012),
        );
        receiver(a, m, ground, gallery, side, cy, sign, copper, steel)?;
    }
    kitchens::recess_sinks(a, m)
}

fn invert(y: f64) -> f64 {
    2.980 + (CROWN - EAVES[0] - (y - CROWN).abs()) * FALL
}

fn trim_to_bank(ring: &[Point2], x: f64, sign: f64) -> Vec<Point2> {
    let mut out = Vec::new();
    for (&a, &b) in ring
        .iter()
        .zip(ring.iter().cycle().skip(1))
        .take(ring.len())
    {
        let (s, t) = ((a.x - x) * sign, (b.x - x) * sign);
        if s >= 0. {
            out.push(a);
        }
        if s * t < 0. {
            out.push(p(x, a.y + (b.y - a.y) * s / (s - t)));
        }
    }
    out
}

fn folded_plate(a: &mut Assembly, level: Id, name: &str, v: [[f64; 3]; 3], mat: Id) {
    let [b, c, d] = v;
    let u = [c[0] - b[0], c[1] - b[1], c[2] - b[2]];
    let w = [d[0] - b[0], d[1] - b[1], d[2] - b[2]];
    let det = u[0] * w[1] - u[1] * w[0];
    let gradient = p(
        (u[2] * w[1] - u[1] * w[2]) / det,
        (u[0] * w[2] - u[2] * w[0]) / det,
    );
    RoofPlane {
        level,
        origin: p(b[0], b[1]),
        elevation: b[2],
        gradient,
    }
    .polygon(
        a,
        name,
        mat,
        v.map(|t| p(t[0], t[1])).to_vec(),
        vec![],
        (0., 0.008),
    );
}

fn receiver(
    a: &mut Assembly,
    m: &Model,
    ground: Id,
    gallery: &Level,
    side: &str,
    cy: f64,
    sign: f64,
    copper: Id,
    steel: Id,
) -> Result<()> {
    let level = gallery.id();
    let z = gallery.parameters.elevation;
    let outline = |hx, hy| rectangle(AXIS - hx, cy - hy, AXIS + hx, cy + hy);
    let piece = |s: &str| format!("Valley / {side} {s}");
    a.layer(
        &piece("rainhead"),
        level,
        outline(0.165, 0.145),
        vec![outline(0.155, 0.135)],
        copper,
        (2.94, 0.19),
    );
    a.layer(
        &piece("sump plate"),
        level,
        outline(0.165, 0.145),
        vec![outline(0.054, 0.054)],
        copper,
        (2.75, 0.012),
    );
    let foot = if sign < 0. { -0.205 } else { 0.055 };
    let top = z + 2.738;
    a.layer(
        &piece("downpipe"),
        ground,
        outline(0.065, 0.065),
        vec![outline(0.054, 0.054)],
        copper,
        (top, top - foot),
    );
    for (n, h) in [0.90, z + 1.08].into_iter().enumerate() {
        a.layer(
            &piece(&format!("pipe band {}", n + 1)),
            ground,
            outline(0.074, 0.074),
            vec![outline(0.065, 0.065)],
            steel,
            (h, 0.028),
        );
        let wall = if sign < 0. { -0.12 } else { 8.52 };
        let band = cy - sign * 0.074;
        plate(
            a,
            ground,
            &piece(&format!("wall stay {}", n + 1)),
            [AXIS - 0.035, band.min(wall), AXIS + 0.035, band.max(wall)],
            h,
            0.028,
            steel,
        );
    }
    if sign < 0. {
        for (deck, lvl) in [
            ("Walk / access gallery", level),
            ("Walk / common forecourt", ground),
        ] {
            let q = &floor(m, deck)?.parameters;
            floor_voids(a, m, deck, vec![outline(0.080, 0.080)])?;
            let name = if lvl == ground {
                "forecourt sleeve"
            } else {
                "gallery sleeve"
            };
            a.layer(
                &piece(name),
                lvl,
                outline(0.080, 0.080),
                vec![outline(0.065, 0.065)],
                steel,
                (q.top_offset, q.thickness),
            );
        }
    } else {
        let gravel = a.material("Rainhead splash gravel", 1750., [161, 153, 131]);
        plate(
            a,
            ground,
            "Valley / garden splash bed",
            [6.89, 8.52, 7.51, 9.16],
            -0.035,
            0.16,
            gravel,
        );
    }
    Ok(())
}
