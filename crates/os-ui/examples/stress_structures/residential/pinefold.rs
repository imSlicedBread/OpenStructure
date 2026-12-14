//! Two insulated pavilions joined by the lower entrance hall.
use super::*;

pub(crate) fn pinefold(a: &mut Assembly, l: Id) -> Result<()> {
    let mut h = House::new(
        a,
        l,
        ("Charred larch", [56, 58, 55], 610.),
        ("Oiled larch", [181, 139, 89]),
        ("Black zinc", [49, 59, 64]),
    );
    let rock = h.a.material("Split granite", 2650., [138, 135, 125]);
    let pane = h.a.opening_type(
        "Full height forest light",
        OpeningKind::Window,
        [2.46, 2.38, 0.15],
        WindowOperation::Fixed,
        h.glass,
        h.metal,
    );
    let link = h.a.opening_type(
        "Entrance sidelight",
        OpeningKind::Window,
        [0.56, 2.16, 0.12],
        WindowOperation::Fixed,
        h.glass,
        h.metal,
    );
    h.floor("Sleeping wing", [-0.12, 0.88, 6.12, 8.12], h.oak, 0., 0.27);
    h.floor("Great room", [8.88, -0.12, 17.12, 8.12], h.oak, 0., 0.27);
    h.floor("Stone link", [6.12, 2.63, 8.88, 5.37], rock, 0., 0.27);
    h.wall(
        "Suite front",
        [0., 1.],
        [6., 1.],
        true,
        &[("Bed window", 0.38, pane), ("Reading window", 3.16, pane)],
    );
    h.wall(
        "Pine wall",
        [0., 1.],
        [0., 8.],
        true,
        &[("Side light", 1.82, h.sash), ("Shower light", 5.54, h.high)],
    );
    h.wall(
        "Sleeping wing rear",
        [0., 8.],
        [6., 8.],
        true,
        &[
            ("Bathroom vent", 1.26, h.high),
            ("Desk light", 3.67, h.sash),
        ],
    );
    h.wall(
        "Suite return",
        [6., 1.],
        [6., 8.],
        true,
        &[("Suite entry", 2.52, h.door)],
    );
    h.wall(
        "Headboard wall",
        [0., 5.24],
        [6., 5.24],
        false,
        &[("Bath door", 1.76, h.door), ("Study door", 4.52, h.door)],
    );
    h.wall("Shower partition", [3.12, 5.24], [3.12, 8.], false, &[]);
    h.wall(
        "Entrance",
        [6., 5.25],
        [9., 5.25],
        true,
        &[("Front door", 0.57, h.entry), ("Hall light", 1.96, link)],
    );
    h.wall(
        "Porch door",
        [6., 2.75],
        [9., 2.75],
        true,
        &[("Link to deck", 0.55, h.garden)],
    );
    h.wall(
        "Living return",
        [9., 0.],
        [9., 8.],
        true,
        &[("Great room door", 3.52, h.door)],
    );
    h.wall(
        "Lake wall",
        [9., 0.],
        [17., 0.],
        true,
        &[
            ("Hearth light", 0.38, pane),
            ("Terrace doors", 3.1, h.garden),
            ("Long view", 5.16, pane),
        ],
    );
    h.wall(
        "Morning wall",
        [17., 0.],
        [17., 8.],
        true,
        &[
            ("Sofa light", 0.84, pane),
            ("Dining light", 4.38, h.picture),
        ],
    );
    h.wall(
        "Kitchen wall",
        [9., 8.],
        [17., 8.],
        true,
        &[
            ("Sink light", 1.33, h.sash),
            ("Window seat light", 5., h.sash),
        ],
    );
    h.rooms(&[
        ("01", "Entry", 7.35, 4.),
        ("02", "Living and dining", 13.1, 4.7),
        ("03", "Bedroom", 3.28, 2.8),
        ("04", "Washroom", 1.64, 6.62),
        ("05", "Writing room", 4.38, 6.29),
    ])?;
    h.bed("Suite", 3.49, 3.98, 1.80);
    h.bath(0.31, 6.84);
    h.basin(0.56, 5.78);
    h.fit(
        "Studio desk",
        "Desk",
        [4.57, 7.48, 0.71],
        [2.16, 0.63, 0.055],
        h.oak,
    );
    for x in [3.59, 5.55] {
        h.fit(
            &format!("Desk end {x}"),
            "End panel",
            [x, 7.48, 0.],
            [0.06, 0.62, 0.71],
            h.oak,
        );
    }
    h.fit(
        "Desk stool",
        "Stool",
        [4.40, 6.79, 0.],
        [0.42, 0.42, 0.45],
        h.cloth,
    );
    h.sofa(11.36, 2.71, [11.26, 1.72]);
    h.table(14.91, 5.45);
    h.kitchen(11.94, 7.48);
    h.fit(
        "Wall of books",
        "Shelving back",
        [9.19, 5.81, 0.],
        [0.09, 2.04, 2.18],
        h.oak,
    );
    for i in 0..6 {
        h.fit(
            &format!("Bookshelf {}", i + 1),
            "Long shelf",
            [9.38, 5.81, 0.1 + 0.40 * f64::from(i)],
            [0.29, 2.04, 0.052],
            h.oak,
        );
    }
    h.flat(
        "Link roof",
        rectangle(6.12, 2.46, 8.88, 5.56),
        vec![],
        3.01,
        0.21,
        h.metal,
    );
    gable(&mut h, "Suite", 3., 3., 1., 0.84);
    gable(&mut h, "Great room", 13., 4., 0., 0.74);
    h.a.layer(
        "Continuous lake deck",
        l,
        vec![
            p(-0.12, -2.14),
            p(17.12, -2.14),
            p(17.12, -0.12),
            p(8.88, -0.12),
            p(8.88, 2.63),
            p(6.12, 2.63),
            p(6.12, 0.88),
            p(-0.12, 0.88),
        ],
        vec![],
        h.oak,
        (-0.02, 0.25),
    );
    h.floor(
        "Forest approach",
        [6.62, 5.37, 8.38, 9.07],
        h.oak,
        -0.02,
        0.25,
    );
    for y in [-1.70, 1.54, 5.80, 7.75] {
        for x in [0.37, 5.64, 9.37, 13., 16.63] {
            h.post(
                &format!("Granite foot {x} {y}"),
                p(x, y),
                -1.56,
                1.04,
                0.46,
                rock,
            );
        }
        let runs = if y > 0. {
            vec![(-0.06, 6.12), (8.88, 17.06)]
        } else {
            vec![(-0.06, 17.06)]
        };
        for (x0, x1) in runs {
            h.floor(
                &format!("Deck header {y} {x0}"),
                [x0, y - 0.14, x1, y + 0.14],
                h.metal,
                -0.27,
                0.25,
            );
        }
    }
    for x in [6.84, 8.16] {
        for y in [5.7, 8.78] {
            h.post(
                &format!("Walk support {x} {y}"),
                p(x, y),
                -1.56,
                1.29,
                0.28,
                rock,
            );
        }
    }
    // An exterior stone hearth stands in the recess between the two gables.
    h.floor("Hearth apron", [7.33, 0.22, 8.28, 1.54], rock, 0.21, 0.23);
    for x in [7.47, 8.14] {
        h.post(
            &format!("Firebox reveal {x}"),
            p(x, 0.98),
            0.21,
            0.88,
            0.22,
            rock,
        );
    }
    h.floor(
        "Firebox back",
        [7.36, 1.09, 8.25, 1.48],
        h.metal,
        1.09,
        0.88,
    );
    h.floor("Granite stack", [7.36, 0.87, 8.25, 1.48], rock, 5.52, 4.43);
    h.floor("Stack cap", [7.31, 0.82, 8.30, 1.53], h.metal, 5.61, 0.09);
    let guard = FramedGlass::new(h.a, h.glass, h.metal);
    for (i, ends) in [
        [p(0., -2.04), p(17., -2.04)],
        [p(0., -2.04), p(0., 0.87)],
        [p(17., -2.04), p(17., -0.13)],
        [p(6.67, 5.38), p(6.67, 9.06)],
        [p(8.33, 5.38), p(8.33, 9.06)],
    ]
    .into_iter()
    .enumerate()
    {
        guard.screen(h.a, l, format!("Deck glass {}", i + 1), ends, -0.02, 1.04)?;
    }
    Ok(())
}

