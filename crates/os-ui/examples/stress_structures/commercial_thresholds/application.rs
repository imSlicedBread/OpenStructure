use super::*;
use crate::commercial::development as design;

pub(crate) fn rounds(title: &str) -> Option<Vec<Detail>> {
    let detail = |name, ends, heights, build| Detail {
        name,
        ends,
        heights,
        build,
    };
    let mut rounds = match title {
        "Spindle Hall Materials Exchange" => vec![
            detail(
                "Public porch and cleared aisle",
                [p(6.1, -3.0), p(6.1, 8.1)],
                [-0.27, 4.4],
                design::mill_entry,
            ),
            detail(
                "Reopened north roof bay",
                [p(9.9, 6.13), p(9.9, 9.06)],
                [4.36, 5.91],
                design::mill_light,
            ),
            detail(
                "Materials library and review table",
                [p(9.5, 5.35), p(9.5, 9.25)],
                [-0.18, 2.20],
                design::mill_library,
            ),
            detail(
                "Returns apron and grading bench",
                [p(19.32, 9.45), p(19.32, 14.45)],
                [-0.25, 4.20],
                design::mill_yard,
            ),
            detail(
                "Library shelf and end rail",
                [p(1.20, 8.57), p(3.40, 8.57)],
                [-0.09, 2.08],
                design::mill_coordination,
            ),
            detail(
                "Goods threshold and apron",
                [p(16.90, 9.92), p(16.90, 10.90)],
                [-0.24, 0.18],
                design::mill_alignment,
            ),
            detail(
                "Rooflight sill to north pitch",
                [p(10.25, 8.28), p(10.25, 8.86)],
                [4.48, 5.04],
                design::mill_water,
            ),
        ],
        "Rill Court Classroom" => vec![
            detail(
                "Folded catchment canopy",
                [p(8.86, 0.21), p(8.86, 5.51)],
                [-0.23, 4.03],
                design::school_canopy,
            ),
            detail(
                "Valley channel and outlet",
                [p(5.03, 2.70), p(13.17, 2.70)],
                [-0.22, 3.55],
                design::school_valley,
            ),
            detail(
                "Stone inlet and planted bed",
                [p(12.85, 0.10), p(12.85, 3.41)],
                [-0.59, 0.73],
                design::school_bed,
            ),
            detail(
                "Field hatch and sampling counter",
                [p(12.27, 4.86), p(12.27, 6.83)],
                [-0.25, 3.13],
                design::school_station,
            ),
            detail(
                "Outlet crosshead and cup suspension",
                [p(12.85, 2.45), p(12.85, 2.99)],
                [-0.28, 3.26],
                design::school_coordination,
            ),
            detail(
                "Open sample hatch and receiving shelf",
                [p(11.74, 5.18), p(11.74, 6.60)],
                [-0.06, 2.29],
                design::school_alignment,
            ),
            detail(
                "Bed overflow beneath the court edge",
                [p(13.861, 0.89), p(13.861, 1.29)],
                [-0.36, 0.02],
                design::classroom_water,
            ),
        ],
        "Juniper Walk Apartments" => vec![
            detail(
                "Stair and common landing",
                [p(1.68, -3.05), p(9.39, -3.05)],
                [-0.26, 4.45],
                design::homes_access,
            ),
            detail(
                "Kitchen and bath service stack",
                [p(6.85, 1.06), p(6.85, 4.39)],
                [-0.23, 5.97],
                design::homes_services,
            ),
            detail(
                "Paired garden loggias",
                [p(1.51, 7.72), p(1.51, 10.91)],
                [-0.28, 6.20],
                design::homes_loggias,
            ),
            detail(
                "Sliding garden screen tracks",
                [p(0.19, 9.21), p(3.40, 9.21)],
                [2.92, 5.90],
                design::homes_screens,
            ),
            detail(
                "Loggia track bracket and guard",
                [p(0.18, 8.99), p(0.18, 10.66)],
                [2.82, 5.91],
                design::homes_coordination,
            ),
            detail(
                "Sliding carriage in head track",
                [p(3.24, 9.15), p(3.24, 9.37)],
                [5.46, 5.67],
                design::homes_alignment,
            ),
            detail(
                "Garden valley outlet and rainhead",
                [p(7.18, 8.23), p(7.18, 9.03)],
                [5.67, 6.14],
                design::homes_water,
            ),
        ],
        "Fold Street Printworks" => vec![
            detail(
                "Covered paper receiving",
                [p(15.35, 10.5), p(15.35, 15.4)],
                [-0.28, 4.2],
                receiving,
            ),
            detail(
                "Ventilated drying rack",
                [p(10.32, 5.0), p(12.68, 5.0)],
                [-0.14, 2.2],
                drying_rack,
            ),
            detail(
                "Three registration proofs",
                [p(8.5, 3.604), p(15.1, 3.604)],
                [0.66, 2.78],
                proofs,
            ),
            detail(
                "Paper inspection hatch",
                [p(13.68, 10.92), p(13.68, 15.32)],
                [-0.22, 3.80],
                inspection,
            ),
        ],
        "Stillwater Listening Room" => vec![
            detail(
                "Incline to the stage",
                [p(8.12, 0.96), p(14.49, 0.96)],
                [-0.27, 1.5],
                stage_access,
            ),
            detail(
                "Listening position and mix desk",
                [p(3.72, 2.42), p(7.48, 2.42)],
                [-0.18, 2.30],
                mix_desk,
            ),
            detail(
                "Felt lining and cherry slats",
                [p(12.92, 4.37), p(14.56, 4.37)],
                [-0.22, 4.28],
                stage_lining,
            ),
            detail(
                "Listening bay and companion seat",
                [p(5.70, 4.42), p(5.70, 9.45)],
                [-0.28, 1.86],
                listening_bay,
            ),
        ],
        "Cairn Loop Trailhead" => vec![
            detail(
                "Map room to field terrace",
                [p(4.42, 2.75), p(10.0, 2.75)],
                [-0.38, 4.4],
                terrace,
            ),
            detail(
                "Terrace shelter and eave",
                [p(4.36, 5.83), p(8.36, 5.83)],
                [-0.38, 4.18],
                shelter,
            ),
            detail(
                "Relief atlas and reading rail",
                [p(4.44, 3.99), p(7.99, 3.99)],
                [0.22, 3.95],
                field_atlas,
            ),
            detail(
                "Boardwalk bearing and rail",
                [p(7.485, -2.70), p(7.485, -0.30)],
                [-0.88, 1.61],
                boardwalk,
            ),
        ],
        _ => return None,
    };
    rounds.push(craft::detail(title)?.1);
    Some(rounds)
}

