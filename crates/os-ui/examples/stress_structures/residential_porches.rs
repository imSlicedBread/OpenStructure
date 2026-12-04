use super::*;
use early_studies::{apply_assembly, material, rectangular_post};
use os_core::Error;

pub(super) fn supports(title: &str) -> bool {
    matches!(
        title,
        "Lime Court House" | "Lantern Stair House" | "Reedbank House"
    )
}

fn counter(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let lime = material(m, "Limewashed masonry")?;
    let stone = material(m, "Honed limestone")?;
    let clay = material(m, "Terracotta coping")?;
    let cedar = material(m, "Oiled cedar")?;
    a.layer(
        "Kitchen court apron",
        level,
        rectangle(5.36, -2.16, 9.78, -0.12),
        vec![],
        stone,
        (-0.02, 0.14),
    );
    // The gap between the two low walls lines up with the open side of the planting trough.
    for (label, bounds, top) in [
        ("Gate cheek", [5.46, -2.13, 6.22, -1.93], 0.60),
        ("Potting wall", [7.70, -2.13, 9.75, -1.93], 1.12),
        ("Garden return", [9.55, -1.93, 9.75, -0.13], 1.12),
    ] {
        let [x0, y0, x1, y1] = bounds;
        let footprint = rectangle(x0, y0, x1, y1);
        a.layer(
            label,
            level,
            footprint.clone(),
            vec![],
            lime,
            (top, top + 0.02),
        );
        a.layer(
            &format!("{label} / coping"),
            level,
            footprint,
            vec![],
            clay,
            (top + 0.045, 0.045),
        );
    }
    let tray = rectangle(8.14, -1.85, 8.72, -1.48);
    a.layer(
        "Potting counter",
        level,
        rectangle(7.72, -1.93, 9.55, -1.32),
        vec![tray.clone()],
        stone,
        (0.86, 0.065),
    );
    a.layer(
        "Removable terracotta trug",
        level,
        rectangle(8.10, -1.89, 8.76, -1.44),
        vec![tray],
        clay,
        (0.795, 0.115),
    );
    a.layer(
        "Trug base",
        level,
        rectangle(8.10, -1.89, 8.76, -1.44),
        vec![],
        clay,
        (0.680, 0.025),
    );
    let cheek = joinery_type(a, "Cedar potting bench end", [0.07, 0.55, 0.815], cedar);
    for (n, x) in [7.81, 9.47].into_iter().enumerate() {
        joinery(
            a,
            &format!("Potting counter / end {}", n + 1),
            level,
            cheek,
            p(x, -1.63),
            -0.02,
            0.0,
        );
    }
    let shelf = joinery_type(a, "Lower pot shelf", [1.59, 0.42, 0.044], cedar);
    joinery(
        a,
        "Potting counter / lower shelf",
        level,
        shelf,
        p(8.64, -1.64),
        0.22,
        0.0,
    );
    Ok(())
}

fn street_porch(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let brick = material(m, "Umber brick")?;
    let oak = material(m, "White oak")?;
    let steel = material(m, "Blackened steel")?;
    let stoop = m
        .floors
        .values()
        .find(|f| f.parameters.name == "Street stoop")
        .ok_or_else(|| Error::Invalid("Missing street stoop".into()))?;
    let mut deck = stoop.parameters.clone();
    deck.boundary = rectangle(0.02, -1.90, 6.34, -0.12);
    a.commands.push(Command::UpdateFloor {
        id: stoop.id(),
        parameters: deck,
    });
    let hood = m
        .roofs
        .values()
        .find(|r| r.parameters.name == "Entrance hood")
        .ok_or_else(|| Error::Invalid("Missing entrance hood".into()))?;
    let mut roof = hood.parameters.clone();
    roof.boundary = rectangle(-0.09, -1.96, 6.46, 0.02);
    roof.slope_start = p(0.0, -1.90);
    roof.slope_end = p(0.0, -0.90);
    roof.rise_per_run = 0.06;
    roof.top_offset = 2.54;
    a.commands.push(Command::UpdateRoof {
        id: hood.id(),
        parameters: roof,
    });
    for (idx, x) in [0.56, 6.06].into_iter().enumerate() {
        rectangular_post(
            a,
            level,
            format!("Street porch / brick pier {}", idx + 1),
            p(x, -1.61),
            [0.32, 0.32, 2.285],
            -0.02,
            brick,
        );
    }
    rectangular_post(
        a,
        level,
        "Street porch / intermediate steel post".into(),
        p(3.66, -1.61),
        [0.09, 0.09, 2.285],
        -0.02,
        steel,
    );
    let beam = joinery_type(a, "Porch edge beam", [6.16, 0.14, 0.175], steel);
    joinery(
        a,
        "Street porch / edge beam",
        level,
        beam,
        p(3.18, -1.61),
        2.265,
        0.0,
    );
    let seat = joinery_type(a, "Street bench oak seat", [2.50, 0.49, 0.065], oak);
    joinery(
        a,
        "Street porch / window bench",
        level,
        seat,
        p(1.84, -0.42),
        0.375,
        0.0,
    );
    let shoe = joinery_type(a, "Street bench brick foot", [0.22, 0.43, 0.395], brick);
    for (n, x) in [0.71, 2.91].into_iter().enumerate() {
        joinery(
            a,
            &format!("Street porch / bench foot {}", n + 1),
            level,
            shoe,
            p(x, -0.42),
            -0.02,
            0.0,
        );
    }
    Ok(())
}

