use super::*;
use early_studies::{apply_assembly, material};
use public_spaces::oblique;

pub(super) fn add(editor: &mut Editor) -> Result<()> {
    let m = editor.document.model();
    let ground = m
        .levels
        .values()
        .find(|v| v.parameters.name == "Ground")
        .ok_or_else(|| os_core::Error::Invalid("Missing ground level".into()))?
        .id();
    let mut assembly = Assembly::default();
    let (title, start, end, lo, hi, level) = match m.project.parameters.name.as_str() {
        "Oculus Market" => (
            "Collector and rain leader",
            p(-5.16, -4.0),
            p(-2.80, -4.0),
            -0.40,
            3.87,
            ground,
        ),
        "Atlas Reading Rooms" => (
            "South window and ash blades",
            p(0.0, -6.07),
            p(0.0, -4.52),
            -0.30,
            3.37,
            ground,
        ),
        "Contour Walk" => (
            "East balcony at the third turn",
            oblique(p(9.23, 2.86)),
            oblique(p(12.73, 2.86)),
            -0.15,
            5.10,
            m.levels
                .values()
                .find(|v| v.parameters.name == "Terrace 3")
                .ok_or_else(|| os_core::Error::Invalid("Missing third terrace".into()))?
                .id(),
        ),
        _ => return Err(os_core::Error::Invalid("Unknown public-space study".into())),
    };
    ensure(
        !m.views.values().any(|v| v.parameters.name == title),
        "This study already contains the refinements",
    )?;
    match m.project.parameters.name.as_str() {
        "Oculus Market" => collectors(&mut assembly, m, ground)?,
        "Atlas Reading Rooms" => sunshades(&mut assembly, m, ground)?,
        _ => balconies(&mut assembly, m, ground)?,
    }
    apply_assembly(editor, title, assembly)?;
    editor.create_section_view(title, level, SectionViewSettings::new(start, end, lo, hi))?;
    Ok(())
}

fn collectors(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let brass = material(m, "Brushed brass")?;
    let steel = material(m, "Weathering steel")?;
    let slab = m
        .floors
        .values()
        .find(|f| f.parameters.name == "Market square")
        .ok_or_else(|| os_core::Error::Invalid("Missing market square".into()))?;
    let mut pavement = slab.parameters.clone();
    for n in 1..=4 {
        let mast = m
            .columns
            .values()
            .find(|c| c.parameters.name == format!("Umbrella mast {n}"))
            .ok_or_else(|| os_core::Error::Invalid(format!("Missing market mast {n}")))?;
        let c = mast.parameters.center;
        let name = format!("Collector {n}");
        let outlet = |r| rectangle(c.x + 0.28 - r, c.y - r, c.x + 0.28 + r, c.y + r);
        // Leave 10 mm around the leader where it passes through the paving.
        pavement.holes.push(outlet(0.10));
        a.layer(
            &format!("{name} / brass leader"),
            level,
            outlet(0.09),
            vec![outlet(0.07)],
            brass,
            (3.037, 3.037 + pavement.thickness),
        );
        a.layer(
            &format!("{name} / mast head"),
            level,
            rectangle(c.x - 0.178, c.y - 0.178, c.x + 0.178, c.y + 0.178),
            vec![],
            steel,
            (2.97, 0.05),
        );
        for (j, (dx, dy)) in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)]
            .into_iter()
            .enumerate()
        {
            let roof = m
                .roofs
                .values()
                .find(|r| r.parameters.name == format!("Canopy {n} fold {}", j + 1))
                .ok_or_else(|| os_core::Error::Invalid("Missing market roof fold".into()))?;
            let mut q = roof.parameters.clone();
            let pt = |r: f64, t: f64| p(c.x + dx * r - dy * t, c.y + dy * r + dx * t);
            // Replace only the pointed end. Keep the original eaves, aperture and plane.
            q.boundary = vec![
                pt(0.48, -0.48),
                q.boundary[1],
                q.boundary[2],
                pt(0.48, 0.48),
            ];
            let rim = q.top_offset + q.rise_per_run * 0.48;
            let original = RoofPlane {
                level,
                origin: c,
                elevation: q.top_offset - q.thickness,
                gradient: p(dx * q.rise_per_run, dy * q.rise_per_run),
            };
            a.commands.push(Command::UpdateRoof {
                id: roof.id(),
                parameters: q,
            });
            let r = 0.28 * dx + 0.07;
            let t = -0.28 * dy;
            let fall = (rim - 3.055) / (0.48 - r);
            let pan = RoofPlane {
                level,
                origin: pt(r, t),
                elevation: 3.055,
                gradient: p(dx * fall, dy * fall),
            };
            pan.polygon(
                a,
                &format!("{name} / pan {}", j + 1),
                brass,
                vec![
                    pt(r, t - 0.07),
                    pt(0.48, -0.48),
                    pt(0.48, 0.48),
                    pt(r, t + 0.07),
                ],
                vec![],
                (0.0, 0.018),
            );
            // Paired ribs meet at the hips and leave the off-centre outlet free.
            for side in [-1.0, 1.0] {
                let mut outline = vec![
                    pt(0.105, side * 0.063),
                    pt(0.70, side * 0.658),
                    pt(0.70, side * 0.70),
                    pt(0.105, side * 0.105),
                ];
                if side < 0.0 {
                    outline.reverse();
                }
                original.polygon(
                    a,
                    &format!("{name} / hip rib {} {side}", j + 1),
                    steel,
                    outline,
                    vec![],
                    (0.0, 0.095),
                );
            }
        }
    }
    a.commands.push(Command::UpdateFloor {
        id: slab.id(),
        parameters: pavement,
    });
    Ok(())
}