pub(crate) fn apply(editor: &mut Editor, rounds: &[Detail], next_only: bool) -> Result<()> {
    let rack_repaired = editor.document.model().project.parameters.name
        == "Spindle Hall Materials Exchange"
        && design::seat_original_stock_rack(editor)?;
    for detail in rounds {
        if !editor
            .document
            .model()
            .views
            .values()
            .any(|v| v.parameters.name == detail.name)
        {
            detail.apply(editor)?;
            if next_only {
                return Ok(());
            }
        }
    }
    ensure(
        !next_only || rack_repaired,
        "All design rounds are already present",
    )
}

pub(super) fn map_level(m: &Model) -> Result<Id> {
    m.levels
        .values()
        .find(|l| l.parameters.name == "Map porch")
        .map(Level::id)
        .ok_or_else(|| Error::Invalid("Missing map porch level".into()))
}

fn inspection(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let wood = material(m, "Maple")?;
    let steel = material(m, "Ink green steel")?;
    let glass = material(m, "Clear shop glass")?;
    let host = m
        .walls
        .values()
        .find(|w| w.parameters.name == "Loading elevation")
        .ok_or_else(|| Error::Invalid("Missing loading elevation".into()))?;
    let ty = a.opening_type(
        "Inspection slider",
        OpeningKind::Window,
        [1.34, 0.97, 0.91],
        WindowOperation::Sliding,
        glass,
        steel,
    );
    a.opening(
        "Paper inspection hatch",
        host.id(),
        13.03,
        ty,
        OpeningState::SlidingFraction(0.8),
    );
    let mut f = Fittings {
        a,
        level,
        bay: "Inspection hatch",
    };
    f.members(
        "apron worktop",
        wood,
        [1.49, 0.55, 0.075],
        &[[13.70, 12.395, 0.835]],
    );
    f.members(
        "store worktop",
        wood,
        [1.49, 0.45, 0.075],
        &[[13.70, 11.655, 0.835]],
    );
    f.members(
        "outside brackets",
        steel,
        [0.065, 0.52, 0.07],
        &[[13.18, 12.38, 0.765], [14.22, 12.38, 0.765]],
    );
    f.members(
        "inside brackets",
        steel,
        [0.065, 0.43, 0.07],
        &[[13.18, 11.665, 0.765], [14.22, 11.665, 0.765]],
    );
    f.members(
        "outer bracket plates",
        steel,
        [0.12, 0.03, 0.25],
        &[[13.18, 12.135, 0.585], [14.22, 12.135, 0.585]],
    );
    f.members(
        "inner bracket plates",
        steel,
        [0.12, 0.03, 0.25],
        &[[13.18, 11.865, 0.585], [14.22, 11.865, 0.585]],
    );
    Ok(())
}

