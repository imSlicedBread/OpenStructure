//! Experimental, restricted IFC4 wall exchange. Desktop availability is separately gated.
use os_core::{Error, Id, Point2, Result, ensure};
use os_model::{
    ClearanceEnd, DoorLeaves, LayerFunction, LiteSide, MaterialParams, Model, OpeningClearance,
    OpeningFamily, OpeningHostCut, OpeningKind, OpeningState, OpeningTypeParams, SideLite,
    WindowOperation, WindowPanePosition,
};

/// Restricted wall-subset desktop exchange passed independent viewer acceptance.
pub const AVAILABLE: bool = true;
pub const UNAVAILABLE_REASON: &str = "IFC exchange is disabled for this adapter. Use WallIfc for the supported IFC4 wall subset; see docs/ifc-roadmap.md.";
mod opening_accessories;
mod opening_lengths;
mod reader;
mod step;
mod writer;

use opening_accessories::{
    accessory_role_name, encode_opening_accessories, parse_accessory_role,
    split_opening_accessories,
};
use opening_lengths::{
    LENGTH_SET_NAME, OpeningLengthMetadata, decode_length_parameter_description,
    encode_length_parameter_description, encode_opening_length_bindings,
    split_opening_length_bindings,
};

const SIDELIGHT_CLASS: &str = "OpenStructure.Sidelight";
const PHASE_SET_NAME: &str = "OpenStructure_Phases";
const LIFECYCLE_SET_NAME: &str = "OpenStructure_ElementLifecycle";

fn flight_description(upper_level: Id, end: Point2, thickness: f64) -> String {
    format!(
        "OpenStructure.StraightFlight.v1;upper={};end={:?},{:?};thickness={thickness:?}",
        step::guid(upper_level),
        end.x,
        end.y,
    )
}

fn encode_railing_type(params: &os_model::StairRailingTypeParams) -> String {
    format!(
        "OpenStructure.StairRailingType.v1;{:?},{:?},{:?},{:?},{:?},{:?}",
        params.top_rail_height,
        params.top_rail_width,
        params.top_rail_depth,
        params.post_width,
        params.post_depth,
        params.max_post_spacing,
    )
}

fn decode_railing_type(
    text: &str,
    name: String,
    material: Option<Id>,
) -> Result<os_model::StairRailingTypeParams> {
    let dimensions = text
        .strip_prefix("OpenStructure.StairRailingType.v1;")
        .ok_or_else(|| step::bad("unsupported railing type description"))?;
    let fields = dimensions.splitn(7, ',').collect::<Vec<_>>();
    ensure(
        fields.len() == 6,
        "IFC: expected six railing type dimensions",
    )?;
    let mut dimensions = [0.; 6];
    for (value, field) in dimensions.iter_mut().zip(fields) {
        *value = field
            .parse::<f64>()
            .map_err(|_| step::bad("invalid railing type dimension"))?;
        ensure(
            value.is_finite() && field == format!("{value:?}"),
            "IFC: invalid railing type dimension",
        )?;
    }
    let [
        top_rail_height,
        top_rail_width,
        top_rail_depth,
        post_width,
        post_depth,
        max_post_spacing,
    ] = dimensions;
    let params = os_model::StairRailingTypeParams {
        name,
        top_rail_height,
        top_rail_width,
        top_rail_depth,
        post_width,
        post_depth,
        max_post_spacing,
        material,
    };
    params.validate()?;
    Ok(params)
}

fn railing_description(side: os_model::StairRailingSide) -> &'static str {
    match side {
        os_model::StairRailingSide::Left => "OpenStructure.StairRailing.v1;side=Left",
        os_model::StairRailingSide::Right => "OpenStructure.StairRailing.v1;side=Right",
    }
}

fn parse_railing_description(text: &str) -> Result<os_model::StairRailingSide> {
    for side in [
        os_model::StairRailingSide::Left,
        os_model::StairRailingSide::Right,
    ] {
        if text == railing_description(side) {
            return Ok(side);
        }
    }
    Err(step::bad("unsupported stair railing description"))
}

