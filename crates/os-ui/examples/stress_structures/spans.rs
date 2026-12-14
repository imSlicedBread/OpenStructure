//! Three large studies of repetition. All geometry goes through editor commands.
use super::*;
use std::f64::consts::{PI, TAU};

fn polar(radius: f64, angle: f64) -> Point2 {
    p(radius * angle.cos(), radius * angle.sin())
}

fn ring(radius: f64, n: usize) -> Vec<Point2> {
    (0..n)
        .map(|i| polar(radius, TAU * i as f64 / n as f64))
        .collect()
}

fn post(
    a: &mut Assembly,
    level: Id,
    name: &str,
    center: Point2,
    material: Id,
    size: [f64; 3],
    base: f64,
) {
    let [width, depth, height] = size;
    a.commands.push(Command::AddColumn(Column::new(
        "core.column",
        ColumnParams {
            name: name.into(),
            level,
            center,
            width,
            depth,
            height,
            base_offset: base,
            material: Some(material),
        },
    )));
}

// Solve the two directional derivatives so adjoining folds share both endpoints.
fn fold(
    a: &mut Assembly,
    level: Id,
    label: &str,
    mat: Id,
    vertices: [(Point2, f64); 3],
    perforate: bool,
) {
    let [(o, z), (b, h), (c, k)] = vertices;
    let (u, v) = (p(b.x - o.x, b.y - o.y), p(c.x - o.x, c.y - o.y));
    let det = u.x * v.y - u.y * v.x;
    let gradient = p(
        ((h - z) * v.y - (k - z) * u.y) / det,
        ((k - z) * u.x - (h - z) * v.x) / det,
    );
    let plane = RoofPlane {
        level,
        origin: o,
        elevation: z,
        gradient,
    };
    let corners = vec![o, b, c];
    let holes = if perforate {
        let center = p((o.x + b.x + c.x) / 3., (o.y + b.y + c.y) / 3.);
        vec![
            corners
                .iter()
                .map(|q| p(0.67 * q.x + 0.33 * center.x, 0.67 * q.y + 0.33 * center.y))
                .collect(),
        ]
    } else {
        vec![]
    };
    plane.polygon(a, label, mat, corners, holes, (0., 0.16));
}