fn listening_bay(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let inlay = a.material("Blue-grey linoleum", 1280., [121, 153, 150]);
    let host = m
        .floors
        .values()
        .find(|f| f.parameters.name == "Listening room floor")
        .ok_or_else(|| Error::Invalid("Missing hall floor".into()))?;
    let bay = rectangle(5.175, 6.20, 6.225, 7.65);
    let mut floor = host.parameters.clone();
    floor.holes.push(bay.clone());
    a.commands.push(Command::UpdateFloor {
        id: host.id(),
        parameters: floor,
    });
    a.layer(
        "Listening bay / subfloor",
        level,
        bay.clone(),
        vec![],
        material(m, "Honed aggregate")?,
        (-0.008, 0.232),
    );
    a.layer(
        "Listening bay / flush inlay",
        level,
        bay,
        vec![],
        inlay,
        (0., 0.008),
    );
    let mut revised = 0;
    for c in m
        .casework
        .values()
        .filter(|c| c.parameters.name.starts_with("Audience /"))
    {
        let mut q = c.parameters.clone();
        if !(5.4..5.8).contains(&q.center.x) || !(6.5..8.6).contains(&q.center.y) {
            continue;
        }
        if q.name == "Audience / seat" || q.name == "Audience / upholstered back" {
            let t = &m.casework_types[&q.type_id].parameters;
            q.type_id = joinery_type(
                a,
                &format!("Companion {}", q.name.split(" / ").last().unwrap()),
                [t.width, 1.18, t.height],
                t.material
                    .ok_or_else(|| Error::Invalid("Missing bench finish".into()))?,
            );
            q.center.y = 8.31;
        } else if q.name.starts_with("Audience / seat supports") {
            q.center.y = if q.center.y < 7.55 { 7.86 } else { 8.76 };
        } else {
            continue;
        }
        a.commands.push(Command::UpdateCasework {
            id: c.id(),
            parameters: q,
        });
        revised += 1;
    }
    ensure(
        revised == 4,
        "Expected one bench, back and two supports at the listening bay",
    )
}

