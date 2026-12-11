use super::*;

fn gallery_level(m: &Model) -> Result<Id> {
    m.levels
        .values()
        .find(|v| v.parameters.name == "Gallery")
        .map(Level::id)
        .ok_or_else(|| Error::Invalid("Missing gallery level".into()))
}

pub(crate) fn homes(a: &mut Assembly, l: Id, building: Id) -> Result<()> {
    let upper = Level::new(
        "core.level",
        LevelParams {
            name: "Gallery".into(),
            building,
            elevation: 3.06,
        },
    );
    let u = upper.id();
    a.commands.push(Command::AddLevel(upper));
    let mut b = Premises::new(
        a,
        l,
        ("Pale terracotta", 1780., [203, 154, 121]),
        ("Oiled chestnut", [163, 115, 77]),
        ("Pine green steel", [70, 98, 86]),
    );
    let roof = b.a.material("Sage standing seam", 7080., [129, 151, 132]);
    for (level, storey) in [(l, "Ground"), (u, "Gallery")] {
        b.level = level;
        b.slab(
            &format!("{storey} dwelling slab"),
            [-0.12, -0.12, 14.52, 8.52],
            0.,
            0.21,
            b.stone,
        );
        b.wall(
            &format!("{storey} party wall"),
            [7.2, 0.],
            [7.2, 8.4],
            2.85,
            b.shell,
            &[],
        );
        for (side, east) in [("west", false), ("east", true)] {
            let x = |t| if east { 14.4 - t } else { t };
            let unit = format!("{storey} {side}");
            let mark = |s| format!("{unit} {s}");
            let eave = if level == u { 2.96 } else { 2.85 };
            b.wall(
                &mark("entry wall"),
                [x(0.), 0.],
                [x(7.2), 0.],
                eave,
                b.shell,
                &[
                    (&mark("entry"), 0.86, b.staff),
                    (&mark("street light"), 3.26, b.display),
                ],
            );
            b.wall(
                &mark("garden wall"),
                [x(0.), 8.4],
                [x(7.2), 8.4],
                eave,
                b.shell,
                &[
                    (&mark("garden bay"), 0.72, b.sash),
                    (&mark("bedroom light"), 4.48, b.sash),
                ],
            );
            b.wall(
                &mark("outer wall"),
                [x(0.), 0.],
                [x(0.), 8.4],
                eave,
                b.shell,
                &[
                    (&mark("dining window"), 2.55, b.sash),
                    (&mark("sitting window"), 5.70, b.sash),
                ],
            );
            b.wall(
                &mark("bedroom side"),
                [x(3.5), 4.4],
                [x(3.5), 8.4],
                2.85,
                b.lining,
                &[(&mark("bedroom door"), 0.60, b.staff)],
            );
            b.wall(
                &mark("bedroom head"),
                [x(3.5), 4.4],
                [x(7.2), 4.4],
                2.85,
                b.lining,
                &[],
            );
            b.wall(
                &mark("bath side"),
                [x(4.8), 2.],
                [x(4.8), 4.4],
                2.85,
                b.lining,
                &[(&mark("bath door"), 0.62, b.staff)],
            );
            b.wall(
                &mark("service wall"),
                [x(4.8), 2.],
                [x(7.2), 2.],
                2.85,
                b.lining,
                &[],
            );
            b.parts(
                "Bedroom",
                "bed base",
                b.timber,
                [1.48, 2.0, 0.32],
                &[[x(5.52), 6.99, 0.]],
            );
            b.parts(
                "Bedroom",
                "mattress",
                b.ceramic,
                [1.46, 1.98, 0.17],
                &[[x(5.52), 6.99, 0.32]],
            );
        }
        b.a.rooms(
            level,
            &[
                ("W1", "West living", 1.9, 4.1),
                ("W2", "West bedroom", 5.35, 6.8),
                ("W3", "West bath", 5.8, 3.35),
                ("E1", "East living", 12.5, 4.1),
                ("E2", "East bedroom", 9.05, 6.8),
                ("E3", "East bath", 8.6, 3.35),
            ],
        )?;
    }
    for (x0, x1, name) in [(-0.24, 7.20, "West"), (7.20, 14.64, "East")] {
        let mid = (x0 + x1) * 0.5;
        let half = (x1 - x0) * 0.5;
        let (front, back) = (-0.24, 8.64);
        let a1 = p(mid, front + half);
        let a2 = p(mid, back - half);
        for (label, origin, gradient, ring) in [
            (
                "west rake",
                p(x0, 0.),
                p(0.30, 0.),
                vec![p(x0, front), a1, a2, p(x0, back)],
            ),
            (
                "east rake",
                p(x1, 0.),
                p(-0.30, 0.),
                vec![a1, p(x1, front), p(x1, back), a2],
            ),
            (
                "street hip",
                p(0., front),
                p(0., 0.30),
                vec![p(x0, front), p(x1, front), a1],
            ),
            (
                "garden hip",
                p(0., back),
                p(0., -0.30),
                vec![a2, p(x1, back), p(x0, back)],
            ),
        ] {
            RoofPlane {
                level: u,
                origin,
                elevation: 3.00,
                gradient,
            }
            .polygon(
                b.a,
                &format!("{name} roof / {label}"),
                roof,
                ring,
                vec![],
                (0., 0.16),
            );
        }
    }
    Ok(())
}

