//! A second garden for the published Corbel Garden House. Keep the dining
//! terrace, front step and all seven room boundaries of the first design.
use super::*;
use early_studies::{apply_assembly, material, rectangular_post};
use fittings::Fittings;

pub(super) fn ready(m: &Model) -> bool {
    m.project.parameters.name == "Corbel Garden House"
        && m.views
            .values()
            .any(|v| v.parameters.name == "Espalier and planter sockets")
}

const POOL_SECTION: &str = "Reading bench and water court";

pub(super) fn refine(editor: &mut Editor) -> Result<()> {
    let m = editor.document.model();
    ensure(
        !m.views.values().any(|v| v.parameters.name == POOL_SECTION),
        "Water court already present",
    )?;
    let host = m
        .roofs
        .values()
        .find(|r| r.parameters.name == "L-shaped main roof")
        .ok_or_else(|| os_core::Error::Invalid("Missing main roof".into()))?;
    let l = host.parameters.level;
    let mut a = Assembly::default();
    court(&mut a, m, l)?;
    arbor(&mut a, m, l)?;
    lantern(&mut a, m, host)?;
    interiors(&mut a, m, l)?;
    planting(&mut a, m, l)?;
    apply_assembly(editor, "Water court and family room lantern", a)?;
    for (name, start, end, top) in [
        (POOL_SECTION, p(-0.6, -3.36), p(15.6, -3.36), 3.1),
        (
            "Desk below the bedroom shade",
            p(2.45, -1.1),
            p(2.45, 1.62),
            2.74,
        ),
        (
            "Lantern above the family room",
            p(10.12, -0.6),
            p(10.12, 10.),
            4.55,
        ),
        (
            "Bedroom shade and garden wall",
            p(5.82, -6.45),
            p(5.82, 4.15),
            3.5,
        ),
    ] {
        let id =
            editor.create_section_view(name, l, SectionViewSettings::new(start, end, -0.5, top))?;
        let drawing = editor.native_drawing(id)?;
        ensure(
            !drawing
                .section_fills(editor.native_view_context(id)?)?
                .is_empty(),
            "Garden section has no cut solids",
        )?;
    }
    Ok(())
}

fn court(a: &mut Assembly, m: &Model, l: Id) -> Result<()> {
    let stone = material(m, "Honed limestone")?;
    let brick = material(m, "Garden brick")?;
    let bronze = material(m, "Dark bronze")?;
    let soil = material(m, "Planting soil")?;
    let water = a.material("Water court / reflecting pool", 1000., [82, 148, 151]);
    let gravel = a.material("Pale river gravel", 1680., [185, 173, 147]);
    // Trace the existing approach, terrace and loggia instead of covering them.
    let basin = rectangle(2.94, -4.28, 7.64, -2.44);
    a.layer(
        "Water court / garden paving",
        l,
        vec![
            p(-0.12, -6.12),
            p(15.24, -6.12),
            p(15.24, -4.12),
            p(10.18, -4.12),
            p(10.18, -1.62),
            p(8.27, -1.62),
            p(8.27, -0.39),
            p(8.12, -0.39),
            p(8.12, -0.12),
            p(-0.12, -0.12),
        ],
        vec![basin.clone()],
        gravel,
        (-0.065, 0.14),
    );
    let inside = rectangle(3.08, -4.14, 7.50, -2.58);
    a.layer(
        "Pool / tank base",
        l,
        basin.clone(),
        vec![],
        brick,
        (-0.19, 0.12),
    );
    a.layer(
        "Pool / brick lining",
        l,
        basin.clone(),
        vec![inside.clone()],
        brick,
        (-0.02, 0.17),
    );
    a.layer(
        "Pool / limestone rim",
        l,
        basin,
        vec![inside.clone()],
        stone,
        (0.045, 0.065),
    );
    a.layer("Pool / water", l, inside, vec![], water, (-0.045, 0.145));
    // The centreline of the entry flags bisects the first opening in the arcade.
    for j in 0..9 {
        let y = -6.12 + 0.5 * f64::from(j);
        a.layer(
            &format!("Entry / flag {}", j + 1),
            l,
            rectangle(8.955, y, 10.155, y + 0.488),
            vec![],
            stone,
            (-0.04, 0.025),
        );
    }
    for (j, (x0, x1)) in [(-0.12, 8.78), (10.33, 15.24)].into_iter().enumerate() {
        let outer = rectangle(x0, -6.12, x1, -5.48);
        let bed = rectangle(x0 + 0.12, -6., x1 - 0.12, -5.60);
        a.layer(
            &format!("Entry / planter {}", j + 1),
            l,
            outer,
            vec![bed.clone()],
            brick,
            (0.415, 0.48),
        );
        a.layer(
            &format!("Entry / soil {}", j + 1),
            l,
            bed,
            vec![],
            soil,
            (0.36, 0.425),
        );
        let x = if j == 0 { x1 - 0.16 } else { x0 + 0.16 };
        rectangular_post(
            a,
            l,
            format!("Entry / gatepost {}", j + 1),
            p(x, -5.32),
            [0.32, 0.32, 1.5],
            -0.065,
            brick,
        );
        a.layer(
            &format!("Entry / bronze cap {}", j + 1),
            l,
            rectangle(x - 0.19, -5.51, x + 0.19, -5.13),
            vec![],
            bronze,
            (1.485, 0.05),
        );
    }
    // The low garden wall stops short of the trellis and returns to the loggia.
    a.layer(
        "Dining court / return",
        l,
        rectangle(15.06, -5.48, 15.24, -4.12),
        vec![],
        brick,
        (0.78, 0.845),
    );
    Ok(())
}