fn boardwalk(a: &mut Assembly, m: &Model, ground: Id) -> Result<()> {
    let flight = m
        .ramps
        .values()
        .find(|r| r.parameters.name == "Inclined boardwalk")
        .ok_or_else(|| Error::Invalid("Missing boardwalk flight".into()))?;
    let q = &flight.parameters;
    let wood = material(m, "Douglas fir")?;
    let steel = material(m, "Pine green enamel")?;
    let stone = material(m, "Granite")?;
    let run = q.end.x - q.start.x;
    let rise = m.levels[&q.upper_level].parameters.elevation
        - m.levels[&q.lower_level].parameters.elevation;
    let plane = RoofPlane {
        level: ground,
        origin: q.start,
        elevation: -q.structural_thickness,
        gradient: p(rise / run, 0.),
    };
    for (i, y) in [-2.13, -0.87].into_iter().enumerate() {
        plane.panel(
            a,
            &format!("Boardwalk / edge stringer {}", i + 1),
            wood,
            [0., y - 0.065, 12., y + 0.065],
            vec![],
            (0., 0.18),
        );
    }
    // The fourth support lines up with the fifth intermediate rail upright.
    for (i, x) in [0.18, 2.52, 4.86, 7.485, 9.54, 11.82]
        .into_iter()
        .enumerate()
    {
        plane.panel(
            a,
            &format!("Boardwalk / crosshead {}", i + 1),
            steel,
            [x - 0.08, -2.30, x + 0.08, -0.70],
            vec![],
            (-0.18, 0.12),
        );
        let top = plane.height(x, -1.5) - 0.30;
        for (side, y) in [("south", -2.13), ("north", -0.87)] {
            rectangular_post(
                a,
                ground,
                format!("Boardwalk / {side} pile {}", i + 1),
                p(x, y),
                [0.15, 0.18, top + 0.76],
                -0.76,
                stone,
            );
        }
    }
    Ok(())
}

fn proofs(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let maple = material(m, "Maple")?;
    let paper = a.material("Warm cotton paper", 780., [244, 227, 195]);
    let ochre = a.material("Saffron ink", 1000., [224, 159, 57]);
    let blue = a.material("Prussian blue ink", 1000., [44, 87, 114]);
    let overprint = a.material("Green overprint", 1000., [74, 115, 87]);
    let mut f = Fittings {
        a,
        level,
        bay: "Registration proofs",
    };
    let xs = [9.45, 11.38, 13.55];
    let at = |y, z| xs.map(|x| [x, y, z]);
    f.members("maple frame", maple, [1.16, 0.062, 1.43], &at(3.649, 1.13));
    f.members("paper", paper, [1.055, 0.016, 1.315], &at(3.610, 1.185));
    // The three sheets display the first plate, the second plate and their overprint.
    f.members(
        "first plate",
        ochre,
        [0.56, 0.006, 0.83],
        &[[xs[0] - 0.102, 3.599, 1.49], [xs[2] - 0.102, 3.599, 1.49]],
    );
    f.members(
        "second plate",
        blue,
        [0.57, 0.006, 0.38],
        &[[xs[1] + 0.105, 3.599, 1.60], [xs[2] + 0.105, 3.593, 1.60]],
    );
    f.members(
        "registered overlap",
        overprint,
        [0.3575, 0.006, 0.38],
        &[[xs[2] - 0.00075, 3.587, 1.60]],
    );
    Ok(())
}

fn stage_lining(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let wood = material(m, "Oiled cherry")?;
    let felt = material(m, "Indigo felt")?;
    let slats: Vec<_> = m
        .casework
        .values()
        .filter(|c| c.parameters.name == "Stage / cherry slat")
        .collect();
    ensure(
        slats.len() == 18,
        "Expected the eighteen original stage battens",
    )?;
    for slat in slats {
        let mut q = slat.parameters.clone();
        q.center.x = 14.154;
        a.commands.push(Command::UpdateCasework {
            id: slat.id(),
            parameters: q,
        });
    }
    let mut f = Fittings {
        a,
        level,
        bay: "Stage lining",
    };
    f.members(
        "horizontal cleat",
        wood,
        [0.026, 7.44, 0.09],
        &[
            [14.267, 5.42, 0.28],
            [14.267, 5.42, 1.67],
            [14.267, 5.42, 3.17],
        ],
    );
    f.members(
        "felt backing panel",
        felt,
        [0.050, 2.47, 3.10],
        &[
            [14.229, 2.938, 0.18],
            [14.229, 5.42, 0.18],
            [14.229, 7.902, 0.18],
        ],
    );
    Ok(())
}