pub(super) fn forum(a: &mut Assembly, l: Id) {
    let chalk = a.material("Chalk enamel", 2750., [242, 230, 201]);
    let shade = a.material("Sand enamel", 2750., [217, 187, 144]);
    let copper = a.material("Oxidised copper", 8850., [65, 144, 135]);
    let dark = a.material("Patinated steel", 7800., [43, 77, 77]);
    let stone = a.material("Honed limestone", 2380., [204, 191, 166]);
    let wood = a.material("Oiled ash", 680., [181, 139, 89]);
    let terracotta = a.material("Fired clay", 2100., [165, 88, 62]);
    a.slab("Circular apron", l, ring(15.2, 144), vec![], stone);
    a.layer(
        "Performance floor",
        l,
        ring(4.7, 96),
        vec![],
        wood,
        (0.08, 0.08),
    );
    a.layer(
        "Clay inlay",
        l,
        ring(5.3, 96),
        vec![ring(4.7, 96)],
        terracotta,
        (0.024, 0.024),
    );
    let pitch = TAU / 24.;
    for i in 0..24 {
        let t = i as f64 * pitch;
        let left = (polar(5.3, t), 6.45);
        let right = (polar(5.3, t + pitch), 6.45);
        let peak = (polar(16., t + pitch / 2.), 8.2);
        let valley = |angle| (polar(14., angle), 4.55);
        fold(
            a,
            l,
            &format!("Sail {} west", i + 1),
            chalk,
            [left, valley(t), peak],
            false,
        );
        fold(
            a,
            l,
            &format!("Sail {} east", i + 1),
            shade,
            [right, peak, valley(t + pitch)],
            false,
        );
        fold(
            a,
            l,
            &format!("Sail {} aperture", i + 1),
            copper,
            [left, peak, right],
            true,
        );
        // Haunch below each radial valley.
        let axis = polar(1., t);
        let edge = |r: f64, s: f64| p(axis.x * r - axis.y * s, axis.y * r + axis.x * s);
        let slope = (4.55 - 6.45) / (14. - 5.3);
        let plane = RoofPlane {
            level: l,
            origin: left.0,
            elevation: left.1 - 0.16,
            gradient: polar(slope, t),
        };
        plane.polygon(
            a,
            &format!("Valley rib {}", i + 1),
            dark,
            vec![
                edge(5.3, -0.08),
                edge(14., -0.08),
                edge(14., 0.08),
                edge(5.3, 0.08),
            ],
            vec![],
            (0., 0.29),
        );
        let seat = plane.height(axis.x * 13., axis.y * 13.) - 0.29;
        post(
            a,
            l,
            &format!("Pier {}", i + 1),
            polar(13., t),
            dark,
            [0.25, 0.25, seat - 0.4],
            0.4,
        );
        post(
            a,
            l,
            &format!("Plinth {}", i + 1),
            polar(13., t),
            terracotta,
            [0.54, 0.54, 0.4],
            0.,
        );
    }
    // The north and south aisles remain level. East and west climb the banks.
    for quadrant in 0..4 {
        for tier in 0..5 {
            let r = 6. + 1.03 * tier as f64;
            let z = 0.39 * (tier + 1) as f64;
            let bank = |inner: f64, outer: f64| {
                let arc = |radius: f64, j: i32| {
                    let gap = (0.92 / radius).asin();
                    polar(
                        radius,
                        quadrant as f64 * PI / 2. + gap + (PI / 2. - 2. * gap) * j as f64 / 24.,
                    )
                };
                (0..=24)
                    .map(|j| arc(outer, j))
                    .chain((0..=24).rev().map(|j| arc(inner, j)))
                    .collect()
            };
            if quadrant % 2 == 0 {
                let sign = if quadrant == 0 { 1. } else { -1. };
                for j in 0..3 {
                    let x = sign * (r + (j as f64 + 0.5) * 1.03 / 3.);
                    let top = z - (2 - j) as f64 * 0.13;
                    a.layer(
                        &format!("Aisle {quadrant} tread {}", 3 * tier + j + 1),
                        l,
                        rectangle(x - 1.03 / 6., -0.91, x + 1.03 / 6., 0.91),
                        vec![],
                        stone,
                        (top, top),
                    );
                }
            }
            let label = format!("Bank {} row {}", quadrant + 1, tier + 1);
            a.layer(
                &label,
                l,
                bank(r, r + 1.03),
                vec![],
                stone,
                (z - 0.06, z - 0.06),
            );
            a.layer(
                &format!("{label} seat"),
                l,
                bank(r, r + 0.53),
                vec![],
                wood,
                (z, 0.06),
            );
            a.layer(
                &format!("{label} walk"),
                l,
                bank(r + 0.53, r + 1.03),
                vec![],
                terracotta,
                (z, 0.06),
            );
        }
    }
}