fn railing_meshes(
    params: &os_model::StairRailingParams,
    model: &Model,
) -> Result<Vec<os_geometry::Mesh>> {
    let mut members = os_geometry::railings::railing_geometry(params, model)?.members;
    let host = &model.stairs[&params.stair].parameters;
    let lower = model.levels[&host.lower_level].parameters.elevation;
    let run = host.run();
    let (ux, uy) = (
        (host.end.x - host.start.x) / run,
        (host.end.y - host.start.y) / run,
    );
    for member in &mut members {
        for vertex in &mut member.vertices {
            let x = vertex.x - host.start.x;
            let y = vertex.y - host.start.y;
            vertex.x = x * ux + y * uy;
            vertex.y = -x * uy + y * ux;
            vertex.z -= lower;
        }
    }
    Ok(members)
}

fn parse_flight_description(text: &str) -> Result<(Id, Point2, f64)> {
    fn coordinate(text: &str) -> Result<f64> {
        let value = text
            .parse::<f64>()
            .map_err(|_| step::bad("invalid flight dimension"))?;
        ensure(
            value.is_finite() && text == format!("{value:?}"),
            "IFC: invalid flight dimension",
        )?;
        Ok(value)
    }
    let (upper, geometry) = text
        .strip_prefix("OpenStructure.StraightFlight.v1;upper=")
        .and_then(|text| text.split_once(";end="))
        .ok_or_else(|| step::bad("invalid straight flight metadata"))?;
    let (end, thickness) = geometry
        .split_once(";thickness=")
        .ok_or_else(|| step::bad("missing flight thickness"))?;
    let (x, y) = end
        .split_once(',')
        .ok_or_else(|| step::bad("invalid flight end"))?;
    Ok((
        step::identity(upper)?,
        Point2::new(coordinate(x)?, coordinate(y)?),
        coordinate(thickness)?,
    ))
}

fn flight_outline(run: f64, rise: f64, thickness: f64, risers: Option<u32>) -> Vec<Point2> {
    let mut outline = vec![
        Point2::new(0., -thickness),
        Point2::new(run, rise - thickness),
        Point2::new(run, rise),
    ];
    if let Some(count) = risers {
        for i in (0..count).rev() {
            let x = run * (f64::from(i) / f64::from(count));
            outline.push(Point2::new(x, rise * (f64::from(i + 1) / f64::from(count))));
            outline.push(Point2::new(x, rise * (f64::from(i) / f64::from(count))));
        }
    } else {
        outline.push(Point2::new(0., 0.));
    }
    outline
}

fn phase_description(id: Id) -> String {
    format!("OpenStructure.Phase.v1;id={}", step::guid(id))
}

fn phase_reference_description(id: Id) -> String {
    format!("OpenStructure.PhaseRef.v1;id={}", step::guid(id))
}

