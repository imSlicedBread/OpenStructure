use super::*;

pub(super) fn polar(radius: f64, degrees: f64) -> Point2 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    p(radius * cos, radius * sin)
}

pub(super) fn ring(radius: f64) -> Vec<Point2> {
    (0..64)
        .map(|i| polar(radius, 360.0 * f64::from(i) / 64.0))
        .collect()
}

pub(super) fn rotunda(a: &mut Assembly, level: Id) {
    let stone = a.material("Pale limestone", 2450.0, [226, 209, 175]);
    let copper = a.material("Patinated copper", 8950.0, [80, 146, 135]);
    let bronze = a.material("Bronze", 8700.0, [111, 78, 54]);
    let glass = a.material("Sea glass", 2500.0, [140, 194, 198]);
    a.slab(
        "Promenade around tidal court",
        level,
        ring(12.6),
        vec![ring(6.8)],
        stone,
    );
    let light = a.opening_type(
        "Curved ribbon light",
        OpeningKind::Window,
        [1.6, 1.5, 1.0],
        WindowOperation::Fixed,
        glass,
        bronze,
    );
    for i in 0..8 {
        let axis = f64::from(i) * 45.0;
        // Adjacent screens have opposite travel directions but identical physical apertures.
        let direction = if i % 2 == 0 { 1.0 } else { -1.0 };
        let screen = a.wall(
            &format!("Limestone screen {}", i + 1),
            level,
            WallPath::CircularArc {
                center: p(0.0, 0.0),
                radius: 11.3,
                start_angle_rad: (axis - direction * 16.0).to_radians(),
                signed_sweep_rad: (direction * 32.0).to_radians(),
            },
            3.8,
            stone,
        );
        for (j, offset) in [0.45, 2.35, 4.25].into_iter().enumerate() {
            a.opening(
                &format!("R{}-{}", i + 1, j + 1),
                screen,
                offset,
                light,
                OpeningState::Default,
            );
        }
        for edge in [-14.0, 14.0] {
            a.column(
                &format!("Inner colonnade {} {edge:+}", i + 1),
                level,
                polar(7.6, axis + edge),
                3.8,
                bronze,
            );
        }
        let angles: Vec<_> = (0..=8).map(|j| axis - 20.0 + f64::from(j) * 5.0).collect();
        let boundary = angles
            .iter()
            .map(|&t| polar(12.35, t))
            .chain(angles.iter().rev().map(|&t| polar(7.15, t)))
            .collect();
        a.commands.push(Command::AddRoof(Roof::new(
            "core.roof",
            RoofParams {
                name: format!("Copper canopy {}", i + 1),
                level,
                material: Some(copper),
                boundary,
                holes: vec![],
                thickness: 0.20,
                top_offset: 4.0,
                slope_start: polar(7.6, axis),
                slope_end: polar(11.3, axis),
                rise_per_run: 0.0,
            },
        )));
    }
}

fn grids(count: u32, spacing: f64) -> Vec<CurtainGrid> {
    (0..=count)
        .map(|i| CurtainGrid {
            id: Id::new(),
            position: f64::from(i) * spacing,
        })
        .collect()
}