// Roof planes provide the vertical extrusion of each pitched arch segment.
// Keep the crown bracing and deck ties horizontal, as level-based slabs.
pub(super) fn crossing(a: &mut Assembly, l: Id) {
    let vermilion = a.material("Vermilion steel", 7850., [212, 73, 40]);
    let oxide = a.material("Oxide red", 7850., [147, 46, 28]);
    let iron = a.material("Gunmetal", 7850., [51, 72, 78]);
    let steel = a.material("Brushed stainless steel", 7900., [169, 181, 179]);
    let wood = a.material("Larch decking", 620., [194, 161, 109]);
    let stone = a.material("Bush hammered concrete", 2400., [195, 187, 166]);
    let water = a.material("River datum", 1000., [82, 148, 151]);
    a.layer(
        "River surface",
        l,
        rectangle(-19.8, -7.8, 19.8, 7.8),
        vec![],
        water,
        (-2.6, 0.05),
    );
    a.layer(
        "Promenade",
        l,
        rectangle(-21., -2.68, 21., 2.68),
        vec![],
        wood,
        (0., 0.16),
    );
    for s in [-1., 1.] {
        let end = if s < 0. { "West" } else { "East" };
        let x = 22.4 * s;
        a.layer(
            &format!("{end} landing"),
            l,
            rectangle(x - 1.4, -4., x + 1.4, 4.),
            vec![],
            stone,
            (0., 0.6),
        );
        a.layer(
            &format!("{end} abutment"),
            l,
            rectangle(21.5 * s - 1.7, -3.6, 21.5 * s + 1.7, 3.6),
            vec![],
            stone,
            (-0.6, 2.05),
        );
        let y = 3. * s;
        let side = if s < 0. { "South" } else { "North" };
        let top = |x: f64| 0.64 + 9.45 * (1. - (x / 21.).powi(2));
        a.layer(
            &format!("{side} tie"),
            l,
            rectangle(-21., y - 0.32, 21., y + 0.32),
            vec![],
            oxide,
            (0., 0.6),
        );
        for j in 0..28 {
            let x = -21. + 1.5 * j as f64;
            let gradient = p((top(x + 1.5) - top(x)) / 1.5, 0.);
            let plane = RoofPlane {
                level: l,
                origin: p(x, y),
                elevation: top(x),
                gradient,
            };
            for (part, w, z, d, mat) in [
                ("cap", 0.31, 0., 0.085, vermilion),
                ("web", 0.19, -0.085, 0.47, vermilion),
                ("flange", 0.31, -0.555, 0.085, oxide),
            ] {
                plane.panel(
                    a,
                    &format!("{side} arch {} {part}", j + 1),
                    mat,
                    [x, y - w, x + 1.5, y + w],
                    vec![],
                    (z, d),
                );
            }
            if j > 0 {
                let h = top(x) - 0.64;
                post(
                    a,
                    l,
                    &format!("{side} hanger {j}"),
                    p(x, y),
                    iron,
                    [0.075, 0.075, h - 0.32],
                    0.32,
                );
                post(
                    a,
                    l,
                    &format!("{side} clevis {j}"),
                    p(x, y),
                    vermilion,
                    [0.21, 0.21, 0.32],
                    0.,
                );
            }
        }
        let rail = 2.54 * s;
        for i in 0..=84 {
            post(
                a,
                l,
                &format!("{side} baluster {}", i + 1),
                p(-21. + 0.5 * i as f64, rail),
                iron,
                [0.05, 0.05, 1.08],
                0.,
            );
        }
        for j in 1..=4 {
            let w = if j == 4 { 0.075 } else { 0.018 };
            a.layer(
                &format!("{side} rail {j}"),
                l,
                rectangle(-21., rail - w, 21., rail + w),
                vec![],
                if j == 4 { wood } else { steel },
                (0.27 * j as f64 + w, w),
            );
        }
        a.layer(
            &format!("{side} stringer"),
            l,
            rectangle(-21., 1.48 * s - 0.12, 21., 1.48 * s + 0.12),
            vec![],
            iron,
            (-0.16, 0.44),
        );
    }
    for j in -6..=6 {
        let x = j as f64 * 3.;
        a.layer(
            &format!("Transom {}", j + 7),
            l,
            rectangle(x - 0.15, -3.32, x + 0.15, 3.32),
            vec![],
            iron,
            (-0.6, 0.23),
        );
    }
    for j in -4..=4 {
        let x = 3. * j as f64;
        let z = 0.64 + 9.45 * (1. - (x / 21.).powi(2));
        a.layer(
            &format!("Crown strut {}", j + 5),
            l,
            rectangle(x - 0.09, -2.81, x + 0.09, 2.81),
            vec![],
            vermilion,
            (z - 0.18, 0.28),
        );
    }
}
const STOREYS: usize = 16;
pub(super) const TOWER_TOP: f64 = 3.4 * STOREYS as f64 + 1.;