fn parse_phase_id(text: &str, prefix: &str) -> Result<Id> {
    step::identity(
        text.strip_prefix(prefix)
            .ok_or_else(|| step::bad("invalid phase identity description"))?,
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GridAxisRelation {
    Parallel,
    Perpendicular,
    Oblique,
}

fn grid_axis_relation(a: Point2, b: Point2, c: Point2, d: Point2) -> GridAxisRelation {
    let direction = |start: Point2, end: Point2| {
        let (x, y) = (end.x - start.x, end.y - start.y);
        let length = x.hypot(y);
        (x / length, y / length)
    };
    let (ax, ay) = direction(a, b);
    let (bx, by) = direction(c, d);
    if (ax * by - ay * bx).abs() <= 1e-8 {
        GridAxisRelation::Parallel
    } else if (ax * bx + ay * by).abs() <= 1e-8 {
        GridAxisRelation::Perpendicular
    } else {
        GridAxisRelation::Oblique
    }
}

fn encode_opening_clearance(lock: OpeningClearance) -> String {
    let end = match lock.end {
        ClearanceEnd::Start => "Start",
        ClearanceEnd::End => "End",
        ClearanceEnd::Equal => "Equal",
        ClearanceEnd::AlignedTo(reference) => return format!("Align:{reference}"),
        ClearanceEnd::Align(rule) => {
            use os_model::{AlignmentTarget as Target, OpeningAnchor as Anchor};
            let name = |anchor| match anchor {
                Anchor::Start => "Start",
                Anchor::Center => "Center",
                Anchor::End => "End",
            };
            let target = match rule.target {
                Target::Opening(anchor) => name(anchor),
                Target::Grid => "Grid",
                Target::WallAxis => "Axis",
                Target::LeftFace => "Left",
                Target::RightFace => "Right",
            };
            return format!("Anchor:{}:{target}:{}", name(rule.anchor), rule.reference);
        }
        ClearanceEnd::EqualGaps(member) => {
            let mut record = format!("Gaps:{}:{}", member.index, member.count);
            if let Some([first, last]) = member.anchors {
                record.push_str(&format!(":{first}:{last}"));
            }
            return record;
        }
    };
    format!("{end}:{:?}", lock.distance)
}

fn decode_opening_clearance(text: &str) -> Result<OpeningClearance> {
    if let Some(record) = text.strip_prefix("Anchor:") {
        use os_model::{AlignmentTarget as Target, OpeningAnchor as Anchor};
        let bad = || step::bad("invalid opening alignment record");
        let mut fields = record.split(':');
        let anchor = |s| match s {
            "Start" => Ok(Anchor::Start),
            "Center" => Ok(Anchor::Center),
            "End" => Ok(Anchor::End),
            _ => Err(bad()),
        };
        let moving = anchor(fields.next().ok_or_else(bad)?)?;
        let target = match fields.next().ok_or_else(bad)? {
            "Grid" => Target::Grid,
            "Axis" => Target::WallAxis,
            "Left" => Target::LeftFace,
            "Right" => Target::RightFace,
            value => Target::Opening(anchor(value)?),
        };
        let reference = Id(fields.next().ok_or_else(bad)?.parse().map_err(|_| bad())?);
        let lock = os_model::OpeningAlignment {
            anchor: moving,
            target,
            reference,
        }
        .clearance();
        lock.validate()?;
        ensure(
            encode_opening_clearance(lock) == text,
            "IFC: noncanonical opening alignment record",
        )?;
        return Ok(lock);
    }
    if let Some(reference) = text.strip_prefix("Align:") {
        let id = Id(reference
            .parse()
            .map_err(|_| step::bad("invalid alignment reference"))?);
        let lock = OpeningClearance::aligned_to(id);
        lock.validate()?;
        ensure(
            encode_opening_clearance(lock) == text,
            "IFC: noncanonical alignment reference",
        )?;
        return Ok(lock);
    }
    if let Some(series) = text.strip_prefix("Gaps:") {
        let invalid = || step::bad("invalid equal spacing record");
        let mut parts = series.split(':');
        let index = parts
            .next()
            .ok_or_else(invalid)?
            .parse()
            .map_err(|_| invalid())?;
        let count = parts
            .next()
            .ok_or_else(invalid)?
            .parse()
            .map_err(|_| invalid())?;
        let anchors = match (parts.next(), parts.next()) {
            (None, None) => None,
            (Some(first), Some(last)) => Some([
                Id(first.parse().map_err(|_| invalid())?),
                Id(last.parse().map_err(|_| invalid())?),
            ]),
            _ => return Err(invalid()),
        };
        let lock = os_model::GapMember {
            anchors,
            index,
            count,
        }
        .clearance();
        lock.validate()?;
        ensure(
            encode_opening_clearance(lock) == text,
            "IFC: noncanonical equal spacing record",
        )?;
        return Ok(lock);
    }
    let (end, distance) = text
        .split_once(':')
        .ok_or_else(|| step::bad("missing opening clearance distance"))?;
    let end = match end {
        "Start" => ClearanceEnd::Start,
        "End" => ClearanceEnd::End,
        "Equal" => ClearanceEnd::Equal,
        _ => return Err(step::bad("unsupported opening clearance end")),
    };
    let value = distance
        .parse::<f64>()
        .map_err(|_| step::bad("invalid opening clearance distance"))?;
    ensure(
        value.is_finite() && value >= 0. && distance == format!("{value:?}"),
        "IFC: invalid opening clearance distance",
    )?;
    let lock = OpeningClearance {
        end,
        distance: value,
    };
    lock.validate()?;
    Ok(lock)
}

enum SidelightOperation {
    Door(DoorLeaves),
    Window(WindowOperation),
}

struct SidelightMetadata {
    lite: SideLite,
    operation: SidelightOperation,
}

fn lite_side_name(side: LiteSide) -> &'static str {
    match side {
        LiteSide::Start => "Start",
        LiteSide::End => "End",
    }
}

fn parse_lite_side(text: &str) -> Result<LiteSide> {
    match text {
        "Start" => Ok(LiteSide::Start),
        "End" => Ok(LiteSide::End),
        _ => Err(step::bad("unsupported sidelight side")),
    }
}

fn encode_sidelight(params: &OpeningTypeParams) -> Option<String> {
    let lite = params.family.side_lite.as_ref()?;
    let operation = match (
        params.kind,
        params.family.door_leaves,
        params.window_operation,
    ) {
        (OpeningKind::Door, DoorLeaves::Single, _) => "DoorSingle".into(),
        (OpeningKind::Door, DoorLeaves::Paired { active_fraction }, _) => {
            format!("DoorPair,{active_fraction:?}")
        }
        (_, _, WindowOperation::Fixed) => "WindowFixed".into(),
        (_, _, WindowOperation::Sliding) => "WindowSliding".into(),
        (_, _, WindowOperation::Casement) => "WindowCasement".into(),
        (
            _,
            _,
            WindowOperation::PairedCasement {
                start_fraction,
                mullion_width,
            },
        ) => {
            format!("WindowPair,{start_fraction:?},{mullion_width:?}")
        }
    };
    Some(format!(
        "{},{:?},{:?},{operation}",
        lite_side_name(lite.side),
        lite.width_fraction,
        lite.mullion_width,
    ))
}

fn split_sidelight(text: &str) -> Result<(&str, Option<SidelightMetadata>)> {
    fn number(text: Option<&str>) -> Result<f64> {
        let text = text.ok_or_else(|| step::bad("missing sidelight dimension"))?;
        let value = text
            .parse::<f64>()
            .map_err(|_| step::bad("invalid sidelight dimension"))?;
        ensure(
            value.is_finite() && text == format!("{value:?}"),
            "IFC: invalid sidelight dimension",
        )?;
        Ok(value)
    }

    let Some((base, metadata)) = text.split_once(";sidelight=") else {
        return Ok((text, None));
    };
    ensure(
        base.starts_with("OpenStructure.Type.v3;"),
        "IFC: sidelights require v3 type dimensions",
    )?;
    let mut fields = metadata.split(',');
    let side = parse_lite_side(fields.next().unwrap_or_default())?;
    let width_fraction = number(fields.next())?;
    let mullion_width = number(fields.next())?;
    let operation = match fields.next() {
        Some("DoorSingle") => SidelightOperation::Door(DoorLeaves::Single),
        Some("DoorPair") => SidelightOperation::Door(DoorLeaves::Paired {
            active_fraction: number(fields.next())?,
        }),
        Some("WindowFixed") => SidelightOperation::Window(WindowOperation::Fixed),
        Some("WindowSliding") => SidelightOperation::Window(WindowOperation::Sliding),
        Some("WindowCasement") => SidelightOperation::Window(WindowOperation::Casement),
        Some("WindowPair") => SidelightOperation::Window(WindowOperation::PairedCasement {
            start_fraction: number(fields.next())?,
            mullion_width: number(fields.next())?,
        }),
        _ => return Err(step::bad("unsupported sidelight operation")),
    };
    ensure(fields.next().is_none(), "IFC: extra sidelight fields")?;
    Ok((
        base,
        Some(SidelightMetadata {
            lite: SideLite {
                side,
                width_fraction,
                mullion_width,
                material: None,
            },
            operation,
        }),
    ))
}

struct OpeningConstruction {
    depth: f64,
    frame_width: f64,
    frame_depth: f64,
    pane_position: WindowPanePosition,
}

fn pane_position_name(position: WindowPanePosition) -> &'static str {
    match position {
        WindowPanePosition::Center => "Center",
        WindowPanePosition::LeftFace => "LeftFace",
        WindowPanePosition::RightFace => "RightFace",
    }
}

