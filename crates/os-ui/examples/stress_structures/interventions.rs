use super::*;
use buildings::polar;
use early_studies::{apply_assembly, material, pier_point, rectangular_post};
use os_core::Error;

fn existing_glazing(model: &Model, name: &str) -> Result<FramedGlass> {
    model
        .curtain_systems
        .values()
        .find(|s| s.parameters.name == name)
        .map(FramedGlass::from_system)
        .ok_or_else(|| Error::Invalid(format!("Missing glazing system {name}")))
}

fn portico(a: &mut Assembly, model: &Model, ground: Id) -> Result<()> {
    let stone = material(model, "Pale limestone")?;
    let copper = material(model, "Patinated copper")?;
    let bronze = material(model, "Bronze")?;
    let glass = material(model, "Sea glass")?;
    // The inner arc shares all five promenade vertices. Both slabs finish at zero.
    let mut apron = vec![pier_point(16.85, -2.85), pier_point(16.85, 2.85)];
    apron.extend(
        (2..=6)
            .rev()
            .map(|i| polar(12.6, f64::from(i) * 360.0 / 64.0)),
    );
    a.slab(
        "Entrance portico / limestone fan",
        ground,
        apron,
        vec![],
        stone,
    );
    let footprint = |r0, r1, t0, t1| {
        vec![
            pier_point(r0, t0),
            pier_point(r1, t0),
            pier_point(r1, t1),
            pier_point(r0, t1),
        ]
    };
    let axis = pier_point(1.0, 0.0);
    let roof = RoofPlane {
        level: ground,
        origin: pier_point(16.05, 0.0),
        elevation: 4.42,
        gradient: p(-0.055 * axis.x, -0.055 * axis.y),
    };
    let r0 = 10.55;
    let r1 = 16.05;
    for side in [-1.0_f64, 1.0] {
        let inner = side * 0.38;
        let outer = side * 1.94;
        roof.polygon(
            a,
            &format!("Entrance portico / copper wing {side:+}"),
            copper,
            footprint(r0, r1, inner.min(outer), inner.max(outer)),
            vec![],
            (0.0, 0.13),
        );
        let rail = side * 1.48;
        roof.polygon(
            a,
            &format!("Entrance portico / bronze girder {side:+}"),
            bronze,
            footprint(r0 + 0.06, r1 - 0.06, rail - 0.08, rail + 0.08),
            vec![],
            (-0.13, 0.22),
        );
        for r in [12.91, 15.72] {
            let pt = pier_point(r, rail);
            rectangular_post(
                a,
                ground,
                format!("Entrance portico / column {r}/{side:+}"),
                pt,
                [0.19, 0.19, roof.height(pt.x, pt.y) - 0.35],
                0.0,
                bronze,
            );
        }
        // A continuous bronze rebate supports each side of the glazed seam.
        roof.polygon(
            a,
            &format!("Entrance portico / glazing rebate {side:+}"),
            bronze,
            footprint(r0, r1, inner.min(side * 0.34), inner.max(side * 0.34)),
            vec![],
            (-0.055, 0.055),
        );
    }
    for bay in 0..4 {
        let lo = r0 + (r1 - r0) * f64::from(bay) / 4.0;
        let hi = r0 + (r1 - r0) * f64::from(bay + 1) / 4.0;
        roof.polygon(
            a,
            &format!("Entrance portico / roof glass {}", bay + 1),
            glass,
            footprint(lo + 0.025, hi - 0.025, -0.38, 0.38),
            vec![],
            (-0.015, 0.04),
        );
    }
    for i in 0..=4 {
        let r = r0 + (r1 - r0) * f64::from(i) / 4.0;
        roof.polygon(
            a,
            &format!("Entrance portico / transverse glazing bar {i}"),
            bronze,
            footprint((r - 0.025).max(r0), (r + 0.025).min(r1), -0.38, 0.38),
            vec![],
            (0.0, 0.055),
        );
    }
    Ok(())
}