pub(super) fn northlight(a: &mut Assembly, level: Id) -> Result<()> {
    let brick = a.material("Burnt umber brick", 1850.0, [183, 103, 74]);
    let zinc = a.material("Blue-grey zinc", 7100.0, [117, 148, 158]);
    let steel = a.material("Graphite steel", 7850.0, [73, 85, 89]);
    let glass = a.material("Wired clerestory glass", 2500.0, [161, 207, 210]);
    let concrete = a.material("Concrete", 2400.0, [196, 191, 178]);
    a.slab(
        "Machine hall floor",
        level,
        rectangle(-9.3, -20.3, 9.3, 20.3),
        vec![],
        concrete,
    );
    let panel = CurtainPanelType::new(
        "core.curtain_panel_type",
        CurtainPanelTypeParams {
            name: "Wired glass".into(),
            kind: CurtainPanelKind::Glazing,
            thickness: 0.025,
            material: Some(glass),
        },
    );
    let panel_type = panel.id();
    let mullion = CurtainMullionType::new(
        "core.curtain_mullion_type",
        CurtainMullionTypeParams {
            name: "Rolled glazing bar".into(),
            width: 0.07,
            depth: 0.105,
            material: Some(steel),
        },
    );
    let mullion_type = mullion.id();
    a.commands.push(Command::AddCurtainPanelType(panel));
    a.commands.push(Command::AddCurtainMullionType(mullion));
    let sash = a.opening_type(
        "Paired workshop casement",
        OpeningKind::Window,
        [3.4, 2.1, 1.0],
        WindowOperation::PairedCasement {
            start_fraction: 0.5,
            mullion_width: 0.08,
        },
        glass,
        steel,
    );
    for (side, x) in [("E", 9.0), ("W", -9.0)] {
        let wall = a.wall(
            &format!("{side} bay wall"),
            level,
            straight(p(x, -20.0), p(x, 20.0)),
            4.3,
            brick,
        );
        for i in 0..8 {
            a.opening(
                &format!("{side}-{:02}", i + 1),
                wall,
                0.8 + f64::from(i) * 5.0,
                sash,
                OpeningState::CasementPairAngles {
                    start_degrees: f64::from(i % 4) * 12.0,
                    end_degrees: 12.0,
                },
            );
        }
    }
    let door = a.opening_type(
        "Workshop entrance",
        OpeningKind::Door,
        [1.65, 2.45, 0.0],
        WindowOperation::Fixed,
        steel,
        zinc,
    );
    for (name, y) in [("South", -20.0), ("North", 20.0)] {
        let end = a.wall(
            &format!("{name} end wall"),
            level,
            straight(p(-9.0, y), p(9.0, y)),
            4.3,
            brick,
        );
        a.opening(
            &format!("{name}-01"),
            end,
            8.175,
            door,
            OpeningState::DoorAngle(30.0),
        );
    }
    for i in 0..8 {
        let lo = -20.0 + f64::from(i) * 5.0;
        let hi = lo + 5.0;
        a.commands.push(Command::AddRoof(Roof::new(
            "core.roof",
            RoofParams {
                name: format!("Northlight tooth {}", i + 1),
                level,
                material: Some(zinc),
                boundary: rectangle(-9.25, lo, 9.25, hi),
                holes: vec![],
                thickness: 0.20,
                top_offset: 4.5,
                slope_start: p(0.0, lo),
                slope_end: p(0.0, hi),
                rise_per_run: 0.43,
            },
        )));
        let mut curtain = CurtainSystemParams {
            name: format!("North-facing clerestory {}", i + 1),
            level,
            start: p(-9.0, hi),
            end: p(9.0, hi),
            base_offset: 4.5,
            height: 1.95,
            normal_flip: false,
            panel_type,
            mullion_type,
            vertical: grids(12, 1.5),
            horizontal: grids(2, 0.975),
            panels: vec![],
            mullions: vec![],
        };
        curtain.reconcile()?;
        a.commands
            .push(Command::AddCurtainSystem(CurtainSystem::new(
                "core.curtain_system",
                curtain,
            )));
        for x in [-8.5, 0.0, 8.5] {
            a.column(
                &format!("Frame {} at {x:+}", i + 1),
                level,
                p(x, hi - 0.22),
                4.3 + (5.0 - 0.22) * 0.43,
                steel,
            );
        }
    }
    Ok(())
}