fn parse_pane_position(name: &str) -> Result<WindowPanePosition> {
    match name {
        "Center" => Ok(WindowPanePosition::Center),
        "LeftFace" => Ok(WindowPanePosition::LeftFace),
        "RightFace" => Ok(WindowPanePosition::RightFace),
        _ => Err(step::bad("unsupported window pane position")),
    }
}

fn encode_opening_construction(params: &OpeningTypeParams) -> Option<String> {
    let default = OpeningFamily::default();
    let family = &params.family;
    (family.depth != default.depth
        || family.frame_width != default.frame_width
        || family.frame_depth != default.frame_depth
        || params.pane_position != WindowPanePosition::Center)
        .then(|| {
            format!(
                "{:?},{:?},{:?},{}",
                family.depth,
                family.frame_width,
                family.frame_depth,
                pane_position_name(params.pane_position),
            )
        })
}

fn split_opening_construction(text: &str) -> Result<(&str, Option<OpeningConstruction>)> {
    let Some((base, construction)) = text.split_once(";construction=") else {
        return Ok((text, None));
    };
    ensure(
        base.starts_with("OpenStructure.Type.v3;"),
        "IFC: opening construction requires v3 type dimensions",
    )?;
    let mut fields = construction.split(',');
    let mut dimension = || -> Result<f64> {
        let text = fields
            .next()
            .ok_or_else(|| step::bad("missing opening construction dimension"))?;
        let value = text
            .parse::<f64>()
            .map_err(|_| step::bad("invalid opening construction dimension"))?;
        ensure(
            value.is_finite() && text == format!("{value:?}"),
            "IFC: invalid opening construction dimension",
        )?;
        Ok(value)
    };
    let (depth, frame_width, frame_depth) = (dimension()?, dimension()?, dimension()?);
    let pane_position = parse_pane_position(
        fields
            .next()
            .ok_or_else(|| step::bad("missing window pane position"))?,
    )?;
    ensure(
        fields.next().is_none(),
        "IFC: extra opening construction fields",
    )?;
    Ok((
        base,
        Some(OpeningConstruction {
            depth,
            frame_width,
            frame_depth,
            pane_position,
        }),
    ))
}