fn drawing_loft(a: &mut Assembly, model: &Model, ground: Id) -> Result<Id> {
    let steel = material(model, "Graphite steel")?;
    let larch = material(model, "Oiled larch")?;
    let guard = existing_glazing(model, "North-facing clerestory 8")?;
    let elevation = 2.64;
    let storey = Level::new(
        "core.level",
        LevelParams {
            name: "Drawing loft".into(),
            elevation,
            building: model.levels[&ground].parameters.building,
        },
    );
    let loft = storey.id();
    a.commands.push(Command::AddLevel(storey));
    a.layer(
        "Drawing loft / deck",
        loft,
        rectangle(1.45, 16.85, 7.70, 19.88),
        vec![],
        larch,
        (0.0, 0.16),
    );
    for y in [17.04, 19.65] {
        a.layer(
            &format!("Drawing loft / transverse beam {y}"),
            loft,
            rectangle(1.52, y - 0.075, 7.63, y + 0.075),
            vec![],
            steel,
            (-0.16, 0.20),
        );
        for x in [1.68, 7.47] {
            rectangular_post(
                a,
                ground,
                format!("Drawing loft / column {x}/{y}"),
                p(x, y),
                [0.15, 0.15, elevation - 0.36],
                0.0,
                steel,
            );
        }
    }
    let stair = Stair::new(
        "core.stair",
        StairParams {
            name: "Drawing loft / stair".into(),
            lower_level: ground,
            upper_level: loft,
            start: p(2.55, 12.05),
            end: p(2.55, 16.85),
            width: 1.45,
            riser_count: 16,
            structural_thickness: 0.15,
            material: Some(larch),
        },
    );
    let stair_id = stair.id();
    a.commands.push(Command::AddStair(stair));
    let rail = StairRailingType::new(
        "core.railing_type",
        StairRailingTypeParams {
            name: "Workshop stair rail".into(),
            top_rail_height: 1.0,
            top_rail_width: 0.055,
            top_rail_depth: 0.055,
            post_width: 0.038,
            post_depth: 0.038,
            max_post_spacing: 0.85,
            material: Some(steel),
        },
    );
    let ty = rail.id();
    a.commands.push(Command::AddRailingType(rail));
    for side in [StairRailingSide::Left, StairRailingSide::Right] {
        a.commands.push(Command::AddRailing(StairRailing::new(
            "core.railing",
            StairRailingParams {
                name: format!("Drawing loft / stair rail {side:?}"),
                stair: stair_id,
                railing_type: ty,
                side,
            },
        )));
    }
    for (name, ends) in [
        ("west", [p(1.49, 19.86), p(1.49, 16.89)]),
        ("landing", [p(1.49, 16.89), p(1.77, 16.89)]),
        ("hall", [p(3.33, 16.89), p(7.47, 16.89)]),
    ] {
        guard.screen(
            a,
            loft,
            format!("Drawing loft / {name} guard"),
            ends,
            0.0,
            1.06,
        )?;
    }
    a.wall(
        "Drawing loft / pin-up parapet",
        loft,
        straight(p(7.58, 16.85), p(7.58, 19.88)),
        1.06,
        larch,
    );
    let top = joinery_type(a, "Drawing table / larch top", [2.65, 0.85, 0.08], larch);
    let leg = joinery_type(
        a,
        "Drawing table / steel trestle",
        [0.10, 0.65, 0.76],
        steel,
    );
    joinery(
        a,
        "Drawing loft / table",
        loft,
        top,
        p(5.38, 18.51),
        0.76,
        0.0,
    );
    for x in [4.36, 6.40] {
        joinery(
            a,
            &format!("Drawing loft / table trestle {x}"),
            loft,
            leg,
            p(x, 18.51),
            0.0,
            0.0,
        );
    }
    Ok(loft)
}