// A linear guard sits on the edge of its host deck. Both outer posts lie entirely on the deck.
fn guard(
    a: &mut Assembly,
    l: Id,
    bay: &'static str,
    from: Point2,
    to: Point2,
    bottom: f64,
    steel: Id,
) {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let len = dx.hypot(dy);
    let mut f = Fittings { a, level: l, bay };
    let bar = if dx.abs() > dy.abs() {
        [len, 0.045, 0.052]
    } else {
        [0.045, len, 0.052]
    };
    let (cx, cy) = (0.5 * (to.x + from.x), 0.5 * (to.y + from.y));
    f.members("top rail", steel, bar, &[[cx, cy, bottom + 1.03]]);
    f.members("bottom rail", steel, bar, &[[cx, cy, bottom + 0.12]]);
    let n = (len / 0.15).ceil() as usize;
    let at = (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            [from.x + t * dx, from.y + t * dy, bottom + 0.15]
        })
        .collect::<Vec<_>>();
    f.members("picket", steel, [0.022, 0.022, 0.88], &at);
    let n = (len / 1.36).ceil() as usize;
    let at = (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            [from.x + t * dx, from.y + t * dy, bottom]
        })
        .collect::<Vec<_>>();
    f.members("stanchion", steel, [0.055, 0.055, 1.03], &at);
}

pub(crate) fn homes_access(a: &mut Assembly, m: &Model, l: Id) -> Result<()> {
    let u = gallery_level(m)?;
    let steel = material(m, "Pine green steel")?;
    let stone = material(m, "Honed aggregate")?;
    plate(
        a,
        l,
        "Walk / common forecourt",
        [-0.30, -4.12, 14.70, -0.12],
        -0.015,
        0.15,
        stone,
    );
    plate(
        a,
        u,
        "Walk / access gallery",
        [-0.12, -1.92, 14.52, -0.12],
        0.,
        0.17,
        stone,
    );
    plate(
        a,
        u,
        "Walk / stair landing",
        [7.40, -3.79, 9.07, -1.92],
        0.,
        0.17,
        stone,
    );
    for x in [0.16, 3.68, 7.20, 10.72, 14.22] {
        rectangular_post(
            a,
            l,
            format!("Walk / gallery pier {x}"),
            p(x, -1.75),
            [0.14, 0.14, 2.70],
            -0.015,
            steel,
        );
    }
    plate(
        a,
        l,
        "Walk / gallery bearer",
        [-0.12, -1.83, 14.52, -1.67],
        2.89,
        0.205,
        steel,
    );
    rectangular_post(
        a,
        l,
        "Walk / landing pier".into(),
        p(8.90, -3.63),
        [0.14, 0.14, 2.905],
        -0.015,
        steel,
    );
    let rail = StairRailingType::new(
        "core.railing_type",
        StairRailingTypeParams {
            name: "Walk flight rail".into(),
            top_rail_height: 1.0,
            top_rail_width: 0.055,
            top_rail_depth: 0.055,
            post_width: 0.04,
            post_depth: 0.04,
            max_post_spacing: 0.75,
            material: Some(steel),
        },
    );
    let ty = rail.id();
    a.commands.push(Command::AddRailingType(rail));
    let flight = Stair::new(
        "core.stair",
        StairParams {
            name: "Walk / common stair".into(),
            lower_level: l,
            upper_level: u,
            start: p(2.0, -3.05),
            end: p(7.40, -3.05),
            width: 1.36,
            riser_count: 18,
            structural_thickness: 0.16,
            material: Some(stone),
        },
    );
    let stair = flight.id();
    a.commands.push(Command::AddStair(flight));
    for side in [StairRailingSide::Left, StairRailingSide::Right] {
        a.commands.push(Command::AddRailing(StairRailing::new(
            "core.railing",
            StairRailingParams {
                name: format!("Walk / flight rail {side:?}"),
                stair,
                railing_type: ty,
                side,
            },
        )));
    }
    for (start, end) in [
        (p(0., -1.85), p(7.40, -1.85)),
        (p(9.07, -1.85), p(14.40, -1.85)),
        (p(0., -1.85), p(0., -0.13)),
        (p(14.40, -1.85), p(14.40, -0.13)),
        (p(7.44, -3.75), p(9.02, -3.75)),
        (p(9.02, -3.75), p(9.02, -1.87)),
        (p(7.44, -2.34), p(7.44, -1.88)),
    ] {
        guard(a, u, "Walk guard", start, end, 0., steel);
    }
    Ok(())
}

