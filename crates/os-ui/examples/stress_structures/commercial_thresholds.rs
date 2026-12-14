use super::*;
use early_studies::{apply_assembly, material, rectangular_post};
use fittings::Fittings;
use os_core::Error;

pub(super) mod application;
pub(super) mod craft;
mod warehouse_floors;
mod warehouse_yards;
mod workrooms;

pub(super) struct Detail {
    pub(super) name: &'static str,
    ends: [Point2; 2],
    heights: [f64; 2],
    build: fn(&mut Assembly, &Model, Id) -> Result<()>,
}

pub(super) fn details(title: &str) -> Option<[Detail; 2]> {
    if let Some(floor) = warehouse_floors::warehouse_detail(title) {
        return Some([floor, warehouse_yards::detail(title)?]);
    }
    Some([threshold(title)?, workrooms::detail(title)?])
}

pub(super) fn refine(editor: &mut Editor, [previous, latest]: [Detail; 2]) -> Result<()> {
    if !editor
        .document
        .model()
        .views
        .values()
        .any(|v| v.parameters.name == previous.name)
    {
        previous.apply(editor)?;
    }
    latest.apply(editor)
}

fn threshold(title: &str) -> Option<Detail> {
    Some(match title {
        "Hearth Lane Bakehouse" => Detail {
            name: "Street bread hatch",
            ends: [p(9.71, -1.88), p(9.71, 1.36)],
            heights: [-0.18, 3.70],
            build: bread_hatch,
        },
        "Spoke Yard Cycles" => Detail {
            name: "Wash rail and trench drain",
            ends: [p(8.16, -1.83), p(8.16, 0.60)],
            heights: [-0.19, 1.68],
            build: wash_bay,
        },
        "Fern Court Offices" => Detail {
            name: "Covered pin-up terrace",
            ends: [p(-0.25, 13.175), p(5.82, 13.175)],
            heights: [-0.20, 3.36],
            build: pinup_terrace,
        },
        _ => return None,
    })
}

impl Detail {
    pub(super) fn apply(&self, editor: &mut Editor) -> Result<()> {
        let m = editor.document.model();
        ensure(
            !m.views.values().any(|v| v.parameters.name == self.name),
            "This detail is already present",
        )?;
        let level = m
            .levels
            .values()
            .find(|v| v.parameters.name == "Ground")
            .ok_or_else(|| Error::Invalid("Missing ground level".into()))?
            .id();
        let mut a = Assembly::default();
        (self.build)(&mut a, m, level)?;
        apply_assembly(editor, self.name, a)?;
        editor.create_section_view(
            self.name,
            level,
            SectionViewSettings::new(self.ends[0], self.ends[1], self.heights[0], self.heights[1]),
        )?;
        Ok(())
    }
}

fn opening<'a>(m: &'a Model, name: &str) -> Result<&'a Opening> {
    m.openings
        .values()
        .find(|o| o.parameters.name == name)
        .ok_or_else(|| Error::Invalid(format!("Missing {name}")))
}

fn move_casework(a: &mut Assembly, item: &Casework, dx: f64, dy: f64) {
    let mut q = item.parameters.clone();
    q.center.x += dx;
    q.center.y += dy;
    a.commands.push(Command::UpdateCasework {
        id: item.id(),
        parameters: q,
    });
}