struct OpeningProfiles {
    host_cut: OpeningHostCut,
    component: Vec<Point2>,
    cut: Vec<Point2>,
}

fn encode_opening_profiles(family: &OpeningFamily) -> Option<String> {
    let rectangle = OpeningFamily::rectangle();
    if family.host_cut == OpeningHostCut::Rectangular
        && family.profile == rectangle
        && family.cut_profile == rectangle
    {
        return None;
    }
    let kind = match family.host_cut {
        OpeningHostCut::Rectangular => "Rectangular",
        OpeningHostCut::Profile => "Profile",
    };
    Some(format!(
        "{kind}:{}|{}",
        encode_profile_ring(&family.profile),
        encode_profile_ring(&family.cut_profile)
    ))
}

fn encode_profile_ring(points: &[Point2]) -> String {
    points
        .iter()
        .map(|point| format!("{:?},{:?}", point.x, point.y))
        .collect::<Vec<_>>()
        .join("/")
}

fn decode_profile_ring(text: &str) -> Result<Vec<Point2>> {
    fn ordinate(text: &str) -> Result<f64> {
        let value = text
            .parse::<f64>()
            .map_err(|_| step::bad("invalid opening profile ordinate"))?;
        ensure(
            (0.0..=1.0).contains(&value) && text == format!("{value:?}"),
            "IFC: invalid opening profile ordinate",
        )?;
        Ok(value)
    }

    let mut points = Vec::new();
    for point in text.split('/') {
        ensure(
            points.len() < OpeningFamily::MAX_VERTICES,
            "IFC: too many opening profile points",
        )?;
        let (x, y) = point
            .split_once(',')
            .ok_or_else(|| step::bad("invalid opening profile point"))?;
        points.push(Point2::new(ordinate(x)?, ordinate(y)?));
    }
    ensure(points.len() >= 3, "IFC: too few opening profile points")?;
    Ok(points)
}