fn sunshades(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let ash = material(m, "Oiled ash")?;
    let bronze = material(m, "Patinated bronze")?;
    for n in 1..=3 {
        let name = format!("South shade {n}");
        let wall = m
            .walls
            .values()
            .find(|w| w.parameters.name == format!("S facade {n}"))
            .ok_or_else(|| os_core::Error::Invalid("Missing south window wall".into()))?;
        let WallPath::Straight { start, .. } = wall.parameters.path else {
            return Err(os_core::Error::Invalid(
                "South wall must be straight".into(),
            ));
        };
        let opening = m
            .openings
            .values()
            .find(|o| o.parameters.host == wall.id())
            .ok_or_else(|| os_core::Error::Invalid("Missing south window".into()))?;
        let x = start.x + opening.parameters.offset;
        let y = start.y - wall.parameters.thickness / 2.0;
        let bay = m
            .opening_types
            .values()
            .find(|v| v.parameters.name == "Picture window")
            .ok_or_else(|| os_core::Error::Invalid("Missing picture window type".into()))?;
        let width = bay.parameters.width;
        for (i, station) in [x - 0.14, x + width / 2.0, x + width + 0.14]
            .into_iter()
            .enumerate()
        {
            // The carrier is fixed to masonry above and below the opening.
            for (j, z) in [0.63, 2.48].into_iter().enumerate() {
                a.layer(
                    &format!("{name} / anchor {}-{}", i + 1, j + 1),
                    level,
                    rectangle(station - 0.025, y - 0.24, station + 0.025, y),
                    vec![],
                    bronze,
                    (z, 0.05),
                );
            }
            a.layer(
                &format!("{name} / carrier {}", i + 1),
                level,
                rectangle(station - 0.025, y - 0.28, station + 0.025, y - 0.24),
                vec![],
                bronze,
                (2.48, 1.90),
            );
        }
        for (j, z) in [1.24, 1.72, 2.20].into_iter().enumerate() {
            let pitch = RoofPlane {
                level,
                origin: p(x, y - 0.28),
                elevation: z,
                gradient: p(0.0, 0.26),
            };
            let depth = 0.36;
            pitch.panel(
                a,
                &format!("{name} / ash blade {}", j + 1),
                ash,
                [x - 0.21, y - 0.28 - depth, x + width + 0.21, y - 0.28],
                vec![],
                (0.0, 0.055),
            );
            for (i, station) in [x - 0.14, x + width / 2.0, x + width + 0.14]
                .into_iter()
                .enumerate()
            {
                pitch.panel(
                    a,
                    &format!("{name} / blade cleat {}-{}", j + 1, i + 1),
                    bronze,
                    [station - 0.023, y - 0.60, station + 0.023, y - 0.28],
                    vec![],
                    (-0.055, 0.035),
                );
            }
        }
    }
    Ok(())
}