fn field_atlas(a: &mut Assembly, m: &Model, _ground: Id) -> Result<()> {
    let level = map_level(m)?;
    let wood = material(m, "Douglas fir")?;
    let metal = material(m, "Pine green enamel")?;
    let brass = a.material("Brushed brass", 8400., [194, 154, 89]);
    let desk = RoofPlane {
        level,
        origin: p(5.02, 0.),
        elevation: 1.04,
        gradient: p(-0.36, 0.),
    };
    desk.panel(
        a,
        "Field atlas / reading rail",
        wood,
        [5.02, 2.46, 5.60, 5.52],
        vec![],
        (0., 0.07),
    );
    for (i, y) in [2.65, 5.33].into_iter().enumerate() {
        rectangular_post(
            a,
            level,
            format!("Field atlas / pedestal {}", i + 1),
            p(5.34, y),
            [0.14, 0.19, desk.height(5.34, y) - 0.07],
            0.,
            metal,
        );
    }
    for i in 0..3 {
        let y = 2.55 + f64::from(i) * 0.98;
        desk.panel(
            a,
            &format!("Field atlas / plate {}", i + 1),
            brass,
            [5.055, y, 5.565, y + 0.92],
            vec![],
            (0.012, 0.012),
        );
        for j in 0..3 {
            let u = 5.10 + f64::from(j) * 0.103;
            let bend = 0.04 + f64::from(i) * 0.027;
            let pts = [
                (u, y + 0.06),
                (u + bend, y + 0.31),
                (u + 0.015, y + 0.61),
                (u + 0.085, y + 0.86),
            ];
            // Both sides of the ridge follow the same polyline and the desk pitch.
            let outline = pts
                .iter()
                .map(|(x, y)| p(*x, *y))
                .chain(pts.iter().rev().map(|(x, y)| p(x + 0.014, *y)))
                .collect();
            desk.polygon(
                a,
                &format!("Field atlas / relief {}.{}", i + 1, j + 1),
                metal,
                outline,
                vec![],
                (0.022, 0.010),
            );
        }
    }
    let mut f = Fittings {
        a,
        level,
        bay: "Field terrace",
    };
    f.members(
        "rest seat",
        wood,
        [1.48, 0.39, 0.075],
        &[[6.85, 5.65, 0.405]],
    );
    f.members(
        "seat leg",
        metal,
        [0.10, 0.33, 0.405],
        &[[6.26, 5.65, 0.], [7.44, 5.65, 0.]],
    );
    Ok(())
}

fn drying_rack(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let steel = material(m, "Ink green steel")?;
    let wood = material(m, "Maple")?;
    let mut f = Fittings {
        a,
        level,
        bay: "Drying rack",
    };
    let (x, y) = (11.52, 5.0);
    let mut feet = vec![];
    for dx in [-0.76, 0.76] {
        for dy in [-0.44, 0.44] {
            feet.push([x + dx, y + dy, 0.]);
        }
    }
    f.members("frame standard", steel, [0.05, 0.05, 1.62], &feet);
    let mut rails = vec![];
    let mut slats = vec![];
    let mut pulls = vec![];
    for i in 0..6 {
        let z = 0.18 + f64::from(i) * 0.25;
        for dy in [-0.44, 0.44] {
            rails.push([x, y + dy, z]);
        }
        for j in 0..9 {
            slats.push([x - 0.64 + f64::from(j) * 0.16, y, z + 0.052]);
        }
        pulls.push([x, y - 0.47, z + 0.052]);
    }
    f.members("tray bearer", steel, [1.52, 0.046, 0.052], &rails);
    f.members("maple slat", wood, [0.083, 0.90, 0.034], &slats);
    f.members("front lip", wood, [1.47, 0.04, 0.053], &pulls);
    Ok(())
}