fn bread_hatch(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let bronze = material(m, "Dark bronze")?;
    let oak = material(m, "Oiled oak")?;
    let stone = material(m, "Honed aggregate")?;
    let glass = material(m, "Clear shop glass")?;
    let canvas = a.material("Saffron awning canvas", 520., [202, 153, 75]);
    let cream = a.material("Unbleached awning canvas", 520., [229, 216, 184]);
    let arch = opening(m, "East arch")?;
    let original = m
        .opening_types
        .values()
        .find(|t| t.parameters.name == "Round-headed shop light")
        .ok_or_else(|| Error::Invalid("Missing arched light type".into()))?;
    let mut fan = original.parameters.clone();
    fan.name = "Bread hatch / fixed fanlight".into();
    // Keep the full masonry cut and glaze only the segment above the spring line.
    fan.family.profile.retain(|p| p.y >= 0.55);
    let ty = OpeningType::new("core.opening_type", fan);
    let mut window = arch.parameters.clone();
    window.definition = OpeningDefinition::Typed { type_id: ty.id() };
    a.commands.push(Command::AddOpeningType(ty));
    a.commands.push(Command::UpdateOpening {
        id: arch.id(),
        parameters: window,
    });
    let bar = m
        .casework
        .values()
        .find(|c| c.parameters.name == "Shopfront / arch mullion 9.05")
        .ok_or_else(|| Error::Invalid("Missing east arch mullion".into()))?;
    let mut q = bar.parameters.clone();
    q.base_offset = 2.027;
    q.type_id = joinery_type(
        a,
        "Bread hatch / fanlight mullion",
        [0.047, 0.070, 3.32 - q.base_offset],
        bronze,
    );
    a.commands.push(Command::UpdateCasework {
        id: bar.id(),
        parameters: q,
    });
    for item in m.casework.values().filter(|c| {
        matches!(
            c.parameters.name.as_str(),
            "Coffee tables / pedestal 3"
                | "Coffee tables / oak top 3"
                | "Coffee tables / stool 3 1"
                | "Coffee tables / stool 3 2"
        )
    }) {
        move_casework(a, item, -7.25, 2.81);
    }
    let pitch = RoofPlane {
        level,
        origin: p(9.05, -0.12),
        elevation: 3.50,
        gradient: p(0., 0.36),
    };
    let mut f = Fittings {
        a,
        level,
        bay: "Bread hatch",
    };
    f.members("oak apron", oak, [2.68, 0.16, 0.58], &[[9.05, 0., 0.28]]);
    f.members(
        "serving counter",
        stone,
        [2.86, 0.82, 0.06],
        &[[9.05, 0.005, 0.86]],
    );
    f.members(
        "counter bracket",
        bronze,
        [0.075, 0.61, 0.085],
        &[
            [7.85, 0.005, 0.775],
            [9.05, 0.005, 0.775],
            [10.25, 0.005, 0.775],
        ],
    );
    // The lower sashes park on parallel tracks at the left jamb.
    for (label, x, y) in [("outer sash", 8.375, -0.091), ("parked sash", 8.415, 0.013)] {
        f.members(
            &format!("{label} stile"),
            bronze,
            [0.042, 0.046, 1.01],
            &[[x - 0.646, y, 0.947], [x + 0.646, y, 0.947]],
        );
        f.members(
            &format!("{label} rail"),
            bronze,
            [1.25, 0.046, 0.040],
            &[[x, y, 0.947], [x, y, 1.917]],
        );
        f.members(
            &format!("{label} glass"),
            glass,
            [1.25, 0.018, 0.93],
            &[[x, y, 0.987]],
        );
    }
    f.members(
        "sash track",
        bronze,
        [2.67, 0.15, 0.027],
        &[[9.05, -0.04, 0.92], [9.05, -0.04, 1.953]],
    );
    f.members(
        "closing jamb",
        bronze,
        [0.038, 0.15, 1.006],
        &[[10.366, -0.04, 0.947]],
    );
    for i in 0..9 {
        let x = 7.475 + f64::from(i) * 0.35;
        let cloth = if i % 2 == 0 { canvas } else { cream };
        pitch.panel(
            f.a,
            &format!("Bread hatch / canopy stripe {}", i + 1),
            cloth,
            [x, -1.47, x + 0.35, -0.12],
            vec![],
            (0., 0.026),
        );
        f.members(
            &format!("valance {}", i + 1),
            cloth,
            [0.35, 0.028, 0.16],
            &[[x + 0.175, -1.456, pitch.height(x, -1.47) - 0.186]],
        );
    }
    for (i, x) in [7.51, 10.59].into_iter().enumerate() {
        pitch.panel(
            f.a,
            &format!("Bread hatch / arm {}", i + 1),
            bronze,
            [x - 0.031, -1.47, x + 0.031, -0.12],
            vec![],
            (-0.026, 0.065),
        );
        let brace = RoofPlane {
            level,
            origin: p(x, -1.38),
            elevation: pitch.height(x, -1.38) - 0.091,
            gradient: p(0., -0.42),
        };
        brace.panel(
            f.a,
            &format!("Bread hatch / knee brace {}", i + 1),
            bronze,
            [x - 0.022, -1.38, x + 0.022, -0.12],
            vec![],
            (0., 0.046),
        );
    }
    f.members(
        "front rail",
        bronze,
        [3.15, 0.045, 0.045],
        &[[9.05, -1.44, pitch.height(9.05, -1.44) - 0.071]],
    );
    Ok(())
}