fn arbor(a: &mut Assembly, m: &Model, l: Id) -> Result<()> {
    let oak = material(m, "Smoked oak")?;
    let brick = material(m, "Garden brick")?;
    let bronze = material(m, "Dark bronze")?;
    let linen = material(m, "Woven linen")?;
    let mut f = Fittings {
        a,
        level: l,
        bay: "Reading arbor",
    };
    for x in [0.14, 2.38] {
        for y in [-5.18, -1.22] {
            rectangular_post(
                f.a,
                l,
                format!("Arbor post {x} {y}"),
                p(x, y),
                [0.14, 0.14, 2.25],
                0.015,
                oak,
            );
            rectangular_post(
                f.a,
                l,
                format!("Arbor shoe {x} {y}"),
                p(x, y),
                [0.18, 0.18, 0.08],
                -0.065,
                bronze,
            );
        }
    }
    f.members(
        "edge beam",
        oak,
        [0.16, 4.24, 0.17],
        &[[0.14, -3.2, 2.265], [2.38, -3.2, 2.265]],
    );
    f.members(
        "shade slat",
        oak,
        [2.65, 0.085, 0.14],
        &(0..23)
            .map(|i| [1.26, -5.235 + 0.185 * f64::from(i), 2.435])
            .collect::<Vec<_>>(),
    );
    // Alternating headers leave slots in the back of the seat.
    f.members("plinth", brick, [0.20, 3.82, 0.34], &[[0.14, -3.2, -0.065]]);
    for j in 0..10 {
        let count = if j % 2 == 0 { 10 } else { 9 };
        let z = 0.275 + 0.17 * f64::from(j);
        let cells = (0..count)
            .map(|i| {
                [
                    0.14,
                    -3.20 + 0.38 * (f64::from(i) - f64::from(count - 1) / 2.),
                    z,
                ]
            })
            .collect::<Vec<_>>();
        f.members(
            &format!("brick course {}", j + 1),
            brick,
            [0.18, 0.266, 0.17],
            &cells,
        );
    }
    f.members(
        "screen cap",
        brick,
        [0.22, 3.82, 0.075],
        &[[0.14, -3.2, 1.975]],
    );
    f.members(
        "bench cheek",
        brick,
        [0.54, 0.12, 0.415],
        &[
            [0.58, -4.66, -0.065],
            [0.58, -3.2, -0.065],
            [0.58, -1.74, -0.065],
        ],
    );
    f.members("seat deck", oak, [0.62, 3.18, 0.055], &[[0.58, -3.2, 0.35]]);
    f.members(
        "seat pad",
        linen,
        [0.53, 1.01, 0.058],
        &[
            [0.58, -4.24, 0.405],
            [0.58, -3.2, 0.405],
            [0.58, -2.16, 0.405],
        ],
    );
    // Each shallow oak hood frames a south casement, clear of its opening.
    f.bay = "Bedroom hoods";
    f.members(
        "brick sill",
        brick,
        [1.92, 0.26, 0.10],
        &[[1.92, -0.25, 0.69], [5.86, -0.25, 0.69]],
    );
    f.members(
        "reveal",
        oak,
        [0.088, 0.26, 1.49],
        &[1.10, 2.74, 5.04, 6.68].map(|x| [x, -0.25, 0.79]),
    );
    f.members(
        "outrigger",
        bronze,
        [0.074, 0.66, 0.09],
        &[1.10, 2.74, 5.04, 6.68].map(|x| [x, -0.45, 2.28]),
    );
    f.members(
        "sun blade",
        oak,
        [1.96, 0.07, 0.095],
        &(0..6)
            .flat_map(|i| [1.92, 5.86].map(|x| [x, -0.175 - 0.11 * f64::from(i), 2.37]))
            .collect::<Vec<_>>(),
    );
    Ok(())
}

