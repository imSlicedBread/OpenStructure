use super::*;
use buildings::polar;
use early_studies::{apply_assembly, material};
use fittings::Fittings;
use os_core::Error;

pub(super) fn arc_strip(inner: f64, outer: f64, start: f64, end: f64) -> Vec<Point2> {
    let steps = ((end - start) / 2.0).ceil() as u32;
    let angle = |i| start + (end - start) * f64::from(i) / f64::from(steps);
    (0..=steps)
        .map(|i| polar(outer, angle(i)))
        .chain((0..=steps).rev().map(|i| polar(inner, angle(i))))
        .collect()
}

fn west_reading_bay(a: &mut Assembly, m: &Model, ground: Id) -> Result<()> {
    let bronze = material(m, "Bronze")?;
    let glass = material(m, "Sea glass")?;
    let oak = material(m, "Oiled oak")?;
    let canopy = m
        .roofs
        .values()
        .find(|v| v.parameters.name == "Copper canopy 5")
        .ok_or_else(|| Error::Invalid("Missing west copper canopy".into()))?;
    let opening = arc_strip(9.42, 10.35, 174.0, 186.0);
    let mut q = canopy.parameters.clone();
    q.holes.push(opening.clone());
    a.commands.push(Command::UpdateRoof {
        id: canopy.id(),
        parameters: q,
    });

    // The upstand extends into the canopy; the glazing sheds toward the outer wall.
    let glazing = RoofPlane {
        level: ground,
        origin: p(-10.0, 0.0),
        elevation: 4.14,
        gradient: p(1.0 / 24.0, 0.0),
    };
    glazing.polygon(
        a,
        "West reading bay / bronze upstand",
        bronze,
        arc_strip(9.33, 10.44, 173.45, 186.55),
        vec![opening],
        (0.0, 0.20),
    );
    for (i, (start, end, mat)) in [
        (173.70, 177.88, glass),
        (177.88, 178.12, bronze),
        (178.12, 181.88, glass),
        (181.88, 182.12, bronze),
        (182.12, 186.30, glass),
    ]
    .into_iter()
    .enumerate()
    {
        let part = if mat == glass {
            "roof glass"
        } else {
            "glazing bar"
        };
        glazing.polygon(
            a,
            &format!("West reading bay / {part} {}", i + 1),
            mat,
            arc_strip(9.37, 10.40, start, end),
            vec![],
            (0.035, 0.035),
        );
    }
    a.layer(
        "West reading bay / curved chart shelf",
        ground,
        arc_strip(10.64, 11.18, 170.0, 190.0),
        vec![],
        oak,
        (0.89, 0.055),
    );
    let bracket = joinery_type(
        a,
        "Chart shelf / bronze corbel",
        [0.53, 0.065, 0.11],
        bronze,
    );
    for deg in [172.0_f64, 180.0, 188.0] {
        joinery(
            a,
            &format!("West reading bay / corbel {deg}"),
            ground,
            bracket,
            polar(10.94, deg),
            0.725,
            deg.to_radians(),
        );
    }
    Ok(())
}

fn stock_bay(a: &mut Assembly, m: &Model, ground: Id) -> Result<()> {
    let steel = material(m, "Graphite steel")?;
    let wood = material(m, "Oiled larch")?;
    let mut bay = Fittings {
        a,
        level: ground,
        bay: "East stock bay",
    };
    let stations = [-3.70, -1.30];
    let feet = stations.map(|y| [5.80, y, 0.0]);
    bay.members("trestle foot", steel, [0.90, 0.13, 0.06], &feet);
    let legs: Vec<_> = stations
        .into_iter()
        .flat_map(|y| [5.47, 6.13].map(|x| [x, y, 0.06]))
        .collect();
    bay.members("trestle leg", steel, [0.075, 0.09, 0.70], &legs);
    bay.members(
        "bearer",
        steel,
        [0.88, 0.12, 0.06],
        &stations.map(|y| [5.80, y, 0.76]),
    );
    bay.members(
        "low stretcher",
        steel,
        [0.065, 2.31, 0.085],
        &[[5.47, -2.50, 0.21], [6.13, -2.50, 0.21]],
    );
    bay.members(
        "cutting top",
        wood,
        [0.90, 3.30, 0.065],
        &[[5.80, -2.50, 0.82]],
    );
    bay.members(
        "bench stop",
        steel,
        [0.52, 0.035, 0.024],
        &[[5.80, -0.99, 0.885]],
    );

    let racks = [-3.70, -2.50, -1.30];
    bay.members(
        "rack shoe",
        steel,
        [0.75, 0.15, 0.05],
        &racks.map(|y| [8.325, y, 0.0]),
    );
    bay.members(
        "rack upright",
        steel,
        [0.075, 0.075, 0.88],
        &racks.map(|y| [8.65, y, 0.05]),
    );
    for (label, base) in [("lower arm", 0.20), ("upper arm", 0.59)] {
        bay.members(
            label,
            steel,
            [0.64, 0.065, 0.055],
            &racks.map(|y| [8.2925, y, base]),
        );
    }
    bay.members(
        "wide larch blank",
        wood,
        [0.21, 3.22, 0.07],
        &[[8.18, -2.50, 0.255], [8.42, -2.50, 0.255]],
    );
    bay.members(
        "narrow larch blank",
        wood,
        [0.16, 2.92, 0.055],
        &[[8.24, -2.48, 0.645], [8.44, -2.48, 0.645]],
    );
    Ok(())
}