fn wash_bay(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let concrete = material(m, "Yard concrete")?;
    let zinc = material(m, "Galvanized sheet")?;
    let steel = material(m, "Graphite steel")?;
    let yellow = material(m, "Ochre enamel")?;
    let blue = material(m, "Petrol-blue steel")?;
    let yard = m
        .floors
        .values()
        .find(|f| f.parameters.name == "Service yard")
        .ok_or_else(|| Error::Invalid("Missing service yard".into()))?;
    let outer = rectangle(6.10, -1.52, 9.00, 0.28);
    let trench = rectangle(6.58, -0.72, 8.52, -0.52);
    let mut slab = yard.parameters.clone();
    let rim = slab.top_offset;
    slab.holes.push(outer.clone());
    a.commands.push(Command::UpdateFloor {
        id: yard.id(),
        parameters: slab,
    });
    // Each face meets the original slab flush and falls 18 mm to the same grate.
    for (i, gradient) in [
        p(0., -0.018 / 0.80),
        p(0.018 / 0.48, 0.),
        p(0., 0.018 / 0.80),
        p(-0.018 / 0.48, 0.),
    ]
    .into_iter()
    .enumerate()
    {
        let next = (i + 1) % 4;
        let plane = RoofPlane {
            level,
            origin: outer[i],
            elevation: rim,
            gradient,
        };
        plane.polygon(
            a,
            &format!("Wash bay / concrete fall {}", i + 1),
            concrete,
            vec![outer[i], outer[next], trench[next], trench[i]],
            vec![],
            (0., 0.135),
        );
    }
    a.layer(
        "Wash bay / drain channel",
        level,
        trench.clone(),
        vec![rectangle(6.605, -0.70, 8.495, -0.54)],
        steel,
        (rim - 0.024, 0.105),
    );
    let outlet = |radius: f64| -> Vec<Point2> {
        (0..16)
            .map(|i| {
                let angle = f64::from(i) * std::f64::consts::TAU / 16.0;
                p(8.41 + radius * angle.cos(), -0.62 + radius * angle.sin())
            })
            .collect()
    };
    a.layer(
        "Wash bay / channel invert",
        level,
        rectangle(6.605, -0.70, 8.495, -0.54),
        vec![outlet(0.045)],
        steel,
        (rim - 0.113, 0.016),
    );
    a.layer(
        "Wash bay / drain sleeve",
        level,
        outlet(0.052),
        vec![outlet(0.045)],
        zinc,
        (rim - 0.129, 0.16),
    );
    let mut f = Fittings {
        a,
        level,
        bay: "Wash bay",
    };
    let bars: Vec<_> = (0..32)
        .map(|i| [6.58 + (f64::from(i) + 0.5) * 1.94 / 32., -0.62, rim - 0.024])
        .collect();
    f.members("grate bar", zinc, [0.048, 0.20, 0.006], &bars);
    f.members(
        "screen post",
        yellow,
        [0.075, 0.075, 1.35],
        &[[6.23, -1.455, -0.034], [8.87, -1.455, -0.034]],
    );
    f.members(
        "screen rail",
        yellow,
        [2.565, 0.065, 0.057],
        &[[7.55, -1.455, 0.22], [7.55, -1.455, 1.24]],
    );
    f.members(
        "splash panel",
        blue,
        [2.565, 0.036, 0.963],
        &[[7.55, -1.455, 0.277]],
    );
    f.members(
        "leaning rail foot",
        steel,
        [0.17, 0.18, 0.047],
        &[[6.55, -1.06, -0.035], [8.16, -1.06, -0.035]],
    );
    f.members(
        "leaning rail leg",
        yellow,
        [0.057, 0.057, 0.79],
        &[[6.55, -1.06, 0.012], [8.16, -1.06, 0.012]],
    );
    f.members(
        "leaning rail",
        yellow,
        [1.667, 0.057, 0.057],
        &[[7.355, -1.06, 0.802]],
    );
    f.members(
        "water riser",
        zinc,
        [0.044, 0.044, 1.12],
        &[[8.62, -1.34, -0.026]],
    );
    f.members("tap", zinc, [0.044, 0.19, 0.042], &[[8.62, -1.267, 1.052]]);
    f.members(
        "tap handle",
        yellow,
        [0.105, 0.035, 0.028],
        &[[8.62, -1.255, 1.094]],
    );
    f.members(
        "filler spout",
        zinc,
        [0.044, 0.044, 0.073],
        &[[8.62, -1.194, 0.979]],
    );
    Ok(())
}

