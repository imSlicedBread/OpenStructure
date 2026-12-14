//! Folio Library. The width of the skylight follows two of the twelve
//! 800 mm roof bays. The two galleries share a continuous slab.
use super::*;

struct Palette {
    oak: Id,
    brass: Id,
    plaster: Id,
    zinc: Id,
    glass: Id,
    birch: Id,
    brick: Id,
    lamp: Id,
    books: [Id; 5],
}

pub(crate) fn library(a: &mut Assembly, l: Id, building: Id) -> Result<()> {
    let ink = Palette {
        oak: a.material("Fumed oak", 690., [166, 115, 72]),
        brass: a.material("Oxidised brass", 8450., [74, 72, 54]),
        plaster: a.material("Limewash", 1630., [234, 225, 204]),
        zinc: a.material("Dull green zinc", 7120., [86, 144, 129]),
        glass: a.material("Gallery glass", 2500., [159, 199, 201]),
        birch: a.material("Pale birch", 650., [194, 161, 109]),
        brick: a.material("Hand pressed brick", 1830., [178, 96, 70]),
        lamp: a.material("Opal reading light", 2350., [255, 218, 146]),
        books: [
            a.material("Bindings / ocean", 650., [44, 78, 90]),
            a.material("Bindings / oxide", 650., [154, 71, 44]),
            a.material("Bindings / linen", 650., [213, 191, 154]),
            a.material("Bindings / moss", 650., [89, 111, 81]),
            a.material("Bindings / ochre", 650., [206, 144, 68]),
        ],
    };
    let m = &ink;
    let upper = Level::new(
        "core.level",
        LevelParams {
            name: "Gallery".into(),
            building,
            elevation: 3.25,
        },
    );
    let u = upper.id();
    a.commands.push(Command::AddLevel(upper));
    a.slab(
        "Reading floor",
        l,
        rectangle(-8.52, -0.12, 8.52, 21.72),
        vec![],
        m.birch,
    );
    a.layer(
        "Entrance landing",
        l,
        rectangle(-3.2, -2.38, 3.2, -0.12),
        vec![],
        m.plaster,
        (-0.015, 0.16),
    );
    let entrance = a.opening_type(
        "Glazed entry",
        OpeningKind::Door,
        [1.2, 2.42, 0.],
        WindowOperation::Fixed,
        m.glass,
        m.brass,
    );
    let view = a.opening_type(
        "Tall reading light",
        OpeningKind::Window,
        [1.32, 2.45, 0.24],
        WindowOperation::Fixed,
        m.glass,
        m.brass,
    );
    let slot = a.opening_type(
        "Stack light",
        OpeningKind::Window,
        [0.84, 2.28, 0.39],
        WindowOperation::Fixed,
        m.glass,
        m.brass,
    );
    for (level, z, height) in [(l, "Lower", 2.97), (u, "Upper", 3.05)] {
        for (x, side) in [(-8.4, "west"), (8.4, "east")] {
            let wall = a.wall(
                &format!("{z} {side} stacks"),
                level,
                straight(p(x, 0.), p(x, 21.6)),
                height,
                m.brick,
            );
            for j in 0..5 {
                opening(
                    a,
                    &format!("{z} {side} light {}", j + 1),
                    wall,
                    2.38 + 4. * f64::from(j),
                    slot,
                );
            }
        }
        for (y, side) in [(0., "south"), (21.6, "north")] {
            let wall = a.wall(
                &format!("{z} {side} wall"),
                level,
                straight(p(-8.4, y), p(8.4, y)),
                height,
                m.brick,
            );
            for j in 0..6 {
                let door = level == l && y == 0. && (j == 2 || j == 3);
                opening(
                    a,
                    &format!("{z} {side} bay {}", j + 1),
                    wall,
                    4.4 + 1.60 * f64::from(j) - if door { 0.6 } else { 0.66 },
                    if door { entrance } else { view },
                );
            }
        }
        for x in [-4.8, 4.8] {
            for j in 0..9 {
                let y = frame_y(j);
                rectangular_post(
                    a,
                    level,
                    format!("{z} frame {x} / {}", j + 1),
                    p(x, y),
                    [0.26, 0.26, height],
                    0.,
                    m.oak,
                );
            }
        }
        stacks(a, level, m);
    }
    let opening = rectangle(-4.62, 2.93, 4.62, 18.67);
    let well = rectangle(-7.43, 8.04, -5.97, 13.56);
    a.rooms(l, &[("01", "Reading room", 0., 5.)])?;
    // Connect the two cutouts to perimeter walls so each gallery is a
    // simple room face. Leave the atrium and stair opening unoccupied.
    for (hole, right) in [(&opening, 8.4), (&well, well[2].x)] {
        let lo = hole[0];
        let hi = hole[2];
        for (start, end) in [
            (p(-8.4, lo.y), p(right, lo.y)),
            (p(-8.4, hi.y), p(right, hi.y)),
            (lo, p(lo.x, hi.y)),
            (p(hi.x, lo.y), hi),
        ] {
            a.commands
                .push(Command::AddRoomSeparationLine(RoomSeparationLine::new(
                    "core.room_separation_line",
                    RoomSeparationLineParams {
                        level: u,
                        start,
                        end,
                    },
                )));
        }
    }
    a.rooms(
        u,
        &[
            ("02", "East stacks", 6., 6.),
            ("03", "West stacks", -6., 6.),
            ("04", "South bridge", 0., 1.5),
            ("05", "North bridge", 0., 20.),
            ("06", "Window walk", -7.85, 10.8),
        ],
    )?;
    a.slab(
        "Gallery ring",
        u,
        rectangle(-8.52, -0.12, 8.52, 21.72),
        vec![opening, well],
        m.oak,
    );
    let rails = FramedGlass::new(a, m.glass, m.brass);
    for (i, [x, y, v, w]) in [
        [-4.63, 2.89, 4.63, 2.89],
        [-4.63, 18.71, 4.63, 18.71],
        [-4.63, 2.93, -4.63, 18.67],
        [4.63, 2.93, 4.63, 18.67],
        [-7.47, 8., -7.47, 13.56],
        [-5.93, 8., -5.93, 13.56],
        [-7.47, 8., -5.93, 8.],
    ]
    .into_iter()
    .enumerate()
    {
        rails.screen(
            a,
            u,
            format!("Gallery guard {}", i + 1),
            [p(x, y), p(v, w)],
            0.,
            1.07,
        )?;
    }
    let stair = Stair::new(
        "core.stair",
        StairParams {
            name: "West gallery stair".into(),
            lower_level: l,
            upper_level: u,
            start: p(-6.7, 8.04),
            end: p(-6.7, 13.56),
            width: 1.34,
            riser_count: 19,
            structural_thickness: 0.17,
            material: Some(m.oak),
        },
    );
    let host = stair.id();
    a.commands.push(Command::AddStair(stair));
    let guard = StairRailingType::new(
        "core.railing_type",
        StairRailingTypeParams {
            name: "Gallery rail".into(),
            top_rail_height: 1.02,
            top_rail_width: 0.055,
            top_rail_depth: 0.06,
            post_width: 0.035,
            post_depth: 0.035,
            max_post_spacing: 0.38,
            material: Some(m.brass),
        },
    );
    let railing_type = guard.id();
    a.commands.push(Command::AddRailingType(guard));
    for side in [StairRailingSide::Left, StairRailingSide::Right] {
        a.commands.push(Command::AddRailing(StairRailing::new(
            "core.railing",
            StairRailingParams {
                name: format!("West stair {side:?}"),
                stair: host,
                railing_type,
                side,
            },
        )));
    }
    desks(a, l, m);
    vault(a, u, m);
    Ok(())
}