fn lantern(a: &mut Assembly, model: &Model) -> Result<()> {
    let crown = model
        .roofs
        .values()
        .find(|r| r.parameters.name == "Open court crown")
        .ok_or_else(|| Error::Invalid("Missing open court crown".into()))?;
    let crown = &crown.parameters;
    let level = crown.level;
    let z = crown.top_offset;
    let steel = material(model, "Dark bronze steel")?;
    let oak = material(model, "Oiled oak")?;
    let glass = material(model, "Gallery glass")?;
    let curtain = existing_glazing(model, "Gallery 2 / opposite loggia guard")?;
    a.layer(
        "Court lantern / bronze curb",
        level,
        rectangle(-4.32, -3.32, 4.32, 3.32),
        crown.holes.clone(),
        steel,
        (z + 0.24, 0.24),
    );
    for (name, ends) in [
        ("north", [p(-4.15, 3.15), p(4.15, 3.15)]),
        ("south", [p(-4.15, -3.15), p(4.15, -3.15)]),
        ("west", [p(-4.15, -3.1175), p(-4.15, 3.1175)]),
        ("east", [p(4.15, -3.1175), p(4.15, 3.1175)]),
    ] {
        curtain.screen(
            a,
            level,
            format!("Court lantern / {name} glazing"),
            ends,
            z + 0.24,
            1.04,
        )?;
    }
    let cap = RoofPlane {
        level,
        origin: p(0.0, -3.68),
        elevation: z + 1.63,
        gradient: p(0.0, 0.021),
    };
    // One true opening in the cap. Six panes and their bars occupy the rebate.
    let aperture = rectangle(-3.54, -0.30, 3.54, 2.42);
    cap.panel(
        a,
        "Court lantern / bronze cap",
        steel,
        [-4.55, -3.68, 4.55, 3.68],
        vec![aperture],
        (0.0, 0.18),
    );
    for i in 0..6 {
        let left = -3.54 + 1.18 * f64::from(i);
        cap.panel(
            a,
            &format!("Court lantern / roof pane {}", i + 1),
            glass,
            [left + 0.035, -0.255, left + 1.145, 2.375],
            vec![],
            (-0.025, 0.04),
        );
    }
    for i in 0..=6 {
        let x = -3.54 + 1.18 * f64::from(i);
        cap.panel(
            a,
            &format!("Court lantern / glazing bar {}", i + 1),
            steel,
            [(x - 0.035).max(-3.54), -0.255, (x + 0.035).min(3.54), 2.375],
            vec![],
            (0.0, 0.125),
        );
    }
    for (name, y) in [("low", -0.30), ("high", 2.375)] {
        cap.panel(
            a,
            &format!("Court lantern / {name} glazing channel"),
            steel,
            [-3.54, y, 3.54, y + 0.045],
            vec![],
            (0.0, 0.125),
        );
    }
    for y in [-3.25, 3.25] {
        for x in [-4.24, 0.0, 4.24] {
            rectangular_post(
                a,
                level,
                format!("Court lantern / cap standard {x}/{y}"),
                p(x, y),
                [0.12, 0.12, cap.height(x, y) - 0.18 - (z + 0.24)],
                z + 0.24,
                steel,
            );
        }
    }
    for i in 0..3 {
        let top = z + 0.51 + f64::from(i) * 0.32;
        a.layer(
            &format!("Court lantern / south oak blade {}", i + 1),
            level,
            rectangle(-4.32, -3.62, 4.32, -3.31),
            vec![],
            oak,
            (top, 0.065),
        );
    }
    Ok(())
}

pub(super) fn refine(editor: &mut Editor) -> Result<()> {
    let model = editor.document.model();
    let ground = model
        .levels
        .values()
        .find(|l| l.parameters.name == "Ground")
        .ok_or_else(|| Error::Invalid("Missing ground level".into()))?
        .id();
    let mut a = Assembly::default();
    let mut loft = None;
    let (name, start, end, bottom, top) = match model.project.parameters.name.as_str() {
        "Tideline Rotunda" => {
            portico(&mut a, model, ground)?;
            (
                "Portico and promenade",
                pier_point(9.5, 1.48),
                pier_point(17.35, 1.48),
                -0.4,
                5.15,
            )
        }
        "Northlight Works" => {
            loft = Some(drawing_loft(&mut a, model, ground)?);
            (
                "Stair to the drawing loft",
                p(2.55, 11.55),
                p(2.55, 20.35),
                -0.4,
                7.0,
            )
        }
        "Switchback Court" => {
            lantern(&mut a, model)?;
            (
                "Lantern above the stairwell",
                p(0.12, -4.95),
                p(0.12, 4.95),
                14.6,
                18.35,
            )
        }
        _ => return Err(Error::Invalid("Unknown architectural study".into())),
    };
    apply_assembly(editor, name, a)?;
    if let Some(level) = loft {
        editor.create_floor_plan("Drawing loft plan", level)?;
    }
    editor.create_section_view(
        name,
        ground,
        SectionViewSettings::new(start, end, bottom, top),
    )?;
    Ok(())
}
