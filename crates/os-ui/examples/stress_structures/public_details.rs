use super::*;
use early_studies::{apply_assembly, material, rectangular_post};
use os_core::Error;
use public_spaces::oblique;

pub(super) fn supports(title: &str) -> bool {
    matches!(
        title,
        "Oculus Market" | "Atlas Reading Rooms" | "Contour Walk"
    )
}

fn market(a: &mut Assembly, model: &Model, level: Id) -> Result<()> {
    let brass = material(model, "Brushed brass")?;
    let tile = material(model, "Blue tile")?;
    let stone = material(model, "Chalk concrete")?;
    let glass = a.material("Market roof glass", 2500.0, [157, 201, 203]);
    let oak = a.material("Oiled market oak", 690.0, [177, 133, 82]);
    for roof in model
        .roofs
        .values()
        .filter(|r| r.parameters.name.starts_with("Canopy "))
    {
        let q = &roof.parameters;
        let [hole] = q.holes.as_slice() else {
            return Err(Error::Invalid(
                "Expected one opening per market fold".into(),
            ));
        };
        ensure(hole.len() == 3, "Expected a triangular opening")?;
        let middle = p(
            hole.iter().map(|v| v.x).sum::<f64>() / 3.0,
            hole.iter().map(|v| v.y).sum::<f64>() / 3.0,
        );
        let outline = |k: f64| {
            hole.iter()
                .map(|v| {
                    p(
                        middle.x + k * (v.x - middle.x),
                        middle.y + k * (v.y - middle.y),
                    )
                })
                .collect()
        };
        let dx = q.slope_end.x - q.slope_start.x;
        let dy = q.slope_end.y - q.slope_start.y;
        let factor = q.rise_per_run / dx.hypot(dy);
        let pitch = RoofPlane {
            level,
            origin: q.slope_start,
            elevation: q.top_offset,
            gradient: p(dx * factor, dy * factor),
        };
        pitch.polygon(
            a,
            &format!("Rooflight / {} brass curb", q.name),
            brass,
            outline(1.14),
            vec![hole.clone()],
            (0.075, 0.075),
        );
        pitch.polygon(
            a,
            &format!("Rooflight / {} glass", q.name),
            glass,
            outline(1.075),
            vec![],
            (0.103, 0.028),
        );
    }
    let packing = joinery_type(a, "Market counter / oak top", [0.68, 2.65, 0.07], oak);
    let ledge = joinery_type(
        a,
        "Market counter / low sales top",
        [1.53, 0.58, 0.065],
        oak,
    );
    let leg = joinery_type(
        a,
        "Market counter / tiled pedestal",
        [0.16, 0.42, 0.715],
        tile,
    );
    for (bay, (cx, cy)) in [(-4.0, -4.0_f64), (4.0, -4.0), (-4.0, 4.0), (4.0, 4.0)]
        .into_iter()
        .enumerate()
    {
        let n = bay + 1;
        let sign = cy.signum();
        for side in [-1.0, 1.0] {
            joinery(
                a,
                &format!("Stall {n} / worktop {side:+}"),
                level,
                packing,
                p(cx + side * 1.65, cy + sign * 0.35),
                0.96,
                0.0,
            );
        }
        let front = cy - sign * 1.265;
        joinery(
            a,
            &format!("Stall {n} / low sales ledge"),
            level,
            ledge,
            p(cx - 1.185, front),
            0.715,
            0.0,
        );
        for dx in [-1.76, -0.61] {
            joinery(
                a,
                &format!("Stall {n} / sales pedestal {dx}"),
                level,
                leg,
                p(cx + dx, front),
                0.0,
                0.0,
            );
        }
        for (i, along) in [-0.25, 0.76].into_iter().enumerate() {
            let x = cx - 1.65;
            let y = cy + sign * along;
            a.layer(
                &format!("Stall {n} / produce tray {} base", i + 1),
                level,
                rectangle(x - 0.295, y - 0.46, x + 0.295, y + 0.46),
                vec![],
                stone,
                (1.065, 0.035),
            );
            a.layer(
                &format!("Stall {n} / produce tray {} rim", i + 1),
                level,
                rectangle(x - 0.295, y - 0.46, x + 0.295, y + 0.46),
                vec![rectangle(x - 0.265, y - 0.43, x + 0.265, y + 0.43)],
                brass,
                (1.14, 0.075),
            );
        }
    }
    Ok(())
}

