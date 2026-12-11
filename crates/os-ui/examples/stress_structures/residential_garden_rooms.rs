use super::*;
use early_studies::{apply_assembly, material, rectangular_post};
use fittings::Fittings;
use os_core::Error;

mod indoor_rooms;

const PORCH: &str = "Cloth porch and drying rack";
const TERRACE: &str = "Garden table and planted seat";
const STUDY: &str = "Writing window and copper hood";

type Builder = fn(&mut Assembly, &Model, Id) -> Result<()>;

struct Detail {
    name: &'static str,
    level: &'static str,
    endpoints: [Point2; 2],
    heights: [f64; 2],
    build: Builder,
}

fn detail(title: &str) -> Option<Detail> {
    Some(match title {
        "Loomlight House" => Detail {
            name: PORCH,
            level: "Ground",
            endpoints: [p(4.29, -2.88), p(4.29, 0.51)],
            heights: [-0.22, 3.09],
            build: cloth_porch,
        },
        "Corbel Garden House" => Detail {
            name: TERRACE,
            level: "Ground",
            endpoints: [p(13.31, -4.35), p(13.31, -0.48)],
            heights: [-0.24, 1.33],
            build: garden_terrace,
        },
        "Copper Kite House" => Detail {
            name: STUDY,
            level: "Upper floor",
            endpoints: [p(-1.29, 3.78), p(1.30, 3.78)],
            heights: [2.78, 5.91],
            build: writing_window,
        },
        _ => return None,
    })
}

pub(super) fn supports(title: &str) -> bool {
    detail(title).is_some()
}

pub(super) fn refine(editor: &mut Editor) -> Result<()> {
    let m = editor.document.model();
    let title = &m.project.parameters.name;
    let garden = detail(title)
        .ok_or_else(|| Error::Invalid("Expected a second-series residential study".into()))?;
    let indoor = indoor_rooms::detail(title)
        .ok_or_else(|| Error::Invalid("Missing interior study".into()))?;
    ensure(
        !m.views.values().any(|v| v.parameters.name == indoor.name),
        "The house already contains this interior refinement",
    )?;
    if !m.views.values().any(|v| v.parameters.name == garden.name) {
        apply_detail(editor, garden)?;
    }
    apply_detail(editor, indoor)
}

fn apply_detail(editor: &mut Editor, d: Detail) -> Result<()> {
    let m = editor.document.model();
    let level = m
        .levels
        .values()
        .find(|l| l.parameters.name == d.level)
        .ok_or_else(|| Error::Invalid(format!("Missing {} level", d.level)))?
        .id();
    let mut a = Assembly::default();
    (d.build)(&mut a, m, level)?;
    apply_assembly(editor, d.name, a)?;
    editor.create_section_view(
        d.name,
        level,
        SectionViewSettings::new(d.endpoints[0], d.endpoints[1], d.heights[0], d.heights[1]),
    )?;
    Ok(())
}