// A repeated 2.70 m bay between the narrow side windows.
fn stacks(a: &mut Assembly, level: Id, m: &Palette) {
    let mut shelves = vec![];
    let mut uprights = vec![];
    let mut volumes: [Vec<[f64; 3]>; 5] = Default::default();
    for s in [-1., 1.] {
        for j in 0..4 {
            // Keep the west stair landings clear on both levels.
            if s < 0. && (1..=2).contains(&j) {
                continue;
            }
            let y = 4.8 + 4. * f64::from(j);
            for dy in [-1.32, 0., 1.32] {
                uprights.push([8.06 * s, y + dy, 0.]);
            }
            for row in 0..7 {
                let z = 0.12 + 0.34 * f64::from(row);
                for half in [-1., 1.] {
                    let center = y + 0.66 * half;
                    shelves.push([8.06 * s, center, z]);
                    if row == 6 {
                        continue;
                    }
                    for k in 0..5 {
                        let tint = ((2 * j + row + 3 * k) % 5) as usize;
                        volumes[tint].push([
                            8.07 * s,
                            center + (f64::from(k) - 2.) * 0.245,
                            z + 0.035,
                        ]);
                    }
                }
            }
        }
    }
    let mut f = Fittings {
        a,
        level,
        bay: "Open stacks",
    };
    f.members("birch shelf", m.birch, [0.38, 1.27, 0.035], &shelves);
    f.members("oak end", m.oak, [0.40, 0.05, 2.23], &uprights);
    for (i, positions) in volumes.iter().enumerate() {
        f.members(
            &format!("bindings {}", i + 1),
            m.books[i],
            [0.27, 0.237, 0.23 + 0.015 * i as f64],
            positions,
        );
    }
}

