//! Final coordinated sections. The preceding view identifies an already developed study
//! so opening a published archive does not repeat the preceding design rounds.
use super::*;
use crate::public_spaces::oblique;
mod civic;
mod homes;
mod studios;
mod trade;

type Builder = fn(&mut Assembly, &Model, Id) -> Result<()>;

pub(crate) fn detail(title: &str) -> Option<(&'static str, Detail)> {
    let (previous, name, ends, heights, build): (_, _, _, _, Builder) = match title {
        "Tideline Rotunda" => (
            "West rooflight and chart shelf",
            "Chart shelf and compass rim",
            [p(-11.36, 0.), p(-10.38, 0.)],
            [0.65, 1.12],
            civic::rotunda,
        ),
        "Northlight Works" => (
            "Pattern drawers under the loft",
            "Flat file and paired runners",
            [p(2.17, 19.02), p(3.86, 19.02)],
            [-0.06, 1.05],
            civic::works,
        ),
        "Switchback Court" => (
            "West lookout shade frame",
            "Gallery pier and balcony bearing",
            [p(5.65, 4.75), p(7.78, 4.75)],
            [2.27, 3.86],
            civic::court,
        ),
        "Oculus Market" => (
            "Trading counter and glazed fold",
            "Packing shelf and stall back",
            [p(-4.93, -5.97), p(-4.93, -4.86)],
            [0.89, 1.91],
            civic::market,
        ),
        "Atlas Reading Rooms" => (
            "North light and window desk",
            "Map desk and paper stop",
            [p(1.57, 3.93), p(1.57, 5.15)],
            [0.57, 1.06],
            civic::atlas,
        ),
        "Contour Walk" => (
            "Map ledge and splayed view hood",
            "Rest bench and rising arm",
            [oblique(p(-11.88, -1.72)), oblique(p(-11.12, -1.72))],
            [2.29, 3.31],
            civic::walk,
        ),
        "Compass Mews" => (
            "Court shelter cross section",
            "Shared table and drawing rack",
            [p(-1.65, 0.), p(1.65, 0.)],
            [-0.12, 1.06],
            civic::mews,
        ),
        "Kiln Yard" => (
            "North rooflight section",
            "Glaze library and sample rails",
            [p(4.6, -5.42), p(4.6, -4.)],
            [-0.09, 1.02],
            civic::kiln,
        ),
        "Strata Lookout" => (
            "Upper bridge cross section",
            "Lift landing and pit return",
            [p(0., 6.86), p(0., 10.29)],
            [-0.86, 2.6],
            civic::lookout,
        ),
        "Reedbank House" => (
            "Breakfast booth and stool bays",
            "Canopy shoe and gravel margin",
            [p(-0.98, -2.01), p(0.29, -2.01)],
            [-0.24, 0.51],
            homes::reedbank,
        ),
        "Lantern Stair House" => (
            "Landing library and casement",
            "Landing shelves and book stops",
            [p(0.62, 10.03), p(2.34, 10.03)],
            [2.92, 4.78],
            homes::lantern,
        ),
        "Lime Court House" => (
            "Potting counter and trug",
            "Pergola post at kitchen doors",
            [p(8.34, 3.63), p(10.29, 3.63)],
            [-0.18, 2.88],
            homes::lime,
        ),
        "Loomlight House" => (
            "Dye trough and cutting table",
            "Yarn bays beside the loom",
            [p(4.87, 4.01), p(4.87, 7.68)],
            [-0.08, 1.86],
            homes::loom,
        ),
        "Corbel Garden House" => (
            "Rooflight over the bedroom passage",
            "Espalier and planter sockets",
            [p(14.85, -4.21), p(14.85, -0.8)],
            [-0.19, 1.84],
            homes::corbel,
        ),
        "Copper Kite House" => (
            "Pantry beneath the gallery stair",
            "Flush pantry hinge",
            [p(5.43, 4.934), p(5.87, 4.934)],
            [0.025, 0.39],
            homes::kite,
        ),
        "Hearth Lane Bakehouse" => (
            "Northlight and cooling trays",
            "Cooling rack and tray stops",
            [p(4.72, 7.62), p(5.9, 7.62)],
            [-0.06, 1.1],
            trade::hearth,
        ),
        "Spoke Yard Cycles" => (
            "Wheel bench and repair aisle",
            "Rim rail above the wheel jig",
            [p(10.78, 7.8), p(14.88, 7.8)],
            [0.64, 2.37],
            trade::spoke,
        ),
        "Fern Court Offices" => (
            "Materials room and focus desk",
            "Pinboard sill and chalk groove",
            [p(0.12, 11.85), p(0.86, 11.85)],
            [0.57, 1.34],
            trade::fern,
        ),
        "Quayline Transfer Shed" => (
            "Dispatch window and walking strip",
            "Dock rail and flush lane edge",
            [p(6.68, 1.16), p(8.07, 1.16)],
            [-0.14, 1.27],
            trade::quay,
        ),
        "Pomona Cold Store" => (
            "Wash bench and grading aisle",
            "Grading bench and crate shelf",
            [p(0.85, 9.46), p(0.85, 10.85)],
            [-0.07, 1.15],
            trade::pomona,
        ),
        "Rafter Row Timber Depot" => (
            "Daylit timber rack",
            "Sticker and rack stop",
            [p(7.95, -2.18), p(7.95, -0.17)],
            [0.18, 1.45],
            trade::rafter,
        ),
        "Fold Street Printworks" => (
            "Three registration proofs",
            "Print ledge and mounting cleat",
            [p(9.35, 3.18), p(9.35, 4.04)],
            [0.57, 1.34],
            studios::fold,
        ),
        "Stillwater Listening Room" => (
            "Listening position and mix desk",
            "Mixing console and cable trough",
            [p(4.83, 1.38), p(4.83, 3.48)],
            [-0.07, 1.34],
            studios::stillwater,
        ),
        "Cairn Loop Trailhead" => (
            "Boardwalk bearing and rail",
            "Field equipment and wet shelf",
            [p(15.53, 6.48), p(18.67, 6.48)],
            [0.45, 2.59],
            studios::cairn,
        ),
        "Spindle Hall Materials Exchange" => (
            "Rooflight sill to north pitch",
            "Material sorting and review bench",
            [p(8.32, 6.12), p(11.43, 6.12)],
            [-0.09, 1.14],
            studios::spindle,
        ),
        "Rill Court Classroom" => (
            "Bed overflow beneath the court edge",
            "Classroom water sample tray",
            [p(1.24, 8.6), p(3.98, 8.6)],
            [-0.09, 1.14],
            studios::rill,
        ),
        "Juniper Walk Apartments" => (
            "Garden valley outlet and rainhead",
            "Bedroom shelf below the garden light",
            [p(5.52, 7.56), p(5.52, 8.75)],
            [-0.08, 1.52],
            studios::juniper,
        ),
        _ => return None,
    };
    Some((
        previous,
        Detail {
            name,
            ends,
            heights,
            build,
        },
    ))
}