fn lantern(a: &mut Assembly, m: &Model, host: &Roof) -> Result<()> {
    let bronze = material(m, "Dark bronze")?;
    let glass = material(m, "Clear window glass")?;
    let oak = material(m, "Smoked oak")?;
    let lime = material(m, "Lime render")?;
    let zinc = a.material("Lantern / patinated zinc", 7140., [81, 123, 114]);
    let mut roof = host.parameters.clone();
    let l = roof.level;
    let well = rectangle(8.96, 4.24, 13.48, 6.56);
    roof.holes.push(well.clone());
    a.commands.push(Command::UpdateRoof {
        id: host.id(),
        parameters: roof,
    });
    a.layer(
        "Lantern / upstand",
        l,
        rectangle(8.80, 4.08, 13.64, 6.72),
        vec![well],
        lime,
        (3.19, 0.17),
    );
    let system = FramedGlass::new(a, glass, bronze);
    // Shorten the end frames to fit inside the depth of the long frames.
    for (side, ends) in [
        ("south", [p(8.85, 4.16), p(13.59, 4.16)]),
        ("north", [p(8.85, 6.64), p(13.59, 6.64)]),
        ("west", [p(8.88, 4.1925), p(8.88, 6.6075)]),
        ("east", [p(13.56, 4.1925), p(13.56, 6.6075)]),
    ] {
        system.screen(a, l, format!("Lantern / {side} lights"), ends, 3.19, 0.64)?;
    }
    let mut f = Fittings {
        a,
        level: l,
        bay: "Lantern",
    };
    f.members(
        "oak baffle",
        oak,
        [0.076, 2.32, 0.19],
        &(0..9)
            .map(|j| [9.22 + 0.5 * f64::from(j), 5.40, 2.83])
            .collect::<Vec<_>>(),
    );
    f.members(
        "shade fin",
        oak,
        [0.055, 0.26, 0.64],
        &(0..17)
            .map(|j| [8.88 + 0.2925 * f64::from(j), 3.99, 3.19])
            .collect::<Vec<_>>(),
    );
    f.members(
        "fin foot",
        bronze,
        [4.82, 0.28, 0.045],
        &[[11.22, 3.99, 3.145]],
    );
    a.layer(
        "Lantern / fascia",
        l,
        rectangle(8.52, 3.75, 13.92, 6.98),
        vec![],
        bronze,
        (3.95, 0.12),
    );
    a.layer(
        "Lantern / zinc cap",
        l,
        rectangle(8.48, 3.71, 13.96, 7.02),
        vec![],
        zinc,
        (4., 0.05),
    );
    let mut f = Fittings {
        a,
        level: l,
        bay: "Lantern",
    };
    f.members(
        "standing seam",
        zinc,
        [0.028, 3.31, 0.036],
        &(0..11)
            .map(|j| [8.72 + 0.50 * f64::from(j), 5.365, 4.])
            .collect::<Vec<_>>(),
    );
    Ok(())
}

fn interiors(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let oak = material(m, "Smoked oak")?;
    let linen = material(m, "Woven linen")?;
    let bronze = material(m, "Dark bronze")?;
    let sage = a.material("Sage lacquer", 760., [115, 145, 128]);
    let mut f = Fittings {
        a,
        level,
        bay: "Garden study",
    };
    // Shared tops sit below the 790 mm sills. Put the stools beside the
    // feet of the beds so the route back to the passage stays open.
    let mut tops = Vec::new();
    let mut cheeks = Vec::new();
    let mut seats = Vec::new();
    let mut bases = Vec::new();
    for x in [2.88, 5.12] {
        tops.push([x, 0.43, 0.72]);
        cheeks.extend([[x - 0.69, 0.43, 0.], [x + 0.69, 0.43, 0.]]);
        seats.push([x, 1.03, 0.405]);
        bases.push([x, 1.03, 0.]);
    }
    f.members("writing top", oak, [1.52, 0.56, 0.045], &tops);
    f.members("side panel", sage, [0.055, 0.51, 0.72], &cheeks);
    f.members("stool base", oak, [0.34, 0.34, 0.405], &bases);
    f.members("stool pad", linen, [0.39, 0.39, 0.045], &seats);

    f.bay = "Main bedroom";
    f.members("wardrobe", oak, [0.56, 2.70, 2.25], &[[4.41, 7.94, 0.]]);
    let fronts = (0..6)
        .map(|j| [4.115, 6.815 + 0.45 * f64::from(j), 0.08])
        .collect::<Vec<_>>();
    f.members("wardrobe door", sage, [0.03, 0.44, 2.15], &fronts);
    let pulls = (0..6)
        .map(|j| {
            [
                4.08,
                6.815 + 0.45 * f64::from(j) + if j % 2 == 0 { 0.16 } else { -0.16 },
                0.87,
            ]
        })
        .collect::<Vec<_>>();
    f.members("bronze pull", bronze, [0.04, 0.024, 0.32], &pulls);
    f.bay = "Family room";
    f.members(
        "window chest",
        oak,
        [0.55, 2.34, 0.37],
        &[[14.565, 5.17, 0.]],
    );
    f.members(
        "window seat",
        sage,
        [0.55, 1.15, 0.075],
        &[[14.565, 4.58, 0.37], [14.565, 5.76, 0.37]],
    );
    f.members("pantry", oak, [1.15, 0.63, 2.25], &[[8.79, 9.08, 0.]]);
    f.members(
        "pantry door",
        sage,
        [0.56, 0.03, 2.15],
        &[[8.50, 8.75, 0.08], [9.08, 8.75, 0.08]],
    );
    Ok(())
}

