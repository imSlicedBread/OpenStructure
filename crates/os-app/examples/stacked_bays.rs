//! Two storeys with live alignment, a saved Entry underlay and a shared facade.
//! cargo run -p os-app --example stacked_bays -- outputs/underlay-bays.osb
use os_core::{Id, Point2, ensure};
use os_document::Command;
use os_model::{
    AlignmentTarget, Dimension, DimensionEndpoint, DimensionJamb, DimensionLayout, DimensionParams,
    DimensionReference, ElevationSide, FacadeViewSettings, Floor, FloorParams, Level, LevelParams,
    Opening, OpeningAlignment, OpeningAnchor, OpeningDefinition, OpeningKind, OpeningParams,
    OpeningTag, OpeningTagLabelPreset, OpeningTagParams, OpeningType, OpeningTypeParams,
    SectionPhase, Sheet, SheetParams, SheetViewport, Wall, WallParams, WallPath,
};
use os_ui::Editor;
use std::path::PathBuf;

fn family(name: &str, kind: OpeningKind, width: f64, height: f64, sill: f64) -> OpeningType {
    OpeningType::new(
        "core.opening_type",
        OpeningTypeParams {
            name: name.into(),
            kind,
            width,
            height,
            sill,
            family: os_model::OpeningFamily {
                frame_width: 0.07,
                frame_depth: 0.1,
                ..Default::default()
            },
            window_operation: if kind == OpeningKind::Window {
                os_model::WindowOperation::PairedCasement {
                    start_fraction: 0.5,
                    mullion_width: 0.055,
                }
            } else {
                Default::default()
            },
            pane_position: Default::default(),
        },
    )
}

