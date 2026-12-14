//! Build, exercise and save one of the native architectural stress fixtures.
mod buildings;
mod commercial;
mod commercial_thresholds;
mod courtyard;
mod early_studies;
mod fittings;
mod gathering_spaces;
mod interventions;
mod light_studies;
mod original_workrooms;
mod portfolio;
mod public_details;
mod public_envelopes;
mod public_spaces;
mod public_thresholds;
mod residential;
mod residential_exteriors;
mod residential_garden_rooms;
mod residential_interiors;
mod residential_porches;
mod spans;
mod working_spaces;

use commercial_thresholds::craft;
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

    fn rooms(&mut self, level: Id, labels: &[(&str, &str, f64, f64)]) -> Result<()> {
        let paths: Vec<_> = self
            .commands
            .iter()
            .filter_map(|cmd| match cmd {
                Command::AddWall(w) if w.parameters.level == level => {
                    Some((w.id(), w.parameters.path))
                }
                Command::AddRoomSeparationLine(s) if s.parameters.level == level => {
                    Some((s.id(), straight(s.parameters.start, s.parameters.end)))
                }
                _ => None,
            })
            .collect();
        let faces = os_geometry::rooms::derive_path_faces(&paths)
            .map_err(|e| os_core::Error::Invalid(format!("Room graph: {e:?}")))?;
        let mut occupied = std::collections::BTreeSet::new();
        for &(number, name, x, y) in labels {
            let seed = p(x, y);
            let face = faces
                .assign_seed(seed)
                .map_err(|e| os_core::Error::Invalid(format!("{name}: {e:?}")))?;
            let signature = face.key.host_signature();
            ensure(
                occupied.insert(signature.clone()),
                "Two rooms occupy one face",
            )?;
            let parameters = RoomParams {
                number: number.into(),
                name: name.into(),
                level,
                seed,
                boundary_signature: signature,
                floor_finish: None,
                wall_finish: None,
                ceiling_finish: None,
                floor_material: None,
                wall_material: None,
                ceiling_material: None,
            };
            parameters
                .validate()
                .map_err(|e| os_core::Error::Invalid(format!("{name}: {e}")))?;
            self.commands
                .push(Command::AddRoom(Room::new("core.room", parameters)));
        }
        Ok(())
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
                    if model.project.parameters.name == "Folio Library"
                        && view.parameters.name == "Gallery plan"
                    {
                        let gallery_area = 16.8 * 21.6 - 9.24 * 15.74 - 1.46 * 5.52;
                        let total = rooms.iter().map(|r| r.area_m2).sum::<f64>();
                        ensure(
                            rooms.len() == 5 && (total - gallery_area).abs() < 1e-7,
                            "gallery area must exclude both floor openings",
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
                    && craft::detail(&model.project.parameters.name)
                        .is_none_or(|(_, cut)| view.parameters.name != cut.name)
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
    let mut args: Vec<_> = std::env::args_os().skip(1).collect();
    let base_only = args.first().is_some_and(|arg| arg == "--base");
    if base_only {
        args.remove(0);
    }
    let next_only = args.first().is_some_and(|arg| arg == "--refine-next");
    let refining = args.len() == 3 && (args[0] == "--refine" || next_only);
    if args.len() != 2 && (!refining || base_only) {
        return Err("Use [--base] <study-key> <new.osb>, or --refine / --refine-next <study.osb> <new.osb>. See fixtures/README.md for study keys.".into());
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
        if courtyard::ready(editor.document.model()) {
            courtyard::refine(&mut editor)?;
            return publish(&mut editor, path);
        }
        if let Some(rounds) = commercial_thresholds::application::rounds(
            &editor.document.model().project.parameters.name,
        ) {
            commercial_thresholds::application::apply(&mut editor, &rounds, next_only)?;
            return publish(&mut editor, path);
        } else if craft::ready(editor.document.model()) {
            craft::apply(&mut editor)?;
            return publish(&mut editor, path);
        } else if next_only {
            return Err("--refine-next takes an architectural work sample".into());
        } else if let Some(details) =
            commercial_thresholds::details(&editor.document.model().project.parameters.name)
        {
            commercial_thresholds::refine(&mut editor, details)?;
        } else if residential_garden_rooms::supports(
            &editor.document.model().project.parameters.name,
        ) {
            residential_garden_rooms::refine(&mut editor)?;
        } else if residential_porches::supports(&editor.document.model().project.parameters.name) {
            residential_porches::refine(&mut editor)?;
        } else if public_details::supports(&editor.document.model().project.parameters.name) {
            public_details::refine(&mut editor)?;
        } else {
            early_studies::refine(&mut editor)?;
        }
        craft::apply(&mut editor)?;
        return publish(&mut editor, path);
    }
    let ground = editor.document.model().levels.values().next().unwrap();
    let ground_id = ground.id();
    let building = ground.parameters.building;
    let mut assembly = Assembly::default();
    let (title, section_start, section_end, section_top) = match args[0].to_str() {
        Some("folio") => {
            light_studies::library(&mut assembly, ground_id, building)?;
            ("Folio Library", p(0., -2.8), p(0., 22.3), 9.6)
        }
        Some("saltstep") => {
            light_studies::baths(&mut assembly, ground_id)?;
            ("Saltstep Baths", p(0., -8.6), p(0., 18.), 5.8)
        }
        Some("pinefold") => {
            residential::pinefold(&mut assembly, ground_id)?;
            ("Pinefold Retreat", p(-1., 4.10), p(18., 4.10), 6.65)
        }
        Some("sundial") => {
            spans::forum(&mut assembly, ground_id);
            ("Sundial Forum", p(-17., 0.), p(17., 0.), 9.)
        }
        Some("tideway") => {
            spans::crossing(&mut assembly, ground_id);
            ("Tideway Crossing", p(-26., -3.), p(26., -3.), 11.)
        }
        Some("helix") => {
            spans::tower(&mut assembly, ground_id, building)?;
            (
                "Helix Winter Garden",
                p(-13., 0.8),
                p(13., 0.8),
                spans::TOWER_TOP,
            )
        }
        Some("spindle-hall") => {
            commercial::development::mill(&mut assembly, ground_id)?;
            portfolio::apply_phase(
                &mut assembly,
                0,
                editor.document.model().existing_phase().unwrap(),
                None,
            );
            (
                "Spindle Hall Materials Exchange",
                p(6.1, -3.4),
                p(6.1, 10.7),
                6.4,
            )
        }
        Some("rill-court") => {
            commercial::development::school(&mut assembly, ground_id)?;
            ("Rill Court Classroom", p(9.0, -0.7), p(9.0, 11.5), 5.5)
        }
        Some("juniper-walk") => {
            commercial::development::homes(&mut assembly, ground_id, building)?;
            ("Juniper Walk Apartments", p(2.36, -4.3), p(2.36, 10.9), 7.4)
        }
        Some("fold-street") => {
            commercial::career::printworks(&mut assembly, ground_id)?;
            ("Fold Street Printworks", p(6.1, -1.1), p(6.1, 12.8), 6.5)
        }
        Some("stillwater") => {
            commercial::career::listening(&mut assembly, ground_id)?;
            ("Stillwater Listening Room", p(-0.6, 3.8), p(15.0, 3.8), 5.8)
        }
        Some("cairn-loop") => {
            commercial::career::trailhead(&mut assembly, ground_id, building)?;
            ("Cairn Loop Trailhead", p(-2.5, -1.5), p(15.0, -1.5), 4.8)
        }
        Some("quayline") => {
            commercial::warehouses::quayline(&mut assembly, ground_id)?;
            ("Quayline Transfer Shed", p(9.9, -6.2), p(9.9, 21.2), 8.1)
        }
        Some("pomona") => {
            commercial::warehouses::pomona(&mut assembly, ground_id)?;
            ("Pomona Cold Store", p(11.4, -4.6), p(11.4, 19.8), 7.4)
        }
        Some("rafter-row") => {
            commercial::warehouses::rafter_row(&mut assembly, ground_id)?;
            ("Rafter Row Timber Depot", p(11.6, -6.8), p(11.6, 13.8), 8.2)
        }
        Some("hearth-lane") => {
            commercial::bakehouse(&mut assembly, ground_id)?;
            ("Hearth Lane Bakehouse", p(2.05, -2.4), p(2.05, 11.3), 5.9)
        }
        Some("spoke-yard") => {
            commercial::cycles(&mut assembly, ground_id)?;
            ("Spoke Yard Cycles", p(-0.72, 1.55), p(18.65, 1.55), 5.8)
        }
        Some("fern-court") => {
            commercial::offices(&mut assembly, ground_id)?;
            ("Fern Court Offices", p(-0.65, 5.90), p(16.65, 5.90), 5.8)
        }
        Some("loomlight") => {
            residential::loomlight(&mut assembly, ground_id)?;
            ("Loomlight House", p(2.82, -1.85), p(2.82, 8.74), 4.65)
        }
        Some("corbel-garden") => {
            residential::corbel_garden(&mut assembly, ground_id)?;
            (
                "Corbel Garden House",
                p(10.66, -1.05),
                p(10.66, 10.12),
                3.65,
            )
        }
        Some("copper-kite") => {
            residential::copper_kite(&mut assembly, ground_id, building)?;
            ("Copper Kite House", p(5.96, -2.18), p(5.96, 9.28), 8.75)
        }
        Some("lime-court") => {
            residential::lime_court(&mut assembly, ground_id)?;
            ("Lime Court House", p(-1.0, 4.86), p(15.5, 4.86), 4.4)
        }
        Some("lantern-stair") => {
            residential::lantern_stair(&mut assembly, ground_id, building)?;
            ("Lantern Stair House", p(5.13, -1.5), p(5.13, 15.4), 7.8)
        }
        Some("reedbank") => {
            residential::reedbank(&mut assembly, ground_id, building)?;
            ("Reedbank House", p(7.562, -3.49), p(7.562, 6.51), 6.2)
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
            portfolio::kiln(
                &mut assembly,
                ground_id,
                model.existing_phase().unwrap(),
                model.latest_phase().unwrap(),
            );
            ("Kiln Yard", p(-13.0, 2.6), p(14.0, 2.6), 11.0)
        }
        Some("strata") => {
            portfolio::strata(&mut assembly, ground_id, building)?;
            ("Strata Lookout", p(-10.4, 0.77), p(10.4, 0.77), 14.5)
        }
        _ => return Err("Unknown structure. See fixtures/README.md for study keys.".into()),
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
    if args[0] == "spindle-hall" {
        commercial::development::mill_plans(&mut editor, ground_id)?;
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
    if args[0] == "saltstep" {
        let name = "Canopy plan";
        let id = editor.create_floor_plan(name, ground_id)?;
        let mut settings = editor.document.model().views[&id].parameters.plan.unwrap();
        settings.range.cut = 4.78;
        settings.range.top = 5.60;
        editor.update_floor_plan(id, name, ground_id, settings)?;
    }
    let section_bottom = match args[0].to_str() {
        Some("tideway") => -3.0,
        Some("saltstep" | "pinefold") => -1.8,
        _ => -1.0,
    };
    editor.create_section_view(
        "Long section",
        ground_id,
        SectionViewSettings::new(section_start, section_end, section_bottom, section_top),
    )?;
    let detail = match args[0].to_str() {
        Some("folio") => Some(("Reading hall and galleries", p(-9., 10.8), p(9., 10.8), 9.6)),
        Some("pinefold") => Some(("Deck and great room", p(13., -2.8), p(13., 8.8), 6.65)),
        Some("saltstep") => Some(("Pool and side galleries", p(-8., 7.5), p(8., 7.5), 5.8)),
        Some("sundial") => {
            let angle = std::f64::consts::PI / 24.;
            let at = |r: f64| p(r * angle.cos(), r * angle.sin());
            Some(("Banks and skylights", at(-17.), at(17.), 9.))
        }
        Some("tideway") => Some(("Crown and promenade", p(0., -5.), p(0., 5.), 11.)),
        Some("helix") => Some((
            "Paired stair flights",
            p(0., -13.),
            p(0., 13.),
            spans::TOWER_TOP,
        )),
        Some("fold-street") => Some(("Pressroom to paper store", p(-0.7, 8.6), p(18.7, 8.6), 6.5)),
        Some("stillwater") => Some(("Foyer and sound lock", p(1.45, -2.2), p(1.45, 11.4), 5.8)),
        Some("cairn-loop") => Some(("Landing to map room", p(13.05, -2.7), p(13.05, 7.6), 5.2)),
        Some("quayline") => Some((
            "Dispatch and transfer lanes",
            p(-0.6, 3.1),
            p(30.6, 3.1),
            7.7,
        )),
        Some("pomona") => Some(("Twin chill rooms", p(-0.6, 13.4), p(22.6, 13.4), 7.3)),
        Some("rafter-row") => Some((
            "Stock hall and cutting shop",
            p(-0.6, 9.25),
            p(29.6, 9.25),
            8.2,
        )),
        Some("hearth-lane") => Some(("Three shopfront arches", p(-0.42, 0.0), p(14.42, 0.0), 4.24)),
        Some("spoke-yard") => Some((
            "Repair benches and lantern",
            p(14.20, -0.65),
            p(14.20, 11.7),
            5.8,
        )),
        Some("fern-court") => Some((
            "Arrival through the forecourt",
            p(8.0, -1.2),
            p(8.0, 11.85),
            4.2,
        )),
        Some("loomlight") => Some((
            "Studio to living room",
            p(-0.75, 2.37),
            p(14.68, 2.37),
            4.65,
        )),
        Some("corbel-garden") => {
            Some(("Three corbelled bays", p(7.85, 0.30), p(15.27, 0.30), 3.30))
        }
        Some("copper-kite") => Some(("Hip roof and study", p(-0.74, 4.22), p(7.94, 4.22), 8.75)),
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
            SectionViewSettings::new(start, end, section_bottom, top),
        )?;
    }
    let roof_detail = match args[0].to_str() {
        Some("folio") => Some((
            "Ridge light and oak rib",
            p(-2.4, 10.8),
            p(2.4, 10.8),
            7.25,
            9.5,
        )),
        Some("pinefold") => Some(("Forest eave", p(15.8, 0.12), p(17.9, 0.12), 2.0, 4.3)),
        Some("saltstep") => Some(("Waterline and coping", p(1.9, 6.), p(3.8, 6.), -1.55, 0.42)),
        Some("sundial") => Some(("Fold and pier", p(11., 0.), p(15., 0.), 3.2, 6.)),
        Some("tideway") => Some(("Deck and hanger", p(3., -3.8), p(3., -1.5), -1., 1.6)),
        Some("helix") => Some(("Terrace edge", p(5., 0.), p(12., 0.), 19.8, 24.)),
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
    if residential_garden_rooms::supports(title) {
        residential_garden_rooms::refine(&mut editor)?;
    }
    if let Some(details) = commercial_thresholds::details(title) {
        commercial_thresholds::refine(&mut editor, details)?;
    }
    if let Some(rounds) = commercial_thresholds::application::rounds(title) {
        if !base_only {
            commercial_thresholds::application::apply(&mut editor, &rounds, false)?;
        }
    } else if base_only {
        return Err("--base takes an architectural work sample with design rounds".into());
    } else if matches!(args[0].to_str(), Some("sundial" | "tideway" | "helix")) {
        spans::check(&editor, title)?;
    } else if args[0] == "saltstep" {
        light_studies::check_baths(editor.document.model())?;
    } else if args[0] == "pinefold" {
        ensure(assembled.rooms.len() == 5, "Missing retreat room")?;
    } else if args[0] == "folio" {
        light_studies::check_library(editor.document.model())?;
    } else {
        craft::apply(&mut editor)?;
    }
    publish(&mut editor, path)
}

fn publish(
    editor: &mut Editor,
    path: &Path,
) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let title = editor.document.model().project.parameters.name.clone();
    if title == "Spindle Hall Materials Exchange" {
        commercial::development::mill_view_phases(editor)?;
    }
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
    if title == "Helix Winter Garden" {
        spans::check_fin_edit(&mut reopened)?;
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