fn arrival_desk(a: &mut Assembly, m: &Model, ground: Id) -> Result<()> {
    let oak = material(m, "Oiled oak")?;
    let bronze = material(m, "Dark bronze steel")?;
    let clay = material(m, "Terracotta rainscreen")?;
    let mut desk = Fittings {
        a,
        level: ground,
        bay: "Arrival desk",
    };
    desk.members(
        "recessed cabinet foot",
        bronze,
        [1.16, 0.62, 0.10],
        &[[5.06, -6.00, 0.0]],
    );
    desk.members(
        "oak service cabinet",
        oak,
        [1.30, 0.76, 0.87],
        &[[5.06, -6.00, 0.10]],
    );
    desk.members(
        "high counter",
        oak,
        [1.40, 0.88, 0.055],
        &[[5.06, -6.00, 0.97]],
    );
    desk.members(
        "low counter end",
        oak,
        [0.065, 0.69, 0.705],
        &[[2.54, -6.00, 0.0]],
    );
    desk.members(
        "low counter bearer",
        bronze,
        [1.87, 0.065, 0.075],
        &[[3.4925, -5.70, 0.630]],
    );
    desk.members(
        "map counter",
        oak,
        [1.915, 0.82, 0.055],
        &[[3.4525, -6.00, 0.705]],
    );
    desk.members(
        "route model base",
        bronze,
        [0.96, 0.54, 0.025],
        &[[3.55, -6.03, 0.760]],
    );
    // Four alternating flights and five landings repeat the section of the court.
    for flight in 0..4 {
        let y = -6.21 + f64::from(flight) * 0.12;
        for tread in 0..6 {
            let step = if flight % 2 == 0 { tread } else { 5 - tread };
            let height = 0.014 + f64::from(flight * 6 + tread) * 0.006;
            let x = 3.55 + (f64::from(step) - 2.5) * 0.10;
            desk.members(
                &format!("flight {} tread {}", flight + 1, tread + 1),
                oak,
                [0.10, 0.082, height],
                &[[x, y, 0.785]],
            );
        }
    }
    for i in 0..5 {
        let x = if i % 2 == 0 { 3.19 } else { 3.91 };
        let y = -6.21 + (f64::from(i) - 0.5).clamp(0.0, 3.0) * 0.12;
        let depth = if i == 0 || i == 4 { 0.082 } else { 0.202 };
        desk.members(
            &format!("terracotta landing {}", i + 1),
            clay,
            [0.12, depth, 0.014 + f64::from(i) * 0.036],
            &[[x, y, 0.785]],
        );
    }
    Ok(())
}

pub(super) fn refine(editor: &mut Editor) -> Result<()> {
    let model = editor.document.model();
    let previous_view = match model.project.parameters.name.as_str() {
        "Tideline Rotunda" => "West rooflight and chart shelf",
        "Northlight Works" => "Cutting bench and stock rack",
        "Switchback Court" => "Welcome counter and stair model",
        _ => {
            return Err(Error::Invalid(
                "Expected an original architectural study".into(),
            ));
        }
    };
    if model
        .views
        .values()
        .any(|v| v.parameters.name == previous_view)
    {
        return gathering_spaces::refine(editor);
    }
    let ground = model
        .levels
        .values()
        .find(|l| l.parameters.name == "Ground")
        .ok_or_else(|| Error::Invalid("Missing ground level".into()))?
        .id();
    let mut a = Assembly::default();
    let (name, start, end, bottom, top) = match model.project.parameters.name.as_str() {
        "Tideline Rotunda" => {
            west_reading_bay(&mut a, model, ground)?;
            (
                "West rooflight and chart shelf",
                p(-11.70, -0.018),
                p(-8.90, -0.018),
                -0.34,
                4.45,
            )
        }
        "Northlight Works" => {
            stock_bay(&mut a, model, ground)?;
            (
                "Cutting bench and stock rack",
                p(4.86, -3.704),
                p(9.45, -3.704),
                -0.38,
                1.57,
            )
        }
        "Switchback Court" => {
            arrival_desk(&mut a, model, ground)?;
            (
                "Welcome counter and stair model",
                p(2.16, -6.209),
                p(5.99, -6.209),
                -0.28,
                1.23,
            )
        }
        _ => {
            return Err(Error::Invalid(
                "Expected an original architectural study".into(),
            ));
        }
    };
    apply_assembly(editor, name, a)?;
    editor.create_section_view(
        name,
        ground,
        SectionViewSettings::new(start, end, bottom, top),
    )?;
    gathering_spaces::refine(editor)
}
