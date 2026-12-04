use super::*;
use buildings::{polar, ring};
use os_core::Error;

pub(super) fn material(model: &Model, name: &str) -> Result<Id> {
    model
        .materials
        .values()
        .find(|m| m.parameters.name == name)
        .map(Material::id)
        .ok_or_else(|| Error::Invalid(format!("Missing material {name}")))
}

pub(super) fn rectangular_post(
    a: &mut Assembly,
    level: Id,
    name: String,
    center: Point2,
    size: [f64; 3],
    base: f64,
    material: Id,
) {
    let [width, depth, height] = size;
    a.commands.push(Command::AddColumn(Column::new(
        "core.column",
        ColumnParams {
            name,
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

fn arc_band(inner: f64, outer: f64, axis: f64, half_angle: f64) -> Vec<Point2> {
    let angles = (0..=8).map(|i| axis - half_angle + f64::from(i) * half_angle / 4.0);
    angles
        .clone()
        .map(|a| polar(outer, a))
        .chain(angles.rev().map(|a| polar(inner, a)))
        .collect()
}

// Local coordinates follow the gap between the east and northeast screens.
pub(super) fn pier_point(radius: f64, across: f64) -> Point2 {
    let (s, c) = 22.5_f64.to_radians().sin_cos();
    p(radius * c - across * s, radius * s + across * c)
}

fn rotunda(a: &mut Assembly, model: &Model, level: Id) -> Result<()> {
    let stone = material(model, "Pale limestone")?;
    let bronze = material(model, "Bronze")?;
    let oak = a.material("Oiled oak", 710.0, [163, 116, 73]);
    let water = a.material("Tide pool water", 1000.0, [82, 148, 151]);
    let guard = FramedGlass::new(a, material(model, "Sea glass")?, bronze);
    for (index, (outer, inner)) in [(6.8, 6.2), (6.2, 5.6), (5.6, 5.0)].into_iter().enumerate() {
        let elevation = -0.16 * (index + 1) as f64;
        a.layer(
            &format!("Tide court / limestone ledge {}", index + 1),
            level,
            ring(outer),
            vec![ring(inner)],
            stone,
            (elevation, 0.19),
        );
    }
    a.layer(
        "Tide court / water datum",
        level,
        ring(5.0),
        vec![],
        water,
        (-0.60, 0.12),
    );

    // The five outer vertices coincide with the original 64-sided promenade opening.
    let half = 6.8 * 11.25_f64.to_radians().sin();
    let root = 6.8 * 11.25_f64.to_radians().cos();
    let mut jetty = vec![pier_point(2.60, -half)];
    jetty.extend((2..=6).map(|i| polar(6.8, f64::from(i) * 360.0 / 64.0)));
    jetty.push(pier_point(2.60, half));
    a.layer(
        "Tide pier / oak deck",
        level,
        jetty,
        vec![],
        oak,
        (0.0, 0.14),
    );
    a.layer(
        "Tide pier / landing bearing",
        level,
        vec![
            pier_point(6.58, -1.15),
            pier_point(6.66, -1.15),
            pier_point(6.66, 1.15),
            pier_point(6.58, 1.15),
        ],
        vec![],
        bronze,
        (-0.14, 0.02),
    );
    for side in [-1.0, 1.0] {
        let end = pier_point(2.67, side * (half - 0.07));
        guard.screen(
            a,
            level,
            format!("Tide pier / side guard {side:+}"),
            [end, pier_point(root - 0.06, side * (half - 0.07))],
            0.0,
            1.04,
        )?;
        for radius in [2.84, 4.70] {
            rectangular_post(
                a,
                level,
                format!("Tide pier / pile {side:+}/{radius}"),
                pier_point(radius, side * 0.88),
                [0.18, 0.18, 0.72],
                -0.86,
                bronze,
            );
        }
    }
    guard.screen(
        a,
        level,
        "Tide pier / end guard".into(),
        [
            pier_point(2.67, -half + 0.07),
            pier_point(2.67, half - 0.07),
        ],
        0.0,
        1.04,
    )?;
    for axis in [0.0, 90.0, 180.0, 270.0] {
        for foot in [-8.0, 8.0] {
            a.layer(
                &format!("Promenade seat / limestone foot {axis}/{foot}"),
                level,
                arc_band(8.34, 8.68, axis + foot, 0.90),
                vec![],
                stone,
                (0.365, 0.365),
            );
        }
        for (board, r) in [8.20, 8.39, 8.58].into_iter().enumerate() {
            a.layer(
                &format!("Promenade seat / oak board {axis}/{}", board + 1),
                level,
                arc_band(r, r + 0.18, axis, 12.0),
                vec![],
                oak,
                (0.445, 0.08),
            );
        }
    }
    Ok(())
}

fn northlight(a: &mut Assembly, model: &Model, level: Id) -> Result<()> {
    let zinc = material(model, "Blue-grey zinc")?;
    let steel = material(model, "Graphite steel")?;
    let concrete = material(model, "Concrete")?;
    let timber = a.material("Oiled larch", 590.0, [194, 148, 94]);
    // Each stave stops at the low end of the raking soffit. The zinc apron
    // laps the staggered heads by one stave's rise along the entire cheek.
    let stave = 5.0 / 16.0;
    for bay in 0..8 {
        let lo = -20.0 + 5.0 * f64::from(bay);
        let plane = RoofPlane {
            level,
            origin: p(0.0, lo),
            elevation: 4.30,
            gradient: p(0.0, 0.43),
        };
        for side in [-1.0_f64, 1.0] {
            let edge = side * 9.0;
            let a_x = edge + side * 0.045;
            let b_x = edge + side * 0.25;
            plane.panel(
                a,
                &format!("Tooth {} / zinc cheek flashing {side:+}", bay + 1),
                zinc,
                [a_x.min(b_x), lo, a_x.max(b_x), lo + 5.0],
                vec![],
                (0.0, stave * 0.43 + 0.012),
            );
            for n in 1..16 {
                let run = stave * f64::from(n);
                rectangular_post(
                    a,
                    level,
                    format!("Tooth {} / larch stave {side:+}/{n}", bay + 1),
                    p(edge, lo + run + stave / 2.0),
                    [0.09, stave, run * 0.43],
                    4.30,
                    timber,
                );
            }
        }
    }
    a.layer(
        "North clerestory / sill beam",
        level,
        rectangle(-9.0, 19.94, 9.0, 20.06),
        vec![],
        steel,
        (4.5, 0.2),
    );
    a.slab(
        "Works yard / brushed concrete apron",
        level,
        rectangle(-7.95, -25.45, 3.80, -20.30),
        vec![],
        concrete,
    );
    let canopy = RoofPlane {
        level,
        origin: p(0.0, -24.75),
        elevation: 3.20,
        gradient: p(0.0, 0.055),
    };
    canopy.panel(
        a,
        "Works porch / single zinc pitch",
        zinc,
        [-7.45, -24.75, 3.30, -20.12],
        vec![],
        (0.0, 0.13),
    );
    for (name, y) in [("eaves", -24.45), ("wall ledger", -20.22)] {
        canopy.panel(
            a,
            &format!("Works porch / {name} beam"),
            steel,
            [-7.35, y - 0.10, 3.20, y + 0.10],
            vec![],
            (-0.13, 0.22),
        );
    }
    for x in [-7.05, -2.20, 2.9] {
        for y in [-24.45, -20.22] {
            rectangular_post(
                a,
                level,
                format!("Works porch / post {x}/{y}"),
                p(x, y),
                [0.18, 0.18, canopy.height(x, y) - 0.35],
                0.0,
                timber,
            );
        }
    }
    let top = joinery_type(a, "Larch assembly bench top", [3.20, 1.15, 0.09], timber);
    let base = joinery_type(a, "Assembly bench trestle", [0.19, 0.89, 0.77], steel);
    for (name, y) in [("porch", -22.55), ("hall", -16.30)] {
        joinery(
            a,
            &format!("Assembly bench / {name} top"),
            level,
            top,
            p(-4.75, y),
            0.77,
            0.0,
        );
        for x in [-5.95, -3.55] {
            joinery(
                a,
                &format!("Assembly bench / {name} trestle {x}"),
                level,
                base,
                p(x, y),
                0.0,
                0.0,
            );
        }
    }
    let hatch = a.opening_type(
        "Yard transfer window",
        OpeningKind::Window,
        [3.20, 1.75, 0.87],
        WindowOperation::Sliding,
        material(model, "Wired clerestory glass")?,
        steel,
    );
    let wall = model
        .walls
        .values()
        .find(|w| w.parameters.name == "South end wall")
        .ok_or_else(|| Error::Invalid("Missing south workshop wall".into()))?;
    a.opening(
        "Yard transfer hatch",
        wall.id(),
        2.65,
        hatch,
        OpeningState::SlidingFraction(0.75),
    );
    // A work shelf immediately outside the sliding hatch links the hall and porch.
    let shelf = joinery_type(a, "Larch transfer shelf", [3.32, 0.43, 0.07], timber);
    joinery(
        a,
        "Works porch / transfer shelf",
        level,
        shelf,
        p(-4.75, -20.335),
        0.80,
        0.0,
    );
    let bracket = joinery_type(
        a,
        "Transfer shelf steel bracket",
        [0.045, 0.39, 0.055],
        steel,
    );
    for x in [-6.0, -3.50] {
        joinery(
            a,
            &format!("Works porch / shelf bracket {x}"),
            level,
            bracket,
            p(x, -20.30),
            0.745,
            0.0,
        );
    }
    Ok(())
}

fn court(a: &mut Assembly, model: &Model) -> Result<()> {
    let stone = material(model, "Sandstone concrete")?;
    let steel = material(model, "Dark bronze steel")?;
    let guard = FramedGlass::new(a, material(model, "Gallery glass")?, steel);
    let timber = a.material("Oiled oak", 710.0, [163, 116, 73]);
    let seat = joinery_type(a, "Lookout seat / oak", [1.90, 0.49, 0.08], timber);
    let foot = joinery_type(a, "Lookout seat / foot", [0.18, 0.36, 0.37], stone);
    let mut levels: Vec<_> = model.levels.values().collect();
    levels.sort_by(|a, b| a.parameters.elevation.total_cmp(&b.parameters.elevation));
    ensure(levels.len() == 5, "Expected five existing gallery levels")?;
    for (i, level) in levels.into_iter().enumerate().skip(1) {
        let level = level.id();
        let n = i + 1;
        let side = if i % 2 == 1 { 1.0 } else { -1.0 };
        let edge = 11.2 - i as f64 * 0.55;
        // This flush extension is reached at the end of the arriving flight.
        let balcony = [
            (edge, -3.50),
            (edge + 1.38, -3.50),
            (edge + 2.02, -2.86),
            (edge + 2.02, 2.86),
            (edge + 1.38, 3.50),
            (edge, 3.50),
        ];
        let outline: Vec<_> = balcony.iter().map(|&(x, y)| p(side * x, y)).collect();
        a.slab(
            &format!("Lookout {n} / balcony"),
            level,
            outline,
            vec![],
            stone,
        );
        let rail = [
            (edge - 0.23, -3.50),
            (edge + 1.35, -3.50),
            (edge + 1.95, -2.90),
            (edge + 1.95, 2.90),
            (edge + 1.35, 3.50),
            (edge - 0.23, 3.50),
        ];
        for (j, segment) in rail.windows(2).enumerate() {
            guard.screen(
                a,
                level,
                format!("Lookout {n} / guard {}", j + 1),
                [
                    p(side * segment[0].0, segment[0].1),
                    p(side * segment[1].0, segment[1].1),
                ],
                0.0,
                1.10,
            )?;
        }
        guard.screen(
            a,
            level,
            format!("Gallery {n} / opposite loggia guard"),
            [
                p(-side * (edge - 0.23), -3.50),
                p(-side * (edge - 0.23), 3.50),
            ],
            0.0,
            1.10,
        )?;
        let pier_axis = side * 6.25;
        a.layer(
            &format!("Lookout {n} / girder on gallery piers"),
            level,
            rectangle(pier_axis - 0.11, -4.92, pier_axis + 0.11, 4.92),
            vec![],
            steel,
            (-0.28, 0.22),
        );
        for y in [-2.45, 2.45] {
            let x0 = side * (6.25 + 0.11);
            let x1 = side * (edge + 1.85);
            a.layer(
                &format!("Lookout {n} / bronze edge support {y}"),
                level,
                rectangle(x0.min(x1), y - 0.10, x0.max(x1), y + 0.10),
                vec![],
                steel,
                (-0.28, 0.22),
            );
        }
        let seat_x = side * (edge + 0.66);
        joinery(
            a,
            &format!("Lookout {n} / seat"),
            level,
            seat,
            p(seat_x, 2.08),
            0.37,
            std::f64::consts::FRAC_PI_2,
        );
        for y in [1.39, 2.77] {
            joinery(
                a,
                &format!("Lookout {n} / seat foot {y}"),
                level,
                foot,
                p(seat_x, y),
                0.0,
                std::f64::consts::FRAC_PI_2,
            );
        }
        // Both flights meet the same end of each intermediate deck. Leave clear
        // openings at their actual lane positions, and close the unused end.
        let end = 4.035 * side;
        guard.screen(
            a,
            level,
            format!("Gallery {n} / closed well end"),
            [p(-end, -2.98), p(-end, 2.98)],
            0.0,
            1.05,
        )?;
        let mut lanes = vec![side * 1.15];
        if i < 4 {
            lanes.push(-side * 1.15);
        }
        lanes.sort_by(f64::total_cmp);
        let mut start = -2.98;
        for (j, finish) in lanes
            .iter()
            .map(|&y| y - 0.83)
            .chain(std::iter::once(2.98))
            .enumerate()
        {
            guard.screen(
                a,
                level,
                format!("Gallery {n} / landing guard {}", j + 1),
                [p(end, start), p(end, finish)],
                0.0,
                1.05,
            )?;
            if let Some(lane) = lanes.get(j) {
                start = lane + 0.83;
            }
        }
    }
    Ok(())
}

pub(super) fn refine(editor: &mut Editor) -> Result<()> {
    let model = editor.document.model();
    let (first, second, latest) = match model.project.parameters.name.as_str() {
        "Tideline Rotunda" => (
            "Tide pier / oak deck",
            "Entrance portico / limestone fan",
            "Tide station / limestone footing",
        ),
        "Northlight Works" => (
            "Works yard / brushed concrete apron",
            "Drawing loft / deck",
            "North dispatch / apron",
        ),
        "Switchback Court" => (
            "Lookout 2 / balcony",
            "Court lantern / bronze curb",
            "Study gallery / stone plinth",
        ),
        _ => {
            return Err(Error::Invalid(
                "Expected one of the three original architectural studies".into(),
            ));
        }
    };
    let has_floor = |name| model.floors.values().any(|f| f.parameters.name == name);
    if has_floor(latest) {
        return original_workrooms::refine(editor);
    }
    let needs_second = !has_floor(second);
    if !has_floor(first) {
        first_round(editor)?;
    }
    if needs_second {
        interventions::refine(editor)?;
    }
    working_spaces::refine(editor)?;
    original_workrooms::refine(editor)
}

fn first_round(editor: &mut Editor) -> Result<()> {
    let model = editor.document.model();
    let ground = model
        .levels
        .values()
        .find(|l| l.parameters.name == "Ground")
        .ok_or_else(|| Error::Invalid("Missing ground level".into()))?
        .id();
    let mut a = Assembly::default();
    let (name, start, end, bottom, top, mode) = match model.project.parameters.name.as_str() {
        "Tideline Rotunda" => {
            rotunda(&mut a, model, ground)?;
            (
                "Tide pier and ledges",
                pier_point(0.0, 0.88),
                pier_point(13.0, 0.88),
                -0.92,
                4.50,
                SectionDisplayMode::CutAndProjection,
            )
        }
        "Northlight Works" => {
            northlight(&mut a, model, ground)?;
            (
                "Workshop porch and transfer hatch",
                p(-4.75, -25.95),
                p(-4.75, -14.85),
                -0.50,
                7.05,
                SectionDisplayMode::CutAndProjection,
            )
        }
        "Switchback Court" => {
            court(&mut a, model)?;
            (
                "Alternating lookout balconies",
                p(-14.25, 0.06),
                p(14.25, 0.06),
                -0.55,
                16.7,
                SectionDisplayMode::CutOnly,
            )
        }
        _ => {
            return Err(Error::Invalid(
                "Expected one of the three original architectural studies".into(),
            ));
        }
    };
    ensure(
        !model.views.values().any(|v| v.parameters.name == name),
        "This study already contains the refinements",
    )?;
    apply_assembly(editor, name, a)?;
    let mut section = SectionViewSettings::new(start, end, bottom, top);
    section.mode = mode;
    if mode == SectionDisplayMode::CutAndProjection {
        section.far_depth = 3.8;
    }
    editor.create_section_view(name, ground, section)?;
    Ok(())
}

pub(super) fn apply_assembly(editor: &mut Editor, name: &str, a: Assembly) -> Result<()> {
    let before = editor.document.model().clone();
    editor.commands(name, a.commands)?;
    let refined = editor.document.model().clone();
    let assembled_scene = editor.scene.clone();
    editor.undo()?;
    ensure(
        editor.document.model() == &before,
        "Undo changed the original study",
    )?;
    editor.redo()?;
    ensure(
        editor.document.model() == &refined && editor.scene == assembled_scene,
        "Redo changed the refined study or its geometry",
    )?;
    for mesh in editor.scene.values() {
        mesh.validate()?;
        ensure(
            mesh.signed_volume() > 0.0,
            "Refined study contains a nonpositive solid",
        )?;
    }
    Ok(())
}