fn mix_desk(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let wood = material(m, "Oiled cherry")?;
    let steel = material(m, "Graphite steel")?;
    let felt = material(m, "Indigo felt")?;
    let mut f = Fittings {
        a,
        level,
        bay: "Mix desk",
    };
    f.members(
        "operator worktop",
        wood,
        [0.68, 1.68, 0.08],
        &[[4.72, 2.42, 0.76]],
    );
    f.members(
        "rack cabinet",
        steel,
        [0.54, 0.45, 0.76],
        &[[4.75, 1.88, 0.]],
    );
    f.members("end leg", steel, [0.53, 0.075, 0.76], &[[4.72, 3.15, 0.]]);
    f.members("console", steel, [0.45, 0.78, 0.085], &[[4.69, 2.51, 0.84]]);
    let channels: Vec<_> = (0..8)
        .map(|i| [4.68, 2.21 + f64::from(i) * 0.085, 0.925])
        .collect();
    f.members("channel strip", felt, [0.29, 0.037, 0.012], &channels);
    f.members(
        "monitor enclosure",
        steel,
        [0.21, 0.16, 0.23],
        &[[4.88, 1.81, 0.84], [4.88, 3.04, 0.84]],
    );
    Ok(())
}

fn shelter(a: &mut Assembly, m: &Model, _ground: Id) -> Result<()> {
    let level = map_level(m)?;
    let wood = material(m, "Douglas fir")?;
    let copper = material(m, "Weathered copper")?;
    let pitch = RoofPlane {
        level,
        origin: p(4.56, 0.),
        elevation: 2.52,
        gradient: p(0.105, 0.),
    };
    pitch.panel(
        a,
        "Terrace shelter / copper roof",
        copper,
        [4.54, 1.63, 7.94, 6.33],
        vec![],
        (0., 0.09),
    );
    for (i, y) in [2.14, 5.83].into_iter().enumerate() {
        let h = pitch.height(5.08, y) - 0.09 - 0.12 - 0.19;
        rectangular_post(
            a,
            level,
            format!("Terrace shelter / larch post {}", i + 1),
            p(5.08, y),
            [0.14, 0.14, h],
            0.,
            wood,
        );
    }
    let mut f = Fittings {
        a,
        level,
        bay: "Terrace shelter",
    };
    f.members(
        "outer beam",
        wood,
        [0.15, 4.36, 0.19],
        &[[5.08, 3.98, pitch.height(5.08, 0.) - 0.40]],
    );
    f.members(
        "wall ledger",
        wood,
        [0.12, 4.36, 0.19],
        &[[7.82, 3.98, pitch.height(7.82, 0.) - 0.40]],
    );
    for (i, y) in [1.92, 2.95, 3.98, 5.01, 6.04].into_iter().enumerate() {
        pitch.panel(
            f.a,
            &format!("Terrace shelter / rafter {}", i + 1),
            wood,
            [4.66, y - 0.045, 7.88, y + 0.045],
            vec![],
            (-0.09, 0.12),
        );
    }
    Ok(())
}