fn desks(a: &mut Assembly, level: Id, m: &Palette) {
    let mut tops = vec![];
    let mut legs = vec![];
    let mut seats = vec![];
    let mut backs = vec![];
    let mut frames = vec![];
    let mut lamps = vec![];
    let mut stems = vec![];
    for x in [-2.22, 2.22] {
        for y in [6., 10.8, 15.6] {
            tops.push([x, y, 0.72]);
            lamps.push([x, y, 1.13]);
            for side in [-1., 1.] {
                legs.push([x, y + side * 1.38, 0.]);
                stems.push([x, y + side * 1.06, 0.78]);
                for j in -1..=1 {
                    let v = y + f64::from(j) * 1.08;
                    seats.push([x + side * 0.94, v, 0.415]);
                    backs.push([x + side * 1.145, v, 0.47]);
                    for offset in [-0.17, 0.17] {
                        frames.push([x + side * 0.94, v + offset, 0.]);
                    }
                }
            }
        }
    }
    let mut f = Fittings {
        a,
        level,
        bay: "Reader",
    };
    f.members("shared table", m.birch, [1.33, 3.72, 0.06], &tops);
    f.members("trestle", m.oak, [1.07, 0.095, 0.72], &legs);
    f.members("task light", m.lamp, [0.085, 2.40, 0.073], &lamps);
    f.members("light stem", m.brass, [0.028, 0.028, 0.35], &stems);
    f.members("seat", m.oak, [0.47, 0.46, 0.055], &seats);
    f.members("chair back", m.oak, [0.06, 0.46, 0.37], &backs);
    f.members("chair support", m.brass, [0.4, 0.037, 0.415], &frames);
    f.members(
        "returns desk",
        m.oak,
        [2.48, 0.80, 0.94],
        &[[3.35, 1.95, 0.]],
    );
    f.members(
        "counter",
        m.birch,
        [2.62, 0.90, 0.06],
        &[[3.35, 1.95, 0.94]],
    );
}

// Use the same piecewise planar profile for the roof, end infill and ribs.
// Heights here are measured from the gallery floor.
fn spring(x: f64) -> f64 {
    3.05 + 2.35 * (1. - (x / 4.8).powi(2))
}

fn vault(a: &mut Assembly, u: Id, m: &Palette) {
    const BAY: f64 = 0.8;
    for (side, left, right) in [("west", -8.72, -4.8), ("east", 4.8, 8.72)] {
        let outline = rectangle(left, -0.35, right, 21.95);
        a.layer(
            &format!("Gallery lining / {side}"),
            u,
            outline.clone(),
            vec![],
            m.plaster,
            (3.23, 0.18),
        );
        a.layer(
            &format!("Gallery cap / {side}"),
            u,
            outline,
            vec![],
            m.zinc,
            (3.27, 0.04),
        );
    }
    for i in 0..12 {
        let x = (f64::from(i) - 6.) * BAY;
        let slope = (spring(x + BAY) - spring(x)) / BAY;
        let plane = RoofPlane {
            level: u,
            origin: p(x, 0.),
            elevation: spring(x),
            gradient: p(slope, 0.),
        };
        let bounds = [x, -0.35, x + BAY, 21.95];
        let n = i + 1;
        let glazed = i == 5 || i == 6;
        if glazed {
            plane.panel(
                a,
                &format!("Ridge glazing {n}"),
                m.glass,
                bounds,
                vec![],
                (0.17, 0.04),
            );
            for (start, end) in [(x, x + 0.028), (x + BAY - 0.028, x + BAY)] {
                plane.panel(
                    a,
                    &format!("Ridge cap {n} / {start:.2}"),
                    m.brass,
                    [start, -0.35, end, 21.95],
                    vec![],
                    (0.23, 0.06),
                );
            }
        } else {
            plane.panel(
                a,
                &format!("Birch undersheet {n}"),
                m.birch,
                bounds,
                vec![],
                (0.18, 0.18),
            );
            plane.panel(
                a,
                &format!("Zinc cover {n}"),
                m.zinc,
                bounds,
                vec![],
                (0.22, 0.04),
            );
        }
        for j in 0..9 {
            let y = frame_y(j);
            plane.panel(
                a,
                &format!("Oak rib {} / {n}", j + 1),
                m.oak,
                [x, y - 0.09, x + BAY, y + 0.09],
                vec![],
                (0., 0.31),
            );
            if glazed {
                plane.panel(
                    a,
                    &format!("Ridge bar {} / {n}", j + 1),
                    m.brass,
                    [x, y - 0.038, x + BAY, y + 0.038],
                    vec![],
                    (0.13, 0.13),
                );
            }
        }
        for (side, y) in [("south", 0.), ("north", 21.6)] {
            for j in 0..5 {
                let dx = BAY / 5.;
                let center = (f64::from(j) + 0.5) * dx;
                let top = spring(x) + slope * center + 0.5 * dx * slope.abs();
                rectangular_post(
                    a,
                    u,
                    format!("{side} tympanum / {}", 5 * i + j + 1),
                    p(x + center, y),
                    [dx, 0.18, top - 3.05],
                    3.05,
                    if j == 2 { m.oak } else { m.birch },
                );
            }
        }
    }
}

fn frame_y(index: i32) -> f64 {
    2.8 + 2. * f64::from(index)
}

pub(crate) fn check_library(model: &Model) -> Result<()> {
    ensure(
        model
            .floors
            .values()
            .any(|slab| slab.parameters.holes.len() == 2)
            && model.stairs.len() == 1
            && model
                .roofs
                .values()
                .filter(|r| r.parameters.name.starts_with("Oak rib "))
                .count()
                == 9 * 12
            && model
                .casework
                .values()
                .filter(|c| c.parameters.name.starts_with("Reader / seat "))
                .count()
                == 36,
        "Incomplete library gallery, vault or seating",
    )
}
