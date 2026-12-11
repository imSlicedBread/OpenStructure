use super::*;
use early_studies::{apply_assembly, material, rectangular_post};
use fittings::Fittings;
use os_core::Error;

fn shutters(a: &mut Assembly, m: &Model, ground: Id) -> Result<()> {
    let cedar = material(m, "Oiled cedar")?;
    let bronze = material(m, "Bronze joinery")?;
    let blade = joinery_type(
        a,
        "Shutter / vertical cedar blade",
        [0.108, 0.032, 1.45],
        cedar,
    );
    for (bay, opening, travel) in [
        ("Primary shutter", "West bedroom casement", 0.74),
        ("Guest shutter", "Guest casement", 1.60),
    ] {
        let sill_start = m
            .openings
            .values()
            .find(|o| o.parameters.name == opening)
            .ok_or_else(|| Error::Invalid(format!("Missing {opening}")))?
            .parameters
            .offset;
        let mid = sill_start + 0.74 + travel;
        let track_mid = sill_start + 1.54;
        let mut j = Fittings {
            a,
            level: ground,
            bay,
        };
        j.members(
            "head track",
            bronze,
            [0.084, 3.24, 0.068],
            &[[-0.33, track_mid, 2.32]],
        );
        j.members(
            "sill guide",
            bronze,
            [0.064, 3.24, 0.050],
            &[[-0.33, track_mid, 0.67]],
        );
        let mut brackets = Vec::new();
        for y in [track_mid - 1.52, track_mid, track_mid + 1.52] {
            brackets.push([-0.212, y, 2.33]);
            brackets.push([-0.212, y, 0.675]);
        }
        j.members("wall bracket", bronze, [0.184, 0.052, 0.035], &brackets);
        j.members(
            "sash rail",
            cedar,
            [0.125, 1.56, 0.075],
            &[[-0.33, mid, 0.72], [-0.33, mid, 2.245]],
        );
        j.members(
            "sash stile",
            cedar,
            [0.125, 0.05, 1.45],
            &[[-0.33, mid - 0.755, 0.795], [-0.33, mid + 0.755, 0.795]],
        );
        for n in 0..14 {
            let y = mid + (f64::from(n) - 6.5) * 0.104;
            joinery(
                j.a,
                &format!("{bay} / blade {}", n + 1),
                ground,
                blade,
                p(-0.33, y),
                0.795,
                0.48,
            );
        }
    }
    Ok(())
}

fn balcony(a: &mut Assembly, m: &Model, ground: Id, upper: Id) -> Result<()> {
    let oak = material(m, "White oak")?;
    let steel = material(m, "Blackened steel")?;
    let opening = m
        .openings
        .values()
        .find(|o| o.parameters.name == "Garden reading light")
        .ok_or_else(|| Error::Invalid("Missing upper garden opening".into()))?;
    let door = m
        .openings
        .values()
        .find(|o| o.parameters.name == "Dining garden doors")
        .ok_or_else(|| Error::Invalid("Missing garden door family".into()))?;
    let mut q = opening.parameters.clone();
    q.name = "Garden balcony doors".into();
    q.definition = door.parameters.definition.clone();
    q.offset = 4.12;
    a.commands.push(Command::UpdateOpening {
        id: opening.id(),
        parameters: q,
    });
    a.commands.push(Command::SetOpeningMark {
        id: opening.id(),
        mark: Some("Garden balcony doors".into()),
    });
    a.layer(
        "Garden balcony / oak deck",
        upper,
        rectangle(3.12, 13.32, 6.36, 15.00),
        vec![],
        oak,
        (-0.02, 0.14),
    );
    let soffit = m.levels[&upper].parameters.elevation - 0.16;
    let terrace = m
        .floors
        .values()
        .find(|f| f.parameters.name == "Garden terrace")
        .ok_or_else(|| Error::Invalid("Missing garden terrace".into()))?
        .parameters
        .top_offset;
    for (i, x) in [3.37, 5.93].into_iter().enumerate() {
        rectangular_post(
            a,
            ground,
            format!("Garden balcony / post {}", i + 1),
            p(x, 14.84),
            [0.095, 0.095, soffit - 0.18 - terrace],
            terrace,
            steel,
        );
    }
    let mut frame = Fittings {
        a,
        level: ground,
        bay: "Garden balcony",
    };
    frame.members(
        "edge beam",
        steel,
        [3.24, 0.14, 0.18],
        &[[4.74, 14.84, soffit - 0.18]],
    );
    frame.members(
        "wall ledger",
        steel,
        [3.24, 0.14, 0.18],
        &[[4.74, 13.39, soffit - 0.18]],
    );
    let joists: Vec<_> = (0..7)
        .map(|i| [3.24 + f64::from(i) * 0.5, 14.115, soffit - 0.13])
        .collect();
    frame.members("joist", oak, [0.065, 1.31, 0.13], &joists);
    let mut guard = Fittings {
        a,
        level: upper,
        bay: "Garden balcony",
    };
    let mut pickets: Vec<_> = (0..=30)
        .map(|i| [3.18 + f64::from(i) * 0.104, 14.92, -0.02])
        .collect();
    for x in [3.18, 6.30] {
        for i in 0..15 {
            pickets.push([x, 13.36 + f64::from(i) * 0.104, -0.02]);
        }
    }
    guard.members("picket", steel, [0.022, 0.022, 1.05], &pickets);
    guard.members(
        "front handrail",
        steel,
        [3.17, 0.05, 0.05],
        &[[4.74, 14.92, 1.03]],
    );
    guard.members(
        "return handrail",
        steel,
        [0.05, 1.575, 0.05],
        &[[3.18, 14.1075, 1.03], [6.30, 14.1075, 1.03]],
    );
    Ok(())
}

