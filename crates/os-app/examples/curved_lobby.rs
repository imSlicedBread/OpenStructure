//! A small editable plan for inspecting curved wall and opening alignment.
//! cargo run -p os-app --example curved_lobby -- outputs/curved-lobby-plan.osb
use os_core::{Id, Point2, ensure};
use os_document::Command;
use os_model::{
    AlignmentTarget, DoorHinge, Opening, OpeningAlignment, OpeningAnchor, OpeningDefinition,
    OpeningKind, OpeningParams, OpeningType, OpeningTypeParams, Wall, WallParams, WallPath,
};
use os_ui::Editor;
use std::{f64::consts::FRAC_PI_2, path::PathBuf};

fn annotate(
    editor: &mut Editor,
    plan: Id,
    [entry, north]: [Id; 2],
    [door, garden, west, vision]: [Id; 4],
) -> os_core::Result<()> {
    use os_model::{
        Dimension, DimensionEndpoint as End, DimensionJamb as Jamb, DimensionLayout,
        DimensionParams, DimensionReference as Anchor, OpeningTag, OpeningTagLabelPreset,
        OpeningTagParams, Sheet, SheetParams, SheetViewport,
    };
    let mut annotations = Vec::new();
    for (opening, x, y) in [
        (door, 1.35, -3.36),
        (garden, 1.35, 1.95),
        (west, -2.6, 1.95),
        (vision, -1.65, -1.7),
    ] {
        annotations.push(Command::AddOpeningTag(OpeningTag::new(
            "core.opening_tag",
            OpeningTagParams {
                view: plan,
                opening,
                position: Point2::new(x, y),
                label_preset: OpeningTagLabelPreset::InstanceName,
            },
        )));
    }
    let endpoint = |wall, endpoint| Anchor::WallEndpoint { wall, endpoint };
    let jamb = |opening, jamb| Anchor::OpeningJamb { opening, jamb };
    let mut dimension = |first, second, additional: Vec<Anchor>, offset_m, orphan_hint| {
        let layout = if additional.is_empty() {
            DimensionLayout::Aligned
        } else {
            DimensionLayout::Chain
        };
        annotations.push(Command::AddDimension(Dimension::new(
            "core.dimension",
            DimensionParams {
                view: plan,
                layout,
                first,
                second,
                additional,
                offset_m,
                orphan_hint,
                baseline_spacing_m: 0.25,
            },
        )));
    };
    dimension(
        endpoint(entry, End::Start),
        jamb(door, Jamb::Start),
        vec![jamb(door, Jamb::End), endpoint(entry, End::End)],
        -0.65,
        Point2::new(0., -3.65),
    );
    dimension(
        endpoint(north, End::Start),
        jamb(west, Jamb::Start),
        vec![
            jamb(west, Jamb::End),
            jamb(garden, Jamb::Start),
            jamb(garden, Jamb::End),
            endpoint(north, End::End),
        ],
        0.65,
        Point2::new(0., 3.65),
    );
    dimension(
        endpoint(entry, End::End),
        endpoint(north, End::End),
        vec![],
        -0.8,
        Point2::new(5.3, 0.),
    );
    let mut sheet = SheetParams::new("A101", "Curved lobby / Floor plan");
    sheet.viewports.push(SheetViewport {
        id: Id::new(),
        view: plan,
        detail_number: "1".into(),
        title_override: None,
        model_center_m: Point2::default(),
        paper_center_mm: Point2::new(210., 128.),
        width_mm: 366.,
        height_mm: 228.,
        scale_denominator: 40.,
    });
    annotations.push(Command::AddSheet(Sheet::new("core.sheet", sheet)));
    editor.commands("Dimension and tag the lobby", annotations)
}