fn gable(h: &mut House<'_>, name: &str, center: f64, half: f64, front: f64, pitch: f64) {
    let ridge = 2.8 + 0.22 + pitch * (half + 0.12);
    for sign in [-1., 1.] {
        let plane = RoofPlane {
            level: h.level,
            origin: p(center, front),
            elevation: ridge,
            gradient: p(-sign * pitch, 0.),
        };
        let span = |a: f64, b: f64| {
            let u = center + sign * a;
            let v = center + sign * b;
            (u.min(v), u.max(v))
        };
        let (lo, hi) = span(0., half + 0.58);
        let faces_link = (sign > 0. && center < 7.) || (sign < 0. && center > 7.);
        let outline = if faces_link {
            let e = center + sign * (half + 0.58);
            let wall = center + sign * (half + 0.12);
            vec![
                p(center, front - 1.06),
                p(e, front - 1.06),
                p(e, 2.46),
                p(wall, 2.46),
                p(wall, 5.56),
                p(e, 5.56),
                p(e, 8.53),
                p(center, 8.53),
            ]
        } else {
            rectangle(lo, front - 1.06, hi, 8.53)
        };
        let tag = format!("{name} pitch {sign}");
        plane.polygon(
            h.a,
            &format!("{tag} zinc"),
            h.metal,
            outline.clone(),
            vec![],
            (0., 0.12),
        );
        plane.polygon(
            h.a,
            &format!("{tag} soffit"),
            h.oak,
            outline,
            vec![],
            (-0.12, 0.10),
        );
        for j in 0..=((half + 0.36) / 0.38) as i32 {
            let x = center + sign * (0.18 + 0.38 * f64::from(j));
            if faces_link && (x - center).abs() + 0.016 > half + 0.12 {
                continue;
            }
            plane.panel(
                h.a,
                &format!("{tag} seam {}", j + 1),
                h.metal,
                [x - 0.016, front - 1.06, x + 0.016, 8.53],
                vec![],
                (0.036, 0.036),
            );
        }
        // The closely spaced gable boards tuck into the timber soffit.
        let count = (half * 10.) as i32;
        let width = (half + 0.12) / f64::from(count);
        for i in 0..count {
            let (x0, x1) = span(f64::from(i) * width, f64::from(i + 1) * width);
            let rise = pitch * (half + 0.12 - f64::from(i) * width);
            for y in [front, 8.] {
                rectangular_post(
                    h.a,
                    h.level,
                    format!("{tag} gable {y} board {}", i + 1),
                    p((x0 + x1) / 2., y),
                    [width - 0.004, 0.18, rise],
                    2.80,
                    if y == front { h.oak } else { h.shell },
                );
            }
        }
    }
}