// Folded leaves are an abstract planting study. Two whorls share a root
// but have different pitches, so the rosette reads in plan and section.
fn rosette(a: &mut Assembly, level: Id, name: &str, center: Point2, angle: f64, colors: [Id; 3]) {
    for i in 0..24 {
        let t = angle + i as f64 * TAU / 12. + if i < 12 { 0. } else { PI / 12. };
        let (reach, height) = if i < 12 { (0.84, 0.71) } else { (0.54, 1.47) };
        let rise = height + 0.17 * (5. * t).cos();
        let q = |r: f64, w: f64| {
            p(
                center.x + r * t.cos() - w * t.sin(),
                center.y + r * t.sin() + w * t.cos(),
            )
        };
        let plane = RoofPlane {
            level,
            origin: center,
            elevation: 0.42,
            gradient: polar(rise / reach, t),
        };
        plane.polygon(
            a,
            &format!("{name} leaf {}", i + 1),
            colors[i % 3],
            vec![
                center,
                q(reach * 0.58, -0.12),
                q(reach, 0.),
                q(reach * 0.58, 0.12),
            ],
            vec![],
            (0., 0.025),
        );
    }
}
pub(super) fn tower(a: &mut Assembly, ground: Id, building: Id) -> Result<()> {
    let ivory = a.material("Ivory precast", 2400., [237, 226, 200]);
    let bronze = a.material("Deep bronze", 8750., [48, 72, 76]);
    let teal = a.material("Jade frit", 2500., [70, 145, 143]);
    let glass = a.material("Tinted glazing", 2500., [141, 184, 185]);
    let wood = a.material("Honey oak", 680., [181, 139, 89]);
    let earth = a.material("Planting soil", 1400., [96, 75, 54]);
    let leaves = [
        a.material("Sage", 650., [145, 168, 97]),
        a.material("Bay", 650., [56, 105, 72]),
        a.material("Olive", 650., [105, 142, 78]),
    ];
    let screens = FramedGlass::new(a, glass, bronze);
    let rail = StairRailingType::new(
        "core.railing_type",
        StairRailingTypeParams {
            name: "Bronze stair rail".into(),
            top_rail_height: 1.,
            top_rail_width: 0.05,
            top_rail_depth: 0.06,
            post_width: 0.038,
            post_depth: 0.038,
            max_post_spacing: 0.32,
            material: Some(bronze),
        },
    );
    let railing_type = rail.id();
    a.commands.push(Command::AddRailingType(rail));
    let fin = joinery_type(a, "Oak shade blade", [0.66, 0.09, 3.12], wood);
    let mut lower = ground;
    for i in 0..STOREYS {
        let name = format!("Garden {:02}", i + 1);
        let l = if i == 0 {
            ground
        } else {
            let storey = Level::new(
                "core.level",
                LevelParams {
                    name: name.clone(),
                    building,
                    elevation: 3.4 * i as f64,
                },
            );
            let id = storey.id();
            a.commands.push(Command::AddLevel(storey));
            id
        };
        let angle = i as f64 * PI / 24.;
        // The three lobes advance around a stationary glass enclosure and stair.
        let outline = |inset: f64| {
            (0..72)
                .map(|j| {
                    let t = TAU * j as f64 / 72.;
                    polar(9.2 + 1.5 * (3. * (t - angle)).cos() - inset, t)
                })
                .collect::<Vec<_>>()
        };
        let mut holes = vec![];
        if i > 0 {
            let dir = if i % 2 == 1 { 1. } else { -1. };
            holes.push(rectangle(-2.75, 0.8 * dir - 0.735, 2.75, 0.8 * dir + 0.735));
            let stair = Stair::new(
                "core.stair",
                StairParams {
                    name: format!("{name} ascent"),
                    lower_level: lower,
                    upper_level: l,
                    start: p(-2.75 * dir, 0.8 * dir),
                    end: p(2.75 * dir, 0.8 * dir),
                    width: 1.38,
                    riser_count: 20,
                    structural_thickness: 0.16,
                    material: Some(wood),
                },
            );
            let stair_id = stair.id();
            a.commands.push(Command::AddStair(stair));
            for side in [StairRailingSide::Left, StairRailingSide::Right] {
                a.commands.push(Command::AddRailing(StairRailing::new(
                    "core.railing",
                    StairRailingParams {
                        name: format!("{name} {side:?} rail"),
                        stair: stair_id,
                        railing_type,
                        side,
                    },
                )));
            }
            let x = -2.81 * dir;
            a.layer(
                &format!("{name} stair return"),
                l,
                rectangle(x - 0.06, 0.8 * dir - 0.8, x + 0.06, 0.8 * dir + 0.8),
                vec![],
                bronze,
                (1.09, 1.09),
            );
            a.layer(
                &format!("{name} central guard"),
                l,
                rectangle(-2.75, -0.055, 2.75, 0.055),
                vec![],
                bronze,
                (1.09, 1.09),
            );
            a.layer(
                &format!("{name} parapet"),
                l,
                outline(0.08),
                vec![outline(0.19)],
                teal,
                (1., 1.),
            );
            a.layer(
                &format!("{name} coping"),
                l,
                outline(0.04),
                vec![outline(0.23)],
                ivory,
                (1.09, 0.09),
            );
        }
        a.slab(
            &format!("{name} terrace"),
            l,
            if i == 0 { ring(11.7, 72) } else { outline(0.) },
            holes,
            ivory,
        );
        for side in [-1., 1.] {
            let y = 1.69 * side;
            a.wall(
                &format!("{name} spine {side}"),
                l,
                straight(p(-2.85, y), p(2.85, y)),
                3.12,
                ivory,
            );
        }
        for j in 0..16 {
            let t = TAU * j as f64 / 16.;
            let next = t + TAU / 16.;
            let tag = format!("{name} bay {:02}", j + 1);
            post(a, l, &tag, polar(5.55, t), bronze, [0.25, 0.25, 3.12], 0.);
            // Open one full bay for access to the continuous perimeter walk.
            if j != 12 {
                screens.screen(
                    a,
                    l,
                    format!("{tag} glass"),
                    [polar(6., t), polar(6., next)],
                    0.,
                    3.12,
                )?;
                for k in 0..3 {
                    let u = t + (k as f64 + 0.5) * (next - t) / 3.;
                    joinery(
                        a,
                        &format!("{tag} shade {}", k + 1),
                        l,
                        fin,
                        polar(6.47, u),
                        0.,
                        u + 0.55 * (3. * (u - angle)).sin(),
                    );
                }
            }
        }
        for j in 0..3 {
            let t = angle + TAU * j as f64 / 3.;
            let bed = |r: f64| {
                ring(r, 20)
                    .iter()
                    .map(|q| p(q.x + 9. * t.cos(), q.y + 9. * t.sin()))
                    .collect()
            };
            a.layer(
                &format!("{name} planter {}", j + 1),
                l,
                bed(0.94),
                vec![bed(0.76)],
                wood,
                (0.48, 0.48),
            );
            a.layer(
                &format!("{name} soil {}", j + 1),
                l,
                bed(0.76),
                vec![],
                earth,
                (0.4, 0.4),
            );
            rosette(
                a,
                l,
                &format!("{name} planter {}", j + 1),
                polar(9., t),
                t,
                leaves,
            );
        }
        if i + 1 == STOREYS {
            a.layer(
                "Crown canopy",
                l,
                outline(0.),
                vec![ring(3.65, 48)],
                ivory,
                (3.4, 0.28),
            );
            a.layer(
                "Circular rooflight",
                l,
                ring(3.65, 48),
                vec![],
                glass,
                (3.4, 0.06),
            );
            for j in -5..=5 {
                let y = 0.6 * j as f64;
                let x = (3.65_f64.powi(2) - y * y).sqrt() + 0.15;
                a.layer(
                    &format!("Rooflight bar {}", j + 6),
                    l,
                    rectangle(-x, y - 0.05, x, y + 0.05),
                    vec![],
                    bronze,
                    (3.49, 0.09),
                );
            }
        }
        lower = l;
    }
    Ok(())
}

