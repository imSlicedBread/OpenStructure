use super::*;
use early_studies::{apply_assembly, material, rectangular_post};
use public_spaces::oblique;

pub(super) fn section_name(title: &str) -> &'static str {
    match title {
        "Oculus Market" => "Common table at the square",
        "Atlas Reading Rooms" => "West porch and waiting bench",
        _ => "Map ledge and splayed view hood",
    }
}

pub(super) fn add(editor: &mut Editor) -> Result<()> {
    let m = editor.document.model();
    let title = m.project.parameters.name.as_str();
    let name = section_name(title);
    let mut a = Assembly::default();
    let (host, start, end, bottom, top) = match title {
        "Oculus Market" => (
            "Market square",
            p(-5.39, -11.2),
            p(-5.39, -6.35),
            -0.32,
            1.55,
        ),
        "Atlas Reading Rooms" => (
            "Library plinth",
            p(-12.86, -2.08),
            p(-12.86, 2.05),
            -0.32,
            3.13,
        ),
        "Contour Walk" => (
            "Turn deck 4",
            oblique(p(-11.2, 4.30)),
            oblique(p(-7.55, 4.30)),
            4.42,
            7.88,
        ),
        _ => return Err(os_core::Error::Invalid("Unknown public-space study".into())),
    };
    let level = m
        .floors
        .values()
        .find(|f| f.parameters.name == host)
        .ok_or_else(|| os_core::Error::Invalid(format!("Missing {host}")))?
        .parameters
        .level;
    match title {
        "Oculus Market" => market_table(&mut a, m, level)?,
        "Atlas Reading Rooms" => library_porch(&mut a, m, level)?,
        _ => lookout(&mut a, m, level)?,
    }
    apply_assembly(editor, name, a)?;
    editor.create_section_view(
        name,
        level,
        SectionViewSettings::new(start, end, bottom, top),
    )?;
    Ok(())
}

fn market_table(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let oak = material(m, "Oiled market oak")?;
    let tile = material(m, "Blue tile")?;
    let brass = material(m, "Brushed brass")?;
    let clay = a.material("Clay paving", 2050.0, [185, 137, 105]);
    a.slab(
        "Common table / clay apron",
        level,
        vec![
            p(-8.55, -8.55),
            p(-8.55, -10.62),
            p(-8.12, -11.05),
            p(1.18, -11.05),
            p(1.60, -10.63),
            p(1.60, -8.55),
        ],
        vec![],
        clay,
    );
    let board = joinery_type(a, "Table / oak plank", [3.60, 0.16, 0.055], oak);
    for i in 0..5 {
        joinery(
            a,
            &format!("Common table / plank {}", i + 1),
            level,
            board,
            p(-4.25, -8.35 + (f64::from(i) - 2.0) * 0.17),
            0.695,
            0.0,
        );
    }
    let bearer = joinery_type(a, "Table / transverse bearer", [0.17, 0.82, 0.085], brass);
    for x in [-5.39, -3.35] {
        joinery(
            a,
            &format!("Common table / bearer {x}"),
            level,
            bearer,
            p(x, -8.35),
            0.61,
            0.0,
        );
        rectangular_post(
            a,
            level,
            format!("Common table / tiled trestle {x}"),
            p(x, -8.35),
            [0.20, 0.65, 0.61],
            0.0,
            tile,
        );
    }
    let seat = joinery_type(a, "Table bench / oak seat", [2.48, 0.43, 0.06], oak);
    joinery(
        a,
        "Common table / companion bench",
        level,
        seat,
        p(-4.53, -9.26),
        0.39,
        0.0,
    );
    for x in [-5.39, -3.67] {
        rectangular_post(
            a,
            level,
            format!("Common table / bench foot {x}"),
            p(x, -9.26),
            [0.18, 0.32, 0.39],
            0.0,
            tile,
        );
    }
    Ok(())
}