fn receiving(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let steel = material(m, "Ink green steel")?;
    let zinc = material(m, "Patinated zinc")?;
    a.layer(
        "Receiving / trolley apron",
        level,
        rectangle(12.8, 12.12, 17.95, 15.12),
        vec![],
        material(m, "Honed aggregate")?,
        (-0.015, 0.16),
    );
    let canopy = RoofPlane {
        level,
        origin: p(12.5, 12.0),
        elevation: 3.40,
        gradient: p(0., -0.055),
    };
    canopy.panel(
        a,
        "Receiving / zinc awning",
        zinc,
        [12.58, 12.10, 18.05, 15.18],
        vec![],
        (0., 0.12),
    );
    let beam_top = canopy.height(12.95, 14.80) - 0.12;
    for (i, x) in [12.96, 17.68].into_iter().enumerate() {
        rectangular_post(
            a,
            level,
            format!("Receiving / corner post {}", i + 1),
            p(x, 14.80),
            [0.12, 0.12, beam_top - 0.18 + 0.015],
            -0.015,
            steel,
        );
    }
    let mut f = Fittings {
        a,
        level,
        bay: "Receiving",
    };
    f.members(
        "outer beam",
        steel,
        [4.86, 0.14, 0.18],
        &[[15.32, 14.80, beam_top - 0.18]],
    );
    f.members(
        "wall ledger",
        steel,
        [5.37, 0.10, 0.15],
        &[[15.32, 12.15, canopy.height(15.32, 12.15) - 0.27]],
    );
    Ok(())
}

fn stage_access(a: &mut Assembly, m: &Model, ground: Id) -> Result<()> {
    let timber = material(m, "Oiled cherry")?;
    let upper = Level::new(
        "core.level",
        LevelParams {
            name: "Stage deck".into(),
            elevation: 0.18,
            building: m.levels[&ground].parameters.building,
        },
    );
    let level = upper.id();
    a.commands.push(Command::AddLevel(upper));
    a.commands.push(Command::AddRamp(Ramp::new(
        "core.ramp",
        RampParams {
            name: "Stage / side incline".into(),
            lower_level: ground,
            upper_level: level,
            start: p(9.35, 0.95),
            end: p(12.05, 0.95),
            width: 1.34,
            structural_thickness: 0.075,
            material: Some(timber),
        },
    )));
    a.layer(
        "Stage / turning platform",
        level,
        rectangle(12.05, 0.22, 14.25, 1.65),
        vec![],
        timber,
        (0., 0.18),
    );
    Ok(())
}

fn terrace(a: &mut Assembly, m: &Model, ground: Id) -> Result<()> {
    let level = map_level(m)?;
    let timber = material(m, "Douglas fir")?;
    let steel = material(m, "Pine green enamel")?;
    let granite = material(m, "Granite")?;
    let wall = m
        .walls
        .values()
        .find(|w| w.parameters.name == "West end")
        .ok_or_else(|| Error::Invalid("Missing west end".into()))?;
    let door = m
        .opening_types
        .values()
        .find(|t| t.parameters.name == "Flush service door")
        .ok_or_else(|| Error::Invalid("Missing terrace door type".into()))?;
    a.opening(
        "Field terrace door",
        wall.id(),
        0.22,
        door.id(),
        OpeningState::Default,
    );
    a.layer(
        "Field terrace / deck",
        level,
        rectangle(4.88, 1.88, 7.88, 6.08),
        vec![],
        timber,
        (0., 0.19),
    );
    for (i, (x, y)) in [(5.07, 2.08), (5.07, 5.88), (7.61, 2.08), (7.61, 5.88)]
        .into_iter()
        .enumerate()
    {
        rectangular_post(
            a,
            ground,
            format!("Field terrace / pier {}", i + 1),
            p(x, y),
            [0.26, 0.30, 0.54],
            -0.13,
            granite,
        );
    }
    let mut f = Fittings {
        a,
        level,
        bay: "Field terrace",
    };
    f.members(
        "west rail",
        steel,
        [0.07, 4.12, 0.065],
        &[[4.95, 3.98, 0.97]],
    );
    f.members(
        "end rail",
        steel,
        [2.88, 0.07, 0.065],
        &[[6.39, 1.95, 0.97], [6.39, 6.01, 0.97]],
    );
    let mut posts = vec![];
    for y in [1.95, 3.30, 4.66, 6.01] {
        posts.push([4.95, y, 0.]);
    }
    for y in [1.95, 6.01] {
        for x in [6.39, 7.80] {
            posts.push([x, y, 0.]);
        }
    }
    f.members("guard upright", steel, [0.065, 0.065, 0.97], &posts);
    Ok(())
}