fn balconies(a: &mut Assembly, m: &Model, ground: Id) -> Result<()> {
    let stone = material(m, "Limestone aggregate")?;
    let enamel = material(m, "Petrol blue enamel")?;
    let glass = material(m, "Lookout glass")?;
    let oak = material(m, "Weathered oak")?;
    for (i, cy) in [(1, -3.6), (3, 3.6)] {
        let wall = m
            .walls
            .values()
            .find(|w| w.parameters.name == format!("Outer screen {i}"))
            .ok_or_else(|| os_core::Error::Invalid("Missing east landing wall".into()))?;
        let q = &wall.parameters;
        let level = q.level;
        let z = m.levels[&level].parameters.elevation;
        let pt = |x, y| oblique(p(x, cy + y));
        let name = format!("East balcony {i}");
        let mut south = q.clone();
        south.path = straight(pt(10.4, -3.5), pt(10.4, -1.04));
        a.commands.push(Command::UpdateWall {
            id: wall.id(),
            parameters: south,
        });
        a.wall(
            &format!("{name} / screen return"),
            level,
            straight(pt(10.4, 1.04), pt(10.4, 3.5)),
            q.height,
            q.material
                .ok_or_else(|| os_core::Error::Invalid("Unfinished landing wall".into()))?,
        );
        let rim = [
            (10.4, -1.04),
            (11.72, -1.50),
            (12.50, -0.78),
            (12.50, 0.78),
            (11.72, 1.50),
            (10.4, 1.04),
        ];
        a.slab(
            &format!("{name} / deck"),
            level,
            rim.iter().map(|&(x, y)| pt(x, y)).collect(),
            vec![],
            stone,
        );
        for y in [-0.74, 0.74] {
            let pier = rectangle(11.96, y - 0.13, 12.22, y + 0.13)
                .into_iter()
                .map(|v| pt(v.x, v.y))
                .collect();
            a.layer(
                &format!("{name} / pier {y}"),
                ground,
                pier,
                vec![],
                stone,
                (z - 0.28, z - 0.28),
            );
        }
        // Offset each facet along its inward normal. Shared mitres keep the cap continuous.
        let normals: Vec<_> = rim
            .windows(2)
            .map(|v| {
                let (dx, dy): (f64, f64) = (v[1].0 - v[0].0, v[1].1 - v[0].1);
                p(-dy / dx.hypot(dy), dx / dx.hypot(dy))
            })
            .collect();
        let point = |j: usize, inset: f64| {
            let n = normals[j.saturating_sub(1)];
            let next = normals[j.min(normals.len() - 1)];
            let k = inset / (1.0 + n.x * next.x + n.y * next.y);
            pt(rim[j].0 + k * (n.x + next.x), rim[j].1 + k * (n.y + next.y))
        };
        for j in 0..5 {
            for (piece, outer, inner, top, thickness, finish) in [
                ("shoe", 0.032, 0.128, 0.115, 0.115, enamel),
                ("glass", 0.064, 0.096, 1.05, 0.935, glass),
                ("oak cap", 0.047, 0.113, 1.10, 0.05, oak),
            ] {
                a.layer(
                    &format!("{name} / {piece} {}", j + 1),
                    level,
                    vec![
                        point(j, outer),
                        point(j + 1, outer),
                        point(j + 1, inner),
                        point(j, inner),
                    ],
                    vec![],
                    finish,
                    (top, thickness),
                );
            }
        }
    }
    Ok(())
}
