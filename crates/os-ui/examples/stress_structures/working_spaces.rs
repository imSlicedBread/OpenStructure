use super::*;
use early_studies::{apply_assembly, material, pier_point, rectangular_post};
use os_core::Error;

fn tide_station(a: &mut Assembly, model: &Model, ground: Id) -> Result<()> {
    let stone = material(model, "Pale limestone")?;
    let bronze = material(model, "Bronze")?;
    let copper = material(model, "Patinated copper")?;
    let oak = material(model, "Oiled oak")?;
    let enamel = a.material("Ivory enamel", 2550.0, [239, 231, 202]);
    let angle = 22.5_f64.to_radians();
    let footprint = |r0, t0, r1, t1| {
        vec![
            pier_point(r0, t0),
            pier_point(r1, t0),
            pier_point(r1, t1),
            pier_point(r0, t1),
        ]
    };
    a.layer(
        "Tide station / limestone footing",
        ground,
        footprint(0.48, -1.36, 1.22, -0.50),
        vec![],
        stone,
        (-0.72, 0.30),
    );
    let fit = |a: &mut Assembly, name, size, mat, r, t, base| {
        let ty = joinery_type(a, name, size, mat);
        joinery(a, name, ground, ty, pier_point(r, t), base, angle);
    };
    fit(
        a,
        "Tide station / bronze staff",
        [0.14, 0.40, 1.90],
        bronze,
        0.85,
        -0.93,
        -0.72,
    );
    fit(
        a,
        "Tide station / enamel scale",
        [0.028, 0.34, 1.76],
        enamel,
        0.934,
        -0.93,
        -0.68,
    );
    // The bottom of the folded band meets the pool. Its open side leaves the scale clear.
    let collar = [
        (0.752, -1.160),
        (0.943, -1.160),
        (0.943, -1.130),
        (0.78, -1.130),
        (0.78, -0.730),
        (0.943, -0.730),
        (0.943, -0.700),
        (0.752, -0.700),
    ];
    a.layer(
        "Tide station / waterline collar",
        ground,
        collar.map(|(r, t)| pier_point(r, t)).to_vec(),
        vec![],
        copper,
        (-0.52, 0.08),
    );
    let fine = joinery_type(a, "Gauge / tenth metre", [0.012, 0.12, 0.016], bronze);
    let large = joinery_type(a, "Gauge / half metre", [0.012, 0.25, 0.032], bronze);
    let water = joinery_type(a, "Gauge / pool reference", [0.012, 0.30, 0.032], copper);
    for tenth in -6_i32..=10 {
        let (ty, width, height) = if tenth == -6 {
            (water, 0.30, 0.032)
        } else if tenth % 5 == 0 {
            (large, 0.25, 0.032)
        } else {
            (fine, 0.12, 0.016)
        };
        joinery(
            a,
            &format!("Tide station / graduation {tenth:+} dm"),
            ground,
            ty,
            pier_point(0.954, -1.08 + width / 2.0),
            f64::from(tenth) / 10.0 - height / 2.0,
            angle,
        );
    }
    let standard = joinery_type(
        a,
        "Field ledge / bronze standard",
        [0.10, 0.35, 0.79],
        bronze,
    );
    for r in [3.45, 4.67] {
        joinery(
            a,
            &format!("Tide station / writing ledge support {r}"),
            ground,
            standard,
            pier_point(r, -0.97),
            0.0,
            angle,
        );
    }
    fit(
        a,
        "Tide station / oak writing ledge",
        [1.64, 0.48, 0.065],
        oak,
        4.06,
        -0.97,
        0.79,
    );
    fit(
        a,
        "Tide station / bronze pencil lip",
        [1.64, 0.022, 0.020],
        bronze,
        4.06,
        -1.195,
        0.855,
    );
    Ok(())
}