fn check_dimensions(editor: &Editor, plan: Id, distance: f64) -> os_core::Result<()> {
    let drawing = editor.native_drawing(plan)?;
    let context = editor.native_plan_context(plan)?;
    let dimensions = drawing.dimensions(context)?;
    ensure(
        drawing.opening_tags(context)?.len() == 4 && dimensions.len() == 3,
        "Expected four opening tags and three dimension strings",
    )?;
    let entry = dimensions
        .iter()
        .find(|d| d.spans.len() == 2)
        .ok_or_else(|| os_core::Error::Invalid("Missing entry dimensions".into()))?;
    ensure(
        entry.value_m.is_some_and(|v| (v - distance).abs() < 1e-8)
            && dimensions
                .iter()
                .flat_map(|d| d.graphics())
                .all(|d| d.diagnostic.is_none()),
        "Dimension witnesses must follow the live jambs",
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("Choose a new .osb output path")?,
    );
    ensure(!path.exists(), "Output exists. Choose a new path.")?;
    let mut editor = Editor::new()?;
    let level = *editor.document.model().levels.keys().next().unwrap();
    let plan = editor.create_floor_plan("Lobby", level)?;
    let wall = |name: &str, path| {
        Wall::new(
            os_walls::WALL_TYPE,
            WallParams {
                name: name.into(),
                path,
                level,
                height: 3.2,
                thickness: 0.2,
                material: None,
            },
        )
    };
    let line = |name, x, y, x2, y2| {
        wall(
            name,
            WallPath::Straight {
                start: Point2::new(x, y),
                end: Point2::new(x2, y2),
            },
        )
    };
    let entry = line("Entrance", -4.5, -3., 4.5, -3.);
    let north = line("Garden", -4.5, 3., 4.5, 3.);
    let screen = wall(
        "Curved screen",
        WallPath::CircularArc {
            center: Point2::new(-1.6, -3.),
            radius: 2.35,
            start_angle_rad: 0.,
            signed_sweep_rad: FRAC_PI_2,
        },
    );
    let family = |name: &str, kind, width, height, sill| {
        OpeningType::new(
            "core.opening_type",
            OpeningTypeParams {
                name: name.into(),
                kind,
                width,
                height,
                sill,
                family: Default::default(),
                window_operation: Default::default(),
                pane_position: Default::default(),
            },
        )
    };
    let door_type = family("Lobby door", OpeningKind::Door, 1., 2.2, 0.);
    let window_type = family("Lobby glazing", OpeningKind::Window, 1.8, 1.5, 0.75);
    let opening = |name: &str, host, offset, type_id, width_override, hinge| {
        Opening::new(
            "core.opening",
            OpeningParams {
                name: name.into(),
                host,
                offset,
                definition: OpeningDefinition::Typed { type_id },
                width_override,
                height_override: None,
                sill_override: None,
                pane_position_override: None,
                lite_side_override: None,
                hinge,
                swing: Default::default(),
                open_state: Default::default(),
            },
        )
    };
    let door = opening(
        "Entry",
        entry.id(),
        5.35,
        door_type.id(),
        None,
        DoorHinge::End,
    );
    let garden = opening(
        "Garden view",
        north.id(),
        5.45,
        window_type.id(),
        None,
        DoorHinge::Start,
    );
    let west = opening(
        "West view",
        north.id(),
        1.,
        window_type.id(),
        None,
        DoorHinge::Start,
    );
    let vision = opening(
        "Screen glazing",
        screen.id(),
        1.2,
        window_type.id(),
        Some(1.2),
        DoorHinge::Start,
    );
    let (reference, entry_id, garden_id) = (screen.id(), door.id(), garden.id());
    let hosts = [entry.id(), north.id()];
    let symbols = [entry_id, garden_id, west.id(), vision.id()];
    let face = OpeningAlignment {
        anchor: OpeningAnchor::Start,
        reference,
        target: AlignmentTarget::RightFace,
    };
    editor.commands(
        "Create lobby",
        vec![
            Command::RenameProject("Curved lobby".into()),
            Command::AddWall(entry),
            Command::AddWall(north),
            Command::AddWall(screen),
            Command::AddWall(line("West", -4.4, -2.9, -4.4, 2.9)),
            Command::AddWall(line("East", 4.4, -2.9, 4.4, 2.9)),
            Command::AddOpeningType(door_type),
            Command::AddOpeningType(window_type),
            Command::AddOpening(door),
            Command::AddOpening(garden),
            Command::AddOpening(west),
            Command::AddOpening(vision),
            Command::SetOpeningClearance {
                id: entry_id,
                clearance: Some(face.clearance()),
            },
            Command::SetOpeningClearance {
                id: garden_id,
                clearance: Some(OpeningAlignment::centers(entry_id).clearance()),
            },
        ],
    )?;
    annotate(&mut editor, plan, hosts, symbols)?;
    check_dimensions(&editor, plan, 5.35)?;
    editor.save(&path)?;
    let mut opened = Editor::new()?;
    opened.open(&path)?;
    ensure(
        opened.document.model() == editor.document.model() && opened.scene == editor.scene,
        "Lobby changed on reopen",
    )?;
    let drawing = opened.native_drawing(plan)?;
    let lines = drawing.provider_lines(opened.native_plan_context(plan)?)?;
    ensure(
        opened
            .document
            .model()
            .openings
            .keys()
            .all(|id| lines.iter().any(|line| line.entity == *id)),
        "Missing plan symbol",
    )?;

    // Exercise the two links after reopening without changing the saved example.
    let mut parameters = opened.document.model().walls[&reference].parameters.clone();
    parameters.thickness += 0.2;
    opened.wall_command(
        "Widen screen",
        os_plugin_api::Request::EditWall {
            id: reference,
            parameters,
        },
    )?;
    check_dimensions(&opened, plan, 5.45)?;
    for id in [entry_id, garden_id] {
        let old = editor.document.model().openings[&id].parameters.offset;
        let new = opened.document.model().openings[&id].parameters.offset;
        ensure(
            (new - old - 0.1).abs() < 1e-8 && editor.scene[&id] != opened.scene[&id],
            "Expected the entry and garden window to follow the screen by 100 mm",
        )?;
    }
    opened.undo()?;
    check_dimensions(&opened, plan, 5.35)?;
    ensure(
        opened.document.model() == editor.document.model() && opened.scene == editor.scene,
        "Undo did not restore the lobby",
    )?;
    println!(
        "Verified {} with five walls, one door and three windows.",
        path.display()
    );
    Ok(())
}
