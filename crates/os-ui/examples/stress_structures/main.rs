//! Build, exercise and save one of the native architectural stress fixtures.
mod buildings;
mod early_studies;
mod fittings;
mod gathering_spaces;
mod interventions;
mod original_workrooms;
mod portfolio;
mod public_details;
mod public_envelopes;
mod public_spaces;
mod public_thresholds;
mod residential;
mod residential_interiors;
mod residential_porches;
mod working_spaces;

use fittings::{FramedGlass, RoofPlane, joinery, joinery_type};
use os_core::{Id, Point2, Result, ensure};
use os_document::Command;
use os_model::*;
use os_ui::Editor;
use std::path::Path;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn rectangle(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Point2> {
    vec![p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)]
}

fn straight(start: Point2, end: Point2) -> WallPath {
    WallPath::Straight { start, end }
}

#[derive(Default)]
struct Assembly {
    commands: Vec<Command>,
}

impl Assembly {
    fn material(&mut self, name: &str, density: f64, color: [u8; 3]) -> Id {
        let material = Material::new(
            "core.material",
            MaterialParams {
                name: name.into(),
                density_kg_m3: density,
                color,
                cut_pattern: None,
            },
        );
        let id = material.id();
        self.commands.push(Command::AddMaterial(material));
        id
    }

    fn slab(
        &mut self,
        name: &str,
        level: Id,
        boundary: Vec<Point2>,
        holes: Vec<Vec<Point2>>,
        material: Id,
    ) {
        self.layer(name, level, boundary, holes, material, (0.0, 0.28));
    }

    fn layer(
        &mut self,
        name: &str,
        level: Id,
        boundary: Vec<Point2>,
        holes: Vec<Vec<Point2>>,
        material: Id,
        section: (f64, f64),
    ) {
        self.commands.push(Command::AddFloor(Floor::new(
            "core.floor",
            FloorParams {
                name: name.into(),
                level,
                material: Some(material),
                boundary,
                holes,
                thickness: section.1,
                top_offset: section.0,
            },
        )));
    }

    fn wall(&mut self, name: &str, level: Id, path: WallPath, height: f64, material: Id) -> Id {
        let wall = Wall::new(
            os_walls::WALL_TYPE,
            WallParams {
                name: name.into(),
                level,
                path,
                height,
                thickness: 0.24,
                material: Some(material),
            },
        );
        let id = wall.id();
        self.commands.push(Command::AddWall(wall));
        id
    }

    fn column(&mut self, name: &str, level: Id, center: Point2, height: f64, material: Id) {
        self.commands.push(Command::AddColumn(Column::new(
            "core.column",
            ColumnParams {
                name: name.into(),
                level,
                center,
                width: 0.34,
                depth: 0.34,
                height,
                base_offset: 0.0,
                material: Some(material),
            },
        )));
    }

    fn opening_type(
        &mut self,
        name: &str,
        kind: OpeningKind,
        dimensions: [f64; 3],
        operation: WindowOperation,
        panel: Id,
        frame: Id,
    ) -> Id {
        let [width, height, sill] = dimensions;
        let ty = OpeningType::new(
            "core.opening_type",
            OpeningTypeParams {
                name: name.into(),
                kind,
                width,
                height,
                sill,
                window_operation: operation,
                pane_position: WindowPanePosition::Center,
                family: OpeningFamily {
                    panel_material: Some(panel),
                    frame_material: Some(frame),
                    frame_width: 0.06,
                    ..Default::default()
                },
            },
        );
        let id = ty.id();
        self.commands.push(Command::AddOpeningType(ty));
        id
    }

    fn opening(
        &mut self,
        mark: &str,
        host: Id,
        offset: f64,
        type_id: Id,
        open_state: OpeningState,
    ) {
        let opening = Opening::new(
            "core.opening",
            OpeningParams {
                name: mark.into(),
                host,
                offset,
                definition: OpeningDefinition::Typed { type_id },
                open_state,
                width_override: None,
                height_override: None,
                sill_override: None,
                pane_position_override: None,
                lite_side_override: None,
                hinge: Default::default(),
                swing: Default::default(),
            },
        );
        let id = opening.id();
        self.commands.push(Command::AddOpening(opening));
        self.commands.push(Command::SetOpeningMark {
            id,
            mark: Some(mark.into()),
        });
    }
}

