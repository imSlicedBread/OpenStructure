use super::*;
use buildings::polar;
use early_studies::{apply_assembly, material, rectangular_post};
use os_core::Error;

fn sector(inner: f64, outer: f64, start: f64, end: f64, divisions: u32) -> Vec<Point2> {
    let angle = |n| start + (end - start) * f64::from(n) / f64::from(divisions);
    (0..=divisions)
        .map(|n| polar(outer, angle(n)))
        .chain((0..=divisions).rev().map(|n| polar(inner, angle(n))))
        .collect()
}

fn tide_forum(a: &mut Assembly, m: &Model, ground: Id) -> Result<()> {
    let stone = material(m, "Pale limestone")?;
    let oak = material(m, "Oiled oak")?;
    // Four chords mate with the 64-sided promenade; the more finely divided bank
    // outlines stay inside the outer edge of the apron.
    a.layer(
        "Tide forum / fan apron",
        ground,
        sector(12.6, 16.52, 101.25, 123.75, 4),
        vec![],
        stone,
        (0.0, 0.28),
    );
    for (side, start, end) in [("east", 101.25, 108.75), ("west", 116.25, 123.75)] {
        for (row, inner, outer, height) in
            [("lower", 14.10, 15.18, 0.42), ("upper", 15.18, 16.40, 0.84)]
        {
            a.layer(
                &format!("Tide forum / {side} {row} terrace"),
                ground,
                sector(inner, outer, start, end, 5),
                vec![],
                stone,
                (height, height),
            );
            // Separate curved boards leave a small joint at each intermediate support line.
            for i in 0..3 {
                let first = start + f64::from(i) * 2.5 + 0.035;
                a.layer(
                    &format!("Tide forum / {side} {row} seat {}", i + 1),
                    ground,
                    sector(inner + 0.025, inner + 0.475, first, first + 2.43, 3),
                    vec![],
                    oak,
                    (height + 0.045, 0.045),
                );
            }
        }
    }
    for i in 0..6 {
        let inner = 14.10 + 0.36 * f64::from(i);
        let outer = if i == 5 { 16.40 } else { inner + 0.36 };
        let height = 0.14 * f64::from(i + 1);
        a.layer(
            &format!("Tide forum / aisle tread {}", i + 1),
            ground,
            sector(inner, outer, 108.75, 116.25, 5),
            vec![],
            stone,
            (height, height),
        );
    }
    Ok(())
}

fn pattern_archive(a: &mut Assembly, m: &Model, ground: Id) -> Result<()> {
    let timber = material(m, "Oiled larch")?;
    let steel = material(m, "Graphite steel")?;
    let glazing = m
        .curtain_systems
        .values()
        .find(|s| s.parameters.name == "Drawing loft / hall guard")
        .ok_or_else(|| Error::Invalid("Missing drawing loft glazing".into()))?;
    let glass = FramedGlass::from_system(glazing);
    for (name, start, end) in [
        ("west front", p(1.86, 17.22), p(4.04, 17.22)),
        ("east front", p(5.52, 17.22), p(7.27, 17.22)),
        ("west return", p(1.86, 17.22), p(1.86, 19.42)),
        ("east return", p(7.27, 17.22), p(7.27, 19.42)),
    ] {
        glass.screen(
            a,
            ground,
            format!("Pattern archive / {name}"),
            [start, end],
            0.0,
            2.23,
        )?;
    }
    a.wall(
        "Pattern archive / larch back",
        ground,
        straight(p(1.86, 19.54), p(7.27, 19.54)),
        2.48,
        timber,
    );
    let fascia = joinery_type(a, "Archive / entrance fascia", [5.49, 0.12, 0.25], timber);
    joinery(
        a,
        "Pattern archive / entrance fascia",
        ground,
        fascia,
        p(4.565, 17.22),
        2.23,
        0.0,
    );
    let return_head = joinery_type(a, "Archive / return head", [0.10, 2.14, 0.25], steel);
    for x in [1.86, 7.27] {
        joinery(
            a,
            &format!("Pattern archive / return head {x}"),
            ground,
            return_head,
            p(x, 18.35),
            2.23,
            0.0,
        );
    }
    let foot = joinery_type(a, "Archive / recessed toe", [4.46, 0.64, 0.10], steel);
    joinery(
        a,
        "Pattern archive / toe",
        ground,
        foot,
        p(4.51, 19.05),
        0.0,
        0.0,
    );
    let side = joinery_type(a, "Archive / drawer division", [0.04, 0.78, 0.765], timber);
    for i in 0..4 {
        joinery(
            a,
            &format!("Pattern archive / division {}", i + 1),
            ground,
            side,
            p(2.27 + 1.49 * f64::from(i), 19.02),
            0.1,
            0.0,
        );
    }
    let drawer = joinery_type(a, "Archive / flat drawer", [1.44, 0.72, 0.166], timber);
    let pull = joinery_type(a, "Archive / drawer pull", [0.48, 0.045, 0.027], steel);
    for bank in 0..3 {
        let x = 3.015 + 1.49 * f64::from(bank);
        for row in 0..4 {
            let z = 0.12 + 0.185 * f64::from(row);
            joinery(
                a,
                &format!("Pattern archive / drawer {}.{}", bank + 1, row + 1),
                ground,
                drawer,
                p(x, 19.015),
                z,
                0.0,
            );
            joinery(
                a,
                &format!("Pattern archive / pull {}.{}", bank + 1, row + 1),
                ground,
                pull,
                p(x, 18.6325),
                z + 0.115,
                0.0,
            );
        }
    }
    let top = joinery_type(a, "Archive / sorting top", [4.56, 0.84, 0.055], timber);
    joinery(
        a,
        "Pattern archive / sorting top",
        ground,
        top,
        p(4.51, 19.0),
        0.865,
        0.0,
    );
    Ok(())
}