// Exercise type propagation on the reopened copy, leaving the archive unchanged.
pub(super) fn check_fin_edit(editor: &mut Editor) -> Result<()> {
    let before = editor.scene.clone();
    let model = editor.document.model();
    let fin = model
        .casework_types
        .values()
        .find(|ty| ty.parameters.name == "Oak shade blade")
        .ok_or_else(|| os_core::Error::Invalid("Missing shade blade type".into()))?;
    let mut parameters = fin.parameters.clone();
    parameters.width -= 0.1;
    editor.command(
        "Narrow the shade blades",
        Command::UpdateCaseworkType {
            id: fin.id(),
            parameters,
        },
    )?;
    let changed = &editor.document.model().casework;
    ensure(
        before.len() == editor.scene.len()
            && before.iter().all(|(id, mesh)| {
                editor
                    .scene
                    .get(id)
                    .is_some_and(|new| (new != mesh) == changed.contains_key(id))
            }),
        "shade edit failed to update exactly the fin instances",
    )?;
    editor.undo()?;
    ensure(
        before == editor.scene,
        "undo failed to restore tower geometry",
    )
}

pub(super) fn check(editor: &Editor, title: &str) -> Result<()> {
    let m = editor.document.model();
    match title {
        "Sundial Forum" => ensure(
            m.roofs.len() == 96
                && m.roofs
                    .values()
                    .filter(|r| !r.parameters.holes.is_empty())
                    .count()
                    == 24,
            "lost a fold, rib or aperture",
        ),
        "Tideway Crossing" => ensure(
            m.roofs.len() == 168 && m.columns.len() == 278,
            "lost an arch segment, hanger assembly or baluster",
        ),
        _ => ensure(
            m.levels.len() == STOREYS
                && m.curtain_systems.len() == 15 * STOREYS
                && m.casework.len() == 45 * STOREYS
                && m.roofs.len() == 72 * STOREYS
                && m.stairs.len() == STOREYS - 1
                && m.railings.len() == 2 * m.stairs.len(),
            "incomplete tower assembly",
        ),
    }
}