fn split_opening_profiles(text: &str) -> Result<(&str, Option<OpeningProfiles>)> {
    let Some((base, profiles)) = text.split_once(";profiles=") else {
        return Ok((text, None));
    };
    ensure(
        base.starts_with("OpenStructure.Type.v3;"),
        "IFC: opening profiles require v3 type dimensions",
    )?;
    let (kind, rings) = profiles
        .split_once(':')
        .ok_or_else(|| step::bad("missing opening profile kind"))?;
    let host_cut = match kind {
        "Rectangular" => OpeningHostCut::Rectangular,
        "Profile" => OpeningHostCut::Profile,
        _ => return Err(step::bad("unsupported opening profile kind")),
    };
    let (component, cut) = rings
        .split_once('|')
        .ok_or_else(|| step::bad("missing opening profile ring"))?;
    Ok((
        base,
        Some(OpeningProfiles {
            host_cut,
            component: decode_profile_ring(component)?,
            cut: decode_profile_ring(cut)?,
        }),
    ))
}

fn layer_function_name(function: LayerFunction) -> &'static str {
    match function {
        LayerFunction::Structure => "Structure",
        LayerFunction::Substrate => "Substrate",
        LayerFunction::Insulation => "Insulation",
        LayerFunction::Finish => "Finish",
        LayerFunction::Other => "Other",
    }
}

fn parse_layer_function(name: &str) -> Result<LayerFunction> {
    match name {
        "Structure" => Ok(LayerFunction::Structure),
        "Substrate" => Ok(LayerFunction::Substrate),
        "Insulation" => Ok(LayerFunction::Insulation),
        "Finish" => Ok(LayerFunction::Finish),
        "Other" => Ok(LayerFunction::Other),
        _ => Err(step::bad("unsupported wall layer function")),
    }
}

fn compound_wall_description(thickness: f64, material: Option<Id>) -> String {
    let material = material.map_or_else(|| "none".into(), step::guid);
    format!("OpenStructure.CompoundWall.v1;base_thickness={thickness:?};base_material={material}")
}

fn parse_compound_wall_description(description: &str) -> Result<(f64, Option<Id>)> {
    let (thickness, material) = description
        .strip_prefix("OpenStructure.CompoundWall.v1;base_thickness=")
        .and_then(|text| text.split_once(";base_material="))
        .ok_or_else(|| step::bad("invalid compound wall description"))?;
    let value = thickness
        .parse::<f64>()
        .map_err(|_| step::bad("invalid compound wall base thickness"))?;
    ensure(
        value.is_finite() && value > 1e-6 && thickness == format!("{value:?}"),
        "IFC: invalid compound wall base thickness",
    )?;
    let material = if material == "none" {
        None
    } else {
        Some(step::identity(material)?)
    };
    Ok((value, material))
}

fn material_description(id: Id, material: &MaterialParams) -> String {
    let [red, green, blue] = material.color;
    format!(
        "OpenStructure.Material.v1;id={};density={:?};rgb={red:02X}{green:02X}{blue:02X}",
        step::guid(id),
        material.density_kg_m3,
    )
}