fn cloth_porch(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let steel = material(m, "Graphite joinery")?;
    let ash = material(m, "Waxed ash")?;
    let glass = material(m, "Clear window glass")?;
    let stone = material(m, "Honed limestone")?;
    a.layer(
        "Cloth porch / apron extension",
        level,
        rectangle(0.50, -2.65, 5.04, -1.72),
        vec![],
        stone,
        (-0.025, 0.14),
    );
    let pitch = RoofPlane {
        level,
        origin: p(0.0, -0.12),
        elevation: 2.82,
        gradient: p(0.0, 0.075),
    };
    let stations = [0.66, 1.71, 2.76, 3.81, 4.86];
    for (i, x) in stations.iter().enumerate() {
        pitch.panel(
            a,
            &format!("Cloth porch / glazing bar {}", i + 1),
            steel,
            [x - 0.035, -2.52, x + 0.035, -0.12],
            vec![],
            (0.0, 0.115),
        );
    }
    for (i, w) in stations.windows(2).enumerate() {
        pitch.panel(
            a,
            &format!("Cloth porch / glass light {}", i + 1),
            glass,
            [w[0] + 0.035, -2.52, w[1] - 0.035, -0.12],
            vec![],
            (-0.012, 0.025),
        );
    }
    let front_y = -2.38;
    let front_top = pitch.height(0., front_y) - 0.115;
    for (i, x) in [0.70, 4.82].into_iter().enumerate() {
        rectangular_post(
            a,
            level,
            format!("Cloth porch / lane post {}", i + 1),
            p(x, front_y),
            [0.085, 0.085, front_top - 0.14 + 0.025],
            -0.025,
            steel,
        );
    }
    let mut f = Fittings {
        a,
        level,
        bay: "Cloth porch",
    };
    f.members(
        "lane beam",
        steel,
        [4.27, 0.10, 0.14],
        &[[2.76, front_y, front_top - 0.14]],
    );
    f.members(
        "wall ledger",
        steel,
        [4.27, 0.12, 0.14],
        &[[2.76, -0.18, pitch.height(0., -0.18) - 0.255]],
    );
    // The rack hangs beneath the two eastern glazing bars, beside the delivery opening.
    for (i, y) in [-2.12, -0.49].into_iter().enumerate() {
        let depth = pitch.height(0., y) - 0.115 - 2.02;
        f.members(
            &format!("rack hanger {}", i + 1),
            steel,
            [0.025, 0.025, depth],
            &[[3.81, y, 2.02], [4.86, y, 2.02]],
        );
    }
    f.members(
        "rack crossbar",
        steel,
        [1.10, 0.045, 0.05],
        &[[4.335, -2.12, 1.97], [4.335, -0.49, 1.97]],
    );
    f.members(
        "ash drying rail",
        ash,
        [0.042, 1.79, 0.045],
        &[
            [4.00, -1.305, 2.02],
            [4.29, -1.305, 2.02],
            [4.58, -1.305, 2.02],
        ],
    );
    Ok(())
}

fn garden_terrace(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let brick = material(m, "Garden brick")?;
    let oak = material(m, "Smoked oak")?;
    let bronze = material(m, "Dark bronze")?;
    let stone = material(m, "Honed limestone")?;
    let soil = a.material("Planting soil", 1450.0, [99, 82, 57]);
    a.layer(
        "Garden table / terrace",
        level,
        rectangle(10.18, -4.12, 15.24, -0.39),
        vec![],
        stone,
        (-0.04, 0.15),
    );
    for (name, [x0, y0, x1, y1]) in [
        ("west planter", [10.35, -3.96, 11.38, -3.01]),
        ("east planter", [14.58, -3.96, 15.12, -1.04]),
    ] {
        let inner = rectangle(x0 + 0.09, y0 + 0.09, x1 - 0.09, y1 - 0.09);
        a.layer(
            &format!("Garden table / {name}"),
            level,
            rectangle(x0, y0, x1, y1),
            vec![inner.clone()],
            brick,
            (0.47, 0.51),
        );
        a.layer(
            &format!("Garden table / {name} soil"),
            level,
            inner,
            vec![],
            soil,
            (0.39, 0.43),
        );
    }
    let mut f = Fittings {
        a,
        level,
        bay: "Garden table",
    };
    f.members(
        "bench pier",
        brick,
        [0.18, 0.44, 0.41],
        &[
            [11.53, -3.47, -0.04],
            [12.98, -3.47, -0.04],
            [14.43, -3.47, -0.04],
        ],
    );
    f.members(
        "seat board",
        oak,
        [3.20, 0.12, 0.055],
        &[-3.66, -3.53, -3.40, -3.27].map(|y| [12.98, y, 0.37]),
    );
    f.members(
        "back post",
        bronze,
        [0.04, 0.045, 0.83],
        &[
            [11.53, -3.75, -0.04],
            [12.98, -3.75, -0.04],
            [14.43, -3.75, -0.04],
        ],
    );
    f.members(
        "back slat",
        oak,
        [3.20, 0.04, 0.11],
        &[[12.98, -3.7075, 0.54], [12.98, -3.7075, 0.68]],
    );
    f.members(
        "trestle foot",
        bronze,
        [0.12, 0.63, 0.05],
        &[[11.97, -2.66, -0.04], [13.31, -2.66, -0.04]],
    );
    f.members(
        "trestle",
        bronze,
        [0.085, 0.46, 0.67],
        &[[11.97, -2.66, 0.01], [13.31, -2.66, 0.01]],
    );
    f.members(
        "tabletop",
        oak,
        [2.12, 0.83, 0.055],
        &[[12.64, -2.66, 0.68]],
    );
    f.members(
        "stool plinth",
        brick,
        [0.24, 0.25, 0.39],
        &[[11.97, -1.79, -0.04], [13.31, -1.79, -0.04]],
    );
    f.members(
        "stool seat",
        oak,
        [0.40, 0.40, 0.055],
        &[[11.97, -1.79, 0.35], [13.31, -1.79, 0.35]],
    );
    f.members(
        "espalier standard",
        oak,
        [0.065, 0.065, 1.66],
        &[[14.85, -3.73, -0.04], [14.85, -1.27, -0.04]],
    );
    f.members(
        "espalier wire",
        bronze,
        [0.013, 2.46, 0.013],
        &[
            [14.85, -2.50, 0.71],
            [14.85, -2.50, 1.00],
            [14.85, -2.50, 1.29],
            [14.85, -2.50, 1.58],
        ],
    );
    Ok(())
}