pub(crate) fn homes_services(a: &mut Assembly, m: &Model, l: Id) -> Result<()> {
    let upper = gallery_level(m)?;
    let steel = material(m, "Pine green steel")?;
    let wood = material(m, "Oiled chestnut")?;
    let white = material(m, "White ceramic")?;
    let copper = a.material("Services copper", 8900., [176, 115, 74]);
    floor_voids(
        a,
        m,
        "Gallery dwelling slab",
        [6.88, 7.52]
            .iter()
            .map(|x| rectangle(x - 0.15, 2.36, x + 0.15, 2.66))
            .collect(),
    )?;
    for (level, top) in [(l, false), (upper, true)] {
        for east in [false, true] {
            let x = |u| if east { 14.4 - u } else { u };
            let mut f = Fittings {
                a,
                level,
                bay: "Service stack",
            };
            let base = if top { -0.21 } else { 0. };
            let height = if top { 2.71 } else { 2.85 };
            f.members(
                "soil stack",
                steel,
                [0.10, 0.10, height],
                &[[x(6.85), 2.51, base]],
            );
            f.members(
                "supply riser",
                copper,
                [0.043, 0.043, height],
                &[[x(6.99), 2.51, base]],
            );
            f.members(
                "access panel",
                wood,
                [0.46, 0.045, 1.06],
                &[[x(6.86), 2.74, 0.08]],
            );
            f.members(
                "kitchen base",
                wood,
                [2.01, 0.59, 0.82],
                &[[x(5.92), 1.57, 0.]],
            );
            f.a.layer(
                "Service stack / sink worktop",
                level,
                rectangle(x(5.92) - 1.04, 1.245, x(5.92) + 1.04, 1.915),
                vec![rectangle(x(6.32) - 0.21, 1.39, x(6.32) + 0.21, 1.74)],
                white,
                (0.90, 0.08),
            );
            f.members(
                "sink liner",
                steel,
                [0.42, 0.35, 0.035],
                &[[x(6.32), 1.565, 0.82]],
            );
            f.members("WC base", white, [0.44, 0.62, 0.42], &[[x(6.60), 3.84, 0.]]);
            f.members(
                "bath vanity",
                wood,
                [0.59, 0.46, 0.78],
                &[[x(5.52), 4.01, 0.]],
            );
            f.members(
                "wash basin",
                white,
                [0.61, 0.48, 0.11],
                &[[x(5.52), 4.01, 0.78]],
            );
        }
    }
    Ok(())
}