fn library(a: &mut Assembly, model: &Model, level: Id) -> Result<()> {
    let ash = material(model, "Oiled ash")?;
    let copper = material(model, "Oxidised copper")?;
    let brick = material(model, "Ivory glazed brick")?;
    let bronze = a.material("Patinated bronze", 8750.0, [115, 99, 72]);
    let glazing = FramedGlass::new(a, material(model, "Reading room glass")?, bronze);
    let desk = joinery_type(a, "Window desk / ash worktop", [3.72, 0.74, 0.065], ash);
    let trestle = joinery_type(a, "Window desk / ash end", [0.12, 0.63, 0.695], ash);
    for roof in model
        .roofs
        .values()
        .filter(|r| r.parameters.name.starts_with("Roof over "))
    {
        let q = &roof.parameters;
        for well in &q.holes {
            ensure(well.len() == 4, "Expected a rectangular library lightwell")?;
            let ceiling = model
                .ceilings
                .values()
                .find(|c| c.parameters.holes.contains(well))
                .ok_or_else(|| {
                    Error::Invalid("Roof opening has no matching ceiling well".into())
                })?;
            let c = &ceiling.parameters;
            let name = c.name.strip_suffix(" ceiling").unwrap_or(&c.name);
            let x = (well[0].x + well[2].x) / 2.0;
            let y = (well[0].y + well[2].y) / 2.0;
            let outer = || rectangle(x - 1.12, y - 0.77, x + 1.12, y + 0.77);
            let soffit = q.top_offset - q.thickness;
            a.layer(
                &format!("{name} lantern / shaft"),
                level,
                outer(),
                vec![well.clone()],
                brick,
                (soffit, soffit - c.elevation_offset - c.thickness),
            );
            a.layer(
                &format!("{name} lantern / copper curb"),
                level,
                outer(),
                vec![well.clone()],
                copper,
                (q.top_offset + 0.16, 0.16),
            );
            let sill = q.top_offset + 0.16;
            let head = sill + 0.72;
            for side in [-1.0, 1.0] {
                let end = x + 1.06 * side;
                a.layer(
                    &format!("{name} lantern / side cheek {side:+}"),
                    level,
                    rectangle(end - 0.06, y - 0.77, end + 0.06, y + 0.77),
                    vec![],
                    brick,
                    (head, 0.72),
                );
            }
            a.layer(
                &format!("{name} lantern / south lining"),
                level,
                rectangle(x - 1.0, y - 0.77, x + 1.0, y - 0.65),
                vec![],
                brick,
                (head, 0.72),
            );
            glazing.screen(
                a,
                level,
                format!("{name} lantern / north glass"),
                [p(x - 1.0, y + 0.71), p(x + 1.0, y + 0.71)],
                sill,
                0.72,
            )?;
            a.layer(
                &format!("{name} lantern / copper cap"),
                level,
                rectangle(x - 1.23, y - 0.88, x + 1.23, y + 1.05),
                vec![],
                copper,
                (head + 0.105, 0.105),
            );
            if y > 0.0 {
                joinery(
                    a,
                    &format!("{name} / window desk"),
                    level,
                    desk,
                    p(x, 4.49),
                    0.695,
                    0.0,
                );
                for dx in [-1.57, 1.57] {
                    joinery(
                        a,
                        &format!("{name} / desk end {dx}"),
                        level,
                        trestle,
                        p(x + dx, 4.49),
                        0.0,
                        0.0,
                    );
                }
            }
        }
    }
    Ok(())
}