pub(crate) fn ready(m: &Model) -> bool {
    detail(&m.project.parameters.name)
        .is_some_and(|(previous, _)| m.views.values().any(|v| v.parameters.name == previous))
}

pub(crate) fn apply(editor: &mut Editor) -> Result<()> {
    let (_, d) = detail(&editor.document.model().project.parameters.name)
        .ok_or_else(|| Error::Invalid("Missing portfolio study".into()))?;
    d.apply(editor)
}

// Change the existing instances in place. Keep a common type for repeated members,
// splitting only when a particular run has a different span from its siblings.
fn refit(
    a: &mut Assembly,
    m: &Model,
    edit: impl Fn(&str, &mut CaseworkParams, &mut CaseworkTypeParams),
) {
    let mut runs = std::collections::BTreeMap::<Id, Vec<_>>::new();
    for item in m.casework.values() {
        let mut panel = item.parameters.clone();
        let mut size = m.casework_types[&panel.type_id].parameters.clone();
        edit(&item.parameters.name, &mut panel, &mut size);
        runs.entry(panel.type_id)
            .or_default()
            .push((item, panel, size));
    }
    for (id, parts) in runs {
        let original = &m.casework_types[&id].parameters;
        let mut sizes = Vec::new();
        if parts.iter().any(|(_, _, size)| size == original) {
            sizes.push((original.clone(), id));
        }
        for (item, mut panel, size) in parts {
            panel.type_id = if let Some((_, shared)) = sizes.iter().find(|(s, _)| *s == size) {
                *shared
            } else if sizes.is_empty() {
                a.commands.push(Command::UpdateCaseworkType {
                    id,
                    parameters: size.clone(),
                });
                sizes.push((size, id));
                id
            } else {
                let mut alternate = size.clone();
                alternate.name = format!("{} / fitted {}", original.name, sizes.len());
                let member = CaseworkType::new("core.casework_type", alternate);
                let shared = member.id();
                a.commands.push(Command::AddCaseworkType(member));
                sizes.push((size, shared));
                shared
            };
            if panel != item.parameters {
                a.commands.push(Command::UpdateCasework {
                    id: item.id(),
                    parameters: panel,
                });
            }
        }
    }
}

fn floor<'a>(m: &'a Model, name: &str) -> Result<&'a Floor> {
    m.floors
        .values()
        .find(|e| e.parameters.name == name)
        .ok_or_else(|| Error::Invalid(format!("Missing {name}")))
}

fn washstand(a: &mut Assembly, m: &Model) -> Result<()> {
    let rim = &floor(m, "Washroom / basin rim")?.parameters;
    let center = p(
        (rim.boundary[0].x + rim.boundary[2].x) * 0.5,
        (rim.boundary[0].y + rim.boundary[2].y) * 0.5,
    );
    let ceramic = material(m, "White ceramic")?;
    let mut f = Fittings {
        a,
        level: rim.level,
        bay: "Washroom",
    };
    f.members(
        "pedestal foot",
        ceramic,
        [0.28, 0.26, 0.065],
        &[[center.x, center.y, 0.]],
    );
    f.members(
        "basin pedestal",
        ceramic,
        [0.21, 0.19, rim.top_offset - rim.thickness - 0.065],
        &[[center.x, center.y, 0.065]],
    );
    Ok(())
}