pub(super) fn court(a: &mut Assembly, ground: Id, building: Id) {
    let concrete = a.material("Sandstone concrete", 2400.0, [216, 199, 171]);
    let terra = a.material("Terracotta rainscreen", 1900.0, [190, 113, 82]);
    let glass = a.material("Gallery glass", 2500.0, [156, 193, 195]);
    let steel = a.material("Dark bronze steel", 7850.0, [91, 77, 69]);
    let rail = StairRailingType::new(
        "core.railing_type",
        StairRailingTypeParams {
            name: "Court balustrade".into(),
            top_rail_height: 1.05,
            top_rail_width: 0.065,
            top_rail_depth: 0.07,
            post_width: 0.045,
            post_depth: 0.045,
            max_post_spacing: 0.85,
            material: Some(steel),
        },
    );
    let railing_type = rail.id();
    a.commands.push(Command::AddRailingType(rail));
    let sash = a.opening_type(
        "Gallery sliding light",
        OpeningKind::Window,
        [2.2, 1.85, 0.75],
        WindowOperation::Sliding,
        glass,
        steel,
    );
    let door = a.opening_type(
        "Court entry",
        OpeningKind::Door,
        [1.8, 2.3, 0.0],
        WindowOperation::Fixed,
        steel,
        terra,
    );
    let mut lower = ground;
    for storey in 0..5 {
        let number = storey + 1;
        let level = if storey == 0 {
            ground
        } else {
            let entity = Level::new(
                "core.level",
                LevelParams {
                    name: format!("Gallery {number}"),
                    building,
                    elevation: 3.2 * f64::from(storey),
                },
            );
            let id = entity.id();
            a.commands.push(Command::AddLevel(entity));
            id
        };
        let x = 11.2 - f64::from(storey) * 0.55;
        let y = 8.4 - f64::from(storey) * 0.35;
        let well = rectangle(-4.0, -3.0, 4.0, 3.0);
        let holes = if storey == 0 {
            vec![]
        } else {
            vec![well.clone()]
        };
        a.slab(
            &format!("Gallery deck {number}"),
            level,
            rectangle(-x, -y, x, y),
            holes,
            concrete,
        );
        for sx in [-6.25, 6.25] {
            for sy in [-4.75, 0.0, 4.75] {
                a.column(
                    &format!("Gallery {number} pier {sx:+}/{sy:+}"),
                    level,
                    p(sx, sy),
                    2.92,
                    concrete,
                );
            }
        }
        for (side, sy) in [("S", -y + 0.23), ("N", y - 0.23)] {
            let wall = a.wall(
                &format!("Gallery {number} {side}"),
                level,
                straight(p(-x + 0.23, sy), p(x - 0.23, sy)),
                2.92,
                terra,
            );
            let width = 2.0 * (x - 0.23);
            for bay in 0..5 {
                let center = width * (f64::from(bay) + 0.5) / 5.0;
                let mark = format!("{side}{number}-{}", bay + 1);
                if bay == 2 && side == "S" && storey == 0 {
                    a.opening(
                        &mark,
                        wall,
                        center - 0.9,
                        door,
                        OpeningState::DoorAngle(65.0),
                    );
                } else {
                    a.opening(
                        &mark,
                        wall,
                        center - 1.1,
                        sash,
                        OpeningState::SlidingFraction(f64::from((bay + storey) % 4) / 4.0),
                    );
                }
            }
        }
        for (side, sx) in [("E", x - 0.23), ("W", -x + 0.23)] {
            // Recessed ends leave both approaches to the central stairs visible.
            for (end, sy) in [("S", -1.0), ("N", 1.0)] {
                a.wall(
                    &format!("{side}{number} {end} return"),
                    level,
                    straight(p(sx, sy * 3.5), p(sx, sy * (y - 0.23))),
                    2.92,
                    terra,
                );
            }
        }
        if storey > 0 {
            let direction = if storey % 2 == 1 { 1.0 } else { -1.0 };
            let lane = direction * 1.15;
            let stair = Stair::new(
                "core.stair",
                StairParams {
                    name: format!("Flight to gallery {number}"),
                    lower_level: lower,
                    upper_level: level,
                    start: p(-4.0 * direction, lane),
                    end: p(4.0 * direction, lane),
                    width: 1.55,
                    riser_count: 20,
                    structural_thickness: 0.18,
                    material: Some(concrete),
                },
            );
            let host = stair.id();
            a.commands.push(Command::AddStair(stair));
            for side in [StairRailingSide::Left, StairRailingSide::Right] {
                a.commands.push(Command::AddRailing(StairRailing::new(
                    "core.railing",
                    StairRailingParams {
                        name: format!("{number} {side:?} rail"),
                        stair: host,
                        railing_type,
                        side,
                    },
                )));
            }
            for sy in [-3.08, 3.08] {
                a.wall(
                    &format!("Gallery {number} court parapet {sy:+}"),
                    level,
                    straight(p(-4.0, sy), p(4.0, sy)),
                    1.05,
                    concrete,
                );
            }
        }
        if storey == 4 {
            a.commands.push(Command::AddRoof(Roof::new(
                "core.roof",
                RoofParams {
                    name: "Open court crown".into(),
                    level,
                    material: Some(steel),
                    boundary: rectangle(-x, -y, x, y),
                    holes: vec![well],
                    thickness: 0.28,
                    top_offset: 3.2,
                    slope_start: p(0.0, -y),
                    slope_end: p(0.0, y),
                    rise_per_run: 0.0,
                },
            )));
        }
        lower = level;
    }
}