fn north_dispatch(a: &mut Assembly, model: &Model, ground: Id) -> Result<()> {
    let concrete = material(model, "Concrete")?;
    let steel = material(model, "Graphite steel")?;
    let zinc = material(model, "Blue-grey zinc")?;
    let larch = material(model, "Oiled larch")?;
    let north = model
        .walls
        .values()
        .find(|w| w.parameters.name == "North end wall")
        .ok_or_else(|| Error::Invalid("Missing north end wall".into()))?
        .id();
    let door = OpeningType::new(
        "core.opening_type",
        OpeningTypeParams {
            name: "Paired larch dispatch doors".into(),
            kind: OpeningKind::Door,
            width: 3.60,
            height: 3.15,
            sill: 0.0,
            window_operation: WindowOperation::Fixed,
            pane_position: WindowPanePosition::Center,
            family: OpeningFamily {
                door_leaves: DoorLeaves::Paired {
                    active_fraction: 0.5,
                },
                panel_material: Some(larch),
                frame_material: Some(steel),
                frame_width: 0.075,
                ..Default::default()
            },
        },
    );
    let door_id = door.id();
    a.commands.push(Command::AddOpeningType(door));
    a.opening(
        "North dispatch / goods doors",
        north,
        2.40,
        door_id,
        OpeningState::DoorPairAngles {
            active_degrees: 88.0,
            inactive_degrees: 82.0,
        },
    );
    a.slab(
        "North dispatch / apron",
        ground,
        rectangle(-8.05, 20.30, -1.55, 25.15),
        vec![rectangle(-2.30, 23.755, -2.12, 23.935)],
        concrete,
    );
    let roof = RoofPlane {
        level: ground,
        origin: p(-4.8, 20.12),
        elevation: 3.92,
        gradient: p(0.0, -0.07),
    };
    roof.panel(
        a,
        "North dispatch / zinc hood",
        zinc,
        [-7.65, 20.12, -1.95, 23.74],
        vec![],
        (0.0, 0.14),
    );
    // The hood falls north into a folded channel; the channel falls east to its outlet.
    let gutter = RoofPlane {
        level: ground,
        origin: p(-7.65, 23.74),
        elevation: 3.60,
        gradient: p(-0.012, 0.0),
    };
    let bore = rectangle(-2.28, 23.775, -2.14, 23.915);
    gutter.panel(
        a,
        "North dispatch / gutter bed",
        zinc,
        [-7.65, 23.74, -1.95, 23.97],
        vec![bore.clone()],
        (0.0, 0.035),
    );
    for (name, bounds) in [
        ("front lip", [-7.65, 23.95, -1.95, 23.97]),
        ("west stop", [-7.65, 23.74, -7.63, 23.95]),
        ("east stop", [-1.97, 23.74, -1.95, 23.95]),
    ] {
        gutter.panel(
            a,
            &format!("North dispatch / gutter {name}"),
            zinc,
            bounds,
            vec![],
            (0.10, 0.10),
        );
    }
    let pipe_top = gutter.height(-2.21, 23.845) - 0.034;
    a.layer(
        "North dispatch / hollow downpipe",
        ground,
        rectangle(-2.30, 23.755, -2.12, 23.935),
        vec![bore],
        zinc,
        (pipe_top, pipe_top + 0.28),
    );
    for y in [20.21, 23.32] {
        roof.panel(
            a,
            &format!("North dispatch / portal head {y}"),
            steel,
            [-7.50, y - 0.08, -2.10, y + 0.08],
            vec![],
            (-0.14, 0.20),
        );
        for x in [-7.39, -2.21] {
            rectangular_post(
                a,
                ground,
                format!("North dispatch / portal post {x}/{y}"),
                p(x, y),
                [0.20, 0.18, roof.height(x, y) - 0.34],
                0.0,
                steel,
            );
        }
    }
    for x in [-7.39, -2.21] {
        rectangular_post(
            a,
            ground,
            format!("North dispatch / bollard {x}"),
            p(x, 24.10),
            [0.22, 0.22, 0.83],
            0.0,
            steel,
        );
    }
    Ok(())
}