fn verify_drawings(editor: &Editor) -> Result<()> {
    let model = editor.document.model();
    for view in model.views.values() {
        if view.parameters.kind == ViewKind::Perspective {
            continue;
        }
        let drawing = editor.native_drawing(view.id())?;
        let context = editor.native_view_context(view.id())?;
        match view.parameters.kind {
            ViewKind::Plan
                if view
                    .parameters
                    .plan
                    .is_some_and(|plan| plan.view_type == PlanViewType::ReflectedCeilingPlan) =>
            {
                let ceilings = drawing.ceilings(context)?;
                ensure(
                    ceilings.len() == model.ceilings.len(),
                    "reflected plan lost a reading-room ceiling",
                )?;
                for ceiling in model.ceilings.values() {
                    let hole = &ceiling.parameters.holes[0];
                    let center = p((hole[0].x + hole[2].x) / 2.0, (hole[0].y + hole[2].y) / 2.0);
                    ensure(
                        drawing.pick_ceiling(context, center)?.is_none(),
                        "ceiling covers its lightwell",
                    )?;
                    let solid = p(center.x + 1.65, center.y);
                    ensure(
                        drawing.pick_ceiling(context, solid)? == Some(ceiling.id()),
                        "solid beside lightwell is missing",
                    )?;
                }
            }
            ViewKind::Plan => {
                if model.project.parameters.name == "Kiln Yard" {
                    portfolio::check_phase_plan(model, view, &drawing, context)?;
                } else {
                    ensure(
                        !drawing.floors(context)?.is_empty(),
                        "slab missing from floor plan",
                    )?;
                }
                if model
                    .walls
                    .values()
                    .any(|wall| Some(wall.parameters.level) == view.parameters.level)
                {
                    ensure(
                        !drawing.items(context)?.is_empty(),
                        "walls missing from floor plan",
                    )?;
                } else {
                    ensure(
                        !drawing.columns(context)?.is_empty(),
                        "supports missing from pier plan",
                    )?;
                }
                if view.parameters.name == "Folded canopy plan" {
                    let items = drawing.items(context)?;
                    let folds: Vec<_> = model
                        .roofs
                        .values()
                        .filter(|r| r.parameters.name.starts_with("Canopy "))
                        .collect();
                    ensure(folds.len() == 16, "expected sixteen original canopy folds")?;
                    for roof in folds {
                        let hole = &roof.parameters.holes[0];
                        let center = p(
                            (hole[0].x + hole[1].x + hole[2].x) / 3.0,
                            (hole[0].y + hole[1].y + hole[2].y) / 3.0,
                        );
                        let mut patches = items.iter().filter(|i| i.entity == roof.id()).peekable();
                        ensure(
                            patches.peek().is_some(),
                            "roof fold missing from canopy plan",
                        )?;
                        ensure(
                            !patches.any(|i| i.footprint.contains(center)),
                            "roof plan filled a triangular opening",
                        )?;
                    }
                }
                if !model.rooms.is_empty() {
                    let rooms = drawing.rooms(context)?;
                    let count = model
                        .rooms
                        .values()
                        .filter(|r| Some(r.parameters.level) == view.parameters.level)
                        .count();
                    ensure(
                        rooms.len() == count
                            && rooms
                                .iter()
                                .all(|r| r.diagnostic.is_none() && r.area_m2 > 0.0),
                        "saved plan lost a resolved room",
                    )?;
                    if model.project.parameters.name == "Atlas Reading Rooms" {
                        ensure(
                            rooms.len() == 6
                                && rooms.iter().all(|r| (r.area_m2 - 35.0).abs() < 1e-7),
                            "expected six resolved reading rooms of 35 square metres each",
                        )?;
                    }
                }
                for ramp in model
                    .ramps
                    .values()
                    .filter(|r| Some(r.parameters.lower_level) == view.parameters.level)
                {
                    ensure(
                        drawing.ramps(context)?.iter().any(|item| {
                            item.entity == ramp.id() && item.ascent_direction.is_some()
                        }),
                        "ramp missing its plan direction",
                    )?;
                }
            }
            ViewKind::Section => {
                ensure(
                    !drawing.provider_lines(context)?.is_empty(),
                    "empty section drawing",
                )?;
                if !model.material_patterns.is_empty()
                    && view.parameters.name != "Upper bridge cross section"
                {
                    let hatches = drawing.section_hatches(context)?;
                    for material in model
                        .materials
                        .values()
                        .filter(|m| m.parameters.cut_pattern.is_some())
                    {
                        ensure(
                            hatches
                                .iter()
                                .any(|h| h.surface.material == Some(material.id())),
                            "section lost a patterned material layer",
                        )?;
                    }
                }
            }
            _ => unreachable!(),
        }
    }
    Ok(())
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let refining = args.len() == 3 && args[0] == "--refine";
    if args.len() != 2 && !refining {
        return Err("Usage: stress_structures <rotunda|northlight|court|contour|atlas|oculus|mews|kiln|strata|lime-court|lantern-stair|reedbank> <new-file.osb> or stress_structures --refine <study.osb> <new-file.osb>".into());
    }
    let path = Path::new(args.last().unwrap());
    if path
        .extension()
        .is_none_or(|ext| !ext.eq_ignore_ascii_case("osb"))
        || path.exists()
    {
        return Err("Choose a new .osb output path".into());
    }
    let mut editor = Editor::new()?;
    if refining {
        editor.open(Path::new(&args[1]))?;
        if residential_porches::supports(&editor.document.model().project.parameters.name) {
            residential_porches::refine(&mut editor)?;
        } else if public_details::supports(&editor.document.model().project.parameters.name) {
            public_details::refine(&mut editor)?;
        } else {
            early_studies::refine(&mut editor)?;
        }
        return publish(&mut editor, path);
    }
    let ground = editor.document.model().levels.values().next().unwrap();
    let ground_id = ground.id();
    let building = ground.parameters.building;
    let mut assembly = Assembly::default();
    let (title, section_start, section_end, section_top) =
        match args[0].to_str() {
            Some("lime-court") => {
                residential::lime_court(&mut assembly,ground_id)?;
                ("Lime Court House",p(-1.0,4.86),p(15.5,4.86),4.4)
            }
            Some("lantern-stair") => {
                residential::lantern_stair(&mut assembly,ground_id,building)?;
                ("Lantern Stair House",p(5.13,-1.5),p(5.13,15.4),7.8)
            }
            Some("reedbank") => {
                residential::reedbank(&mut assembly,ground_id,building)?;
                ("Reedbank House",p(7.562,-3.49),p(7.562,6.51),6.2)
            }
            Some("rotunda") => {
                buildings::rotunda(&mut assembly, ground_id);
                ("Tideline Rotunda", p(-14.0, 0.9), p(14.0, 0.9), 5.5)
            }
            Some("northlight") => {
                buildings::northlight(&mut assembly, ground_id)?;
                ("Northlight Works", p(0.12, -23.0), p(0.12, 23.0), 8.0)
            }
            Some("court") => {
                buildings::court(&mut assembly, ground_id, building);
                ("Switchback Court", p(-13.0, 1.15), p(13.0, 1.15), 18.0)
            }
            Some("contour") => {
                public_spaces::contour(&mut assembly, ground_id, building);
                (
                    "Contour Walk",
                    public_spaces::oblique(p(-11.0, 5.4)),
                    public_spaces::oblique(p(11.0, 5.4)),
                    9.0,
                )
            }
            Some("atlas") => {
                public_spaces::atlas(&mut assembly, ground_id)?;
                ("Atlas Reading Rooms", p(-12.0, 2.5), p(12.0, 2.5), 5.0)
            }
            Some("oculus") => {
                public_spaces::oculus(&mut assembly, ground_id);
                ("Oculus Market", p(-10.0, 4.0), p(10.0, 4.0), 6.0)
            }
            Some("mews") => {
                portfolio::mews(&mut assembly, ground_id);
                ("Compass Mews", p(-15.0, 0.75), p(15.0, 0.75), 5.0)
            }
            Some("kiln") => {
                let model = editor.document.model();
                portfolio::kiln(&mut assembly, ground_id, model.existing_phase().unwrap(), model.latest_phase().unwrap());
                ("Kiln Yard", p(-13.0, 2.6), p(14.0, 2.6), 11.0)
            }
            Some("strata") => {
                portfolio::strata(&mut assembly, ground_id, building)?;
                ("Strata Lookout", p(-10.4, 0.77), p(10.4, 0.77), 14.5)
            }
            _ => return Err(
                "Unknown structure. Choose rotunda, northlight, court, contour, atlas, oculus, mews, kiln, strata, lime-court, lantern-stair, or reedbank"
                    .into(),
            ),
        };
    assembly.commands.push(Command::RenameProject(title.into()));
    editor.commands(title, assembly.commands)?;
    let assembled = editor.document.model().clone();
    let scene = editor.scene.clone();
    let expected = assembled.walls.len()
        + assembled.openings.len()
        + assembled.floors.len()
        + assembled.columns.len()
        + assembled.roofs.len()
        + assembled.curtain_systems.len()
        + assembled.stairs.len()
        + assembled.railings.len()
        + assembled.ramps.len()
        + assembled.ceilings.len()
        + assembled.casework.len();
    ensure(scene.len() == expected, "missing model geometry")?;
    for mesh in scene.values() {
        mesh.validate()?;
        ensure(mesh.signed_volume() > 0.0, "nonpositive solid volume")?;
    }
    for roof in assembled.roofs.values() {
        let params = &roof.parameters;
        let volume = params.footprint().area() * params.thickness;
        ensure(
            (scene[&roof.id()].signed_volume() - volume).abs() < 1e-7,
            "roof volume disagrees with perforated footprint",
        )?;
    }
    editor.undo()?;
    ensure(editor.scene.is_empty(), "undo left geometry in the scene")?;
    editor.redo()?;
    ensure(
        editor.document.model() == &assembled && editor.scene == scene,
        "redo changed the assembly or its geometry",
    )?;
    for level in assembled.levels.values() {
        let name = format!("{} plan", level.parameters.name);
        let id = editor.create_floor_plan(&name, level.id())?;
        if args[0] == "reedbank" && level.id() == ground_id {
            let mut settings = editor.document.model().views[&id].parameters.plan.unwrap();
            settings.range.cut = 0.55;
            settings.range.top = 1.02;
            editor.update_floor_plan(id, &name, ground_id, settings)?;
        }
        if args[0] == "strata" && level.parameters.name == "Gallery 2" {
            let mut settings = editor.document.model().views[&id].parameters.plan.unwrap();
            settings.range.depth = -0.16;
            editor.update_floor_plan(id, &name, level.id(), settings)?;
        }
    }
    if args[0] == "mews" {
        portfolio::place_studios(&mut editor)?;
    }
    if args[0] == "kiln" {
        portfolio::phase_plans(&mut editor, ground_id)?;
    }
    if !assembled.ceilings.is_empty() {
        editor.create_reflected_ceiling_plan("Reading room lightwells", ground_id)?;
    }
    if args[0] == "oculus" {
        let name = "Folded canopy plan";
        let id = editor.create_floor_plan(name, ground_id)?;
        let mut settings = editor.document.model().views[&id].parameters.plan.unwrap();
        settings.range.cut = 4.26;
        settings.range.top = 5.6;
        editor.update_floor_plan(id, name, ground_id, settings)?;
    }
    editor.create_section_view(
        "Long section",
        ground_id,
        SectionViewSettings::new(section_start, section_end, -1.0, section_top),
    )?;
    let detail = match args[0].to_str() {
        Some("mews") => Some((
            "Window bench section",
            p(-1.17, -13.55),
            p(-1.17, -6.1),
            4.7,
        )),
        Some("kiln") => Some((
            "Display hall cross section",
            p(-4.58, -7.45),
            p(-4.58, 5.65),
            6.4,
        )),
        Some("strata") => Some((
            "Lift and bridge section",
            p(0.48, -7.2),
            p(0.48, 10.5),
            12.2,
        )),
        _ => None,
    };
    if let Some((name, start, end, top)) = detail {
        editor.create_section_view(
            name,
            ground_id,
            SectionViewSettings::new(start, end, -1.0, top),
        )?;
    }
    let roof_detail = match args[0].to_str() {
        Some("mews") => Some((
            "Court shelter cross section",
            p(-0.94, -3.60),
            p(-0.94, 3.60),
            -0.34,
            3.45,
        )),
        Some("kiln") => Some((
            "North rooflight section",
            p(-7.30, 1.55),
            p(-7.30, 5.38),
            3.80,
            5.65,
        )),
        Some("strata") => Some((
            "Upper bridge cross section",
            p(-1.85, 6.58),
            p(1.85, 6.58),
            6.45,
            10.05,
        )),
        _ => None,
    };
    if let Some((name, start, end, bottom, top)) = roof_detail {
        editor.create_section_view(
            name,
            ground_id,
            SectionViewSettings::new(start, end, bottom, top),
        )?;
    }
    if matches!(args[0].to_str(), Some("rotunda" | "northlight" | "court")) {
        early_studies::refine(&mut editor)?;
    }
    if public_details::supports(title) {
        public_details::refine(&mut editor)?;
    }
    if residential_porches::supports(title) {
        residential_porches::refine(&mut editor)?;
    }
    publish(&mut editor, path)
}