fn veranda(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let larch = material(m, "Honey larch")?;
    let steel = material(m, "Oxide steel")?;
    let roof = m
        .roofs
        .values()
        .find(|r| r.parameters.name == "Fly roof / veranda pitch")
        .ok_or_else(|| Error::Invalid("Missing veranda roof".into()))?;
    let pitch = &roof.parameters;
    let gradient = pitch.rise_per_run;
    let plane = RoofPlane {
        level,
        origin: pitch.slope_start,
        elevation: pitch.top_offset,
        gradient: p(0.0, gradient),
    };
    plane.panel(
        a,
        "Writing screen / raking head",
        larch,
        [11.14, -2.19, 11.36, -0.15],
        vec![],
        (-pitch.thickness, 0.14),
    );
    let sill = joinery_type(a, "Writing screen sill", [0.22, 2.04, 0.12], larch);
    joinery(
        a,
        "Writing screen / sill",
        level,
        sill,
        p(11.25, -1.17),
        0.0,
        0.0,
    );
    // Every blade meets the underside of the raking head. The glass guard stays outside the screen.
    for n in 0..11 {
        let y = -2.12 + f64::from(n) * 0.19;
        let height = plane.height(11.25, y) - pitch.thickness - 0.14 - 0.12 + 0.014;
        let blade = joinery_type(
            a,
            &format!("Larch blade {}", n + 1),
            [0.16, 0.042, height],
            larch,
        );
        joinery(
            a,
            &format!("Writing screen / blade {}", n + 1),
            level,
            blade,
            p(11.25, y),
            0.12,
            0.28,
        );
    }
    let top = joinery_type(a, "Veranda writing top", [0.53, 1.45, 0.045], larch);
    joinery(
        a,
        "Veranda / writing table",
        level,
        top,
        p(10.89, -1.17),
        0.70,
        0.0,
    );
    let end = joinery_type(a, "Veranda desk end", [0.45, 0.055, 0.70], steel);
    for (n, y) in [-1.79, -0.55].into_iter().enumerate() {
        joinery(
            a,
            &format!("Veranda / table end {}", n + 1),
            level,
            end,
            p(10.89, y),
            0.0,
            0.0,
        );
    }
    let stool = joinery_type(a, "Larch writing stool", [0.37, 0.39, 0.44], larch);
    joinery(
        a,
        "Veranda / writing stool",
        level,
        stool,
        p(10.26, -1.17),
        0.0,
        0.0,
    );
    Ok(())
}

pub(super) fn refine(editor: &mut Editor) -> Result<()> {
    let model = editor.document.model();
    let (view, level_name, start, end, bottom, top) = match model.project.parameters.name.as_str() {
        "Lime Court House" => (
            "Potting counter and trug",
            "Ground",
            p(8.43, -2.44),
            p(8.43, 1.22),
            -0.26,
            1.38,
        ),
        "Lantern Stair House" => (
            "Street porch and window bench",
            "Ground",
            p(0.665, -2.20),
            p(0.665, 1.15),
            -0.25,
            3.0,
        ),
        "Reedbank House" => (
            "Veranda writing screen",
            "Cabin floor",
            p(9.76, -1.17),
            p(11.94, -1.17),
            0.76,
            5.20,
        ),
        _ => return Err(Error::Invalid("Expected a residential study".into())),
    };
    if model.views.values().any(|v| v.parameters.name == view) {
        return residential_interiors::refine(editor);
    }
    let level = model
        .levels
        .values()
        .find(|l| l.parameters.name == level_name)
        .ok_or_else(|| Error::Invalid(format!("Missing {level_name} level")))?
        .id();
    let mut a = Assembly::default();
    match model.project.parameters.name.as_str() {
        "Lime Court House" => counter(&mut a, model, level)?,
        "Lantern Stair House" => street_porch(&mut a, model, level)?,
        _ => veranda(&mut a, model, level)?,
    }
    apply_assembly(editor, view, a)?;
    editor.create_section_view(
        view,
        level,
        SectionViewSettings::new(start, end, bottom, top),
    )?;
    residential_interiors::refine(editor)
}