fn study_gallery(a: &mut Assembly, model: &Model, level: Id) -> Result<()> {
    let stone = material(model, "Sandstone concrete")?;
    let oak = material(model, "Oiled oak")?;
    let clay = material(model, "Terracotta rainscreen")?;
    let bronze = material(model, "Dark bronze steel")?;
    let glass = material(model, "Gallery glass")?;
    a.layer(
        "Study gallery / stone plinth",
        level,
        rectangle(-3.62, -4.46, 3.62, -3.20),
        vec![],
        stone,
        (0.42, 0.27),
    );
    // A setback under the central open relief brings it closer to standing visitors.
    a.layer(
        "Study gallery / recessed plinth base",
        level,
        vec![
            p(-3.54, -4.38),
            p(-1.24, -4.38),
            p(-1.24, -4.22),
            p(1.24, -4.22),
            p(1.24, -4.38),
            p(3.54, -4.38),
            p(3.54, -3.20),
            p(-3.54, -3.20),
        ],
        vec![],
        stone,
        (0.15, 0.15),
    );
    // Two enclosed model cases flank a lower, open relief within reach of the aisle.
    let base = joinery_type(a, "Display case / oak cabinet", [2.10, 0.91, 0.38], oak);
    let pane = joinery_type(a, "Display case / long glass", [2.10, 0.022, 0.77], glass);
    let end = joinery_type(a, "Display case / end glass", [0.022, 0.866, 0.77], glass);
    let cap = joinery_type(a, "Display case / clear top", [2.10, 0.91, 0.022], glass);
    let rail = joinery_type(
        a,
        "Display case / bronze rail",
        [2.10, 0.030, 0.040],
        bronze,
    );
    for (label, x) in [("Court", -2.41), ("Works", 2.41)] {
        let mut place = |part: &str, ty, dx, y, z| {
            joinery(
                a,
                &format!("Study gallery / {label} {part}"),
                level,
                ty,
                p(x + dx, y),
                z,
                0.0,
            )
        };
        place("cabinet", base, 0.0, -3.95, 0.42);
        for (side, y) in [("front", -4.394), ("back", -3.506)] {
            place(&format!("{side} pane"), pane, 0.0, y, 0.80);
            place(&format!("{side} cap rail"), rail, 0.0, y, 1.592);
        }
        for (side, dx) in [("left", -1.039), ("right", 1.039)] {
            place(&format!("{side} pane"), end, dx, -3.95, 0.80);
        }
        place("lid", cap, 0.0, -3.95, 1.57);
    }
    // A hollow clay courtyard and a three-tooth roof are exhibits in their own right.
    a.layer(
        "Study gallery / courtyard maquette",
        level,
        rectangle(-3.18, -4.26, -1.64, -3.64),
        vec![rectangle(-2.95, -4.11, -1.87, -3.79)],
        clay,
        (1.15, 0.35),
    );
    let tooth_pitch = 0.48;
    for i in 0..3 {
        let x = 1.69 + tooth_pitch * f64::from(i);
        let roof = RoofPlane {
            level,
            origin: p(x, -4.24),
            elevation: 0.91,
            gradient: p(0.48, 0.0),
        };
        roof.panel(
            a,
            &format!("Study gallery / shed maquette tooth {}", i + 1),
            clay,
            [x, -4.24, x + tooth_pitch, -3.66],
            vec![],
            (0.0, 0.08),
        );
        for (side, dx) in [("low", 0.03), ("high", 0.41)] {
            let head = roof.height(x + dx + 0.035, -3.95) - 0.08;
            a.layer(
                &format!("Study gallery / shed bearing {i} {side}"),
                level,
                rectangle(x + dx, -4.21, x + dx + 0.035, -3.69),
                vec![],
                oak,
                (head, head - 0.80),
            );
        }
    }
    for (i, (x0, x1, y0, y1, top, thick)) in [
        (-0.96, 0.96, -4.32, -3.58, 0.58, 0.16),
        (-0.68, 0.78, -4.18, -3.63, 0.72, 0.14),
        (-0.34, 0.58, -4.04, -3.70, 0.86, 0.14),
    ]
    .into_iter()
    .enumerate()
    {
        a.layer(
            &format!("Study gallery / stepped relief {}", i + 1),
            level,
            rectangle(x0, y0, x1, y1),
            vec![],
            clay,
            (top, thick),
        );
    }
    let seat = joinery_type(a, "Study bench / oak top", [4.96, 0.50, 0.08], oak);
    let leg = joinery_type(
        a,
        "Study bench / bronze pedestal",
        [0.22, 0.40, 0.38],
        bronze,
    );
    joinery(
        a,
        "Study gallery / viewing bench",
        level,
        seat,
        p(0.0, -6.66),
        0.38,
        0.0,
    );
    for x in [-2.05, 0.0, 2.05] {
        joinery(
            a,
            &format!("Study gallery / bench foot {x}"),
            level,
            leg,
            p(x, -6.66),
            0.0,
            0.0,
        );
    }
    Ok(())
}

pub(super) fn refine(editor: &mut Editor) -> Result<()> {
    let model = editor.document.model();
    let project = model.project.parameters.name.as_str();
    let level_name = if project == "Switchback Court" {
        "Gallery 2"
    } else {
        "Ground"
    };
    let level = model
        .levels
        .values()
        .find(|l| l.parameters.name == level_name)
        .ok_or_else(|| Error::Invalid(format!("Missing {level_name}")))?
        .id();
    let mut a = Assembly::default();
    let (name, start, end, bottom, top) = match project {
        "Tideline Rotunda" => {
            tide_station(&mut a, model, level)?;
            (
                "Tide staff and writing ledge",
                pier_point(0.12, -1.01),
                pier_point(5.37, -1.01),
                -1.1,
                1.40,
            )
        }
        "Northlight Works" => {
            north_dispatch(&mut a, model, level)?;
            (
                "North dispatch threshold",
                p(-2.21, 18.93),
                p(-2.21, 25.55),
                -0.38,
                4.62,
            )
        }
        "Switchback Court" => {
            study_gallery(&mut a, model, level)?;
            (
                "Gallery two display aisle",
                p(-2.05, -7.97),
                p(-2.05, -2.93),
                2.86,
                5.08,
            )
        }
        _ => return Err(Error::Invalid("Unknown architectural study".into())),
    };
    apply_assembly(editor, name, a)?;
    let mut section = SectionViewSettings::new(start, end, bottom, top);
    section.mode = SectionDisplayMode::CutOnly;
    editor.create_section_view(name, level, section)?;
    Ok(())
}