fn publish(
    editor: &mut Editor,
    path: &Path,
) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let title = editor.document.model().project.parameters.name.clone();
    let parent = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let staging = tempfile::tempdir_in(parent)?;
    let staged = staging.path().join("project.osb");
    editor.save(&staged)?;
    let mut reopened = Editor::new()?;
    reopened.open(&staged)?;
    ensure(
        reopened.document.model() == editor.document.model(),
        "save/reopen changed the model",
    )?;
    ensure(
        reopened.scene == editor.scene,
        "save/reopen changed the geometry",
    )?;
    verify_drawings(&reopened)?;
    if title == "Compass Mews" {
        portfolio::check_shared_edit(&mut reopened)?;
    }
    let meshes = reopened.scene.len();
    let triangles: usize = reopened
        .scene
        .values()
        .map(|mesh| mesh.triangles.len())
        .sum();
    // The verified archive and destination share a filesystem. Publish without clobbering.
    tempfile::TempPath::try_from_path(staged)?.persist_noclobber(path)?;
    println!(
        "{title}: {meshes} meshes, {triangles} triangles, {} saved 2D views",
        reopened
            .document
            .model()
            .views
            .values()
            .filter(|v| v.parameters.kind != ViewKind::Perspective)
            .count()
    );
    Ok(())
}