fn parse_material_description(description: &str) -> Result<(Id, f64, [u8; 3])> {
    let mut fields = description.split(';');
    let (Some("OpenStructure.Material.v1"), Some(id), Some(density), Some(rgb), None) = (
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
    ) else {
        return Err(step::bad("unsupported material description"));
    };
    let (Some(id), Some(density), Some(rgb)) = (
        id.strip_prefix("id="),
        density.strip_prefix("density="),
        rgb.strip_prefix("rgb="),
    ) else {
        return Err(step::bad("invalid material description fields"));
    };
    let id = step::identity(id)?;
    let value = density
        .parse::<f64>()
        .map_err(|_| step::bad("invalid material density"))?;
    ensure(
        value.is_finite() && value > 0. && density == format!("{value:?}"),
        "IFC: invalid material density",
    )?;
    let color = u32::from_str_radix(rgb, 16).map_err(|_| step::bad("invalid material RGB"))?;
    ensure(
        rgb.len() == 6 && rgb == format!("{color:06X}"),
        "IFC: invalid material RGB",
    )?;
    let [_, red, green, blue] = color.to_be_bytes();
    Ok((id, value, [red, green, blue]))
}

fn encode_opening_pose(pose: OpeningState) -> Option<String> {
    Some(match pose {
        OpeningState::Default => return None,
        OpeningState::DoorAngle(angle) => format!("door:{angle:?}"),
        OpeningState::DoorPairAngles {
            active_degrees,
            inactive_degrees,
        } => format!("door-pair:{active_degrees:?}:{inactive_degrees:?}"),
        OpeningState::SlidingFraction(fraction) => format!("slide:{fraction:?}"),
        OpeningState::CasementAngle(angle) => format!("casement:{angle:?}"),
        OpeningState::CasementPairAngles {
            start_degrees,
            end_degrees,
        } => format!("casement-pair:{start_degrees:?}:{end_degrees:?}"),
    })
}

fn decode_opening_pose(text: &str) -> Result<OpeningState> {
    fn number(text: &str) -> Result<f64> {
        let value = text
            .parse::<f64>()
            .map_err(|_| step::bad("invalid opening pose number"))?;
        os_core::ensure(
            value.is_finite() && text == format!("{value:?}"),
            "IFC: invalid opening pose number",
        )?;
        Ok(value)
    }

    let (kind, values) = text
        .split_once(':')
        .ok_or_else(|| step::bad("missing opening pose values"))?;
    match kind {
        "door" => Ok(OpeningState::DoorAngle(number(values)?)),
        "slide" => Ok(OpeningState::SlidingFraction(number(values)?)),
        "casement" => Ok(OpeningState::CasementAngle(number(values)?)),
        "door-pair" | "casement-pair" => {
            let (first, second) = values
                .split_once(':')
                .ok_or_else(|| step::bad("paired opening pose requires two angles"))?;
            let (first, second) = (number(first)?, number(second)?);
            if kind == "door-pair" {
                Ok(OpeningState::DoorPairAngles {
                    active_degrees: first,
                    inactive_degrees: second,
                })
            } else {
                Ok(OpeningState::CasementPairAngles {
                    start_degrees: first,
                    end_degrees: second,
                })
            }
        }
        _ => Err(step::bad("unsupported opening pose kind")),
    }
}

fn paired_casement_mullion_offset(
    width: f64,
    start_fraction: f64,
    mullion_width: f64,
    frame_width: f64,
) -> f64 {
    if start_fraction == 0.5 {
        0.5
    } else {
        (width - 2. * frame_width - mullion_width)
            .mul_add(start_fraction, frame_width + mullion_width * 0.5)
            / width
    }
}