fn contour_rectangle(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Point2> {
    rectangle(x0, y0, x1, y1).into_iter().map(oblique).collect()
}

struct EdgePanel {
    start: Point2,
    end: Point2,
    low: f64,
    high: f64,
}

impl EdgePanel {
    fn place(&self, a: &mut Assembly, level: Id, name: &str, glass: Id, enamel: Id) {
        let dx = self.end.x - self.start.x;
        let dy = self.end.y - self.start.y;
        let length = dx.hypot(dy);
        let point = |station: f64, across: f64| {
            p(
                self.start.x + (dx * station - dy * across) / length,
                self.start.y + (dy * station + dx * across) / length,
            )
        };
        let outline = |width: f64| {
            vec![
                point(0.006, -width / 2.0),
                point(length - 0.006, -width / 2.0),
                point(length - 0.006, width / 2.0),
                point(0.006, width / 2.0),
            ]
        };
        let sill = self.high + 0.085;
        let head = self.high + 1.055;
        a.layer(
            &format!("{name} / channel"),
            level,
            outline(0.10),
            vec![],
            enamel,
            (sill, sill - self.low + 0.09),
        );
        a.layer(
            &format!("{name} / glass"),
            level,
            outline(0.032),
            vec![],
            glass,
            (head, head - sill),
        );
        a.layer(
            &format!("{name} / cap"),
            level,
            outline(0.065),
            vec![],
            enamel,
            (head + 0.035, 0.035),
        );
    }
}

fn walk_edges(a: &mut Assembly, model: &Model, glass: Id, enamel: Id) {
    for ramp in model.ramps.values() {
        let q = &ramp.parameters;
        let dx = q.end.x - q.start.x;
        let dy = q.end.y - q.start.y;
        let length = dx.hypot(dy);
        let rise = model.levels[&q.upper_level].parameters.elevation
            - model.levels[&q.lower_level].parameters.elevation;
        let count = length.round() as usize;
        for side in [-1.0, 1.0] {
            let offset = side * q.width / 2.0;
            let point = |t: f64| {
                p(
                    q.start.x + t * dx - offset * dy / length,
                    q.start.y + t * dy + offset * dx / length,
                )
            };
            for i in 0..count {
                let t0 = i as f64 / count as f64;
                let t1 = (i + 1) as f64 / count as f64;
                EdgePanel {
                    start: point(t0),
                    end: point(t1),
                    low: rise * t0,
                    high: rise * t1,
                }
                .place(
                    a,
                    q.lower_level,
                    &format!("{} edge {side:+} bay {}", q.name, i + 1),
                    glass,
                    enamel,
                );
            }
        }
    }
    // Continue across the exposed inner edge of each landing, leaving each ramp mouth open.
    for i in 0_i32..=4 {
        let deck_name = format!("Turn deck {i}");
        let Some(landing) = model
            .floors
            .values()
            .find(|f| f.parameters.name == deck_name)
        else {
            continue;
        };
        let x = if i % 2 == 0 { -7.0 } else { 7.0 };
        let first = -5.4 + 3.6 * f64::from((i - 1).max(0));
        let last = -5.4 + 3.6 * f64::from(i.min(3));
        for (n, (y0, y1)) in [
            (first - 1.58, first - 1.20),
            (first + 1.20, last - 1.20),
            (last + 1.20, last + 1.58),
        ]
        .into_iter()
        .enumerate()
        {
            if y1 > y0 {
                EdgePanel {
                    start: oblique(p(x, y0)),
                    end: oblique(p(x, y1)),
                    low: 0.0,
                    high: 0.0,
                }
                .place(
                    a,
                    landing.parameters.level,
                    &format!("Turn {i} edge {}", n + 1),
                    glass,
                    enamel,
                );
            }
        }
    }
}

fn walk(a: &mut Assembly, model: &Model, ground: Id) -> Result<()> {
    let deck = material(model, "Limestone aggregate")?;
    let red = material(model, "Oxide red concrete")?;
    let enamel = material(model, "Petrol blue enamel")?;
    let glass = material(model, "Lookout glass")?;
    walk_edges(a, model, glass, enamel);
    let level = model
        .levels
        .values()
        .find(|v| v.parameters.name == "Terrace 2")
        .ok_or_else(|| Error::Invalid("Missing middle terrace".into()))?
        .id();
    let line = |x0, y0, x1, y1| straight(oblique(p(x0, y0)), oblique(p(x1, y1)));
    // Retain the original wall IDs at both new thresholds.
    for (name, path) in [
        ("Deck 0 return -7.1", line(-9.70, -7.10, -10.40, -7.10)),
        ("Outer screen 2", line(-10.40, -3.50, -10.40, -1.12)),
    ] {
        let w = model
            .walls
            .values()
            .find(|v| v.parameters.name == name)
            .ok_or_else(|| Error::Invalid(format!("Missing wall {name}")))?;
        let mut parameters = w.parameters.clone();
        parameters.path = path;
        a.commands.push(Command::UpdateWall {
            id: w.id(),
            parameters,
        });
    }
    a.slab(
        "Walk entry / approach",
        ground,
        contour_rectangle(-9.70, -9.55, -7.0, -7.10),
        vec![],
        deck,
    );
    a.wall(
        "Rest bay / retained screen return",
        level,
        line(-10.40, 1.12, -10.40, 3.50),
        1.35,
        red,
    );
    a.slab(
        "Rest bay / terrace",
        level,
        contour_rectangle(-13.28, -2.46, -10.40, 2.46),
        vec![],
        deck,
    );
    for y in [-2.34, 2.34] {
        a.wall(
            &format!("Rest bay / side parapet {y}"),
            level,
            line(-13.16, y, -10.40, y),
            1.05,
            enamel,
        );
        for x in [-12.98, -10.68] {
            rectangular_post(
                a,
                ground,
                format!("Rest bay / foundation pier {x}/{y}"),
                oblique(p(x, y * 0.91)),
                [0.30, 0.30, 2.12],
                0.0,
                deck,
            );
        }
        rectangular_post(
            a,
            level,
            format!("Rest bay / inner canopy post {y}"),
            oblique(p(-10.65, y * 0.91)),
            [0.16, 0.16, 2.46],
            0.0,
            enamel,
        );
    }
    let wall = a.wall(
        "Rest bay / lookout wall",
        level,
        line(-13.16, -2.34, -13.16, 2.34),
        2.46,
        red,
    );
    let sash = a.opening_type(
        "Rest bay / seated view",
        OpeningKind::Window,
        [1.78, 1.06, 0.82],
        WindowOperation::Fixed,
        glass,
        enamel,
    );
    for (i, offset) in [0.32, 2.58].into_iter().enumerate() {
        a.opening(
            &format!("Rest bay / view {}", i + 1),
            wall,
            offset,
            sash,
            OpeningState::Default,
        );
    }
    a.layer(
        "Rest bay / cover slab",
        level,
        contour_rectangle(-13.66, -2.75, -10.14, 2.75),
        vec![],
        deck,
        (2.64, 0.18),
    );
    for y in [-1.72, -0.54] {
        a.layer(
            &format!("Rest bay / seat pedestal {y}"),
            level,
            contour_rectangle(-11.68, y - 0.10, -11.30, y + 0.10),
            vec![],
            red,
            (0.37, 0.37),
        );
    }
    a.layer(
        "Rest bay / limestone seat",
        level,
        contour_rectangle(-11.75, -2.02, -11.23, -0.24),
        vec![],
        deck,
        (0.45, 0.08),
    );
    Ok(())
}

fn public_spaces(editor: &mut Editor) -> Result<()> {
    let model = editor.document.model();
    let ground = model
        .levels
        .values()
        .find(|v| v.parameters.name == "Ground")
        .ok_or_else(|| Error::Invalid("Missing ground".into()))?
        .id();
    let mut a = Assembly::default();
    let (name, start, end, lo, hi) = match model.project.parameters.name.as_str() {
        "Oculus Market" => (
            "Trading counter and glazed fold",
            p(-8.12, -4.09),
            p(-0.03, -4.09),
            -0.32,
            5.50,
        ),
        "Atlas Reading Rooms" => (
            "North light and window desk",
            p(0.08, 1.14),
            p(0.08, 5.43),
            -0.32,
            4.93,
        ),
        "Contour Walk" => (
            "Halfway seat and view",
            oblique(p(-13.85, -1.72)),
            oblique(p(-9.59, -1.72)),
            1.90,
            5.34,
        ),
        _ => return Err(Error::Invalid("Unknown public-space study".into())),
    };
    ensure(
        !model.views.values().any(|v| v.parameters.name == name),
        "This study already contains the refinements",
    )?;
    match model.project.parameters.name.as_str() {
        "Oculus Market" => market(&mut a, model, ground)?,
        "Atlas Reading Rooms" => library(&mut a, model, ground)?,
        _ => walk(&mut a, model, ground)?,
    }
    apply_assembly(editor, name, a)?;
    editor.create_section_view(name, ground, SectionViewSettings::new(start, end, lo, hi))?;
    Ok(())
}

// Fit out the occupied edges after the roof, facade and terrace assemblies exist.
pub(super) fn refine(editor: &mut Editor) -> Result<()> {
    let model = editor.document.model();
    let (previous, complete) = match model.project.parameters.name.as_str() {
        "Oculus Market" => ("Trading counter and glazed fold", "Stall 1 / packing shelf"),
        "Atlas Reading Rooms" => ("North light and window desk", "Soundings / map stool seat"),
        "Contour Walk" => ("Halfway seat and view", "Rest bay / oak backrest"),
        _ => return Err(Error::Invalid("Unknown public-space study".into())),
    };
    if model.views.values().any(|v| {
        v.parameters.name == public_thresholds::section_name(&model.project.parameters.name)
    }) {
        return public_envelopes::add(editor);
    }
    let furnished = model
        .casework
        .values()
        .any(|c| c.parameters.name == complete)
        || model.floors.values().any(|f| f.parameters.name == complete);
    if !model.views.values().any(|v| v.parameters.name == previous) {
        public_spaces(editor)?;
    }
    if !furnished {
        let model = editor.document.model();
        let mut a = Assembly::default();
        match model.project.parameters.name.as_str() {
            "Oculus Market" => packing_shelves(&mut a, model)?,
            "Atlas Reading Rooms" => map_furniture(&mut a, model)?,
            _ => seat_and_sills(&mut a, model)?,
        }
        apply_assembly(editor, "Furnish the occupied edges", a)?;
    }
    public_thresholds::add(editor)?;
    public_envelopes::add(editor)
}

fn packing_shelves(a: &mut Assembly, m: &Model) -> Result<()> {
    let oak = material(m, "Oiled market oak")?;
    let brass = material(m, "Brushed brass")?;
    let shelf = joinery_type(a, "Packing shelf / oiled oak", [2.40, 0.32, 0.045], oak);
    let cleat = joinery_type(
        a,
        "Packing shelf / folded brass support",
        [0.045, 0.28, 0.12],
        brass,
    );
    let slat = joinery_type(
        a,
        "Produce tray / removable slat",
        [0.515, 0.115, 0.020],
        oak,
    );
    for (index, (x, y)) in [(-4.0, -4.0_f64), (4.0, -4.0), (-4.0, 4.0), (4.0, 4.0)]
        .into_iter()
        .enumerate()
    {
        let n = index + 1;
        let wall = m
            .walls
            .values()
            .find(|w| w.parameters.name == format!("Stall {n} display"))
            .ok_or_else(|| Error::Invalid("Missing stall screen".into()))?;
        let level = wall.parameters.level;
        let side = y.signum();
        let inner = y + side * (1.65 - wall.parameters.thickness / 2.0);
        joinery(
            a,
            &format!("Stall {n} / packing shelf"),
            level,
            shelf,
            p(x, inner - side * 0.16),
            1.275,
            0.0,
        );
        for (j, dx) in [-0.93, 0.93].into_iter().enumerate() {
            joinery(
                a,
                &format!("Stall {n} / shelf cleat {}", j + 1),
                level,
                cleat,
                p(x + dx, inner - side * 0.14),
                1.155,
                0.0,
            );
        }
        for (tray, along) in [-0.25, 0.76].into_iter().enumerate() {
            for k in 0..6 {
                joinery(
                    a,
                    &format!("Stall {n} / tray {} slat {}", tray + 1, k + 1),
                    level,
                    slat,
                    p(x - 1.65, y + side * along + (f64::from(k) - 2.5) * 0.14),
                    1.065,
                    0.0,
                );
            }
        }
    }
    Ok(())
}

fn map_furniture(a: &mut Assembly, m: &Model) -> Result<()> {
    let ash = material(m, "Oiled ash")?;
    let bronze = material(m, "Patinated bronze")?;
    let front = joinery_type(a, "Map drawer / ash face", [1.59, 0.018, 0.090], ash);
    let grip = joinery_type(a, "Map drawer / bronze pull", [0.20, 0.027, 0.018], bronze);
    for instance in m.casework.values() {
        let q = &instance.parameters;
        let ty = &m.casework_types[&q.type_id].parameters;
        if ty.name != "Flat file cabinet" {
            continue;
        }
        let (s, c) = q.yaw.sin_cos();
        let position = |x: f64, y: f64| p(q.center.x + c * x - s * y, q.center.y + s * x + c * y);
        // Fronts face the central aisle on both sides of the room.
        let side = -q.center.y.signum();
        for k in 0..8 {
            let z = q.base_offset + 0.075 + 0.098 * f64::from(k);
            joinery(
                a,
                &format!("{} / drawer {}", q.name, k + 1),
                q.level,
                front,
                position(0.0, side * (ty.depth / 2.0 + 0.009)),
                z,
                q.yaw,
            );
            for (j, dx) in [-0.43, 0.43].into_iter().enumerate() {
                joinery(
                    a,
                    &format!("{} / drawer {} pull {}", q.name, k + 1, j + 1),
                    q.level,
                    grip,
                    position(dx, side * (ty.depth / 2.0 + 0.018 + 0.0135)),
                    z + 0.056,
                    q.yaw,
                );
            }
        }
    }
    let seat = joinery_type(a, "Map stool / seat", [0.46, 0.37, 0.035], ash);
    let end = joinery_type(a, "Map stool / end frame", [0.035, 0.31, 0.415], ash);
    let tie = joinery_type(a, "Map stool / cross rail", [0.325, 0.045, 0.06], ash);
    for desk in m.casework.values() {
        let q = &desk.parameters;
        let Some(room) = q.name.strip_suffix(" / window desk") else {
            continue;
        };
        let x = q.center.x + 0.64;
        let y = q.center.y - 0.73;
        joinery(
            a,
            &format!("{room} / map stool seat"),
            q.level,
            seat,
            p(x, y),
            0.415,
            0.0,
        );
        joinery(
            a,
            &format!("{room} / stool cross rail"),
            q.level,
            tie,
            p(x, y),
            0.12,
            0.0,
        );
        for (i, dx) in [-0.18, 0.18].into_iter().enumerate() {
            joinery(
                a,
                &format!("{room} / stool end {}", i + 1),
                q.level,
                end,
                p(x + dx, y),
                0.0,
                0.0,
            );
        }
    }
    Ok(())
}

fn seat_and_sills(a: &mut Assembly, m: &Model) -> Result<()> {
    let seat = m
        .floors
        .values()
        .find(|f| f.parameters.name == "Rest bay / limestone seat")
        .ok_or_else(|| Error::Invalid("Missing rest bay seat".into()))?;
    let level = seat.parameters.level;
    let stone = material(m, "Limestone aggregate")?;
    let enamel = material(m, "Petrol blue enamel")?;
    let oak = a.material("Weathered oak", 690.0, [159, 124, 85]);
    for (i, y) in [-1.13, 1.13].into_iter().enumerate() {
        a.layer(
            &format!("Rest bay / reading sill {}", i + 1),
            level,
            contour_rectangle(-13.08, y - 0.89, -12.80, y + 0.89),
            vec![],
            stone,
            (0.82, 0.06),
        );
    }
    for (i, y) in [-1.72, -0.54].into_iter().enumerate() {
        a.layer(
            &format!("Rest bay / back standard {}", i + 1),
            level,
            contour_rectangle(-11.285, y - 0.025, -11.245, y + 0.025),
            vec![],
            enamel,
            (0.82, 0.37),
        );
    }
    a.layer(
        "Rest bay / oak backrest",
        level,
        contour_rectangle(-11.33, -2.01, -11.285, -0.25),
        vec![],
        oak,
        (0.82, 0.17),
    );
    Ok(())
}