fn storey(
    editor: &mut Editor,
    level: Id,
    name: &str,
    types: [Id; 3],
    marks: [&str; 3],
) -> os_core::Result<(Id, [Id; 3])> {
    let view = editor.create_floor_plan(name, level)?;
    let mut settings = editor.document.model().views[&view]
        .parameters
        .plan
        .unwrap();
    settings.range.depth = -0.15;
    settings.scale_denominator = 75.;
    editor.update_floor_plan(view, name, level, settings)?;
    let wall = |label: &str, x, y, x2, y2| {
        Wall::new(
            os_walls::WALL_TYPE,
            WallParams {
                name: label.into(),
                level,
                height: 3.,
                thickness: 0.2,
                material: None,
                path: WallPath::Straight {
                    start: Point2::new(x, y),
                    end: Point2::new(x2, y2),
                },
            },
        )
    };
    let front = wall("Street", -4.5, -2.3, 4.5, -2.3);
    let host = front.id();
    let mut commands = vec![
        Command::AddWall(front),
        Command::AddWall(wall("Courtyard", -4.5, 2.3, 4.5, 2.3)),
        Command::AddWall(wall("West", -4.4, -2.2, -4.4, 2.2)),
        Command::AddWall(wall("East", 4.4, -2.2, 4.4, 2.2)),
        Command::AddFloor(Floor::new(
            "core.floor",
            FloorParams {
                name: format!("{name} slab"),
                level,
                material: None,
                thickness: 0.2,
                top_offset: 0.,
                boundary: vec![
                    Point2::new(-4.5, -2.4),
                    Point2::new(4.5, -2.4),
                    Point2::new(4.5, 2.4),
                    Point2::new(-4.5, 2.4),
                ],
                holes: vec![],
            },
        )),
    ];
    let mut witnesses = vec![];
    let ids = [0, 1, 2].map(|i| {
        let x = [-2.9, 0., 2.9][i];
        let type_id = types[i];
        let width = editor.document.model().opening_types[&type_id]
            .parameters
            .width;
        let opening = Opening::new(
            "core.opening",
            OpeningParams {
                name: marks[i].into(),
                host,
                offset: x + 4.5 - width * 0.5,
                definition: OpeningDefinition::Typed { type_id },
                width_override: None,
                height_override: None,
                sill_override: None,
                pane_position_override: None,
                lite_side_override: None,
                hinge: Default::default(),
                swing: Default::default(),
                open_state: Default::default(),
            },
        );
        let id = opening.id();
        commands.push(Command::AddOpening(opening));
        commands.push(Command::SetOpeningMark {
            id,
            mark: Some(marks[i].into()),
        });
        commands.push(Command::AddOpeningTag(OpeningTag::new(
            "core.opening_tag",
            OpeningTagParams {
                view,
                opening: id,
                position: Point2::new(x + 0.38, -0.55),
                label_preset: OpeningTagLabelPreset::Mark,
            },
        )));
        for jamb in [DimensionJamb::Start, DimensionJamb::End] {
            witnesses.push(DimensionReference::OpeningJamb { opening: id, jamb });
        }
        id
    });
    witnesses.push(DimensionReference::WallEndpoint {
        wall: host,
        endpoint: DimensionEndpoint::End,
    });
    commands.push(Command::AddDimension(Dimension::new(
        "core.dimension",
        DimensionParams {
            view,
            layout: DimensionLayout::Chain,
            first: DimensionReference::WallEndpoint {
                wall: host,
                endpoint: DimensionEndpoint::Start,
            },
            second: witnesses.remove(0),
            additional: witnesses,
            offset_m: -0.68,
            orphan_hint: Point2::new(0., -2.98),
            baseline_spacing_m: 0.25,
        },
    )));
    editor.commands(name, commands)?;
    Ok((view, ids))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = PathBuf::from(std::env::args_os().nth(1).ok_or("Choose a new .osb path")?);
    ensure(!path.exists(), "Output exists. Choose a new path.")?;
    let mut editor = Editor::new()?;
    let ground = editor.document.model().levels.values().next().unwrap();
    let upper = Level::new(
        "core.level",
        LevelParams {
            name: "Gallery".into(),
            building: ground.parameters.building,
            elevation: 3.2,
        },
    );
    let (ground, upper_id) = (ground.id(), upper.id());
    let door = family("Entrance", OpeningKind::Door, 1., 2.2, 0.);
    let window = family("Studio", OpeningKind::Window, 1.6, 1.4, 0.8);
    let (d, w) = (door.id(), window.id());
    editor.commands(
        "Stacked bays",
        vec![
            Command::RenameProject("Stacked bays".into()),
            Command::AddLevel(upper),
            Command::AddOpeningType(door),
            Command::AddOpeningType(window),
        ],
    )?;
    let (entry, lower) = storey(
        &mut editor,
        ground,
        "Entry",
        [w, d, w],
        ["W01", "D01", "W02"],
    )?;
    let (gallery, higher) = storey(
        &mut editor,
        upper_id,
        "Gallery",
        [w; 3],
        ["W11", "W12", "W13"],
    )?;
    let mut plan = editor.document.model().views[&gallery]
        .parameters
        .plan
        .unwrap();
    plan.underlay = Some(os_model::PlanUnderlay::at_level(
        editor.document.model(),
        ground,
    )?);
    editor.update_floor_plan(gallery, "Gallery", upper_id, plan)?;
    let mut settings =
        FacadeViewSettings::new(Point2::new(-5., -4.), Point2::new(5., -4.), -0.5, 6.7)?;
    settings.side = ElevationSide::Right;
    settings.phase = SectionPhase::Latest;
    settings.far_depth = 2.1;
    let facade = editor.create_facade_view("Street elevation", ground, settings)?;
    let mut sheet = SheetParams::new("A102", "Stacked bays / Street elevation");
    for (view, number, x, y, center, scale, height) in [
        (entry, "1", 105., 65., Point2::new(0., -0.8), 75., 106.),
        (gallery, "2", 105., 187., Point2::new(0., -0.8), 75., 106.),
        (facade, "3", 309., 126., Point2::new(5., 3.1), 50., 160.),
    ] {
        sheet.viewports.push(SheetViewport {
            id: Id::new(),
            view,
            detail_number: number.into(),
            title_override: None,
            model_center_m: center,
            paper_center_mm: Point2::new(x, y),
            width_mm: 186.,
            height_mm: height,
            scale_denominator: scale,
        });
    }
    let mut commands = vec![Command::AddSheet(Sheet::new("core.sheet", sheet))];
    for (i, anchor) in [
        OpeningAnchor::Start,
        OpeningAnchor::Center,
        OpeningAnchor::End,
    ]
    .into_iter()
    .enumerate()
    {
        let rule = OpeningAlignment {
            anchor,
            reference: lower[i],
            target: AlignmentTarget::Opening(anchor),
        };
        commands.push(Command::SetOpeningClearance {
            id: higher[i],
            clearance: Some(rule.clearance()),
        });
    }
    editor.commands("Align the three bays", commands)?;
    editor.save(&path)?;
    let mut opened = Editor::new()?;
    opened.open(&path)?;
    ensure(
        editor.document.model() == opened.document.model() && editor.scene == opened.scene,
        "Reopen changed the building",
    )?;
    let check = |app: &Editor| -> os_core::Result<()> {
        for view in [entry, gallery] {
            let plan = app.native_drawing(view)?;
            let context = app.native_plan_context(view)?;
            ensure(
                (view == gallery) != plan.underlay(context)?.is_empty()
                    && plan
                        .provider_lines(context)?
                        .iter()
                        .all(|line| view == entry || !lower.contains(&line.entity)),
                "Only the gallery should show the lower floor as reference geometry",
            )?;
            ensure(
                plan.opening_tags(context)?.len() == 3
                    && plan.dimensions(context)?.iter().any(|d| {
                        d.spans.len() == 6 && d.graphics().all(|item| item.diagnostic.is_none())
                    }),
                "Expected three tags and seven measured spans per floor",
            )?;
        }
        let elevation = app.native_drawing(facade)?;
        let lines = elevation.provider_lines(app.native_facade_context(facade)?)?;
        for id in lower.into_iter().chain(higher) {
            ensure(
                lines.iter().any(|l| l.entity == id),
                "A filling is missing from the street elevation",
            )?;
        }
        Ok(())
    };
    check(&opened)?;
    let reference = |app: &Editor| -> os_core::Result<Vec<_>> {
        let plan = app.native_drawing(gallery)?;
        Ok(plan.underlay(app.native_plan_context(gallery)?)?.to_vec())
    };
    let saved = reference(&opened)?;
    let mut parameters = opened.document.model().openings[&lower[1]]
        .parameters
        .clone();
    parameters.offset += 0.35;
    opened.command(
        "Move D01",
        Command::UpdateOpening {
            id: lower[1],
            parameters,
        },
    )?;
    check(&opened)?;
    ensure(
        saved != reference(&opened)?,
        "Entry swing stayed stale after moving D01",
    )?;
    for id in lower.into_iter().chain(higher) {
        let was = &editor.document.model().openings[&id].parameters;
        let now = &opened.document.model().openings[&id].parameters;
        let moved = id == lower[1] || id == higher[1];
        let shift = if moved { 0.35 } else { 0. };
        ensure(
            (now.offset - was.offset - shift).abs() < 1e-8
                && (editor.scene[&id] != opened.scene[&id]) == moved,
            "Unexpected aperture or panel movement",
        )?;
    }
    opened.undo()?;
    ensure(
        saved == reference(&opened)?,
        "Undo failed to restore the underlay",
    )?;
    ensure(
        editor.document.model() == opened.document.model() && editor.scene == opened.scene,
        "Undo failed to restore both storeys",
    )?;
    println!(
        "Verified {} with two floor plans, six openings, three live alignments, one saved underlay and a street elevation.",
        path.display()
    );
    Ok(())
}