// Narrow, pitched leaves make the planter depths and sight lines visible
// in the native sections as well as in the model.
fn planting(a: &mut Assembly, m: &Model, l: Id) -> Result<()> {
    use std::f64::consts::TAU;
    let foliage = [
        a.material("Planting / sage", 650., [145, 169, 91]),
        a.material("Planting / olive", 650., [95, 133, 72]),
        a.material("Planting / bay", 650., [51, 97, 68]),
    ];
    let mut clumps = vec![(10.865, -3.485, 0.39, 0.56)];
    for i in 0..5 {
        clumps.push((14.74, -3.46 + f64::from(i) * 0.48, 0.39, 0.23));
    }
    for (start, count) in [(0.22, 18), (10.68, 10)] {
        for j in 0..count {
            clumps.push((
                start + 0.47 * f64::from(j),
                -5.8,
                0.36,
                if j % 3 == 1 { 0.35 } else { 0.23 },
            ));
        }
    }
    for (index, (x, y, z, r)) in clumps.into_iter().enumerate() {
        for j in 0..12 {
            let angle = TAU * (j as f64 / 12. + index as f64 * 0.047);
            let (s, c) = angle.sin_cos();
            let reach = if j % 2 == 0 { r } else { r * 0.6 };
            let rise = r * (1.44 + 0.48 * (angle * 3.).sin() - if j % 2 == 0 { 0.52 } else { 0. });
            let point =
                |u: f64, v: f64| p(x + c * u * reach - s * v * r, y + s * u * reach + c * v * r);
            let plane = RoofPlane {
                level: l,
                origin: p(x, y),
                elevation: z + 0.008,
                gradient: p(c * rise / reach, s * rise / reach),
            };
            plane.polygon(
                a,
                &format!("Garden rosette {} / leaf {}", index + 1, j + 1),
                foliage[(j + index) % 3],
                vec![
                    p(x, y),
                    point(0.55, -0.18),
                    point(1., 0.),
                    point(0.55, 0.18),
                ],
                vec![],
                (0., 0.018),
            );
        }
    }
    // Branches follow the existing wire levels and sit just west of the trellis.
    let oak = material(m, "Smoked oak")?;
    let mut f = Fittings {
        a,
        level: l,
        bay: "Espalier",
    };
    f.members("trunk", oak, [0.042, 0.042, 1.22], &[[14.81, -2.50, 0.39]]);
    f.members(
        "branch",
        oak,
        [0.022, 2.04, 0.022],
        &(0..4)
            .map(|j| [14.78, -2.5, 0.71 + 0.29 * f64::from(j)])
            .collect::<Vec<_>>(),
    );
    for (i, color) in foliage.into_iter().enumerate() {
        let ty = joinery_type(
            a,
            &format!("Espalier / leaf spray {}", i + 1),
            [0.095, 0.185, 0.098],
            color,
        );
        for row in 0..4 {
            for j in 0..4 {
                let y = -3.48 + 0.18 * (3 * j + i) as f64;
                joinery(
                    a,
                    &format!("Espalier / foliage {}.{}", row + 1, 3 * j + i + 1),
                    l,
                    ty,
                    p(14.74, y),
                    0.69 + 0.29 * f64::from(row),
                    if j % 2 == 0 { 0.48 } else { -0.48 },
                );
            }
        }
    }
    Ok(())
}