fn stair_canopy(a: &mut Assembly, m: &Model, ground: Id) -> Result<()> {
    let zinc = material(m, "Folded zinc")?;
    let larch = material(m, "Honey larch")?;
    let steel = material(m, "Oxide steel")?;
    let stone = material(m, "Honed limestone")?;
    let pitch = RoofPlane {
        level: ground,
        origin: p(-2.44, -1.16),
        elevation: 2.64,
        gradient: p(0.49, 0.0),
    };
    pitch.panel(
        a,
        "Stair canopy / zinc roof",
        zinc,
        [-2.88, -2.18, 0.30, -0.14],
        vec![],
        (0.0, 0.09),
    );
    for (i, y) in [-2.01, -0.31].into_iter().enumerate() {
        pitch.panel(
            a,
            &format!("Stair canopy / raking beam {}", i + 1),
            larch,
            [-2.83, y - 0.065, 0.27, y + 0.065],
            vec![],
            (-0.09, 0.16),
        );
        for (j, x) in [-2.64, -0.37].into_iter().enumerate() {
            let n = 2 * i + j + 1;
            a.layer(
                &format!("Stair canopy / pad {n}"),
                ground,
                rectangle(x - 0.18, y - 0.18, x + 0.18, y + 0.18),
                vec![],
                stone,
                (0.06, 0.16),
            );
            // The post meets the sloped beam at its centre line.
            rectangular_post(
                a,
                ground,
                format!("Stair canopy / standard {n}"),
                p(x, y),
                [0.09, 0.09, pitch.height(x, y) - 0.25 - 0.06],
                0.06,
                steel,
            );
        }
    }
    for i in 0..3 {
        let y = -1.67 + f64::from(i) * 0.51;
        pitch.panel(
            a,
            &format!("Stair canopy / standing seam {}", i + 1),
            zinc,
            [-2.88, y - 0.012, 0.30, y + 0.012],
            vec![],
            (0.032, 0.032),
        );
    }
    Ok(())
}

pub(super) fn refine(editor: &mut Editor) -> Result<()> {
    let m = editor.document.model();
    let title = m.project.parameters.name.as_str();
    let (name, start, end, bottom, top) = match title {
        "Lime Court House" => (
            "West bedroom shutter",
            p(-0.68, 2.43),
            p(1.40, 2.43),
            -0.23,
            2.63,
        ),
        "Lantern Stair House" => (
            "Garden balcony and dining terrace",
            p(5.90, 12.80),
            p(5.90, 15.45),
            -0.26,
            5.78,
        ),
        "Reedbank House" => (
            "Covered boardwalk stair",
            p(-3.28, -1.15),
            p(0.72, -1.15),
            -0.23,
            4.73,
        ),
        _ => return Err(Error::Invalid("Expected a residential study".into())),
    };
    ensure(
        !m.views.values().any(|v| v.parameters.name == name),
        "The house already contains this exterior refinement",
    )?;
    let level = |n: &str| {
        m.levels
            .values()
            .find(|l| l.parameters.name == n)
            .map(Level::id)
            .ok_or_else(|| Error::Invalid(format!("Missing {n} level")))
    };
    let ground = level("Ground")?;
    let mut a = Assembly::default();
    match title {
        "Lime Court House" => shutters(&mut a, m, ground)?,
        "Lantern Stair House" => balcony(&mut a, m, ground, level("Bedroom floor")?)?,
        _ => stair_canopy(&mut a, m, ground)?,
    }
    apply_assembly(editor, name, a)?;
    editor.create_section_view(
        name,
        ground,
        SectionViewSettings::new(start, end, bottom, top),
    )?;
    Ok(())
}