fn filling_meshes(
    opening: &os_model::ResolvedOpening,
    host: &os_model::WallParams,
) -> Result<Vec<os_geometry::Mesh>> {
    use os_core::Point2;
    use os_model::{DoorSwing, OpeningKind, WallPath};

    // Derive the native solids on a host aligned with +X near the origin.
    // This keeps their topology and coordinates independent of site placement.
    let mut local_host = host.clone();
    local_host.path = WallPath::Straight {
        start: Point2::new(0., 0.),
        end: Point2::new(opening.width + 2., 0.),
    };
    local_host.height = opening.height + 1.;
    let mut local_opening = opening.clone();
    local_opening.offset = 1.;
    local_opening.sill = 0.;
    let reverse = opening.kind == OpeningKind::Door && opening.swing == DoorSwing::Right;
    let mut solids = os_geometry::openings::component_solids(&local_opening, &local_host, 0.)?;
    for solid in &mut solids {
        for point in &mut solid.vertices {
            point.x -= local_opening.offset;
            if reverse {
                // IFC's door placement reverses X and Y together for Right swing.
                point.x = opening.width - point.x;
                point.y = -point.y;
            }
        }
    }
    Ok(solids)
}

/// The output plus an explicit account of data outside the supported exchange subset.
#[derive(Debug)]
pub struct Exchange<T> {
    pub value: T,
    pub warnings: Vec<String>,
}

pub struct WallIfc;
impl WallIfc {
    pub fn export_report(&self, model: &Model) -> Result<Exchange<Vec<u8>>> {
        writer::export(model)
    }
    /// Document callers must include auxiliary names so attachment loss is explicit.
    pub fn export_report_with_files<'a>(
        &self,
        model: &Model,
        names: impl IntoIterator<Item = &'a str>,
    ) -> Result<Exchange<Vec<u8>>> {
        Ok(auxiliary_warning(self.export_report(model)?, names))
    }
    /// Export physically present supported occurrences at one explicit phase.
    /// The source model and complete phase/library metadata remain unchanged.
    pub fn export_report_at_phase(&self, model: &Model, target: Id) -> Result<Exchange<Vec<u8>>> {
        writer::export_at_phase(model, target)
    }
    pub fn export_report_with_files_at_phase<'a>(
        &self,
        model: &Model,
        target: Id,
        names: impl IntoIterator<Item = &'a str>,
    ) -> Result<Exchange<Vec<u8>>> {
        Ok(auxiliary_warning(
            self.export_report_at_phase(model, target)?,
            names,
        ))
    }
    pub fn import_report(&self, bytes: &[u8]) -> Result<Exchange<Model>> {
        reader::import(bytes)
    }
}
fn auxiliary_warning<'a>(
    mut report: Exchange<Vec<u8>>,
    names: impl IntoIterator<Item = &'a str>,
) -> Exchange<Vec<u8>> {
    let count = names
        .into_iter()
        .filter(|name| !name.ends_with('/'))
        .count();
    if count > 0 {
        report.warnings.push(format!(
            "{count} native auxiliary file(s) are not included in IFC; keep the original .osb."
        ));
    }
    report
}

impl IfcAdapter for WallIfc {
    fn export(&self, model: &Model) -> Result<Vec<u8>> {
        let report = self.export_report(model)?;
        if !report.warnings.is_empty() {
            return Err(Error::Unsupported(format!(
                "Export requires loss acknowledgement: {}",
                report.warnings.join("; ")
            )));
        }
        Ok(report.value)
    }
    fn import(&self, bytes: &[u8]) -> Result<Model> {
        Ok(self.import_report(bytes)?.value)
    }
}
pub trait IfcAdapter {
    fn export(&self, model: &Model) -> Result<Vec<u8>>;
    fn import(&self, bytes: &[u8]) -> Result<Model>;
}
pub struct UnavailableIfc;
impl IfcAdapter for UnavailableIfc {
    fn export(&self, _model: &Model) -> Result<Vec<u8>> {
        Err(Error::Unsupported(UNAVAILABLE_REASON.into()))
    }
    fn import(&self, _bytes: &[u8]) -> Result<Model> {
        Err(Error::Unsupported(UNAVAILABLE_REASON.into()))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn never_claims_or_emits_ifc_support() {
        assert!(UnavailableIfc.export(&Model::new("Test")).is_err());
        assert!(UnavailableIfc.import(b"ISO-10303-21;").is_err());
    }
}