fn pinup_terrace(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let ash = material(m, "Thermally treated ash")?;
    let green = material(m, "Deep green steel")?;
    let stone = material(m, "Honed aggregate")?;
    let glass = material(m, "Clear shop glass")?;
    let board = a.material("Exterior cork facing", 260., [177, 141, 88]);
    let old = opening(m, "West garden light")?;
    let doors = m
        .opening_types
        .values()
        .find(|o| o.parameters.name == "Paired glazed entrance")
        .ok_or_else(|| Error::Invalid("Missing paired entrance type".into()))?;
    let mut q = old.parameters.clone();
    q.name = "Meeting terrace doors".into();
    q.offset = 3.64;
    q.definition = OpeningDefinition::Typed {
        type_id: doors.id(),
    };
    a.commands.push(Command::UpdateOpening {
        id: old.id(),
        parameters: q,
    });
    a.commands.push(Command::SetOpeningMark {
        id: old.id(),
        mark: Some("Meeting terrace doors".into()),
    });
    for c in m
        .casework
        .values()
        .filter(|c| c.parameters.name.starts_with("Meeting room / "))
    {
        move_casework(a, c, -0.24, 0.0);
    }
    a.layer(
        "Pin-up terrace / paving",
        level,
        rectangle(-0.12, 11.52, 5.62, 14.86),
        vec![],
        stone,
        (-0.012, 0.18),
    );
    let pitch = RoofPlane {
        level,
        origin: p(0., 11.52),
        elevation: 3.09,
        gradient: p(0., -0.095),
    };
    let axes = [-0.035, 1.365, 2.765, 4.165, 5.565];
    for (i, &x) in axes.iter().enumerate() {
        pitch.panel(
            a,
            &format!("Pin-up terrace / glazing bar {}", i + 1),
            green,
            [x - 0.035, 11.52, x + 0.035, 14.80],
            vec![],
            (0.0, 0.095),
        );
    }
    for (i, pair) in axes.windows(2).enumerate() {
        pitch.panel(
            a,
            &format!("Pin-up terrace / glass bay {}", i + 1),
            glass,
            [pair[0] + 0.035, 11.52, pair[1] - 0.035, 14.80],
            vec![],
            (-0.012, 0.024),
        );
    }
    let mut f = Fittings {
        a,
        level,
        bay: "Pin-up terrace",
    };
    for (label, y) in [("garden beam", 14.57), ("wall ledger", 11.59)] {
        f.members(
            label,
            ash,
            [5.67, 0.14, 0.18],
            &[[2.765, y, pitch.height(0., y) - 0.275]],
        );
    }
    let base = -0.012;
    for (i, x) in [0.09, 2.765, 5.44].into_iter().enumerate() {
        rectangular_post(
            f.a,
            level,
            format!("Pin-up terrace / garden post {}", i + 1),
            p(x, 14.57),
            [0.105, 0.105, pitch.height(x, 14.57) - 0.275 - base],
            base,
            green,
        );
    }
    f.members(
        "pinboard standard",
        ash,
        [0.095, 0.095, 2.17],
        &[[0.34, 11.85, base], [0.34, 14.47, base]],
    );
    f.members(
        "board frame",
        ash,
        [0.085, 2.525, 0.08],
        &[[0.34, 13.16, 0.91], [0.34, 13.16, 2.055]],
    );
    f.members(
        "panel backing stud",
        ash,
        [0.08, 0.095, 2.07],
        &[[0.2565, 13.16, base]],
    );
    f.members(
        "panel back",
        green,
        [0.045, 2.525, 1.065],
        &[[0.319, 13.16, 0.99]],
    );
    f.members(
        "cork panel",
        board,
        [0.032, 1.249, 1.065],
        &[[0.3575, 12.525, 0.99], [0.3575, 13.795, 0.99]],
    );
    f.members(
        "pin-up ledge",
        ash,
        [0.33, 2.72, 0.055],
        &[[0.51, 13.16, 0.855]],
    );
    f.members(
        "ledge bracket",
        green,
        [0.31, 0.042, 0.075],
        &[[0.49, 11.85, 0.78], [0.49, 14.47, 0.78]],
    );
    f.members(
        "middle ledge bracket",
        green,
        [0.32, 0.045, 0.075],
        &[[0.4565, 13.16, 0.78]],
    );
    Ok(())
}