fn library_porch(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let brick = material(m, "Ivory glazed brick")?;
    let ash = material(m, "Oiled ash")?;
    let copper = material(m, "Oxidised copper")?;
    let bronze = material(m, "Patinated bronze")?;
    a.slab(
        "West porch / brick landing",
        level,
        rectangle(-13.66, -1.86, -10.85, 1.86),
        vec![],
        brick,
    );
    let pitch = RoofPlane {
        level,
        origin: p(-10.62, 0.0),
        elevation: 2.94,
        gradient: p(0.06, 0.0),
    };
    let canopy = [-13.76, -1.90, -10.62, 1.90];
    pitch.panel(
        a,
        "West porch / copper canopy",
        copper,
        canopy,
        vec![],
        (0.0, 0.035),
    );
    pitch.panel(
        a,
        "West porch / ash soffit",
        ash,
        canopy,
        vec![],
        (-0.035, 0.09),
    );
    for x in [-13.30, -10.92] {
        pitch.panel(
            a,
            &format!("West porch / bronze beam {x}"),
            bronze,
            [x - 0.07, -1.65, x + 0.07, 1.65],
            vec![],
            (-0.125, 0.12),
        );
        for y in [-1.53, 1.53] {
            rectangular_post(
                a,
                level,
                format!("West porch / post {x}/{y}"),
                p(x, y),
                [0.10, 0.10, pitch.height(x, y) - 0.245],
                0.0,
                bronze,
            );
        }
    }
    // Two rails capture the slats between the posts on the bench side.
    for (i, z) in [0.18, 2.38].into_iter().enumerate() {
        a.layer(
            &format!("West porch / screen rail {}", i + 1),
            level,
            rectangle(-13.25, 1.485, -10.97, 1.575),
            vec![],
            bronze,
            (z, 0.065),
        );
    }
    for i in 0..14 {
        let x = -13.18 + 0.163 * f64::from(i);
        rectangular_post(
            a,
            level,
            format!("West porch / ash fin {}", i + 1),
            p(x, 1.53),
            [0.052, 0.085, 2.135],
            0.18,
            ash,
        );
    }
    let seat = joinery_type(a, "Porch / ash bench", [2.12, 0.45, 0.055], ash);
    joinery(
        a,
        "West porch / waiting bench",
        level,
        seat,
        p(-12.06, 1.15),
        0.395,
        0.0,
    );
    for x in [-12.89, -11.23] {
        rectangular_post(
            a,
            level,
            format!("West porch / bench foot {x}"),
            p(x, 1.15),
            [0.20, 0.35, 0.395],
            0.0,
            brick,
        );
    }
    Ok(())
}

fn lookout(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let oak = material(m, "Weathered oak")?;
    let enamel = material(m, "Petrol blue enamel")?;
    let rotated = |poly: Vec<Point2>| poly.into_iter().map(oblique).collect::<Vec<_>>();
    a.layer(
        "Upper lookout / oak map ledge",
        level,
        rotated(rectangle(-10.28, 3.92, -9.87, 6.82)),
        vec![],
        oak,
        (0.91, 0.055),
    );
    for (i, center) in [4.30, 5.35, 6.40].into_iter().enumerate() {
        let slot = i + 1;
        a.layer(
            &format!("Upper lookout / bracket plate {slot}"),
            level,
            rotated(rectangle(-10.28, center - 0.035, -10.25, center + 0.035)),
            vec![],
            enamel,
            (0.82, 0.18),
        );
        a.layer(
            &format!("Upper lookout / bracket arm {slot}"),
            level,
            rotated(rectangle(-10.28, center - 0.035, -9.92, center + 0.035)),
            vec![],
            enamel,
            (0.855, 0.035),
        );
        let wall = -10.52;
        let nose = -10.93;
        for side in [-1.0, 1.0] {
            let near = center + side * 0.35;
            let far = center + side * 0.44;
            let mut cheek = vec![
                p(wall, near),
                p(nose, far),
                p(nose, far + side * 0.035),
                p(wall, near + side * 0.035),
            ];
            if side > 0.0 {
                cheek.reverse();
            }
            a.layer(
                &format!("Upper lookout / hood {slot} cheek {side}"),
                level,
                rotated(cheek),
                vec![],
                enamel,
                (1.90, 0.85),
            );
        }
        let head = vec![
            p(nose, center - 0.475),
            p(wall, center - 0.385),
            p(wall, center + 0.385),
            p(nose, center + 0.475),
        ];
        a.layer(
            &format!("Upper lookout / hood {slot} brow"),
            level,
            rotated(head),
            vec![],
            enamel,
            (1.94, 0.04),
        );
    }
    Ok(())
}