fn west_pergola(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let bronze = material(m, "Dark bronze steel")?;
    let clay = material(m, "Terracotta rainscreen")?;
    // Both bents bear above the existing transverse balcony supports.
    for x in [-10.68, -9.16] {
        for y in [-2.45, 2.45] {
            rectangular_post(
                a,
                level,
                format!("West pergola / post {x} {y}"),
                p(x, y),
                [0.10, 0.10, 2.46],
                0.0,
                bronze,
            );
        }
        a.layer(
            &format!("West pergola / eave rail {x}"),
            level,
            rectangle(x - 0.07, -2.70, x + 0.07, 2.70),
            vec![],
            bronze,
            (2.59, 0.13),
        );
    }
    for y in [-2.45, 2.45] {
        a.layer(
            &format!("West pergola / cross tie {y}"),
            level,
            rectangle(-10.61, y - 0.055, -9.23, y + 0.055),
            vec![],
            bronze,
            (2.59, 0.13),
        );
    }
    for i in 0..18 {
        let y = -2.55 + 0.30 * f64::from(i);
        a.layer(
            &format!("West pergola / overhead baguette {}", i + 1),
            level,
            rectangle(-10.88, y - 0.065, -8.97, y + 0.065),
            vec![],
            clay,
            (2.67, 0.08),
        );
    }
    let blade = joinery_type(
        a,
        "West lookout / vertical clay baguette",
        [0.27, 0.085, 1.29],
        clay,
    );
    for (side, sign) in [("south", -1.0_f64), ("north", 1.0)] {
        let y0 = sign * 0.91;
        let y1 = sign * 2.40;
        a.layer(
            &format!("West pergola / {side} sill"),
            level,
            rectangle(-10.79, y0.min(y1), -10.57, y0.max(y1)),
            vec![],
            bronze,
            (1.17, 0.07),
        );
        for i in 0..5 {
            let y = sign * (1.055 + 0.30 * f64::from(i));
            joinery(
                a,
                &format!("West pergola / {side} fin {}", i + 1),
                level,
                blade,
                p(-10.68, y),
                1.17,
                sign * 24.0_f64.to_radians(),
            );
        }
    }
    Ok(())
}

pub(super) fn refine(editor: &mut Editor) -> Result<()> {
    let m = editor.document.model();
    let mut a = Assembly::default();
    let level_named = |name: &str| {
        m.levels
            .values()
            .find(|l| l.parameters.name == name)
            .map(|l| l.id())
            .ok_or_else(|| Error::Invalid(format!("Missing level {name}")))
    };
    let (name, level, start, end, bottom, top) = match m.project.parameters.name.as_str() {
        "Tideline Rotunda" => {
            let level = level_named("Ground")?;
            tide_forum(&mut a, m, level)?;
            (
                "Forum banks and promenade",
                level,
                polar(12.10, 105.31),
                polar(16.94, 105.31),
                -0.45,
                1.25,
            )
        }
        "Northlight Works" => {
            let level = level_named("Ground")?;
            pattern_archive(&mut a, m, level)?;
            (
                "Pattern drawers under the loft",
                level,
                p(6.015, 16.49),
                p(6.015, 20.47),
                -0.41,
                3.89,
            )
        }
        "Switchback Court" => {
            let level = level_named("Gallery 5")?;
            west_pergola(&mut a, m, level)?;
            (
                "West lookout shade frame",
                level,
                p(-11.52, 2.447),
                p(-8.41, 2.447),
                12.02,
                16.44,
            )
        }
        _ => {
            return Err(Error::Invalid(
                "Expected an original architectural study".into(),
            ));
        }
    };
    ensure(
        !m.views.values().any(|v| v.parameters.name == name),
        "This study already contains the refinements",
    )?;
    apply_assembly(editor, name, a)?;
    editor.create_section_view(
        name,
        level,
        SectionViewSettings::new(start, end, bottom, top),
    )?;
    Ok(())
}