fn writing_window(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let larch = material(m, "Honey larch")?;
    let copper = material(m, "Weathered copper")?;
    let metal = material(m, "Patinated steel")?;
    let opening = m
        .openings
        .values()
        .find(|o| o.parameters.name == "Study casement")
        .ok_or_else(|| Error::Invalid("Missing study casement".into()))?;
    let mut q = opening.parameters.clone();
    q.offset = 4.04;
    q.width_override = Some(2.18);
    q.sill_override = Some(0.83);
    a.commands.push(Command::UpdateOpening {
        id: opening.id(),
        parameters: q,
    });
    let cover = RoofPlane {
        level,
        origin: p(-0.12, 0.0),
        elevation: 2.63,
        gradient: p(0.095, 0.0),
    };
    cover.panel(
        a,
        "Writing window / copper hood",
        copper,
        [-1.08, 2.42, -0.12, 5.14],
        vec![],
        (0.0, 0.075),
    );
    for (i, y) in [2.54, 5.02].into_iter().enumerate() {
        cover.panel(
            a,
            &format!("Writing window / outrigger {}", i + 1),
            larch,
            [-1.04, y - 0.055, -0.12, y + 0.055],
            vec![],
            (-0.075, 0.105),
        );
    }
    // These struts rise from the masonry to the two arms outside the operable leaves.
    let brace = RoofPlane {
        level,
        origin: p(-1.00, 0.0),
        elevation: cover.height(-1., 0.) - 0.180,
        gradient: p(-0.90, 0.),
    };
    for (i, y) in [2.505, 5.02].into_iter().enumerate() {
        brace.panel(
            a,
            &format!("Writing window / knee brace {}", i + 1),
            larch,
            [-1.00, y - 0.025, -0.12, y + 0.025],
            vec![],
            (0.0, 0.085),
        );
    }
    let mut f = Fittings {
        a,
        level,
        bay: "Writing window",
    };
    f.members(
        "screen sill",
        larch,
        [0.92, 0.13, 0.075],
        &[[-0.58, 2.575, 0.77]],
    );
    for (i, x) in [-0.985, -0.785, -0.585, -0.385, -0.185]
        .into_iter()
        .enumerate()
    {
        let top = cover.height(x, 0.) - 0.18;
        f.members(
            &format!("south fin {}", i + 1),
            larch,
            [0.042, 0.075, top - 0.845],
            &[[x, 2.568, 0.845]],
        );
    }
    f.members(
        "paper cabinet",
        larch,
        [0.65, 0.45, 0.73],
        &[[0.58, 4.58, 0.0]],
    );
    f.members(
        "drawer front",
        larch,
        [0.025, 0.44, 0.19],
        &[
            [0.9175, 4.58, 0.07],
            [0.9175, 4.58, 0.29],
            [0.9175, 4.58, 0.51],
        ],
    );
    f.members(
        "drawer pull",
        metal,
        [0.025, 0.12, 0.018],
        &[
            [0.9425, 4.58, 0.21],
            [0.9425, 4.58, 0.43],
            [0.9425, 4.58, 0.65],
        ],
    );
    Ok(())
}