pub(crate) fn homes_loggias(a: &mut Assembly, m: &Model, l: Id) -> Result<()> {
    let upper = gallery_level(m)?;
    let wood = material(m, "Oiled chestnut")?;
    let steel = material(m, "Pine green steel")?;
    let stone = material(m, "Honed aggregate")?;
    let doors = m
        .opening_types
        .values()
        .find(|v| v.parameters.name == "Paired glazed entrance")
        .unwrap()
        .id();
    for o in m
        .openings
        .values()
        .filter(|o| o.parameters.name.ends_with("garden bay"))
    {
        let mut parameters = o.parameters.clone();
        parameters.definition = OpeningDefinition::Typed { type_id: doors };
        a.commands.push(Command::UpdateOpening {
            id: o.id(),
            parameters,
        });
    }
    for (side, x) in [("West", 0.), ("East", 10.80)] {
        plate(
            a,
            l,
            &format!("{side} loggia / terrace"),
            [x, 8.52, x + 3.6, 10.62],
            -0.015,
            0.16,
            stone,
        );
        plate(
            a,
            upper,
            &format!("{side} loggia / gallery deck"),
            [x, 8.52, x + 3.6, 10.62],
            0.,
            0.16,
            wood,
        );
        for dx in [0.13, 3.47] {
            rectangular_post(
                a,
                l,
                format!("{side} loggia / pier {dx}"),
                p(x + dx, 10.48),
                [0.14, 0.14, 2.705],
                -0.015,
                steel,
            );
        }
        plate(
            a,
            l,
            &format!("{side} loggia / bearing"),
            [x, 10.39, x + 3.6, 10.57],
            2.90,
            0.21,
            steel,
        );
        for (start, end) in [
            (p(x + 0.07, 10.55), p(x + 3.53, 10.55)),
            (p(x + 0.07, 8.55), p(x + 0.07, 10.55)),
            (p(x + 3.53, 8.55), p(x + 3.53, 10.55)),
        ] {
            guard(a, upper, "Loggia guard", start, end, 0., steel);
        }
    }
    Ok(())
}

pub(crate) fn homes_screens(a: &mut Assembly, m: &Model, _: Id) -> Result<()> {
    let u = gallery_level(m)?;
    let wood = material(m, "Oiled chestnut")?;
    let steel = material(m, "Pine green steel")?;
    // Both panels run on separate parallel tracks. West overlaps in its parking bay; east screens the opening.
    for (side, x, positions) in [("West", 0., [2.88, 2.88]), ("East", 10.80, [1.69, 2.52])] {
        let runners = [9.21, 9.31]
            .into_iter()
            .map(|y| rectangle(x + 0.09, y - 0.0225, x + 3.51, y + 0.0225))
            .collect();
        floor_voids(a, m, &format!("{side} loggia / gallery deck"), runners)?;
        let mut f = Fittings {
            a,
            level: u,
            bay: "Garden screen",
        };
        for (i, dx) in positions.into_iter().enumerate() {
            let y = 9.21 + i as f64 * 0.10;
            f.members(
                &format!("{side} head track {}", i + 1),
                steel,
                [3.46, 0.066, 0.10],
                &[[x + 1.8, y, 2.49]],
            );
            f.members(
                &format!("{side} sill guide {}", i + 1),
                steel,
                [3.42, 0.045, 0.16],
                &[[x + 1.8, y, -0.16]],
            );
            f.members(
                "guide shoe",
                steel,
                [0.050, 0.025, 0.09],
                &[[x + dx, y, 0.]],
            );
            for z in [0.09, 2.37] {
                f.members("leaf rail", wood, [0.96, 0.065, 0.08], &[[x + dx, y, z]]);
            }
            for j in 0..11 {
                f.members(
                    "vertical blade",
                    wood,
                    [0.047, 0.053, 2.20],
                    &[[x + dx - 0.445 + j as f64 * 0.089, y, 0.17]],
                );
            }
            f.members(
                "carrier",
                steel,
                [0.050, 0.05, 0.05],
                &[[x + dx - 0.36, y, 2.45], [x + dx + 0.36, y, 2.45]],
            );
        }
        f.members(
            "track standard",
            steel,
            [0.08, 0.21, 2.59],
            &[[x + 0.12, 9.26, 0.], [x + 3.48, 9.26, 0.]],
        );
    }
    Ok(())
}
