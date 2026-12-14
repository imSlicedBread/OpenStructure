use os_core::{Id, Point2};
use os_geometry::{GeometryKernel, PrismKernel};
use os_ifc::{IfcAdapter, WallIfc};
use os_model::{
    Casework, CaseworkParams, CaseworkType, CaseworkTypeParams, Column, ColumnParams, DoorHinge,
    DoorSwing, Level, LevelParams, Model, Opening, OpeningDefinition, OpeningFamily,
    OpeningHostCut, OpeningKind, OpeningParams, OpeningType, OpeningTypeParams, Ramp, RampParams,
    Stair, StairParams, StairRailing, StairRailingParams, StairRailingSide, StairRailingType,
    StairRailingTypeParams, Wall, WallParams, WindowPanePosition,
};

fn model() -> Model {
    let mut m = Model::new("Project 'quoted' \\ café 🧱");
    let building = *m.buildings.keys().next().unwrap();
    let level = Level::new(
        "core.level",
        LevelParams {
            name: "Upper étage".into(),
            elevation: 4.2,
            building,
        },
    );
    let upper = level.id();
    m.levels.insert(upper, level);
    let ground = *m
        .levels
        .values()
        .find(|l| l.parameters.elevation == 0.)
        .map(|l| &l.header.id)
        .unwrap();
    for (level, start, end) in [
        (ground, Point2::new(-2., 1.), Point2::new(2., 4.)),
        (upper, Point2::new(8., -3.), Point2::new(5., -7.)),
    ] {
        let wall = Wall::new(
            "org.openstructure.walls.wall",
            WallParams {
                name: "Wall 'α'".into(),
                path: os_model::WallPath::Straight { start, end },
                thickness: 0.3,
                height: 3.5,
                level,
                material: None,
            },
        );
        m.walls.insert(wall.id(), wall);
    }
    m
}

fn add_grid(model: &mut Model, building: Id, name: &str, start: [f64; 2], end: [f64; 2]) {
    let grid = os_model::Grid::new(
        "core.grid",
        os_model::GridParams {
            name: name.into(),
            building,
            start: Point2::new(start[0], start[1]),
            end: Point2::new(end[0], end[1]),
        },
    );
    model.grids.insert(grid.id(), grid);
}

fn set_renovation_phases(model: &mut Model) -> [Id; 3] {
    use os_model::{ElementLifecycle, new_phase};

    let phases = model.ordered_phases();
    let (existing, construction) = (phases[0].id(), phases[1].id());
    let phase = new_phase("Renovation 窓", 2);
    let renovation = phase.id();
    model.phases.insert(renovation, phase);
    let mut walls = model.walls.keys().copied();
    let demolished = walls.next().unwrap();
    let retained = walls.next().unwrap();
    model.element_lifecycles.insert(
        demolished,
        ElementLifecycle {
            created_in: existing,
            demolished_in: Some(renovation),
        },
    );
    model.element_lifecycles.insert(
        retained,
        ElementLifecycle {
            created_in: construction,
            demolished_in: None,
        },
    );
    for opening in model.openings.values() {
        if opening.parameters.host == demolished {
            let created_in = if opening.parameters.offset < 1. {
                existing
            } else {
                renovation
            };
            model.element_lifecycles.insert(
                opening.id(),
                ElementLifecycle {
                    created_in,
                    demolished_in: Some(renovation),
                },
            );
        } else if opening.parameters.offset > 1. {
            model.element_lifecycles.insert(
                opening.id(),
                ElementLifecycle {
                    created_in: construction,
                    demolished_in: None,
                },
            );
        }
    }
    [existing, construction, renovation]
}

fn add_floor(model: &mut Model, level: Id, with_holes: bool, material: Option<Id>) -> Id {
    let ring = |points: &[(f64, f64)]| points.iter().map(|&(x, y)| Point2::new(x, y)).collect();
    let floor = os_model::Floor::new(
        "core.floor",
        os_model::FloorParams {
            name: if with_holes {
                "Floor with cutouts 窓"
            } else {
                "Entry slab"
            }
            .into(),
            level,
            material,
            boundary: ring(&[
                (-2., -1.),
                (5., -1.),
                (5., 4.),
                (2., 4.),
                (2., 6.),
                (-2., 6.),
            ]),
            holes: if with_holes {
                vec![
                    ring(&[(-1., 0.), (-1., 1.), (0., 1.), (0., 0.)]),
                    ring(&[(3., 1.), (4., 2.), (3., 3.)]),
                ]
            } else {
                Vec::new()
            },
            thickness: if with_holes { 0.37 } else { 0.25 },
            top_offset: if with_holes { -0.175 } else { 0.13 },
        },
    );
    let id = floor.id();
    model.floors.insert(id, floor);
    id
}

#[test]
fn floor_slabs_preserve_closed_loops_materials_and_storey_offsets() {
    let mut model = hosted(OpeningKind::Window, true, DoorHinge::Start, DoorSwing::Left);
    assign_opening_materials(&mut model);
    let shared = model
        .opening_types
        .values()
        .next()
        .unwrap()
        .parameters
        .family
        .panel_material;
    let phases = set_renovation_phases(&mut model);
    let levels = model.levels.keys().copied().collect::<Vec<_>>();
    let holed = add_floor(&mut model, levels[0], true, shared);
    add_floor(&mut model, levels[1], false, None);
    model.element_lifecycles.insert(
        holed,
        os_model::ElementLifecycle {
            created_in: phases[1],
            demolished_in: Some(phases[2]),
        },
    );
    let ifc = exported(&model);
    let slabs = rows(&ifc, "IFCSLAB");
    assert_eq!(slabs.len(), 2);
    assert_eq!(rows(&ifc, "IFCARBITRARYPROFILEDEFWITHVOIDS").len(), 1);
    let imported = WallIfc.import(ifc.as_bytes()).unwrap();
    assert_eq!(imported.floors, model.floors);
    assert_eq!(imported.materials, model.materials);
    assert_eq!(imported.element_lifecycles, model.element_lifecycles);
    assert_eq!(imported.walls, model.walls);
    assert_eq!(imported.openings, model.openings);

    rejected(&change(&ifc, slabs[0], |args| args[8] = ".ROOF.".into()));
    let prism = solid(&ifc, slabs[0]);
    let axis = reference(&ifc, prism, 1);
    let origin = reference(&ifc, axis, 0);
    rejected(&change(&ifc, origin, |args| {
        args[0] = "(0.0,0.0,0.0)".into()
    }));
    let profile = rows(&ifc, "IFCARBITRARYPROFILEDEFWITHVOIDS")[0];
    let outer = reference(&ifc, profile, 2);
    rejected(&change(&ifc, profile, |args| {
        args[3] = format!("(#{outer})")
    }));
    let polyline = args(&ifc, outer)[0].clone();
    let last = polyline.rfind(',').unwrap();
    rejected(&change(&ifc, outer, |args| {
        args[0] = format!("{})", &polyline[..last])
    }));
}

#[test]
fn phase_catalog_and_hosted_lifecycles_round_trip_without_flattening() {
    use os_model::PhaseStatus;
    for kind in [OpeningKind::Door, OpeningKind::Window] {
        let mut model = hosted(kind, true, DoorHinge::Start, DoorSwing::Left);
        let phases = set_renovation_phases(&mut model);
        let ifc = exported(&model);
        let imported = WallIfc.import(ifc.as_bytes()).unwrap();
        assert_eq!(imported.phases, model.phases);
        assert_eq!(imported.element_lifecycles, model.element_lifecycles);
        assert_eq!(imported.openings, model.openings);
        let statuses = imported
            .openings
            .keys()
            .map(|id| phases.map(|phase| imported.phase_status(*id, phase).unwrap()))
            .collect::<Vec<_>>();
        assert!(
            statuses
                .iter()
                .any(|statuses| statuses[2] == PhaseStatus::Temporary)
        );
        assert!(
            statuses
                .iter()
                .any(|statuses| statuses[2] == PhaseStatus::Demolished)
        );
        assert!(
            statuses
                .iter()
                .any(|statuses| statuses[1] == PhaseStatus::New)
        );
        assert!(statuses.contains(&[PhaseStatus::Existing; 3]));
        let properties = rows(&ifc, "IFCPROPERTYSINGLEVALUE");
        let ordinal = properties
            .iter()
            .copied()
            .find(|id| args(&ifc, *id)[2] == "IFCINTEGER(2)")
            .unwrap();
        for value in [
            "IFCINTEGER(0)",
            "IFCINTEGER(3)",
            "IFCREAL(2.0)",
            "IFCINTEGER(2.0)",
        ] {
            rejected(&change(&ifc, ordinal, |args| args[2] = value.into()));
        }
        let label = properties
            .iter()
            .copied()
            .find(|id| args(&ifc, *id)[2].starts_with("IFCLABEL("))
            .unwrap();
        rejected(&change(&ifc, label, |args| {
            args[2] = "IFCLABEL('Mismatch')".into()
        }));
        let phases_set = property_set(&ifc, "OpenStructure_Phases");
        let relation = rows(&ifc, "IFCRELDEFINESBYPROPERTIES")
            .into_iter()
            .find(|id| reference(&ifc, *id, 5) == phases_set)
            .unwrap();
        rejected(&remove(&ifc, relation));
    }
}

#[test]
fn building_grids_round_trip_straight_extents_and_axis_identity() {
    let mut model = model();
    let main = *model.buildings.keys().next().unwrap();
    let site = *model.sites.keys().next().unwrap();
    let mut building = |name: &str| {
        let b = os_model::Building::new(
            "core.building",
            os_model::BuildingParams {
                name: name.into(),
                site,
            },
        );
        let id = b.id();
        model.buildings.insert(id, b);
        id
    };
    let skew = building("Angled wing");
    let solo = building("Single datum");
    let complex = building("Three datum directions");
    let near = building("Close angle tolerances");
    for (building, name, start, end) in [
        (main, "Grid 'α'", [-4., 0.], [5., 0.]),
        (main, "Grid B", [5., 2.], [-4., 2.]),
        (main, "1", [0., -4.], [0., 5.]),
        (main, "2", [3., 5.], [3., -4.]),
        (skew, "A", [-3., 0.], [3., 0.]),
        (skew, "1", [3., 1.], [0., -2.]),
        (solo, "A", [70., 50.], [65., 3.]),
        (complex, "A", [-2., 0.], [2., 0.]),
        (complex, "B", [-2., -2.], [2., 2.]),
        (complex, "C", [0., -2.], [0., 2.]),
        (near, "A", [0., 0.], [1., 0.]),
        (near, "B", [0., 1.], [1., 1. + 9e-9]),
        (near, "C", [0., 0.], [9e-9, 1.]),
    ] {
        add_grid(&mut model, building, name, start, end);
    }
    let ifc = exported(&model);
    let grids = rows(&ifc, "IFCGRID");
    assert_eq!(grids.len(), 3);
    assert_eq!(rows(&ifc, "IFCGRIDAXIS").len(), 9);
    let annotations = rows(&ifc, "IFCANNOTATION");
    assert_eq!(annotations.len(), 4);
    let imported = WallIfc.import(ifc.as_bytes()).unwrap();
    assert_eq!(imported.grids, model.grids);
    assert_eq!(imported.buildings, model.buildings);
    assert_eq!(imported.levels, model.levels);
    assert_eq!(imported.walls, model.walls);

    rejected(&change(&ifc, grids[0], |a| a[10] = ".RADIAL.".into()));
    let axis = rows(&ifc, "IFCGRIDAXIS")[0];
    rejected(&change(&ifc, axis, |a| a[2] = ".F.".into()));
    rejected(&change(&ifc, annotations[0], |a| {
        a[4] = "'Other annotation'".into()
    }));
    let building = rows(&ifc, "IFCBUILDING")[0];
    let invalid_parent = rows(&ifc, "IFCBUILDINGSTOREY")[0];
    let containment = rows(&ifc, "IFCRELCONTAINEDINSPATIALSTRUCTURE")
        .into_iter()
        .find(|row| reference(&ifc, *row, 5) == building)
        .unwrap();
    rejected(&change(&ifc, containment, |a| {
        a[5] = format!("#{invalid_parent}")
    }));
}

#[test]
fn native_roof_exchange_fails_closed_in_both_directions() {
    let mut m = model();
    let bytes = WallIfc.export_report(&m).unwrap().value;
    let text = String::from_utf8(bytes).unwrap();
    let with_roof = text.replacen(
        "ENDSEC;\nEND-ISO-10303-21;",
        "#99999=IFCROOF('roof',$,'Roof',$,$,$,$,$,.SHED_ROOF.);\nENDSEC;\nEND-ISO-10303-21;",
        1,
    );
    assert_ne!(with_roof, text);
    let error = WallIfc.import_report(with_roof.as_bytes()).unwrap_err();
    assert!(error.to_string().contains("IFCROOF"), "{error}");
    let roof = os_model::Roof::new(
        "core.roof",
        os_model::RoofParams {
            name: "Roof".into(),
            level: *m.levels.keys().next().unwrap(),
            material: None,
            boundary: vec![
                Point2::new(0., 0.),
                Point2::new(4., 0.),
                Point2::new(0., 4.),
            ],
            holes: vec![],
            thickness: 0.2,
            top_offset: 3.,
            slope_start: Point2::new(0., 0.),
            slope_end: Point2::new(1., 0.),
            rise_per_run: 0.25,
        },
    );
    m.roofs.insert(roof.id(), roof);
    assert!(
        WallIfc
            .export_report(&m)
            .unwrap_err()
            .to_string()
            .contains("native roofs")
    );
}

#[test]
fn native_ceiling_exchange_fails_closed_in_both_directions() {
    let mut m = model();
    let bytes = WallIfc.export_report(&m).unwrap().value;
    let text = String::from_utf8(bytes).unwrap();
    let with_ceiling = text.replacen(
        "ENDSEC;\nEND-ISO-10303-21;",
        "#99999=IFCCOVERING('ceiling',$,'Ceiling',$,$,$,$,$,.CEILING.);\nENDSEC;\nEND-ISO-10303-21;",
        1,
    );
    assert_ne!(with_ceiling, text);
    let error = WallIfc.import_report(with_ceiling.as_bytes()).unwrap_err();
    assert!(error.to_string().contains("IFCCOVERING"), "{error}");

    let ceiling = os_model::Ceiling::new(
        "core.ceiling",
        os_model::CeilingParams {
            name: "Ceiling".into(),
            level: *m.levels.keys().next().unwrap(),
            material: None,
            boundary_room: None,
            boundary: vec![
                Point2::new(0., 0.),
                Point2::new(4., 0.),
                Point2::new(0., 4.),
            ],
            holes: vec![],
            thickness: 0.12,
            elevation_offset: 2.55,
        },
    );
    m.ceilings.insert(ceiling.id(), ceiling);
    assert!(
        WallIfc
            .export_report(&m)
            .unwrap_err()
            .to_string()
            .contains("native ceilings")
    );
}

#[test]
fn semantic_geometry_round_trip_and_explicit_losses() {
    let m = model();
    let output = WallIfc.export_report(&m).unwrap();
    assert_eq!(output.warnings.len(), 1);
    assert!(WallIfc.export(&m).is_err());
    let input = WallIfc.import_report(&output.value).unwrap();
    let b = input.value;
    assert!(!input.warnings.is_empty());
    assert_eq!(m.project, b.project);
    assert_eq!(m.sites, b.sites);
    assert_eq!(m.buildings, b.buildings);
    assert_eq!(m.levels, b.levels);
    assert_eq!(m.walls, b.walls);
    for (id, wall) in &m.walls {
        let original = PrismKernel
            .tessellate(
                &os_walls::wall_solid(
                    &wall.parameters,
                    m.levels[&wall.parameters.level].parameters.elevation,
                )
                .unwrap(),
            )
            .unwrap();
        let imported = &b.walls[id];
        let regenerated = PrismKernel
            .tessellate(
                &os_walls::wall_solid(
                    &imported.parameters,
                    b.levels[&imported.parameters.level].parameters.elevation,
                )
                .unwrap(),
            )
            .unwrap();
        assert_eq!(original, regenerated);
        assert!((original.signed_volume() - 5.25).abs() < 1e-8);
    }
    assert_ne!(m.views, b.views);
    let again = WallIfc
        .import(&WallIfc.export_report(&b).unwrap().value)
        .unwrap();
    assert_eq!(b.walls, again.walls);
}

fn add_column(model: &mut Model, level: Id, shifted: bool, material: Option<Id>) -> Id {
    let column = Column::new(
        "core.column",
        ColumnParams {
            name: if shifted { "Colonne β" } else { "C1" }.into(),
            level,
            center: if shifted {
                Point2::new(53.24, -21.17)
            } else {
                Point2::new(1.0, 2.0)
            },
            width: 0.4,
            depth: 0.6,
            height: if shifted { 3.17 } else { 3.0 },
            base_offset: if shifted { -0.23 } else { 0.145 },
            material,
        },
    );
    let id = column.id();
    model.columns.insert(id, column);
    id
}

#[test]
fn column_prisms_round_trip_center_base_dimensions_material_and_lifecycle() {
    let mut model = model();
    let levels = model.levels.keys().copied().collect::<Vec<_>>();
    let material = os_model::Material::new(
        "core.material",
        os_model::MaterialParams {
            name: "Stone 'column'".into(),
            density_kg_m3: 2100.5,
            color: [93, 105, 171],
            cut_pattern: None,
        },
    );
    let material_id = material.id();
    model.materials.insert(material_id, material);
    add_column(&mut model, levels[0], false, None);
    let column = add_column(&mut model, levels[1], true, Some(material_id));
    let phase = model.latest_phase().unwrap();
    model.element_lifecycles.insert(
        column,
        os_model::ElementLifecycle {
            created_in: phase,
            demolished_in: Some(phase),
        },
    );
    let ifc = exported(&model);
    let columns = rows(&ifc, "IFCCOLUMN");
    assert_eq!(columns.len(), 2);
    let imported = WallIfc.import(ifc.as_bytes()).unwrap();
    assert_eq!(imported.columns, model.columns);
    assert_eq!(imported.materials, model.materials);
    assert_eq!(imported.element_lifecycles, model.element_lifecycles);
    assert_eq!(imported.walls, model.walls);
    for id in model.columns.keys() {
        let native = &model.columns[id].parameters;
        let restored = &imported.columns[id].parameters;
        let elevation = model.levels[&native.level].parameters.elevation;
        assert_eq!(
            os_geometry::columns::column_mesh(native, elevation).unwrap(),
            os_geometry::columns::column_mesh(restored, elevation).unwrap()
        );
    }
    rejected(&change(&ifc, columns[0], |a| a[8] = ".PILASTER.".into()));
    let axis = placement_axis(&ifc, columns[0]);
    rejected(&change(&ifc, reference(&ifc, axis, 2), |a| {
        a[0] = "(0.0,1.0,0.0)".into()
    }));
    let prism = solid(&ifc, columns[0]);
    let profile = reference(&ifc, prism, 0);
    rejected(&change(&ifc, profile, |a| a[3] = "0.0".into()));
    rejected(&change(&ifc, prism, |a| a[3] = "-3.0".into()));
}

#[test]
fn ifc_export_fails_closed_for_native_casework_and_types() {
    let mut m = Model::new("Casework");
    let level = *m.levels.keys().next().unwrap();
    let casework_type = CaseworkType::new(
        "core.casework_type",
        CaseworkTypeParams {
            name: "Base cabinet".into(),
            width: 0.6,
            depth: 0.6,
            height: 0.9,
            material: None,
        },
    );
    let type_id = casework_type.id();
    m.casework_types.insert(type_id, casework_type);
    m.validate().unwrap();
    assert!(
        WallIfc
            .export_report(&m)
            .unwrap_err()
            .to_string()
            .contains("native casework")
    );

    let casework = Casework::new(
        "core.casework",
        CaseworkParams {
            name: "Kitchen cabinet".into(),
            type_id,
            level,
            center: Point2::new(1.0, 2.0),
            yaw: 0.0,
            base_offset: 0.0,
        },
    );
    m.casework.insert(casework.id(), casework);
    m.validate().unwrap();
    assert!(
        WallIfc
            .export_report(&m)
            .unwrap_err()
            .to_string()
            .contains("native casework")
    );
}

#[test]
fn straight_stair_and_hosted_railings_round_trip() {
    let mut model = Model::new("Stairs");
    let lower = *model.levels.keys().next().unwrap();
    let building = model.levels[&lower].parameters.building;
    let upper = Level::new(
        "core.level",
        LevelParams {
            name: "Upper".into(),
            elevation: 3.2,
            building,
        },
    );
    let upper_id = upper.id();
    model.levels.insert(upper_id, upper);
    let stair = Stair::new(
        "core.stair",
        StairParams {
            name: "Main stair".into(),
            lower_level: lower,
            upper_level: upper_id,
            start: Point2::new(-0.7, 1.1),
            end: Point2::new(2.9, -1.6),
            width: 0.9,
            riser_count: 18,
            structural_thickness: 0.16,
            material: None,
        },
    );
    let stair_id = stair.id();
    model.stairs.insert(stair_id, stair);
    model.validate().unwrap();
    let phase = model.latest_phase().unwrap();
    model.element_lifecycles.insert(
        stair_id,
        os_model::ElementLifecycle {
            created_in: phase,
            demolished_in: None,
        },
    );
    let ifc = exported(&model);
    let imported = WallIfc.import(ifc.as_bytes()).unwrap();
    assert_eq!(imported.stairs, model.stairs);
    assert_eq!(imported.element_lifecycles, model.element_lifecycles);
    let flight = rows(&ifc, "IFCSTAIRFLIGHT")[0];
    let flight_args = args(&ifc, flight);
    assert_eq!(&flight_args[8..10], ["18", "18"]);
    rejected(&change(&ifc, flight, |a| a[9] = "17".into()));
    rejected(&change(&ifc, flight, |a| a[10] = "0.2".into()));
    rejected(&change(&ifc, flight, |a| a[12] = ".WINDER.".into()));

    let material = os_model::Material::new(
        "core.material",
        os_model::MaterialParams {
            name: "Rail steel".into(),
            density_kg_m3: 7850.0,
            color: [95, 101, 110],
            cut_pattern: None,
        },
    );
    let material_id = material.id();
    model.materials.insert(material_id, material);
    let mut params = StairRailingTypeParams {
        name: "Standard".into(),
        top_rail_height: 0.95,
        top_rail_width: 0.05,
        top_rail_depth: 0.05,
        post_width: 0.08,
        post_depth: 0.05,
        max_post_spacing: 0.5,
        material: Some(material_id),
    };
    let ty = StairRailingType::new("core.railing_type", params.clone());
    let type_id = ty.id();
    model.railing_types.insert(type_id, ty);
    params.name = "Unplaced".into();
    params.material = None;
    let unused = StairRailingType::new("core.railing_type", params);
    model.railing_types.insert(unused.id(), unused);
    for (name, side) in [
        ("Left guardrail", StairRailingSide::Left),
        ("Right guardrail", StairRailingSide::Right),
    ] {
        let railing = StairRailing::new(
            "core.railing",
            StairRailingParams {
                name: name.into(),
                stair: stair_id,
                railing_type: type_id,
                side,
            },
        );
        model.element_lifecycles.insert(
            railing.id(),
            os_model::ElementLifecycle {
                created_in: phase,
                demolished_in: None,
            },
        );
        model.railings.insert(railing.id(), railing);
    }
    model.validate().unwrap();
    let ifc = exported(&model);
    let imported = WallIfc.import(ifc.as_bytes()).unwrap();
    assert_eq!(imported.stairs, model.stairs);
    assert_eq!(imported.railings, model.railings);
    assert_eq!(imported.railing_types, model.railing_types);
    assert_eq!(imported.materials, model.materials);
    assert_eq!(imported.element_lifecycles, model.element_lifecycles);
    let connections = rows(&ifc, "IFCRELCONNECTSELEMENTS");
    let railings = rows(&ifc, "IFCRAILING");
    assert_eq!(connections.len(), 2);
    assert_eq!(railings.len(), 2);
    assert_eq!(rows(&ifc, "IFCRAILINGTYPE").len(), 2);
    for &connection in &connections {
        assert_eq!(
            reference(&ifc, connection, 5),
            rows(&ifc, "IFCSTAIRFLIGHT")[0]
        );
        assert!(railings.contains(&reference(&ifc, connection, 6)));
    }
    assert_eq!(rows(&ifc, "IFCTRIANGULATEDFACESET").len(), 40);
    rejected(&remove(&ifc, connections[0]));
    rejected(&duplicate_relation(&ifc, connections[0]));
    rejected(&change(&ifc, connections[0], |a| {
        a[5] = format!("#{}", railings[0])
    }));
    rejected(&change(&ifc, railings[0], |a| {
        a[3] = "'OpenStructure.StairRailing.v1;side=Center'".into();
    }));
    rejected(&change(
        &ifc,
        rows(&ifc, "IFCTRIANGULATEDFACESET")[0],
        |a| {
            a[2] = ".F.".into();
        },
    ));
}

#[test]
fn straight_ramp_round_trips_its_levels_and_solid() {
    let mut model = model();
    let lower = model
        .levels
        .values()
        .find(|level| level.parameters.elevation == 0.0)
        .unwrap()
        .id();
    let upper = model
        .levels
        .values()
        .find(|level| level.parameters.elevation == 4.2)
        .unwrap()
        .id();
    let material = os_model::Material::new(
        "core.material",
        os_model::MaterialParams {
            name: "Ramp concrete".into(),
            density_kg_m3: 2400.5,
            color: [181, 178, 169],
            cut_pattern: None,
        },
    );
    let material_id = material.id();
    model.materials.insert(material_id, material);
    let ramp = Ramp::new(
        "core.ramp",
        RampParams {
            name: "Entry ramp".into(),
            lower_level: lower,
            upper_level: upper,
            start: Point2::new(10.0, -7.0),
            end: Point2::new(4.0, 8.0),
            width: 1.5,
            structural_thickness: 0.18,
            material: Some(material_id),
        },
    );
    model.ramps.insert(ramp.id(), ramp);
    model.validate().unwrap();
    let ifc = exported(&model);
    let imported = WallIfc.import(ifc.as_bytes()).unwrap();
    assert_eq!(imported.ramps, model.ramps);
    assert_eq!(imported.materials, model.materials);
    assert_eq!(imported.levels, model.levels);
    let flight = rows(&ifc, "IFCRAMPFLIGHT")[0];
    rejected(&change(&ifc, flight, |a| {
        a[3] = "'OpenStructure.StraightFlight.v1;upper=0000000000000000000001;end=4.0,8.0;thickness=0.18'".into()
    }));
    let shape = solid(&ifc, flight);
    let profile = reference(&ifc, shape, 0);
    let curve = reference(&ifc, profile, 2);
    let points = args(&ifc, curve)[0].clone();
    let first = points
        .split(',')
        .next()
        .unwrap()
        .trim_start_matches(['(', '#'])
        .parse()
        .unwrap();
    rejected(&change(&ifc, first, |a| a[0] = "(0.0,-0.21)".into()));
}

#[test]
fn independently_validated_fixture_imports_and_reexports() {
    let fixture = include_bytes!("../../../fixtures/wall-exchange.ifc");
    let m = WallIfc.import_report(fixture).unwrap().value;
    let wall = m.walls.values().next().unwrap();
    assert_eq!(m.walls.len(), 1);
    assert_eq!(wall.parameters.length(), 7.);
    assert_eq!(m.levels[&wall.parameters.level].parameters.elevation, 3.);
    assert_eq!(
        WallIfc
            .import_report(&WallIfc.export_report(&m).unwrap().value)
            .unwrap()
            .value
            .walls,
        m.walls
    );
    let rotated = WallIfc
        .import_report(include_bytes!("../../../fixtures/rotated-walls.ifc"))
        .unwrap()
        .value;
    assert_eq!(rotated.walls.len(), 2);
    assert_eq!(
        WallIfc
            .import_report(&WallIfc.export_report(&rotated).unwrap().value)
            .unwrap()
            .value
            .walls,
        rotated.walls
    );
}

#[test]
fn parser_limits_and_schema_label_length_are_enforced() {
    let mut m = model();
    m.project.parameters.name = "n".repeat(256);
    assert!(WallIfc.export_report(&m).is_err());
    let deep = format!(
        "ISO-10303-21;HEADER;FILE_DESCRIPTION({}0{});",
        "(".repeat(40),
        ")".repeat(40)
    );
    assert!(WallIfc.import(deep.as_bytes()).is_err());
    let valid = WallIfc.export_report(&model()).unwrap().value;
    // Reproducible byte mutations exercise error paths without a fuzz runtime.
    for index in (0..valid.len()).step_by(7) {
        let mut data = valid.clone();
        data[index] = 0xff;
        assert!(WallIfc.import(&data).is_err());
    }
}

#[test]
fn no_silent_native_extension_loss() {
    let mut m = model();
    m.project
        .header
        .properties
        .insert("custom".into(), "value".into());
    m.project
        .header
        .relationships
        .insert("site".into(), m.sites.keys().copied().collect());
    let output = WallIfc.export_report(&m).unwrap();
    assert_eq!(output.warnings.len(), 2);
    assert!(WallIfc.export(&m).is_err());
}

#[test]
fn malformed_or_unsupported_files_are_rejected_without_panics() {
    let good = String::from_utf8(WallIfc.export_report(&model()).unwrap().value).unwrap();
    for (a, b) in [
        ("'IFC4'", "'IFC2X3'"),
        ("IFCWALL(", "IFCSLAB("),
        (".METRE.", ".FOOT."),
        (".NOTDEFINED.", ".USERDEFINED."),
        ("'SweptSolid'", "'Brep'"),
        ("3.5)", "-3.5)"),
        ("1.E-7", "1.E999"),
        ("END-ISO-10303-21;", ""),
        ("'Body'", "'Axis'"),
        ("#1=", "#0="),
    ] {
        assert_ne!(good.replace(a, b), good, "missing mutation {a}");
        assert!(
            WallIfc.import(good.replace(a, b).as_bytes()).is_err(),
            "accepted {a} => {b}"
        );
    }
    for end in (0..good.len()).step_by(17) {
        assert!(WallIfc.import(&good.as_bytes()[..end]).is_err());
    }
    let duplicate = good.replace(
        "ENDSEC;\nEND-ISO",
        "#1=IFCCARTESIANPOINT((0.,0.,0.));\nENDSEC;\nEND-ISO",
    );
    assert!(WallIfc.import(duplicate.as_bytes()).is_err());
    assert!(WallIfc.import(&vec![b' '; 16 * 1024 * 1024 + 1]).is_err());
}

#[test]
fn identity_and_empty_project() {
    let mut m = Model::new("Empty");
    m.views.clear();
    assert!(WallIfc.export(&m).is_ok());
    assert_eq!(
        WallIfc
            .import(&WallIfc.export(&m).unwrap())
            .unwrap()
            .project
            .id(),
        m.project.id()
    );
    m.project.header.id = Id(uuid::Uuid::nil());
    assert!(WallIfc.export_report(&m).is_err());
}

fn hosted(kind: OpeningKind, typed: bool, hinge: DoorHinge, swing: DoorSwing) -> Model {
    let mut m = model();
    let height = if kind == OpeningKind::Door { 2.1 } else { 1.2 };
    let sill = if kind == OpeningKind::Door { 0. } else { 0.9 };
    let ty = OpeningType::new(
        "core.opening_type",
        OpeningTypeParams {
            window_operation: Default::default(),
            name: "Shared 'type' 窓".into(),
            kind,
            width: 0.8,
            height,
            sill,
            family: OpeningFamily::default(),
            pane_position: WindowPanePosition::Center,
        },
    );
    for host in m.walls.keys() {
        for offset in [0.4, 2.4] {
            let o = Opening::new(
                "core.opening",
                OpeningParams {
                    open_state: Default::default(),
                    width_override: None,
                    height_override: None,
                    sill_override: None,
                    pane_position_override: None,
                    lite_side_override: None,
                    name: format!("Opening 'α' {offset}"),
                    host: *host,
                    offset,
                    hinge,
                    swing,
                    definition: if typed {
                        OpeningDefinition::Typed { type_id: ty.id() }
                    } else {
                        OpeningDefinition::Legacy {
                            kind,
                            width: 0.8,
                            height,
                            sill,
                        }
                    },
                },
            );
            m.openings.insert(o.id(), o);
        }
    }
    if typed {
        m.opening_types.insert(ty.id(), ty);
    }
    m.validate().unwrap();
    m
}

fn exported(m: &Model) -> String {
    String::from_utf8(WallIfc.export_report(m).unwrap().value).unwrap()
}

fn assign_opening_materials(model: &mut Model) {
    let mut materials = [
        ("Panel 'bleu' 窓", 1023.125, [16, 144, 255]),
        ("Frame oak", 700., [232, 80, 0]),
    ]
    .map(|(name, density_kg_m3, color)| {
        os_model::Material::new(
            "core.material",
            os_model::MaterialParams {
                name: name.into(),
                density_kg_m3,
                color,
                cut_pattern: None,
            },
        )
    })
    .into_iter();
    let panel = materials.next().unwrap();
    let frame = materials.next().unwrap();
    let family = &mut model
        .opening_types
        .values_mut()
        .next()
        .unwrap()
        .parameters
        .family;
    family.panel_material = Some(panel.id());
    family.frame_material = Some(frame.id());
    model.materials.insert(panel.id(), panel);
    model.materials.insert(frame.id(), frame);
}

fn add_fixed_sidelight(model: &mut Model, side: os_model::LiteSide, separate_material: bool) {
    let material = separate_material.then(|| {
        let material = os_model::Material::new(
            "core.material",
            os_model::MaterialParams {
                name: "Sidelight glass".into(),
                density_kg_m3: 2580.,
                color: [38, 200, 160],
                cut_pattern: None,
            },
        );
        let id = material.id();
        model.materials.insert(id, material);
        id
    });
    let ty = model.opening_types.values_mut().next().unwrap();
    ty.parameters.family.side_lite = Some(os_model::SideLite {
        side,
        width_fraction: 0.25,
        mullion_width: 0.045,
        material,
    });
}

fn add_opening_accessories(model: &mut Model) {
    use os_model::{
        DoorLeaves, OpeningAttachment as Attachment, OpeningExtrusion, WindowOperation,
    };

    let material = os_model::Material::new(
        "core.material",
        os_model::MaterialParams {
            name: "Hardware 'brass' 窓".into(),
            density_kg_m3: 8500.,
            color: [192, 146, 45],
            cut_pattern: None,
        },
    );
    let id = material.id();
    model.materials.insert(id, material);
    let ty = &mut model.opening_types.values_mut().next().unwrap().parameters;
    let (main, second) = match (ty.family.door_leaves, ty.window_operation) {
        (DoorLeaves::Paired { .. }, _) => (Attachment::ActiveLeaf, Attachment::InactiveLeaf),
        (_, WindowOperation::PairedCasement { .. }) => (Attachment::StartSash, Attachment::EndSash),
        (_, WindowOperation::Sliding | WindowOperation::Casement) => {
            (Attachment::MovingSash, Attachment::OpeningFixed)
        }
        _ => (Attachment::PrimaryPanel, Attachment::OpeningFixed),
    };
    for (ordinal, attachment) in [main, second].into_iter().enumerate() {
        let mut part = OpeningExtrusion::new(format!("Hardware; '| , 部品 {ordinal}"));
        part.attachment = attachment;
        part.position = Point2::new(0.003, -0.005);
        part.depth = 0.018 + ordinal as f64 * 0.002;
        part.normal_offset = if ordinal == 0 { 0.03 } else { -0.02 };
        part.material = (ordinal == 0).then_some(id);
        ty.family.extrusions.push(part);
    }
}

fn bind_opening_lengths(model: &mut Model) -> Id {
    use os_model::{LengthParameter, LengthParameterParams, LengthUnit, OpeningTypeLengthBindings};

    let mut add = |name: &str, unit, value, formula| {
        let parameter = LengthParameter::new(
            "core.length_parameter",
            LengthParameterParams {
                name: name.into(),
                unit,
                value,
                formula,
            },
        );
        let id = parameter.id();
        model.length_parameters.insert(id, parameter);
        id
    };
    let base = add("Base width", LengthUnit::Metres, 0.44, None);
    let count = add("Module count", LengthUnit::Scalar, 2., None);
    let width = add(
        "Window module",
        LengthUnit::Metres,
        0.7,
        Some(format!("  @{{{base}}} * @{{{count}}}  ")),
    );
    let sill = add("Sill height", LengthUnit::Metres, 0.93, None);
    let depth = add("Hardware depth", LengthUnit::Metres, 0.027, None);
    let offset = add("Hardware offset", LengthUnit::Metres, -0.025, None);
    add("Unused parameter", LengthUnit::Scalar, 3.12, None);
    let ty = model.opening_types.values_mut().next().unwrap();
    let ty_id = ty.id();
    ty.parameters.width = 0.;
    if ty.parameters.kind == OpeningKind::Window {
        ty.parameters.sill = 0.45;
    }
    if let Some(part) = ty.parameters.family.extrusions.first_mut() {
        part.bindings.depth = Some(depth);
        part.bindings.normal_offset = Some(offset);
    }
    model.opening_type_length_bindings.insert(
        ty_id,
        OpeningTypeLengthBindings {
            width: Some(width),
            height: None,
            sill: (ty.parameters.kind == OpeningKind::Window).then_some(sill),
        },
    );
    base
}

fn shape_opening_profile(model: &mut Model, host_cut: OpeningHostCut) {
    let family = &mut model
        .opening_types
        .values_mut()
        .next()
        .unwrap()
        .parameters
        .family;
    family.host_cut = host_cut;
    family.profile = [(0.15, 0.05), (0.83, 0.05), (0.81, 0.62), (0.25, 0.62)]
        .map(|(x, y)| Point2::new(x, y))
        .to_vec();
    if host_cut == OpeningHostCut::Profile {
        family.cut_profile = [
            (0.1, 0.),
            (0.9, 0.),
            (0.9, 0.95),
            (0.6, 0.95),
            (0.6, 0.7),
            (0.4, 0.7),
            (0.4, 0.95),
            (0.1, 0.95),
        ]
        .map(|(x, y)| Point2::new(x, y))
        .to_vec();
    }
}

fn assign_compound_walls(model: &mut Model) -> Id {
    use os_model::{LayerFunction, WallLayer, WallType, WallTypeAssignment, WallTypeParams};

    let base = model.opening_types.values().next().unwrap();
    let ty = WallType::new(
        "core.wall_type",
        WallTypeParams {
            name: "Compound 'Envelope'".into(),
            layers: [
                (
                    "External Finish",
                    0.05,
                    LayerFunction::Finish,
                    base.parameters.family.frame_material,
                ),
                ("Service Cavity", 0.1, LayerFunction::Other, None),
                (
                    "Core",
                    0.3,
                    LayerFunction::Structure,
                    base.parameters.family.panel_material,
                ),
            ]
            .into_iter()
            .map(|(name, thickness, function, material)| WallLayer {
                id: Id::new(),
                name: name.into(),
                thickness,
                function,
                material,
            })
            .collect(),
        },
    );
    let type_id = ty.id();
    model.wall_types.insert(type_id, ty);
    for (ordinal, id) in model.walls.keys().copied().enumerate() {
        model.wall_type_assignments.insert(
            id,
            WallTypeAssignment {
                type_id,
                flipped: ordinal % 2 == 1,
            },
        );
    }
    type_id
}

// Retain explicit v2 compatibility coverage after the writer advances to v3.
fn exported_v2(m: &Model) -> String {
    assert_eq!(m.opening_types.len(), 1);
    assert!(
        m.openings.values().all(
            |o| o.parameters.width_override.is_none() && o.parameters.height_override.is_none()
        )
    );
    let text = exported(m);
    let ty = rows(&text, "IFCWINDOWTYPE")[0];
    let sill = m.opening_types.values().next().unwrap().parameters.sill;
    change(&text, ty, |a| {
        a[3] = format!("'OpenStructure.WindowType.v2;default_sill={sill:?}'")
    })
    .replace(
        "OpenStructure.Typed.v3;width=inherit;height=inherit;sill=",
        "OpenStructure.Typed.v2;sill=",
    )
}

#[test]
fn window_sill_v2_preserves_shared_defaults_inherited_and_equal_or_different_overrides() {
    let mut m = hosted(OpeningKind::Window, true, DoorHinge::Start, DoorSwing::Left);
    let ids: Vec<_> = m.openings.keys().copied().collect();
    for (id, value) in ids.iter().zip([None, Some(0.9), Some(1.1), Some(0.0)]) {
        m.openings.get_mut(id).unwrap().parameters.sill_override = value;
    }
    let text = exported_v2(&m);
    assert_ne!(args(&text, rows(&text, "IFCWINDOWTYPE")[0])[3], "$");
    let mut imported = WallIfc.import(text.as_bytes()).unwrap();
    assert_eq!(imported.opening_types, m.opening_types);
    assert_eq!(imported.openings, m.openings);
    let ty = *imported.opening_types.keys().next().unwrap();
    imported.opening_types.get_mut(&ty).unwrap().parameters.sill = 0.7;
    for (id, expected) in ids.iter().zip([0.7, 0.9, 1.1, 0.0]) {
        assert_eq!(
            imported
                .resolve_opening(&imported.openings[id].parameters)
                .unwrap()
                .sill,
            expected
        );
    }
    let again = WallIfc.import(exported(&imported).as_bytes()).unwrap();
    assert_eq!(again.openings, imported.openings);
    assert_eq!(again.opening_types, imported.opening_types);
    // All instances can be pinned: the default must not come from the first one.
    imported
        .openings
        .get_mut(&ids[0])
        .unwrap()
        .parameters
        .sill_override = Some(1.0);
    let again = WallIfc.import(exported(&imported).as_bytes()).unwrap();
    assert_eq!(again.opening_types, imported.opening_types);
    assert_eq!(again.openings, imported.openings);
}

#[test]
fn window_sill_v2_rejects_missing_malformed_and_mixed_metadata() {
    let m = hosted(OpeningKind::Window, true, DoorHinge::Start, DoorSwing::Left);
    let text = exported_v2(&m);
    let ty = rows(&text, "IFCWINDOWTYPE")[0];
    for description in [
        "$",
        "'OpenStructure.WindowType.v2;default_sill=NaN'",
        "'OpenStructure.WindowType.v2;default_sill=-1.0'",
        "'OpenStructure.WindowType.v2;default_sill=0.0005'",
        "'OpenStructure.WindowType.v2;default_sill=0.9;extra=true'",
        "'OpenStructure.WindowType.v2;default_sill=0.8'",
    ] {
        assert!(
            WallIfc
                .import(change(&text, ty, |a| a[3] = description.into()).as_bytes())
                .is_err()
        );
    }
    let window = rows(&text, "IFCWINDOW")[0];
    for description in [
        "$",
        "'OpenStructure.Typed.v1'",
        "'OpenStructure.Typed.v2;sill=unknown'",
    ] {
        assert!(
            WallIfc
                .import(change(&text, window, |a| a[3] = description.into()).as_bytes())
                .is_err()
        );
    }
    let door = exported(&hosted(
        OpeningKind::Door,
        true,
        DoorHinge::Start,
        DoorSwing::Left,
    ));
    assert!(
        WallIfc
            .import(
                door.replace(
                    "OpenStructure.Typed.v3;width=inherit;height=inherit",
                    "OpenStructure.Typed.v2;sill=override"
                )
                .as_bytes()
            )
            .is_err()
    );
}

#[test]
fn typed_window_v1_fixture_imports_inherited_and_upgrades_to_v3() {
    let m = WallIfc
        .import(include_bytes!("../../../fixtures/window-sill-v1.ifc"))
        .unwrap();
    assert!(!m.openings.is_empty());
    assert!(
        m.openings
            .values()
            .all(|o| o.parameters.type_id().is_some() && o.parameters.sill_override.is_none())
    );
    let text = exported(&m);
    assert!(text.contains("OpenStructure.Typed.v3;width=inherit;height=inherit;sill=inherit"));
    let again = WallIfc.import(text.as_bytes()).unwrap();
    assert_eq!(again.openings, m.openings);
    assert_eq!(again.opening_types, m.opening_types);
}

#[test]
fn typed_dimensions_v3_roundtrip_preserves_inheritance_different_pins_and_equal_defaults() {
    for kind in [OpeningKind::Door, OpeningKind::Window] {
        let mut m = hosted(kind, true, DoorHinge::Start, DoorSwing::Left);
        let ids: Vec<_> = m.openings.keys().copied().collect();
        let ty = *m.opening_types.keys().next().unwrap();
        let default_height = m.opening_types[&ty].parameters.height;
        for (i, id) in ids.iter().enumerate() {
            let p = &mut m.openings.get_mut(id).unwrap().parameters;
            p.width_override = [None, Some(0.8), Some(0.6), Some(1.0)][i];
            p.height_override = [None, Some(default_height), Some(1.0), Some(2.2)][i];
            if kind == OpeningKind::Window {
                p.sill_override = [None, Some(0.9), Some(1.1), Some(0.0)][i];
            }
        }
        let mut imported = WallIfc.import(exported(&m).as_bytes()).unwrap();
        assert_eq!(imported.openings, m.openings);
        assert_eq!(imported.opening_types, m.opening_types);
        let t = &mut imported.opening_types.get_mut(&ty).unwrap().parameters;
        t.width = 0.7;
        t.height = 1.3;
        if kind == OpeningKind::Window {
            t.sill = 0.7;
        }
        for (i, id) in ids.iter().enumerate() {
            let p = imported
                .resolve_opening(&imported.openings[id].parameters)
                .unwrap();
            assert_eq!(p.width, [0.7, 0.8, 0.6, 1.0][i]);
            assert_eq!(p.height, [1.3, default_height, 1.0, 2.2][i]);
            if kind == OpeningKind::Window {
                assert_eq!(p.sill, [0.7, 0.9, 1.1, 0.0][i]);
            }
        }
        // Defaults survive even when every occurrence overrides all dimensions.
        let p = &mut imported.openings.get_mut(&ids[0]).unwrap().parameters;
        p.width_override = Some(1.0);
        p.height_override = Some(1.7);
        if kind == OpeningKind::Window {
            p.sill_override = Some(0.4);
        }
        let again = WallIfc.import(exported(&imported).as_bytes()).unwrap();
        assert_eq!(again.openings, imported.openings);
        assert_eq!(again.opening_types, imported.opening_types);
    }
}

#[test]
fn typed_dimensions_v3_rejects_malformed_mixed_missing_and_inconsistent_metadata() {
    for kind in [OpeningKind::Door, OpeningKind::Window] {
        let m = hosted(kind, true, DoorHinge::Start, DoorSwing::Left);
        let text = exported(&m);
        let (fill_kind, type_kind) = if kind == OpeningKind::Door {
            ("IFCDOOR", "IFCDOORTYPE")
        } else {
            ("IFCWINDOW", "IFCWINDOWTYPE")
        };
        let ty = rows(&text, type_kind)[0];
        for description in [
            "$",
            "'OpenStructure.WindowType.v2;default_sill=0.9'",
            "'OpenStructure.Type.v3;width=0.8'",
            "'OpenStructure.Type.v3;width=NaN;height=1.2'",
            "'OpenStructure.Type.v3;width=0.0005;height=1.2'",
            "'OpenStructure.Type.v3;height=1.2;width=0.8'",
            "'OpenStructure.Type.v3;width=0.8;height=1.2;sill=0.9;extra=true'",
        ] {
            assert!(
                WallIfc
                    .import(change(&text, ty, |a| a[3] = description.into()).as_bytes())
                    .is_err()
            );
        }
        let fill = rows(&text, fill_kind)[0];
        for description in [
            "$",
            "'OpenStructure.Typed.v1'",
            "'OpenStructure.Typed.v2;sill=inherit'",
            "'OpenStructure.Typed.v3;width=inherit'",
            "'OpenStructure.Typed.v3;width=unknown;height=inherit'",
            "'OpenStructure.Typed.v3;width=inherit;width=inherit'",
            "'OpenStructure.Typed.v3;width=inherit;height=inherit;sill=inherit;extra=true'",
        ] {
            assert!(
                WallIfc
                    .import(change(&text, fill, |a| a[3] = description.into()).as_bytes())
                    .is_err()
            );
        }
        for field in ["width", "height", "sill"] {
            if field == "sill" && kind == OpeningKind::Door {
                continue;
            }
            let mut pinned = m.clone();
            let p = &mut pinned.openings.values_mut().next().unwrap().parameters;
            match field {
                "width" => p.width_override = Some(1.),
                "height" => p.height_override = Some(1.5),
                _ => p.sill_override = Some(0.6),
            }
            let text = exported(&pinned)
                .replace(&format!("{field}=override"), &format!("{field}=inherit"));
            assert!(WallIfc.import(text.as_bytes()).is_err());
        }
    }
}

#[test]
fn frozen_v2_window_imports_and_upgrades_all_properties_to_v3() {
    let m = WallIfc
        .import(include_bytes!("../../../fixtures/window-sill-v2.ifc"))
        .unwrap();
    for o in m.openings.values() {
        assert_eq!(
            (
                o.parameters.width_override,
                o.parameters.height_override,
                o.parameters.sill_override
            ),
            (None, None, None)
        );
    }
    let again = WallIfc.import(exported(&m).as_bytes()).unwrap();
    assert_eq!(again.openings, m.openings);
    assert_eq!(again.opening_types, m.opening_types);
}

// Small test-only STEP row editor. It operates on exported one-line entities,
// retaining nested lists and strings so negative tests change one actual field.
fn rows(text: &str, kind: &str) -> Vec<u32> {
    text.lines()
        .filter(|l| l.starts_with('#') && l.contains(&format!("={kind}(")))
        .map(|l| l[1..l.find('=').unwrap()].parse().unwrap())
        .collect()
}
fn row(text: &str, id: u32) -> &str {
    text.lines()
        .find(|l| l.starts_with(&format!("#{id}=")))
        .unwrap()
}
fn args(text: &str, id: u32) -> Vec<String> {
    let r = row(text, id);
    let r = &r[r.find('(').unwrap() + 1..r.len() - 2];
    let (mut depth, mut quoted, mut start) = (0_i32, false, 0);
    let mut out = Vec::new();
    for (i, c) in r.char_indices() {
        if c == '\'' {
            quoted = !quoted;
        }
        if quoted {
            continue;
        }
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                out.push(r[start..i].into());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(r[start..].into());
    out
}
fn reference(text: &str, id: u32, at: usize) -> u32 {
    args(text, id)[at]
        .trim_matches(['(', ')', '#'])
        .parse()
        .unwrap()
}
fn property_set(text: &str, name: &str) -> u32 {
    let encoded = name
        .encode_utf16()
        .map(|ch| format!("{ch:04X}"))
        .collect::<String>();
    rows(text, "IFCPROPERTYSET")
        .into_iter()
        .find(|id| {
            let label = &args(text, *id)[2];
            label == &format!("'{name}'") || label.contains(&encoded)
        })
        .unwrap()
}
fn change(text: &str, id: u32, edit: impl FnOnce(&mut Vec<String>)) -> String {
    let original = row(text, id);
    let mut a = args(text, id);
    edit(&mut a);
    text.replace(
        original,
        &format!("{}({});", original.split('(').next().unwrap(), a.join(",")),
    )
}
fn remove(text: &str, id: u32) -> String {
    text.replace(&format!("{}\n", row(text, id)), "")
}
fn duplicate_relation(text: &str, id: u32) -> String {
    let r = row(text, id);
    let mut a = args(text, id);
    a[0] = "'0000000000000000000001'".into();
    let kind = r.split_once('=').unwrap().1.split('(').next().unwrap();
    text.replace(
        "ENDSEC;\nEND-ISO",
        &format!("#99999={kind}({});\nENDSEC;\nEND-ISO", a.join(",")),
    )
}
fn solid(text: &str, product: u32) -> u32 {
    let definition = reference(text, product, 6);
    let shape = reference(text, definition, 2);
    reference(text, shape, 3)
}
fn placement_axis(text: &str, product: u32) -> u32 {
    reference(text, reference(text, product, 5), 1)
}
#[track_caller]
fn rejected(text: &str) {
    assert!(
        WallIfc.import(text.as_bytes()).is_err(),
        "accepted invalid IFC"
    );
}

#[test]
fn hosted_round_trips_preserve_semantics_types_and_regenerated_holes() {
    for kind in [OpeningKind::Door, OpeningKind::Window] {
        for typed in [false, true] {
            for reverse_host in [false, true] {
                for (hinge, swing) in [
                    (DoorHinge::Start, DoorSwing::Left),
                    (DoorHinge::Start, DoorSwing::Right),
                    (DoorHinge::End, DoorSwing::Left),
                    (DoorHinge::End, DoorSwing::Right),
                ] {
                    if kind == OpeningKind::Window
                        && (hinge != DoorHinge::Start || swing != DoorSwing::Left)
                    {
                        continue;
                    }
                    let mut m = hosted(kind, typed, hinge, swing);
                    if reverse_host {
                        for w in m.walls.values_mut() {
                            w.parameters.path = os_model::WallPath::Straight {
                                start: w.parameters.end(),
                                end: w.parameters.start(),
                            };
                        }
                    }
                    let out = WallIfc.export_report(&m).unwrap();
                    assert!(out.warnings.iter().any(|w| w.contains("Body")));
                    assert!(
                        WallIfc
                            .export(&m)
                            .unwrap_err()
                            .to_string()
                            .contains("acknowledgement")
                    );
                    let b = WallIfc.import(&out.value).unwrap();
                    assert_eq!(m.openings, b.openings);
                    assert_eq!(m.opening_types, b.opening_types);
                    assert_eq!(m.walls, b.walls);
                    assert_eq!(m.levels, b.levels);
                    for (id, wall) in &m.walls {
                        let original = os_geometry::walls::NativeWall::from_model(&m, *id).unwrap();
                        let regenerated =
                            os_geometry::walls::NativeWall::from_model(&b, *id).unwrap();
                        assert_eq!(original.mesh().unwrap(), regenerated.mesh().unwrap());
                        let p = &wall.parameters;
                        let h = if kind == OpeningKind::Door { 2.1 } else { 1.2 };
                        let expected =
                            p.length() * p.thickness * p.height - 2. * 0.8 * h * p.thickness;
                        assert!((regenerated.net_volume().unwrap() - expected).abs() < 1e-8);
                    }
                }
            }
        }
    }
}

#[test]
fn filling_bodies_round_trip_and_tampered_meshes_fail_closed() {
    let model = hosted(OpeningKind::Door, true, DoorHinge::End, DoorSwing::Right);
    let ifc = exported(&model);
    let fills = rows(&ifc, "IFCDOOR");
    let body = reference(&ifc, fills[0], 6);
    let shape = reference(&ifc, body, 2);
    let faces = reference(&ifc, shape, 3);
    let points = reference(&ifc, faces, 0);
    assert_eq!(args(&ifc, shape)[2], "'Tessellation'");
    assert_eq!(args(&ifc, faces)[2], ".T.");
    for (index, value) in [(1, "((0.,0.,1.))"), (2, ".F."), (3, "((1,2,999))")] {
        rejected(&change(&ifc, faces, |a| a[index] = value.into()));
    }
    let mut vertices = args(&ifc, points)[0].clone();
    let end = vertices.find(',').unwrap();
    vertices.replace_range(2..end, "999.");
    rejected(&change(&ifc, points, |a| a[0] = vertices));
    rejected(&change(&ifc, fills[1], |a| a[6] = format!("#{body}")));

    let mut bodyless = change(&ifc, fills[0], |a| a[6] = "$".into());
    rejected(&bodyless); // orphaned mesh
    for id in [body, shape, faces, points] {
        bodyless = remove(&bodyless, id);
    }
    let imported = WallIfc.import(bodyless.as_bytes()).unwrap();
    assert_eq!(imported.openings, model.openings);
    assert_eq!(imported.opening_types, model.opening_types);
}

#[test]
fn opening_materials_round_trip_and_require_consistent_styles() {
    let mut model = hosted(OpeningKind::Window, true, DoorHinge::Start, DoorSwing::Left);
    model
        .opening_types
        .values_mut()
        .next()
        .unwrap()
        .parameters
        .window_operation = os_model::WindowOperation::Casement;
    assign_opening_materials(&mut model);
    let ifc = exported(&model);
    let materials = rows(&ifc, "IFCMATERIAL");
    let roles = rows(&ifc, "IFCMATERIALCONSTITUENT");
    let relations = rows(&ifc, "IFCRELASSOCIATESMATERIAL");
    let colors = rows(&ifc, "IFCCOLOURRGB");
    let items = rows(&ifc, "IFCSTYLEDITEM");
    assert_eq!(materials.len(), 2);
    assert_eq!(roles.len(), 2);
    assert_eq!(relations.len(), 1);
    assert_eq!(colors.len(), 2);
    assert!(!items.is_empty());
    let imported = WallIfc.import(ifc.as_bytes()).unwrap();
    assert_eq!(imported.materials, model.materials);
    assert_eq!(imported.opening_types, model.opening_types);
    assert_eq!(imported.openings, model.openings);

    rejected(&change(&ifc, materials[0], |args| {
        args[1] = "'Invalid'".into()
    }));
    rejected(&change(&ifc, materials[1], |a| {
        a[1] = args(&ifc, materials[0])[1].clone()
    }));
    rejected(&change(&ifc, roles[1], |a| {
        a[0] = args(&ifc, roles[0])[0].clone()
    }));
    rejected(&duplicate_relation(&ifc, relations[0]));
    rejected(&remove(&ifc, items[0]));
    rejected(&change(&ifc, colors[0], |a| a[1] = "0.5".into()));
    let first_fill = rows(&ifc, "IFCWINDOW")[0];
    rejected(&change(&ifc, relations[0], |a| {
        a[4] = format!("(#{first_fill})")
    }));

    let mut door = hosted(OpeningKind::Door, true, DoorHinge::Start, DoorSwing::Left);
    assign_opening_materials(&mut door);
    let ifc = exported(&door);
    assert_eq!(rows(&ifc, "IFCMATERIALCONSTITUENT").len(), 2);
    assert_eq!(rows(&ifc, "IFCSURFACESTYLE").len(), 1);
    let imported = WallIfc.import(ifc.as_bytes()).unwrap();
    assert_eq!(imported.materials, door.materials);
    assert_eq!(imported.opening_types, door.opening_types);
}

#[test]
fn wall_materials_round_trip_with_their_prism_styles_and_share_opening_identity() {
    let mut model = hosted(OpeningKind::Door, true, DoorHinge::Start, DoorSwing::Left);
    assign_opening_materials(&mut model);
    let family = &model
        .opening_types
        .values()
        .next()
        .unwrap()
        .parameters
        .family;
    let shared = family.panel_material.unwrap();
    model.walls.values_mut().next().unwrap().parameters.material = Some(shared);
    let ifc = exported(&model);
    let walls = rows(&ifc, "IFCWALL");
    let wall_solid = solid(&ifc, walls[0]);
    let styled_item = rows(&ifc, "IFCSTYLEDITEM")
        .into_iter()
        .find(|row| reference(&ifc, *row, 0) == wall_solid)
        .unwrap();
    let wall_association = rows(&ifc, "IFCRELASSOCIATESMATERIAL")
        .into_iter()
        .find(|row| reference(&ifc, *row, 4) == walls[0])
        .unwrap();
    let material_entity = reference(&ifc, wall_association, 5);
    let other_material = rows(&ifc, "IFCMATERIAL")
        .into_iter()
        .find(|row| *row != material_entity)
        .unwrap();
    assert_eq!(rows(&ifc, "IFCMATERIAL").len(), 2);
    assert_eq!(rows(&ifc, "IFCSURFACESTYLE").len(), 1);
    let imported = WallIfc.import(ifc.as_bytes()).unwrap();
    assert_eq!(imported.materials, model.materials);
    assert_eq!(imported.walls, model.walls);
    assert_eq!(imported.openings, model.openings);
    assert_eq!(imported.opening_types, model.opening_types);

    rejected(&remove(&ifc, styled_item));
    rejected(&remove(&ifc, wall_association));
    rejected(&duplicate_relation(&ifc, wall_association));
    rejected(&change(&ifc, wall_association, |a| {
        a[5] = format!("#{other_material}")
    }));
    let void = rows(&ifc, "IFCOPENINGELEMENT")[0];
    let void_solid = solid(&ifc, void);
    rejected(&change(&ifc, styled_item, |a| {
        a[0] = format!("#{void_solid}")
    }));

    model.opening_types.clear();
    model.openings.clear();
    model.materials.retain(|id, _| *id == shared);
    let imported = WallIfc.import(exported(&model).as_bytes()).unwrap();
    assert_eq!(imported.walls, model.walls);
    assert_eq!(imported.materials, model.materials);
}

#[test]
fn compound_wall_layers_and_flips_round_trip_with_full_depth_openings() {
    let mut model = hosted(OpeningKind::Window, true, DoorHinge::Start, DoorSwing::Left);
    assign_opening_materials(&mut model);
    let type_id = assign_compound_walls(&mut model);
    let mut unused = os_model::WallType::new(
        "core.wall_type",
        model.wall_types[&type_id].parameters.clone(),
    );
    unused.parameters.name = "Unused compound wall".into();
    for layer in &mut unused.parameters.layers {
        layer.id = Id::new();
    }
    model.wall_types.insert(unused.id(), unused);
    let dormant = os_model::Material::new(
        "core.material",
        os_model::MaterialParams {
            name: "Former wall finish".into(),
            density_kg_m3: 1810.,
            color: [15, 25, 35],
            cut_pattern: None,
        },
    );
    model.walls.values_mut().next().unwrap().parameters.material = Some(dormant.id());
    model.materials.insert(dormant.id(), dormant);

    let ifc = exported(&model);
    assert_eq!(rows(&ifc, "IFCWALLTYPE").len(), 2);
    assert_eq!(rows(&ifc, "IFCMATERIALLAYERSET").len(), 2);
    assert_eq!(rows(&ifc, "IFCMATERIALLAYERSETUSAGE").len(), 2);
    assert_eq!(rows(&ifc, "IFCPOLYLINE").len(), 2);
    let imported = WallIfc.import(ifc.as_bytes()).unwrap();
    assert_eq!(imported.materials, model.materials);
    assert_eq!(imported.walls, model.walls);
    assert_eq!(imported.wall_types, model.wall_types);
    assert_eq!(imported.wall_type_assignments, model.wall_type_assignments);
    assert_eq!(imported.openings, model.openings);
    for id in model.walls.keys().copied() {
        assert_eq!(
            imported.resolve_wall(id).unwrap(),
            model.resolve_wall(id).unwrap()
        );
        let native = os_geometry::walls::NativeWall::from_model(&model, id).unwrap();
        let recovered = os_geometry::walls::NativeWall::from_model(&imported, id).unwrap();
        assert_eq!(
            native.layer_quantities().unwrap(),
            recovered.layer_quantities().unwrap()
        );
        assert_eq!(native.mesh().unwrap(), recovered.mesh().unwrap());
    }

    let usage = rows(&ifc, "IFCMATERIALLAYERSETUSAGE")[0];
    for (index, value) in [(1, ".AXIS3."), (3, "0.0"), (4, "5.0")] {
        rejected(&change(&ifc, usage, |a| a[index] = value.into()));
    }
    let layer = rows(&ifc, "IFCMATERIALLAYER")[0];
    rejected(&change(&ifc, layer, |a| a[5] = "'Arbitrary'".into()));
    let axis = rows(&ifc, "IFCPOLYLINE")[0];
    let point = args(&ifc, axis)[0]
        .trim_matches(['(', ')'])
        .split(',')
        .next()
        .unwrap()
        .trim_start_matches('#')
        .parse()
        .unwrap();
    rejected(&change(&ifc, point, |a| a[0] = "(0.,1.)".into()));
    let opening = rows(&ifc, "IFCOPENINGELEMENT")[0];
    rejected(&change(&ifc, solid(&ifc, opening), |a| a[3] = "0.3".into()));
}

#[test]
fn single_door_poses_require_matching_geometry_and_metadata() {
    use os_model::OpeningState::DoorAngle;

    for typed in [false, true] {
        let mut model = hosted(OpeningKind::Door, typed, DoorHinge::End, DoorSwing::Right);
        let opening = model.openings.values_mut().next().unwrap();
        opening.parameters.open_state = DoorAngle(45.125);
        let ifc = exported(&model);
        let fill = rows(&ifc, "IFCDOOR")[0];
        let description = args(&ifc, fill)[3].clone();
        let (base, _) = description.rsplit_once(";pose=").unwrap();
        assert!(description.ends_with(";pose=door:45.125'"));
        let imported = WallIfc.import(ifc.as_bytes()).unwrap();
        assert_eq!(imported.openings, model.openings);
        for suffix in [
            "",
            ";pose=door:50.0",
            ";pose=door:45.125;pose=door:45.125",
            ";pose=door:90.001",
            ";pose=door:NaN",
            ";pose=door:045.125",
            ";pose=slide:0.4",
            ";pose=door-pair:12.0",
        ] {
            rejected(&change(&ifc, fill, |args| {
                args[3] = format!("{base}{suffix}'")
            }));
        }
        let body = reference(&ifc, fill, 6);
        let shape = reference(&ifc, body, 2);
        let faces = reference(&ifc, shape, 3);
        let points = reference(&ifc, faces, 0);
        let mut without_body = change(&ifc, fill, |args| args[6] = "$".into());
        for id in [body, shape, faces, points] {
            without_body = remove(&without_body, id);
        }
        rejected(&without_body);
    }
}

#[test]
fn ordinary_operable_windows_round_trip_and_reject_lossy_exchange() {
    use os_model::{OpeningState, WindowOperation};

    for (operation, partition, layout, pose) in [
        (
            WindowOperation::Casement,
            ".SINGLE_PANEL.",
            &[(".SIDEHUNGLEFTHAND.", ".NOTDEFINED.")][..],
            OpeningState::CasementAngle(30.),
        ),
        (
            WindowOperation::Sliding,
            ".DOUBLE_PANEL_VERTICAL.",
            &[
                (".SLIDINGHORIZONTAL.", ".LEFT."),
                (".FIXEDCASEMENT.", ".RIGHT."),
            ][..],
            OpeningState::SlidingFraction(0.5),
        ),
    ] {
        let mut model = hosted(OpeningKind::Window, true, DoorHinge::Start, DoorSwing::Left);
        model
            .opening_types
            .values_mut()
            .next()
            .unwrap()
            .parameters
            .window_operation = operation;
        let first = *model.openings.keys().next().unwrap();
        model.opening_marks.insert(first, "W-01".into());
        model
            .openings
            .get_mut(&first)
            .unwrap()
            .parameters
            .open_state = pose;
        let ifc = exported(&model);
        let ty = rows(&ifc, "IFCWINDOWTYPE")[0];
        let panels = rows(&ifc, "IFCWINDOWPANELPROPERTIES");
        assert_eq!(args(&ifc, ty)[10], partition);
        assert_eq!(panels.len(), layout.len());
        for (panel, (operation, position)) in panels.iter().zip(layout) {
            assert_eq!(&args(&ifc, *panel)[4..6], [*operation, *position]);
        }
        let imported = WallIfc.import(ifc.as_bytes()).unwrap();
        assert_eq!(imported.openings, model.openings);
        assert_eq!(imported.opening_types, model.opening_types);
        assert_eq!(imported.opening_marks, model.opening_marks);

        for (index, replacement) in [(4, ".OTHEROPERATION."), (5, ".BOTTOM."), (6, "0.05")] {
            rejected(&change(&ifc, panels[0], |a| a[index] = replacement.into()));
        }
        rejected(&change(&ifc, ty, |a| {
            a[10] = ".TRIPLE_PANEL_VERTICAL.".into()
        }));
        rejected(&change(&ifc, ty, |a| {
            a[5] = "$".into();
            a[10] = ".SINGLE_PANEL.".into();
        }));
        rejected(&change(&ifc, panels[0], |a| {
            a[0] = args(&ifc, ty)[0].clone()
        }));
    }
}

#[test]
fn opening_marks_round_trip_on_filling_tags_and_reject_invalid_identifiers() {
    for (kind, entity, entity_type) in [
        (OpeningKind::Door, "IFCDOOR", "IFCDOORTYPE"),
        (OpeningKind::Window, "IFCWINDOW", "IFCWINDOWTYPE"),
    ] {
        for typed in [false, true] {
            let mut model = hosted(kind, typed, DoorHinge::Start, DoorSwing::Left);
            let first = *model.openings.keys().next().unwrap();
            let mark = if kind == OpeningKind::Door {
                "D-Å'023"
            } else {
                "W-窗\\017"
            };
            model.opening_marks.insert(first, mark.into());
            let text = exported(&model);
            let fills = rows(&text, entity);
            assert_ne!(args(&text, fills[0])[7], "$");
            assert!(fills[1..].iter().all(|id| args(&text, *id)[7] == "$"));
            let voids = rows(&text, "IFCOPENINGELEMENT");
            assert!(voids.iter().all(|id| args(&text, *id)[7] == "$"));
            let imported = WallIfc.import(text.as_bytes()).unwrap();
            assert_eq!(imported.opening_marks, model.opening_marks);
            assert_eq!(imported.openings, model.openings);
            assert_eq!(imported.opening_types, model.opening_types);

            let repeated = change(&text, fills[1], |fields| {
                fields[7] = args(&text, fills[0])[7].clone();
            });
            let imported = WallIfc.import(repeated.as_bytes()).unwrap();
            assert_eq!(imported.opening_marks.len(), 2);
            assert!(imported.opening_marks.values().all(|value| value == mark));

            let too_long = format!("'{}'", "X".repeat(65));
            for value in [
                "''",
                "' padded '",
                "'\\X2\\000A\\X0\\'",
                "24.",
                "*",
                too_long.as_str(),
            ] {
                rejected(&change(&text, fills[1], |args| args[7] = value.into()));
            }
            rejected(&change(&text, voids[0], |args| {
                args[7] = "'VOID-01'".into()
            }));
            if typed {
                let types = rows(&text, entity_type);
                assert!(types.iter().all(|id| args(&text, *id)[8] == "$"));
                rejected(&change(&text, types[0], |args| {
                    args[8] = "'TYPE-01'".into()
                }));
            }
        }
    }
}

#[test]
fn ifc_host_prism_void_axes_and_door_hand_match_the_standard_frame() {
    // These expected IFC operation values are from buildingSMART IFC4, not the
    // importer. Check physical hinge position and +Y swing in the host frame.
    for (hinge, swing, operation, direction, x) in [
        (
            DoorHinge::Start,
            DoorSwing::Left,
            ".SINGLE_SWING_LEFT.",
            "(1.0,0.0,0.)",
            0.,
        ),
        (
            DoorHinge::End,
            DoorSwing::Left,
            ".SINGLE_SWING_RIGHT.",
            "(1.0,0.0,0.)",
            0.,
        ),
        (
            DoorHinge::Start,
            DoorSwing::Right,
            ".SINGLE_SWING_RIGHT.",
            "(-1.0,0.0,0.)",
            0.8,
        ),
        (
            DoorHinge::End,
            DoorSwing::Right,
            ".SINGLE_SWING_LEFT.",
            "(-1.0,0.0,0.)",
            0.8,
        ),
    ] {
        let m = hosted(OpeningKind::Door, false, hinge, swing);
        let text = exported(&m);
        for wall in rows(&text, "IFCWALL") {
            let s = solid(&text, wall);
            let p = reference(&text, s, 0);
            assert_eq!(args(&text, p)[3..], ["5.0", "0.3"]);
            assert_eq!(args(&text, s)[3], "3.5");
        }
        for void in rows(&text, "IFCOPENINGELEMENT") {
            let s = solid(&text, void);
            assert_eq!(args(&text, s)[3], "0.3");
            let a = reference(&text, s, 1);
            assert_eq!(args(&text, reference(&text, a, 0))[0], "(0.0,0.15,0.0)");
            assert_eq!(args(&text, reference(&text, a, 1))[0], "(0.,-1.,0.)");
            assert_eq!(args(&text, reference(&text, a, 2))[0], "(1.,0.,0.)");
        }
        for fill in rows(&text, "IFCDOOR") {
            assert_eq!(args(&text, fill)[11], operation);
            let body = reference(&text, fill, 6);
            assert_eq!(args(&text, reference(&text, body, 2))[2], "'Tessellation'");
            let a = placement_axis(&text, fill);
            assert_eq!(args(&text, reference(&text, a, 2))[0], direction);
            assert_eq!(
                args(&text, reference(&text, a, 0))[0],
                format!("({x:?},0.0,0.0)")
            );
            let sign = if swing == DoorSwing::Left { 1. } else { -1. };
            let local_hinge = if operation == ".SINGLE_SWING_LEFT." {
                0.
            } else {
                0.8
            };
            let actual_hinge: f64 = x + sign * local_hinge;
            let expected_hinge = if hinge == DoorHinge::Start { 0. } else { 0.8 };
            assert!((actual_hinge - expected_hinge).abs() < 1e-8);
        }
    }
}

#[test]
fn shared_types_preserve_identity_or_reject_conflicting_ifc_operations() {
    let mut m = hosted(OpeningKind::Door, true, DoorHinge::Start, DoorSwing::Left);
    let id = *m.openings.keys().next().unwrap();
    // Reversing both jamb and swing preserves IFC hand using a 180-degree yaw.
    let o = &mut m.openings.get_mut(&id).unwrap().parameters;
    o.hinge = DoorHinge::End;
    o.swing = DoorSwing::Right;
    let b = WallIfc.import(exported(&m).as_bytes()).unwrap();
    assert_eq!(b.openings, m.openings);
    assert_eq!(b.opening_types, m.opening_types);
    m.openings.get_mut(&id).unwrap().parameters.swing = DoorSwing::Left;
    assert!(
        WallIfc
            .export_report(&m)
            .unwrap_err()
            .to_string()
            .contains("conflicting IFC hands")
    );
}

#[test]
fn unplaced_opening_types_round_trip_without_dummy_occurrences() {
    use os_model::{DoorLeaves, LiteSide, WindowOperation};

    for (kind, leaves, operation, with_sidelight) in [
        (
            OpeningKind::Door,
            DoorLeaves::Single,
            WindowOperation::Fixed,
            false,
        ),
        (
            OpeningKind::Door,
            DoorLeaves::Paired {
                active_fraction: 0.63,
            },
            WindowOperation::Fixed,
            false,
        ),
        (
            OpeningKind::Door,
            DoorLeaves::Paired {
                active_fraction: 0.38,
            },
            WindowOperation::Fixed,
            true,
        ),
        (
            OpeningKind::Window,
            DoorLeaves::Single,
            WindowOperation::Fixed,
            false,
        ),
        (
            OpeningKind::Window,
            DoorLeaves::Single,
            WindowOperation::Sliding,
            false,
        ),
        (
            OpeningKind::Window,
            DoorLeaves::Single,
            WindowOperation::Casement,
            false,
        ),
        (
            OpeningKind::Window,
            DoorLeaves::Single,
            WindowOperation::PairedCasement {
                start_fraction: 0.71,
                mullion_width: 0.04,
            },
            false,
        ),
        (
            OpeningKind::Window,
            DoorLeaves::Single,
            WindowOperation::PairedCasement {
                start_fraction: 0.65,
                mullion_width: 0.04,
            },
            true,
        ),
    ] {
        let hinge = if kind == OpeningKind::Door {
            DoorHinge::End
        } else {
            DoorHinge::Start
        };
        let mut model = hosted(kind, true, hinge, DoorSwing::Left);
        assign_opening_materials(&mut model);
        let ty = &mut model.opening_types.values_mut().next().unwrap().parameters;
        ty.family.door_leaves = leaves;
        ty.window_operation = operation;
        ty.family.frame_width = 0.04;
        if kind == OpeningKind::Window {
            ty.pane_position = WindowPanePosition::RightFace;
        }
        if with_sidelight {
            add_fixed_sidelight(&mut model, LiteSide::End, true);
        }
        add_opening_accessories(&mut model);
        bind_opening_lengths(&mut model);
        let placements = std::mem::take(&mut model.openings);
        let ifc = exported(&model);
        assert!(rows(&ifc, "IFCDOOR").is_empty() && rows(&ifc, "IFCWINDOW").is_empty());
        assert!(rows(&ifc, "IFCRELDEFINESBYTYPE").is_empty());
        assert!(rows(&ifc, "IFCTRIANGULATEDFACESET").is_empty());
        assert!(rows(&ifc, "IFCSTYLEDITEM").is_empty());
        let type_kind = if kind == OpeningKind::Door {
            "IFCDOORTYPE"
        } else {
            "IFCWINDOWTYPE"
        };
        let ty = rows(&ifc, type_kind)[0];
        let mut imported = WallIfc.import(ifc.as_bytes()).unwrap();
        assert_eq!(imported.opening_types, model.opening_types);
        assert_eq!(imported.length_parameters, model.length_parameters);
        assert_eq!(
            imported.opening_type_length_bindings,
            model.opening_type_length_bindings
        );
        assert_eq!(imported.materials, model.materials);
        assert!(imported.openings.is_empty());
        let marker = ";unplaced=1"
            .encode_utf16()
            .map(|c| format!("{c:04X}"))
            .collect::<String>();
        rejected(&change(&ifc, ty, |a| {
            if a[3].contains(";unplaced=1") {
                a[3] = a[3].replace(";unplaced=1", "");
            } else {
                assert!(a[3].contains(&marker));
                a[3] = a[3].replace(&marker, "");
            }
        }));
        if kind == OpeningKind::Door && leaves == DoorLeaves::Single {
            assert_eq!(args(&ifc, ty)[10], ".NOTDEFINED.");
            rejected(&change(&ifc, ty, |a| a[10] = ".SINGLE_SWING_LEFT.".into()));
        }
        imported.openings = placements;
        let placed = exported(&imported);
        assert_eq!(
            WallIfc.import(placed.as_bytes()).unwrap().openings,
            imported.openings
        );
    }
}

#[test]
fn authored_frame_depths_and_pane_pins_round_trip() {
    use os_model::WindowOperation;
    for (kind, operation) in [
        (OpeningKind::Door, WindowOperation::Fixed),
        (OpeningKind::Window, WindowOperation::Fixed),
        (
            OpeningKind::Window,
            WindowOperation::PairedCasement {
                start_fraction: 0.64,
                mullion_width: 0.04,
            },
        ),
    ] {
        let mut model = hosted(kind, true, DoorHinge::Start, DoorSwing::Left);
        assign_opening_materials(&mut model);
        let ty = &mut model.opening_types.values_mut().next().unwrap().parameters;
        ty.window_operation = operation;
        ty.family.depth = 0.045;
        ty.family.frame_width = 0.042;
        ty.family.frame_depth = 0.082;
        if kind == OpeningKind::Window {
            ty.pane_position = WindowPanePosition::LeftFace;
            for (opening, position) in model.openings.values_mut().zip([
                None,
                Some(WindowPanePosition::LeftFace),
                Some(WindowPanePosition::RightFace),
                Some(WindowPanePosition::Center),
            ]) {
                opening.parameters.pane_position_override = position;
            }
        }
        let ifc = exported(&model);
        let imported = WallIfc.import(ifc.as_bytes()).unwrap();
        assert_eq!(imported.opening_types, model.opening_types);
        assert_eq!(imported.openings, model.openings);
        assert_eq!(imported.materials, model.materials);
        let (kind_name, suffix, pane) = if kind == OpeningKind::Door {
            ("IFCDOOR", "", "Center")
        } else {
            ("IFCWINDOW", ";sill=0.9", "LeftFace")
        };
        let type_row = rows(&ifc, &format!("{kind_name}TYPE"))[0];
        let fill = rows(&ifc, kind_name)[0];
        let type_base = format!(
            "OpenStructure.Type.v3;width=0.8;height={:?}{suffix}",
            model
                .opening_types
                .values()
                .next()
                .unwrap()
                .parameters
                .height
        );
        for construction in [
            format!("0.046,0.042,0.082,{pane}"),
            format!("0.045,0.042,7.0,{pane}"),
            "NaN,0.042,0.082,Center".into(),
            "0.045,0.042,0.082,Outside".into(),
        ] {
            rejected(&change(&ifc, type_row, |a| {
                a[3] = format!("'{type_base};construction={construction}'");
            }));
        }
        let fill_base = args(&ifc, fill)[3].trim_end_matches("'").to_owned();
        for pin in ["RightFace", "Outside", "LeftFace;pane=LeftFace"] {
            rejected(&change(&ifc, fill, |a| {
                a[3] = format!("{fill_base};pane={pin}'")
            }));
        }
    }
    let mut model = hosted(OpeningKind::Window, true, DoorHinge::Start, DoorSwing::Left);
    model
        .openings
        .values_mut()
        .next()
        .unwrap()
        .parameters
        .pane_position_override = Some(WindowPanePosition::Center);
    let imported = WallIfc.import(exported(&model).as_bytes()).unwrap();
    assert_eq!(imported.openings, model.openings);
}

#[test]
fn authored_opening_profiles_preserve_nominal_dimensions_and_checked_voids() {
    for kind in [OpeningKind::Door, OpeningKind::Window] {
        for host_cut in [OpeningHostCut::Rectangular, OpeningHostCut::Profile] {
            let mut model = hosted(kind, true, DoorHinge::Start, DoorSwing::Left);
            shape_opening_profile(&mut model, host_cut);
            assign_opening_materials(&mut model);
            let p = &mut model.openings.values_mut().next().unwrap().parameters;
            p.width_override = Some(1.15);
            p.height_override = Some(if kind == OpeningKind::Door {
                2.24
            } else {
                1.33
            });
            let ifc = exported(&model);
            let profiles = rows(&ifc, "IFCARBITRARYCLOSEDPROFILEDEF");
            assert_eq!(
                profiles.len(),
                if host_cut == OpeningHostCut::Profile {
                    model.openings.len()
                } else {
                    0
                }
            );
            let imported = WallIfc.import(ifc.as_bytes()).unwrap();
            assert_eq!(imported.openings, model.openings);
            assert_eq!(imported.opening_types, model.opening_types);
            for id in model.walls.keys().copied() {
                let original = os_geometry::walls::NativeWall::from_model(&model, id).unwrap();
                let rebuilt = os_geometry::walls::NativeWall::from_model(&imported, id).unwrap();
                assert_eq!(original.mesh().unwrap(), rebuilt.mesh().unwrap());
                assert_eq!(
                    original.layer_quantities().unwrap(),
                    rebuilt.layer_quantities().unwrap()
                );
            }
            if let Some(&profile) = profiles.first() {
                let line = reference(&ifc, profile, 2);
                let points = args(&ifc, line)[0]
                    .trim_matches(['(', ')'])
                    .split(',')
                    .map(str::to_owned)
                    .collect::<Vec<_>>();
                let first = points[0].trim_start_matches('#').parse().unwrap();
                rejected(&change(&ifc, first, |a| a[0] = "(0.,0.)".into()));
                rejected(&change(&ifc, line, |a| {
                    a[0] = format!("({})", points[..points.len() - 1].join(","))
                }));
                rejected(&change(&ifc, profile, |a| a[0] = ".CURVE.".into()));
            }
            let ty = rows(
                &ifc,
                if kind == OpeningKind::Door {
                    "IFCDOORTYPE"
                } else {
                    "IFCWINDOWTYPE"
                },
            )[0];
            rejected(&change(&ifc, ty, |a| {
                a[3] =
                    "'OpenStructure.Type.v3;width=0.8;height=1.2;profiles=Profile:0.0,0.0'".into()
            }));
        }
    }
}

#[test]
fn paired_doors_preserve_active_leaf_and_reject_inconsistent_layouts() {
    use os_model::{DoorLeaves, OpeningState};

    let original = hosted(OpeningKind::Door, true, DoorHinge::Start, DoorSwing::Left);
    let text = exported(&original);
    for operation in [
        "DOUBLE_DOOR_SINGLE_SWING",
        "DOUBLE_DOOR_SINGLE_SWING_OPPOSITE_LEFT",
    ] {
        let paired = text.replace("SINGLE_SWING_LEFT", operation);
        assert!(WallIfc.import(paired.as_bytes()).is_err());
    }
    for (active_fraction, hinge, swing) in [
        (0.6, DoorHinge::Start, DoorSwing::Left),
        (0.73, DoorHinge::End, DoorSwing::Left),
        (0.73, DoorHinge::Start, DoorSwing::Right),
        (0.5, DoorHinge::End, DoorSwing::Right),
    ] {
        let mut model = hosted(OpeningKind::Door, true, hinge, swing);
        let ty = model.opening_types.values_mut().next().unwrap();
        ty.parameters.family.door_leaves = DoorLeaves::Paired { active_fraction };
        let id = *model.openings.keys().next().unwrap();
        let p = &mut model.openings.get_mut(&id).unwrap().parameters;
        p.hinge = if hinge == DoorHinge::Start {
            DoorHinge::End
        } else {
            DoorHinge::Start
        };
        if active_fraction != 0.5 {
            p.swing = if swing == DoorSwing::Left {
                DoorSwing::Right
            } else {
                DoorSwing::Left
            };
        }
        p.width_override = Some(1.25);
        model.opening_marks.insert(id, "D-PAIR".into());

        let ifc = exported(&model);
        let ty = rows(&ifc, "IFCDOORTYPE")[0];
        let fill = rows(&ifc, "IFCDOOR")[0];
        let panels = rows(&ifc, "IFCDOORPANELPROPERTIES");
        assert_eq!(args(&ifc, ty)[10], ".DOUBLE_DOOR_SINGLE_SWING.");
        assert_eq!(panels.len(), 2);
        let imported = WallIfc.import(ifc.as_bytes()).unwrap();
        assert_eq!(imported.openings, model.openings);
        assert_eq!(imported.opening_types, model.opening_types);
        assert_eq!(imported.opening_marks, model.opening_marks);
        for (index, replacement) in [(5, ".SLIDING."), (6, "0.1"), (7, ".MIDDLE.")] {
            rejected(&change(&ifc, panels[0], |a| a[index] = replacement.into()));
        }
        rejected(&change(&ifc, ty, |a| a[5] = "$".into()));
        rejected(&change(&ifc, fill, |a| {
            a[3] = format!("{}'", a[3].rsplit_once(";active=").unwrap().0);
        }));

        let p = &mut model.openings.get_mut(&id).unwrap().parameters;
        p.open_state = OpeningState::DoorPairAngles {
            active_degrees: 45.,
            inactive_degrees: 90.,
        };
        let posed = WallIfc.import(exported(&model).as_bytes()).unwrap();
        assert_eq!(posed.openings, model.openings);
        if active_fraction != 0.5 {
            let p = &mut model.openings.get_mut(&id).unwrap().parameters;
            p.open_state = OpeningState::Default;
            p.swing = swing;
            assert!(WallIfc.export_report(&model).is_err());
        }
    }
}

#[test]
fn paired_casement_round_trips_and_rejects_unrepresentable_layouts() {
    use os_model::{OpeningState, WindowOperation};

    let mut model = hosted(OpeningKind::Window, true, DoorHinge::Start, DoorSwing::Left);
    let ty = *model.opening_types.keys().next().unwrap();
    let id = *model.openings.keys().next().unwrap();
    model.opening_marks.insert(id, "W-PAIR".into());
    for (start_fraction, width_override) in [(0.63721, Some(0.8)), (0.5, Some(1.2))] {
        model
            .opening_types
            .get_mut(&ty)
            .unwrap()
            .parameters
            .window_operation = WindowOperation::PairedCasement {
            start_fraction,
            mullion_width: 0.04,
        };
        let p = &mut model.openings.get_mut(&id).unwrap().parameters;
        p.open_state = OpeningState::Default;
        p.width_override = width_override;
        p.sill_override = Some(0.95);
        let ifc = exported(&model);
        let window_type = rows(&ifc, "IFCWINDOWTYPE")[0];
        let lining = rows(&ifc, "IFCWINDOWLININGPROPERTIES")[0];
        let panels = rows(&ifc, "IFCWINDOWPANELPROPERTIES");
        assert_eq!(args(&ifc, window_type)[10], ".DOUBLE_PANEL_VERTICAL.");
        assert_eq!(panels.len(), 2);
        let imported = WallIfc.import(ifc.as_bytes()).unwrap();
        assert_eq!(imported.openings, model.openings);
        assert_eq!(imported.opening_types, model.opening_types);
        assert_eq!(imported.opening_marks, model.opening_marks);

        for (index, replacement) in [(3, "$"), (7, "0.5"), (10, "0.9"), (11, "0.8")] {
            rejected(&change(&ifc, lining, |a| a[index] = replacement.into()));
        }
        rejected(&change(&ifc, panels[1], |a| {
            a[4] = ".SIDEHUNGLEFTHAND.".into()
        }));
        rejected(&change(&ifc, window_type, |a| {
            a[5] = format!("(#{},#{})", panels[0], panels[1]);
        }));
        let p = &mut model.openings.get_mut(&id).unwrap().parameters;
        p.open_state = OpeningState::CasementPairAngles {
            start_degrees: 25.,
            end_degrees: 65.,
        };
        let posed = WallIfc.import(exported(&model).as_bytes()).unwrap();
        assert_eq!(posed.openings, model.openings);
        if start_fraction != 0.5 {
            let p = &mut model.openings.get_mut(&id).unwrap().parameters;
            p.open_state = OpeningState::Default;
            p.width_override = Some(1.2);
            assert!(WallIfc.export_report(&model).is_err());
        }
    }
}

#[test]
fn sidelights_round_trip_with_hands_pins_materials_and_operable_primary_bays() {
    use os_model::{DoorLeaves, LiteSide, OpeningState, WindowOperation};
    for (kind, paired, operation, pose) in [
        (
            OpeningKind::Door,
            false,
            WindowOperation::Fixed,
            OpeningState::DoorAngle(45.),
        ),
        (
            OpeningKind::Door,
            true,
            WindowOperation::Fixed,
            OpeningState::DoorPairAngles {
                active_degrees: 40.,
                inactive_degrees: 20.,
            },
        ),
        (
            OpeningKind::Window,
            false,
            WindowOperation::Fixed,
            OpeningState::Default,
        ),
        (
            OpeningKind::Window,
            false,
            WindowOperation::Sliding,
            OpeningState::SlidingFraction(0.33),
        ),
        (
            OpeningKind::Window,
            false,
            WindowOperation::Casement,
            OpeningState::CasementAngle(33.),
        ),
        (
            OpeningKind::Window,
            false,
            WindowOperation::PairedCasement {
                start_fraction: 0.61,
                mullion_width: 0.04,
            },
            OpeningState::CasementPairAngles {
                start_degrees: 35.,
                end_degrees: 60.,
            },
        ),
    ] {
        let mut model = hosted(kind, true, DoorHinge::Start, DoorSwing::Left);
        assign_opening_materials(&mut model);
        add_fixed_sidelight(
            &mut model,
            LiteSide::Start,
            operation != WindowOperation::Sliding,
        );
        let ty = &mut model.opening_types.values_mut().next().unwrap().parameters;
        ty.window_operation = operation;
        ty.family.frame_width = 0.034;
        ty.family.frame_depth = 0.071;
        if paired {
            ty.family.door_leaves = DoorLeaves::Paired {
                active_fraction: 0.67,
            };
        }
        for (ordinal, opening) in model.openings.values_mut().enumerate() {
            let p = &mut opening.parameters;
            p.lite_side_override = match ordinal {
                1 => Some(LiteSide::Start),
                2 => Some(LiteSide::End),
                _ => None,
            };
            if ordinal == 2 {
                p.open_state = pose;
                p.width_override = Some(1.19);
                if kind == OpeningKind::Door {
                    p.hinge = DoorHinge::End;
                    p.swing = DoorSwing::Right;
                } else {
                    p.pane_position_override = Some(WindowPanePosition::RightFace);
                }
            }
            if ordinal == 3 && kind == OpeningKind::Door {
                p.hinge = DoorHinge::End;
            }
        }
        let ifc = exported(&model);
        let (kind_name, type_name) = if kind == OpeningKind::Door {
            ("IFCDOOR", "IFCDOORTYPE")
        } else {
            ("IFCWINDOW", "IFCWINDOWTYPE")
        };
        let ty = rows(&ifc, type_name)[0];
        let fills = rows(&ifc, kind_name);
        assert_eq!(args(&ifc, ty)[10], ".USERDEFINED.");
        let imported = WallIfc.import(ifc.as_bytes()).unwrap();
        assert_eq!(imported.openings, model.openings);
        assert_eq!(imported.opening_types, model.opening_types);
        assert_eq!(imported.materials, model.materials);

        rejected(&change(&ifc, ty, |a| a[12] = "$".into()));
        rejected(&change(&ifc, fills[2], |a| {
            a[3] = a[3].replace(";lite=End", ";lite=Start");
        }));
        rejected(&change(&ifc, fills[0], |a| a[6] = "$".into()));
        if kind == OpeningKind::Door {
            rejected(&change(&ifc, fills[0], |a| {
                a[3] = a[3].replace(";hinge=Start", "");
            }));
        }
    }
}

#[test]
fn opening_accessories_preserve_identity_and_follow_their_attachments() {
    use os_model::{DoorLeaves, LiteSide, OpeningState, WindowOperation};

    for (kind, leaves, operation, pose) in [
        (
            OpeningKind::Door,
            DoorLeaves::Single,
            WindowOperation::Fixed,
            OpeningState::DoorAngle(42.),
        ),
        (
            OpeningKind::Door,
            DoorLeaves::Paired {
                active_fraction: 0.61,
            },
            WindowOperation::Fixed,
            OpeningState::DoorPairAngles {
                active_degrees: 35.,
                inactive_degrees: 60.,
            },
        ),
        (
            OpeningKind::Window,
            DoorLeaves::Single,
            WindowOperation::Fixed,
            OpeningState::Default,
        ),
        (
            OpeningKind::Window,
            DoorLeaves::Single,
            WindowOperation::Sliding,
            OpeningState::SlidingFraction(0.42),
        ),
        (
            OpeningKind::Window,
            DoorLeaves::Single,
            WindowOperation::Casement,
            OpeningState::CasementAngle(37.),
        ),
        (
            OpeningKind::Window,
            DoorLeaves::Single,
            WindowOperation::PairedCasement {
                start_fraction: 0.64,
                mullion_width: 0.05,
            },
            OpeningState::CasementPairAngles {
                start_degrees: 26.,
                end_degrees: 71.,
            },
        ),
    ] {
        let mut model = hosted(kind, true, DoorHinge::Start, DoorSwing::Left);
        assign_opening_materials(&mut model);
        let ty = &mut model.opening_types.values_mut().next().unwrap().parameters;
        ty.family.door_leaves = leaves;
        ty.window_operation = operation;
        ty.family.frame_width = 0.03;
        if matches!(operation, WindowOperation::PairedCasement { .. })
            || leaves != DoorLeaves::Single
        {
            add_fixed_sidelight(&mut model, LiteSide::End, true);
        }
        add_opening_accessories(&mut model);
        let p = &mut model.openings.values_mut().next().unwrap().parameters;
        p.open_state = pose;
        let ifc = exported(&model);
        let imported = WallIfc.import(ifc.as_bytes()).unwrap();
        assert_eq!(imported.materials, model.materials);
        assert_eq!(imported.opening_types, model.opening_types);
        assert_eq!(imported.openings, model.openings);
        let fill_kind = if kind == OpeningKind::Door {
            "IFCDOOR"
        } else {
            "IFCWINDOW"
        };
        let fill = rows(&ifc, fill_kind)[0];
        let ty = rows(&ifc, &format!("{fill_kind}TYPE"))[0];
        let role = rows(&ifc, "IFCMATERIALCONSTITUENT")
            .last()
            .copied()
            .unwrap();
        rejected(&change(&ifc, role, |a| {
            a[0] = "'Accessory:0000000000000000000001'".into()
        }));
        rejected(&change(&ifc, fill, |a| a[6] = "$".into()));
        rejected(&change(&ifc, ty, |a| {
            a[3] = "'OpenStructure.Type.v3;width=0.8;height=2.1;accessories=invalid'".into()
        }));
    }
}

#[test]
fn shared_length_formulas_and_accessory_drivers_round_trip_as_editable_graphs() {
    let mut model = hosted(OpeningKind::Window, true, DoorHinge::Start, DoorSwing::Left);
    let ty = model.opening_types.values_mut().next().unwrap();
    ty.parameters.window_operation = os_model::WindowOperation::PairedCasement {
        start_fraction: 0.63,
        mullion_width: 0.04,
    };
    assign_opening_materials(&mut model);
    add_opening_accessories(&mut model);
    let source = bind_opening_lengths(&mut model);
    let original_type = model.opening_types.values().next().unwrap();
    let bindings = model.opening_type_length_bindings[&original_type.id()];
    let other_type = OpeningType::new("core.opening_type", original_type.parameters.clone());
    let id = other_type.id();
    model.opening_types.insert(id, other_type);
    model.opening_type_length_bindings.insert(id, bindings);
    let mut first = model.openings.first_entry().unwrap();
    let pinned = *first.key();
    first.get_mut().parameters.definition = OpeningDefinition::Typed { type_id: id };
    first.get_mut().parameters.width_override = Some(0.88);
    let ifc = exported(&model);
    let mut imported = WallIfc.import(ifc.as_bytes()).unwrap();
    assert_eq!(imported.length_parameters, model.length_parameters);
    assert_eq!(
        imported.opening_type_length_bindings,
        model.opening_type_length_bindings
    );
    assert_eq!(imported.openings, model.openings);
    assert_eq!(imported.opening_types, model.opening_types);
    imported
        .length_parameters
        .get_mut(&source)
        .unwrap()
        .parameters
        .value = 0.45;
    for ty in imported.opening_types.keys().copied() {
        let resolved = imported.resolve_opening_type(ty).unwrap();
        assert_eq!(resolved.parameters.width, 0.9);
        assert_eq!(resolved.parameters.sill, 0.93);
        let part = &resolved.parameters.family.extrusions[0];
        assert_eq!((part.depth, part.normal_offset), (0.027, -0.025));
    }
    let pinned = imported
        .resolve_opening(&imported.openings[&pinned].parameters)
        .unwrap();
    assert_eq!(pinned.width, 0.88);

    let property = rows(&ifc, "IFCPROPERTYSINGLEVALUE")
        .into_iter()
        .find(|id| {
            let value = &args(&ifc, *id)[2];
            value.starts_with("IFCLENGTHMEASURE(") || value.starts_with("IFCREAL(")
        })
        .unwrap();
    rejected(&change(&ifc, property, |a| a[2] = "IFCREAL(0.123)".into()));
    rejected(&change(&ifc, property, |a| a[2] = "0.123".into()));
    let set = property_set(&ifc, "OpenStructure_LengthParameters");
    let relation = rows(&ifc, "IFCRELDEFINESBYPROPERTIES")
        .into_iter()
        .find(|id| reference(&ifc, *id, 5) == set)
        .unwrap();
    rejected(&remove(&ifc, relation));

    model.openings.clear();
    model.opening_types.clear();
    model.opening_type_length_bindings.clear();
    let imported = WallIfc.import(exported(&model).as_bytes()).unwrap();
    assert_eq!(imported.length_parameters, model.length_parameters);
}

#[test]
fn equal_gaps_ifc_round_trip_preserves_order_and_rejects_missing_or_forged_anchors() {
    use os_model::GapExtent;
    for extent in [GapExtent::WallEnds, GapExtent::OuterOpenings] {
        let mut model = hosted(OpeningKind::Window, true, DoorHinge::Start, DoorSwing::Left);
        let host = *model.walls.keys().next().unwrap();
        let mut parameters = model
            .openings
            .values()
            .find(|o| o.parameters.host == host)
            .unwrap()
            .parameters
            .clone();
        parameters.offset = 3.7;
        let third = Opening::new("core.opening", parameters);
        model.openings.insert(third.id(), third);
        let selection = model
            .openings
            .values()
            .filter(|o| o.parameters.host == host)
            .map(|o| o.id())
            .collect();
        let mut candidate = model.clone();
        candidate.opening_clearances = model.equal_gap_locks(&selection, extent).unwrap();
        candidate.settle_opening_clearances(&model).unwrap();
        let ifc = exported(&candidate);
        assert!(ifc.contains(";clearance=Gaps:0:"));
        let imported = WallIfc.import(ifc.as_bytes()).unwrap();
        assert_eq!(imported.opening_clearances, candidate.opening_clearances);
        assert_eq!(imported.openings, candidate.openings);
        for tamper in ["Gaps:1:", "Gaps:00:", "Gaps:999:", "Gaps:0:1:bad:"] {
            rejected(&ifc.replacen("Gaps:0:", tamper, 1));
        }
    }
}

#[test]
fn opening_alignment_ifc_uses_canonical_jamb_grid_axis_and_face_references() {
    use os_model::{
        AlignmentTarget as Target, OpeningAlignment, OpeningAnchor as Anchor, WallPath,
    };
    for (kind, typed) in [(OpeningKind::Door, false), (OpeningKind::Window, true)] {
        for (target, tag, station) in [
            (Target::Opening(Anchor::End), "End", 1.2),
            (Target::Grid, "Grid", 1.2),
            (Target::WallAxis, "Axis", 1.35),
            (Target::LeftFace, "Left", 1.2),
            (Target::RightFace, "Right", 1.5),
        ] {
            let mut m = hosted(kind, typed, DoorHinge::Start, DoorSwing::Left);
            let host = *m.walls.keys().next().unwrap();
            let other = *m.walls.keys().last().unwrap();
            let follower = m
                .openings
                .values()
                .find(|o| o.parameters.host == host && o.parameters.offset < 1.)
                .unwrap()
                .id();
            let driver = m
                .openings
                .values()
                .find(|o| o.parameters.host == other && o.parameters.offset < 1.)
                .unwrap()
                .id();
            m.walls.get_mut(&host).unwrap().parameters.path = WallPath::Straight {
                start: Point2::default(),
                end: Point2::new(5., 0.),
            };
            let level = m.walls[&host].parameters.level;
            let second = &mut m.walls.get_mut(&other).unwrap().parameters;
            second.level = level;
            second.path = if target.is_wall() {
                WallPath::Straight {
                    start: Point2::new(1.35, 3.),
                    end: Point2::new(1.35, 8.),
                }
            } else {
                WallPath::Straight {
                    start: Point2::new(0., 3.),
                    end: Point2::new(5., 3.),
                }
            };
            let reference = match target {
                Target::Opening(_) => driver,
                Target::Grid => {
                    let building = m.levels[&level].parameters.building;
                    add_grid(&mut m, building, "A", [1.2, -2.], [1.2, 2.]);
                    *m.grids.keys().next().unwrap()
                }
                _ => other,
            };
            let rule = OpeningAlignment {
                anchor: Anchor::Start,
                reference,
                target,
            };
            m.openings.get_mut(&follower).unwrap().parameters.offset = station;
            m.opening_clearances.insert(follower, rule.clearance());
            let ifc = exported(&m);
            let record = format!("Anchor:Start:{tag}:{reference}");
            assert!(ifc.contains(&record));
            let read = WallIfc.import(ifc.as_bytes()).unwrap();
            assert_eq!(read.opening_clearances, m.opening_clearances);
            assert_eq!(read.openings, m.openings);
            for invalid in [
                format!("Anchor:End:{tag}:{reference}"),
                format!("Anchor:Start:{tag}:{}", Id::new()),
                format!("Anchor:Center:Center:{reference}"),
                format!("{record}:0"),
                format!("Anchor:Middle:{tag}:{reference}"),
            ] {
                rejected(&ifc.replacen(&record, &invalid, 1));
            }
        }
    }
}

#[test]
fn opening_alignment_between_storeys_preserves_hosts_and_the_live_rule() {
    use os_model::{AlignmentTarget, OpeningAlignment, OpeningAnchor};
    for kind in [OpeningKind::Door, OpeningKind::Window] {
        let mut m = hosted(kind, true, DoorHinge::Start, DoorSwing::Left);
        let mut openings = m.openings.values().filter(|o| o.parameters.offset < 1.);
        let (a, b) = (openings.next().unwrap(), openings.next().unwrap());
        let (follower, reference) = (a.id(), b.id());
        let (lower, upper) = (a.parameters.host, b.parameters.host);
        assert_ne!(
            m.walls[&lower].parameters.level,
            m.walls[&upper].parameters.level
        );
        m.walls.get_mut(&lower).unwrap().parameters.path = m.walls[&upper].parameters.path;
        m.opening_clearances.insert(
            follower,
            OpeningAlignment {
                anchor: OpeningAnchor::End,
                reference,
                target: AlignmentTarget::Opening(OpeningAnchor::End),
            }
            .clearance(),
        );
        let ifc = exported(&m);
        let imported = WallIfc.import(ifc.as_bytes()).unwrap();
        assert_eq!(imported.opening_clearances, m.opening_clearances);
        assert_eq!(imported.openings, m.openings);
        for wall in [lower, upper] {
            assert_eq!(
                imported.walls[&wall].parameters.level,
                m.walls[&wall].parameters.level
            );
        }
        let mut moved = imported.clone();
        moved
            .openings
            .get_mut(&reference)
            .unwrap()
            .parameters
            .offset += 0.5;
        assert_eq!(
            moved.settle_opening_clearances(&imported).unwrap(),
            [follower].into()
        );
        moved.validate().unwrap();
        assert!((moved.openings[&follower].parameters.offset - 0.9).abs() < 1e-8);
    }
}

#[test]
fn aligned_opening_clearance_round_trips_driver_and_rejects_forged_reference() {
    for (kind, typed) in [(OpeningKind::Door, false), (OpeningKind::Window, true)] {
        let mut model = hosted(kind, typed, DoorHinge::Start, DoorSwing::Left);
        let mut openings = model.openings.values().filter(|o| o.parameters.offset < 1.);
        let (a, b) = (openings.next().unwrap(), openings.next().unwrap());
        let (follower, reference) = (a.id(), b.id());
        let source = model.walls[&b.parameters.host].parameters.clone();
        let wall = &mut model.walls.get_mut(&a.parameters.host).unwrap().parameters;
        wall.level = source.level;
        let tangent = source.path.tangent(0.);
        wall.path = source
            .path
            .translated(Point2::new(-8. * tangent.y, 8. * tangent.x));
        model
            .opening_clearances
            .insert(follower, os_model::OpeningClearance::aligned_to(reference));
        let ifc = exported(&model);
        let record = format!("Align:{reference}");
        assert!(ifc.contains(&format!(";clearance={record}")));
        let imported = WallIfc.import(ifc.as_bytes()).unwrap();
        assert_eq!(imported.opening_clearances, model.opening_clearances);
        assert_eq!(imported.openings, model.openings);
        let mut moved = imported.clone();
        moved
            .openings
            .get_mut(&reference)
            .unwrap()
            .parameters
            .offset += 0.5;
        assert_eq!(
            moved.settle_opening_clearances(&imported).unwrap(),
            [follower].into()
        );
        moved.validate().unwrap();
        assert!((moved.openings[&follower].parameters.offset - 0.9).abs() < 1e-8);
        for invalid in [
            format!("Align:{follower}"),
            format!("Align:{}", Id::new()),
            format!("{record}:0"),
            "Align:".into(),
        ] {
            rejected(&ifc.replacen(&record, &invalid, 1));
        }
    }
}

#[test]
fn equal_clearance_round_trips_for_doors_and_windows_and_rejects_forged_offsets() {
    for (kind, typed) in [(OpeningKind::Door, false), (OpeningKind::Window, true)] {
        let mut model = hosted(kind, typed, DoorHinge::Start, DoorSwing::Left);
        model.openings.retain(|_, o| o.parameters.offset < 1.);
        for (&id, opening) in &mut model.openings {
            let length = model.walls[&opening.parameters.host].parameters.length();
            opening.parameters.offset = (length - 0.8) * 0.5;
            model
                .opening_clearances
                .insert(id, os_model::OpeningClearance::EQUAL);
        }
        let ifc = exported(&model);
        assert!(ifc.contains(";clearance=Equal:0.0"));
        let imported = WallIfc.import(ifc.as_bytes()).unwrap();
        assert_eq!(imported.opening_clearances, model.opening_clearances);
        assert_eq!(imported.openings, model.openings);
        for invalid in ["Equal:0.1", "Equal:-0.0", "Equal:0", "Start:0.1"] {
            rejected(&ifc.replacen("Equal:0.0", invalid, 1));
        }
    }
}

#[test]
fn host_end_clearance_locks_round_trip_and_follow_host_edits() {
    use os_model::{ClearanceEnd, OpeningClearance};

    for (kind, typed) in [(OpeningKind::Door, false), (OpeningKind::Window, true)] {
        let mut model = hosted(kind, typed, DoorHinge::Start, DoorSwing::Left);
        let width_source = typed.then(|| bind_opening_lengths(&mut model));
        let host_id = *model.walls.keys().next().unwrap();
        let mut hosted = model
            .openings
            .values()
            .filter(|opening| opening.parameters.host == host_id)
            .map(|opening| (opening.id(), opening.parameters.offset))
            .collect::<Vec<_>>();
        hosted.sort_by(|a, b| a.1.total_cmp(&b.1));
        let [(start_id, start_offset), (end_id, end_offset)] = hosted.try_into().unwrap();
        let length = model.walls[&host_id].parameters.length();
        let width = model
            .resolve_opening(&model.openings[&end_id].parameters)
            .unwrap()
            .width;
        model.opening_clearances.insert(
            start_id,
            OpeningClearance {
                end: ClearanceEnd::Start,
                distance: start_offset,
            },
        );
        // Keep the exact authored constraint even when placement is within native tolerance.
        model.opening_clearances.insert(
            end_id,
            OpeningClearance {
                end: ClearanceEnd::End,
                distance: length - width - end_offset + 2e-9,
            },
        );
        let ifc = exported(&model);
        let imported = WallIfc.import(ifc.as_bytes()).unwrap();
        assert_eq!(imported.openings, model.openings);
        assert_eq!(imported.opening_clearances, model.opening_clearances);
        let mut resized = imported.clone();
        let wall = &mut resized.walls.get_mut(&host_id).unwrap().parameters;
        *wall = wall.with_length(length + 1.).unwrap();
        assert_eq!(
            resized.settle_opening_clearances(&imported).unwrap(),
            [end_id].into()
        );
        resized.validate().unwrap();
        assert_eq!(resized.openings[&start_id].parameters.offset, start_offset);
        assert!((resized.openings[&end_id].parameters.offset - end_offset - 1.).abs() < 1e-8);
        if let Some(source) = width_source {
            let mut widened = imported.clone();
            widened
                .length_parameters
                .get_mut(&source)
                .unwrap()
                .parameters
                .value = 0.45;
            let changed = widened.settle_opening_clearances(&imported).unwrap();
            assert!(changed.contains(&end_id));
            widened.validate().unwrap();
            assert_eq!(widened.openings[&start_id].parameters.offset, start_offset);
            assert!((widened.openings[&end_id].parameters.offset - end_offset + 0.02).abs() < 1e-8);
        }

        let fill_kind = if kind == OpeningKind::Door {
            "IFCDOOR"
        } else {
            "IFCWINDOW"
        };
        let locked = rows(&ifc, fill_kind)
            .into_iter()
            .find(|row| args(&ifc, *row)[3].contains(";clearance=Start:"))
            .unwrap();
        let description = args(&ifc, locked)[3].clone();
        let (base, _) = description.rsplit_once(";clearance=").unwrap();
        for suffix in [
            "Start:0.41",
            "End:-1.0",
            "Middle:0.4",
            "Start:NaN",
            "Start:0.4;clearance=Start:0.4",
        ] {
            rejected(&change(&ifc, locked, |a| {
                a[3] = format!("{base};clearance={suffix}'")
            }));
        }
        let body = reference(&ifc, locked, 6);
        let shape = reference(&ifc, body, 2);
        let faces = reference(&ifc, shape, 3);
        let points = reference(&ifc, faces, 0);
        let mut bodyless = change(&ifc, locked, |args| args[6] = "$".into());
        for id in [body, shape, faces, points] {
            bodyless = remove(&bodyless, id);
        }
        if typed {
            rejected(&bodyless); // Length drivers require a checked Body.
        } else {
            let restored = WallIfc.import(bodyless.as_bytes()).unwrap();
            assert_eq!(restored.opening_clearances, model.opening_clearances);
        }
    }
}

#[test]
fn mixed_kinds_legacy_and_equal_but_distinct_types_are_not_merged() {
    let mut m = hosted(OpeningKind::Window, true, DoorHinge::Start, DoorSwing::Left);
    let original_type = m.opening_types.values().next().unwrap().clone();
    let mut door = OpeningType::new("core.opening_type", original_type.parameters.clone());
    door.parameters.kind = OpeningKind::Door;
    door.parameters.sill = 0.;
    let equal_door = OpeningType::new("core.opening_type", door.parameters.clone());
    let ids: Vec<_> = m.openings.keys().copied().collect();
    m.openings.get_mut(&ids[0]).unwrap().parameters.definition =
        OpeningDefinition::Typed { type_id: door.id() };
    m.openings.get_mut(&ids[1]).unwrap().parameters.definition = OpeningDefinition::Typed {
        type_id: equal_door.id(),
    };
    m.openings.get_mut(&ids[2]).unwrap().parameters.definition = OpeningDefinition::Legacy {
        kind: OpeningKind::Window,
        width: 0.8,
        height: 1.2,
        sill: 0.9,
    };
    m.opening_types.insert(door.id(), door);
    m.opening_types.insert(equal_door.id(), equal_door);
    let result = WallIfc.import(exported(&m).as_bytes()).unwrap();
    assert_eq!(result.opening_types, m.opening_types);
    assert_eq!(result.openings, m.openings);
}

#[test]
fn hosted_exchange_keeps_step_entity_and_value_caps() {
    let text = exported(&hosted(
        OpeningKind::Door,
        false,
        DoorHinge::Start,
        DoorSwing::Left,
    ));
    let header = text.split_once("DATA;\n").unwrap().0;
    let mut entities = format!("{header}DATA;\n");
    for id in 1..=100_001 {
        entities.push_str(&format!("#{id}=IFCCARTESIANPOINT((0.,0.,0.));\n"));
    }
    entities.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
    assert!(
        WallIfc
            .import(entities.as_bytes())
            .unwrap_err()
            .to_string()
            .contains("entity limit")
    );
    let values = format!(
        "{header}DATA;\n#1=IFCCARTESIANPOINT(({}0.));\nENDSEC;\nEND-ISO-10303-21;\n",
        "0.,".repeat(1_000_000)
    );
    assert!(
        WallIfc
            .import(values.as_bytes())
            .unwrap_err()
            .to_string()
            .contains("limit")
    );
}

#[test]
fn hosted_relationships_fail_closed_for_missing_duplicate_and_wrong_targets() {
    let m = hosted(OpeningKind::Door, true, DoorHinge::Start, DoorSwing::Left);
    let text = exported(&m);
    let wall = rows(&text, "IFCWALL")[0];
    let void = rows(&text, "IFCOPENINGELEMENT")[0];
    let door = rows(&text, "IFCDOOR")[0];
    let ty = rows(&text, "IFCDOORTYPE")[0];
    for kind in [
        "IFCRELVOIDSELEMENT",
        "IFCRELFILLSELEMENT",
        "IFCRELDEFINESBYTYPE",
        "IFCRELCONTAINEDINSPATIALSTRUCTURE",
    ] {
        let rel = rows(&text, kind)[0];
        rejected(&remove(&text, rel));
        rejected(&duplicate_relation(&text, rel));
        rejected(&change(&text, rel, |a| a[4] = format!("#{ty}")));
        rejected(&change(&text, rel, |a| {
            a[5] = format!("#{}", rows(&text, "IFCPROJECT")[0])
        }));
    }
    let void_rel = rows(&text, "IFCRELVOIDSELEMENT")[0];
    rejected(&change(&text, void_rel, |a| a.swap(4, 5)));
    let actual_host = reference(&text, void_rel, 4);
    let other_host = rows(&text, "IFCWALL")
        .into_iter()
        .find(|id| *id != actual_host)
        .unwrap();
    rejected(&change(&text, void_rel, |a| {
        a[4] = format!("#{other_host}")
    }));
    let fill_rel = rows(&text, "IFCRELFILLSELEMENT")[0];
    rejected(&change(&text, fill_rel, |a| a.swap(4, 5)));
    rejected(&change(&text, fill_rel, |a| a[5] = format!("#{wall}")));
    let contains = rows(&text, "IFCRELCONTAINEDINSPATIALSTRUCTURE")[0];
    rejected(&change(&text, contains, |a| a[4] = format!("(#{void})")));
    let door_ref = format!("#{door}");
    let containments = rows(&text, "IFCRELCONTAINEDINSPATIALSTRUCTURE");
    let owner = *containments
        .iter()
        .find(|id| {
            args(&text, **id)[4]
                .trim_matches(['(', ')'])
                .split(',')
                .any(|s| s == door_ref)
        })
        .unwrap();
    let other = *containments.iter().find(|id| **id != owner).unwrap();
    let moved = change(&text, owner, |a| {
        a[4] = format!(
            "({})",
            a[4].trim_matches(['(', ')'])
                .split(',')
                .filter(|s| *s != door_ref)
                .collect::<Vec<_>>()
                .join(",")
        );
    });
    let moved = change(&moved, other, |a| {
        a[4] = format!("{},#{door})", a[4].trim_end_matches(')'))
    });
    assert!(
        WallIfc
            .import(moved.as_bytes())
            .unwrap_err()
            .to_string()
            .contains("share a storey")
    );
    let type_rel = rows(&text, "IFCRELDEFINESBYTYPE")[0];
    rejected(&change(&text, type_rel, |a| a[4] = format!("(#{wall})")));
    rejected(&change(&text, type_rel, |a| {
        a[4] = format!("(#{door},#{door})")
    }));
    rejected(&change(&text, ty, |a| a[10] = ".NOTDEFINED.".into()));
    rejected(&change(&text, ty, |a| a[5] = format!("(#{wall})"))); // unsupported family properties
    rejected(&change(&text, ty, |a| a[6] = format!("(#{wall})"))); // unsupported component maps
    rejected(&change(&text, door, |a| {
        a[6] = args(&text, wall)[6].clone()
    }));
    rejected(&text.replace("IFCDOORTYPE(", "IFCWINDOWTYPE("));
    // Remove one assignment while the type is still in use: cannot become Legacy.
    rejected(&change(&text, type_rel, |a| a[4] = format!("(#{door})")));
    rejected(&change(&text, door, |a| {
        a[3] = "'OpenStructure.Legacy.v1'".into()
    }));
    rejected(&change(&text, door, |a| {
        a[0] = args(&text, wall)[0].clone()
    }));
    // Required exact arities on every new entity class.
    for kind in [
        "IFCOPENINGELEMENT",
        "IFCDOOR",
        "IFCDOORTYPE",
        "IFCRELVOIDSELEMENT",
        "IFCRELFILLSELEMENT",
        "IFCRELDEFINESBYTYPE",
    ] {
        rejected(&change(&text, rows(&text, kind)[0], |a| {
            a.pop();
        }));
        rejected(&change(&text, rows(&text, kind)[0], |a| a.push("$".into())));
    }
}

#[test]
fn unsupported_void_fill_transforms_and_second_invalid_opening_are_atomic() {
    let text = exported(&hosted(
        OpeningKind::Window,
        true,
        DoorHinge::Start,
        DoorSwing::Left,
    ));
    let voids = rows(&text, "IFCOPENINGELEMENT");
    let void = voids[1]; // another valid opening precedes this failure
    let window = rows(&text, "IFCWINDOW")[1];
    let s = solid(&text, void);
    let a = reference(&text, s, 1);
    let p = reference(&text, s, 0);
    let placement = reference(&text, void, 5);
    let origin = reference(&text, placement_axis(&text, void), 0);
    for value in ["(0.4,0.01,0.9)", "(0.4,0.0,3.4)", "(-1.0,0.0,0.9)"] {
        rejected(&change(&text, origin, |a| a[0] = value.into()));
    }
    rejected(&change(&text, s, |a| a[3] = "0.15".into())); // partial depth
    rejected(&change(&text, s, |a| a[3] = "0.6".into()));
    rejected(&change(&text, reference(&text, a, 1), |a| {
        a[0] = "(0.,0.,1.)".into()
    }));
    rejected(&change(&text, reference(&text, a, 2), |a| {
        a[0] = "(-1.,0.,0.)".into()
    }));
    rejected(&change(&text, reference(&text, a, 0), |a| {
        a[0] = "(0.,0.,0.)".into()
    }));
    rejected(&change(&text, placement, |a| a[0] = "#99998".into()));
    rejected(&change(&text, p, |a| a[3] = "0.7".into()));
    rejected(&text.replace("IFCRECTANGLEPROFILEDEF(", "IFCARBITRARYCLOSEDPROFILEDEF("));
    let fa = placement_axis(&text, window);
    rejected(&change(&text, reference(&text, fa, 0), |a| {
        a[0] = "(0.,0.1,0.)".into()
    }));
    rejected(&change(&text, reference(&text, fa, 1), |a| {
        a[0] = "(0.,1.,0.)".into()
    }));
    rejected(&change(&text, reference(&text, fa, 2), |a| {
        a[0] = "(0.,1.,0.)".into()
    }));
    rejected(&change(&text, window, |a| a[8] = "2.5".into()));
    // A changed occurrence is accepted when explicitly marked as overridden.
    let old = args(&text, origin)[0].clone();
    let changed = change(&text, origin, |a| a[0] = old.replace("0.9)", "1.0)"));
    rejected(&changed); // An inherited placement must still match the default.
    let changed = change(&changed, window, |a| {
        a[3] = "'OpenStructure.Typed.v3;width=inherit;height=inherit;sill=override'".into();
    });
    let imported = WallIfc.import(changed.as_bytes()).unwrap();
    assert_eq!(
        imported
            .openings
            .values()
            .filter(|o| o.parameters.sill_override == Some(1.0))
            .count(),
        1
    );
    assert_eq!(
        imported
            .opening_types
            .values()
            .next()
            .unwrap()
            .parameters
            .sill,
        0.9
    );
    // Overlap passes the geometry/relationship readers and is rejected by the
    // final whole-model validation, after all openings have been reconstructed.
    let rels = rows(&text, "IFCRELVOIDSELEMENT");
    let host = reference(&text, rels[0], 4);
    let same_host: Vec<_> = rels
        .into_iter()
        .filter(|r| reference(&text, *r, 4) == host)
        .map(|r| reference(&text, r, 5))
        .collect();
    let first_origin = reference(&text, placement_axis(&text, same_host[0]), 0);
    let second_origin = reference(&text, placement_axis(&text, same_host[1]), 0);
    let overlapped = change(&text, second_origin, |a| {
        a[0] = args(&text, first_origin)[0].clone()
    });
    assert!(
        WallIfc
            .import(overlapped.as_bytes())
            .unwrap_err()
            .to_string()
            .contains("separation")
    );
    // Entire result remains an error; the caller never receives the earlier opening.
    assert_eq!(WallIfc.import(text.as_bytes()).unwrap().openings.len(), 4);
    for kind in ["IFCWINDOW", "IFCWINDOWTYPE"] {
        rejected(&change(&text, rows(&text, kind)[0], |a| {
            a.pop();
        }));
    }
}

#[test]
#[ignore = "requires OS_IFC_PYTHON pointing to Python with IfcOpenShell; independent schema/geometry gate"]
fn independently_validate_hosted_ifc4_schema_geometry_and_identity() {
    use os_model::WindowOperation::{Casement, Fixed, PairedCasement, Sliding};
    use os_model::{
        AlignmentTarget as Target, ClearanceEnd, OpeningAlignment, OpeningAnchor as Anchor,
        OpeningClearance, OpeningState,
    };

    let python = std::env::var_os("OS_IFC_PYTHON").expect("set OS_IFC_PYTHON");
    let dir = std::env::temp_dir().join(format!("os-ifc-hosted-{}", Id::new()));
    std::fs::create_dir(&dir).unwrap();
    let mut command = std::process::Command::new(python);
    command.arg(format!(
        "{}/tests/validate_hosted.py",
        env!("CARGO_MANIFEST_DIR")
    ));
    let mut index = 0;
    for kind in [OpeningKind::Door, OpeningKind::Window] {
        for typed in [false, true] {
            for reversed in [false, true] {
                for (hinge, swing, operation, paired_fraction) in [
                    (DoorHinge::Start, DoorSwing::Left, Fixed, None),
                    (DoorHinge::Start, DoorSwing::Right, Fixed, None),
                    (DoorHinge::End, DoorSwing::Left, Fixed, None),
                    (DoorHinge::End, DoorSwing::Right, Fixed, None),
                    (DoorHinge::Start, DoorSwing::Left, Casement, None),
                    (DoorHinge::Start, DoorSwing::Left, Sliding, None),
                    (
                        DoorHinge::Start,
                        DoorSwing::Left,
                        PairedCasement {
                            start_fraction: 0.64,
                            mullion_width: 0.06,
                        },
                        None,
                    ),
                    (
                        DoorHinge::Start,
                        DoorSwing::Left,
                        PairedCasement {
                            start_fraction: 0.5,
                            mullion_width: 0.03,
                        },
                        None,
                    ),
                    (DoorHinge::Start, DoorSwing::Left, Fixed, Some(0.6)),
                    (DoorHinge::End, DoorSwing::Left, Fixed, Some(0.73)),
                ] {
                    if kind == OpeningKind::Window
                        && (hinge != DoorHinge::Start || swing != DoorSwing::Left)
                    {
                        continue;
                    }
                    if operation != Fixed && (!typed || kind == OpeningKind::Door) {
                        continue;
                    }
                    if paired_fraction.is_some() && (!typed || kind == OpeningKind::Window) {
                        continue;
                    }
                    let mut m = hosted(kind, typed, hinge, swing);
                    if typed {
                        assign_opening_materials(&mut m);
                        let shared = m
                            .opening_types
                            .values()
                            .next()
                            .unwrap()
                            .parameters
                            .family
                            .panel_material;
                        m.walls.values_mut().next().unwrap().parameters.material = shared;
                    } else if reversed {
                        let material = os_model::Material::new(
                            "core.material",
                            os_model::MaterialParams {
                                name: "Wall finish".into(),
                                density_kg_m3: 1200.,
                                color: [90, 128, 209],
                                cut_pattern: None,
                            },
                        );
                        m.walls.values_mut().next().unwrap().parameters.material =
                            Some(material.id());
                        m.materials.insert(material.id(), material);
                    }
                    if let Some(ty) = m.opening_types.values_mut().next() {
                        ty.parameters.window_operation = operation;
                        if let Some(active_fraction) = paired_fraction {
                            ty.parameters.family.door_leaves =
                                os_model::DoorLeaves::Paired { active_fraction };
                        }
                    }
                    if matches!(operation, PairedCasement { .. }) {
                        assign_compound_walls(&mut m);
                    }
                    let with_sidelight = typed
                        && match kind {
                            OpeningKind::Door => {
                                !reversed
                                    && hinge == DoorHinge::End
                                    && (swing == DoorSwing::Right || paired_fraction.is_some())
                            }
                            OpeningKind::Window => reversed == (operation != Fixed),
                        };
                    if with_sidelight {
                        use os_model::LiteSide::{End, Start};
                        add_fixed_sidelight(&mut m, End, operation != Sliding);
                        m.openings
                            .values_mut()
                            .next()
                            .unwrap()
                            .parameters
                            .lite_side_override = Some(Start);
                    }
                    if typed
                        && operation == Fixed
                        && hinge == DoorHinge::Start
                        && paired_fraction.is_none()
                        && !with_sidelight
                    {
                        shape_opening_profile(
                            &mut m,
                            if reversed {
                                OpeningHostCut::Profile
                            } else {
                                OpeningHostCut::Rectangular
                            },
                        );
                    }
                    if let Some(ty) = m.opening_types.values_mut().next() {
                        let p = &mut ty.parameters;
                        p.family.depth = 0.041;
                        p.family.frame_width = if p.family.rectangular_cut() {
                            0.037
                        } else {
                            0.
                        };
                        p.family.frame_depth = 0.079;
                        if kind == OpeningKind::Window {
                            p.pane_position = WindowPanePosition::LeftFace;
                            m.openings
                                .values_mut()
                                .next()
                                .unwrap()
                                .parameters
                                .pane_position_override = Some(WindowPanePosition::RightFace);
                        }
                    }
                    if m.opening_types.values().next().is_some_and(|ty| {
                        ty.parameters.family.profile == OpeningFamily::rectangle()
                    }) {
                        add_opening_accessories(&mut m);
                    }
                    if typed
                        && (operation == Sliding
                            || (!reversed
                                && matches!(
                                    operation,
                                    PairedCasement {
                                        start_fraction: 0.64,
                                        ..
                                    }
                                )))
                    {
                        bind_opening_lengths(&mut m);
                    }
                    if matches!(
                        operation,
                        PairedCasement {
                            start_fraction: 0.5,
                            ..
                        }
                    ) {
                        m.openings
                            .values_mut()
                            .next()
                            .unwrap()
                            .parameters
                            .width_override = Some(1.2);
                    }
                    if reversed {
                        for w in m.walls.values_mut() {
                            w.parameters.path = os_model::WallPath::Straight {
                                start: w.parameters.end(),
                                end: w.parameters.start(),
                            };
                        }
                    }
                    if typed && kind == OpeningKind::Door {
                        let p = &mut m.openings.values_mut().next().unwrap().parameters;
                        p.hinge = if hinge == DoorHinge::Start {
                            DoorHinge::End
                        } else {
                            DoorHinge::Start
                        };
                        p.swing = if swing == DoorSwing::Left {
                            DoorSwing::Right
                        } else {
                            DoorSwing::Left
                        };
                    }
                    let (pose, pose_text) = match (kind, paired_fraction, operation) {
                        (OpeningKind::Door, Some(_), _) => (
                            OpeningState::DoorPairAngles {
                                active_degrees: 30.,
                                inactive_degrees: 60.,
                            },
                            "door-pair:30.0:60.0",
                        ),
                        (OpeningKind::Door, None, _) => {
                            (OpeningState::DoorAngle(37.5), "door:37.5")
                        }
                        (_, _, Casement) => (OpeningState::CasementAngle(37.5), "casement:37.5"),
                        (_, _, Sliding) => (OpeningState::SlidingFraction(0.375), "slide:0.375"),
                        (_, _, PairedCasement { .. }) => (
                            OpeningState::CasementPairAngles {
                                start_degrees: 25.,
                                end_degrees: 65.,
                            },
                            "casement-pair:25.0:65.0",
                        ),
                        _ => (OpeningState::Default, ""),
                    };
                    let mut first = m.openings.first_entry().unwrap();
                    let posed_id = *first.key();
                    first.get_mut().parameters.open_state = pose;
                    for (ordinal, id) in m.openings.keys().copied().enumerate() {
                        if ordinal % 2 == 0 {
                            let prefix = if kind == OpeningKind::Door { "D" } else { "W" };
                            m.opening_marks
                                .insert(id, format!("{prefix}-Å'{ordinal:03}"));
                            let opening = m.resolve_opening(&m.openings[&id].parameters).unwrap();
                            let (end, distance) = if ordinal == 0 {
                                (ClearanceEnd::Start, opening.offset)
                            } else {
                                let length = m.walls[&opening.host].parameters.length();
                                (ClearanceEnd::End, length - opening.width - opening.offset)
                            };
                            m.opening_clearances
                                .insert(id, OpeningClearance { end, distance });
                        }
                    }
                    if reversed {
                        // Include one equal-end constraint in each reversed-host exchange.
                        let opening = m
                            .openings
                            .values()
                            .find(|o| o.parameters.offset == 2.4)
                            .unwrap();
                        let id = opening.id();
                        let p = m.resolve_opening(&opening.parameters).unwrap();
                        let length = m.walls[&p.host].parameters.length();
                        m.openings.get_mut(&id).unwrap().parameters.offset =
                            (length - p.width) * 0.5;
                        m.opening_clearances.insert(id, OpeningClearance::EQUAL);
                    } else {
                        let host = *m.walls.keys().next().unwrap();
                        let ids = m
                            .openings
                            .values()
                            .filter(|o| o.parameters.host == host)
                            .map(|o| o.id())
                            .collect::<std::collections::BTreeSet<_>>();
                        for id in &ids {
                            m.opening_clearances.remove(id);
                        }
                        let before = m.clone();
                        m.opening_clearances.extend(
                            before
                                .equal_gap_locks(&ids, os_model::GapExtent::WallEnds)
                                .unwrap(),
                        );
                        if operation == Fixed
                            && hinge == DoorHinge::Start
                            && swing == DoorSwing::Left
                            && paired_fraction.is_none()
                        {
                            // One opening on the opposite wall follows the last EQ member.
                            let source = m.walls[&host].parameters.clone();
                            let tangent = source.path.tangent(0.);
                            let other = m.walls.values_mut().find(|w| w.id() != host).unwrap();
                            // Keep both original storeys in typed cases. Legacy cases
                            // exercise these same projections within a single storey.
                            if !typed {
                                other.parameters.level = source.level;
                            }
                            other.parameters.path = source
                                .path
                                .translated(Point2::new(-8. * tangent.y, 8. * tangent.x));
                            let last = |on_source| {
                                m.openings
                                    .values()
                                    .filter(|o| (o.parameters.host == host) == on_source)
                                    .max_by(|a, b| {
                                        a.parameters.offset.total_cmp(&b.parameters.offset)
                                    })
                                    .unwrap()
                                    .id()
                            };
                            let (reference, follower) = (last(true), last(false));
                            m.opening_clearances
                                .insert(follower, OpeningClearance::aligned_to(reference));
                            let first = |on_source| {
                                m.openings
                                    .values()
                                    .filter(|o| (o.parameters.host == host) == on_source)
                                    .min_by(|a, b| {
                                        a.parameters.offset.total_cmp(&b.parameters.offset)
                                    })
                                    .unwrap()
                                    .id()
                            };
                            let (first_reference, first_follower) = (first(true), first(false));
                            let (target, reference) = if typed {
                                (Target::Opening(Anchor::Start), first_reference)
                            } else {
                                let p = &m.openings[&first_follower].parameters;
                                let wall = &m.walls[&p.host].parameters;
                                let (a, b) = (
                                    wall.path.offset_point(p.offset, -2.),
                                    wall.path.offset_point(p.offset, 2.),
                                );
                                let building = m.levels[&wall.level].parameters.building;
                                add_grid(&mut m, building, "Anchor A", [a.x, a.y], [b.x, b.y]);
                                (Target::Grid, *m.grids.keys().next().unwrap())
                            };
                            m.opening_clearances.insert(
                                first_follower,
                                OpeningAlignment {
                                    anchor: Anchor::Start,
                                    reference,
                                    target,
                                }
                                .clearance(),
                            );
                        } else if kind == OpeningKind::Door && paired_fraction.is_none() {
                            // Place the second wall across an extension of the first.
                            let source = m.walls[&host].parameters.clone();
                            let other = m.walls.values_mut().find(|w| w.id() != host).unwrap();
                            // Keep both original storeys in typed cases. Legacy cases
                            // exercise these same projections within a single storey.
                            if !typed {
                                other.parameters.level = source.level;
                            }
                            other.parameters.path = os_model::WallPath::Straight {
                                start: source.path.offset_point(-3., -1.25),
                                end: source.path.offset_point(-3., 3.75),
                            };
                            let follower = m
                                .openings
                                .values()
                                .find(|o| o.parameters.host != host && o.parameters.offset < 1.)
                                .unwrap()
                                .id();
                            let target = match (hinge, swing) {
                                (DoorHinge::Start, _) => Target::WallAxis,
                                (_, DoorSwing::Left) => Target::LeftFace,
                                _ => Target::RightFace,
                            };
                            m.opening_clearances.insert(
                                follower,
                                OpeningAlignment {
                                    anchor: Anchor::Center,
                                    reference: host,
                                    target,
                                }
                                .clearance(),
                            );
                        }
                        m.settle_opening_clearances(&before).unwrap();
                    }
                    let unplaced = if typed && reversed {
                        let original = m.opening_types.values().next().unwrap();
                        let mut ty =
                            OpeningType::new("core.opening_type", original.parameters.clone());
                        ty.parameters.name = "Unplaced choice 窓".into();
                        let ty_id = ty.id();
                        if let Some(bindings) =
                            m.opening_type_length_bindings.get(&original.id()).copied()
                        {
                            m.opening_type_length_bindings.insert(ty_id, bindings);
                        }
                        m.opening_types.insert(ty_id, ty);
                        ty_id.to_string()
                    } else {
                        String::new()
                    };
                    let path = dir.join(format!("{index}.ifc"));
                    if typed {
                        let host = *m.buildings.keys().next().unwrap();
                        add_grid(&mut m, host, "A 窓", [-4., 0.], [7., 0.]);
                        if !reversed {
                            add_grid(&mut m, host, "B", [7., 2.], [-4., 2.]);
                            add_grid(&mut m, host, "1", [2., -3.], [2., 6.]);
                        }
                    }
                    if reversed {
                        set_renovation_phases(&mut m);
                    }
                    if typed && reversed {
                        let levels = m.levels.keys().copied().collect::<Vec<_>>();
                        let material = m.opening_types[&m
                            .openings
                            .values()
                            .next()
                            .unwrap()
                            .parameters
                            .type_id()
                            .unwrap()]
                            .parameters
                            .family
                            .panel_material;
                        let floor = add_floor(&mut m, levels[0], true, material);
                        add_floor(&mut m, levels[1], false, None);
                        m.element_lifecycles.insert(
                            floor,
                            os_model::ElementLifecycle {
                                created_in: m.latest_phase().unwrap(),
                                demolished_in: None,
                            },
                        );
                        let column = add_column(&mut m, levels[0], true, material);
                        add_column(&mut m, levels[1], false, None);
                        m.element_lifecycles.insert(
                            column,
                            os_model::ElementLifecycle {
                                created_in: m.latest_phase().unwrap(),
                                demolished_in: None,
                            },
                        );
                        let lower = m
                            .levels
                            .values()
                            .min_by(|a, b| {
                                a.parameters.elevation.total_cmp(&b.parameters.elevation)
                            })
                            .unwrap()
                            .id();
                        let upper = m
                            .levels
                            .values()
                            .max_by(|a, b| {
                                a.parameters.elevation.total_cmp(&b.parameters.elevation)
                            })
                            .unwrap()
                            .id();
                        let stair = Stair::new(
                            "core.stair",
                            StairParams {
                                name: "Main stair 窓".into(),
                                lower_level: lower,
                                upper_level: upper,
                                start: Point2::new(4.5, 2.5),
                                end: Point2::new(1.1, -1.7),
                                width: 1.2,
                                riser_count: 21,
                                structural_thickness: 0.18,
                                material,
                            },
                        );
                        let ramp = Ramp::new(
                            "core.ramp",
                            RampParams {
                                name: "Entry ramp".into(),
                                lower_level: lower,
                                upper_level: upper,
                                start: Point2::new(-4., 2.),
                                end: Point2::new(8., -3.),
                                width: 1.45,
                                structural_thickness: 0.21,
                                material: None,
                            },
                        );
                        m.element_lifecycles.insert(
                            stair.id(),
                            os_model::ElementLifecycle {
                                created_in: m.latest_phase().unwrap(),
                                demolished_in: None,
                            },
                        );
                        let stair_id = stair.id();
                        m.stairs.insert(stair_id, stair);
                        m.ramps.insert(ramp.id(), ramp);
                        let ty = StairRailingType::new(
                            "core.railing_type",
                            StairRailingTypeParams {
                                name: "Stair guardrail".into(),
                                top_rail_height: 0.95,
                                top_rail_width: 0.06,
                                top_rail_depth: 0.05,
                                post_width: 0.08,
                                post_depth: 0.06,
                                max_post_spacing: 0.5,
                                material,
                            },
                        );
                        let railing_type = ty.id();
                        m.railing_types.insert(railing_type, ty);
                        for (name, side) in [
                            ("Left guardrail", StairRailingSide::Left),
                            ("Right guardrail", StairRailingSide::Right),
                        ] {
                            let rail = StairRailing::new(
                                "core.railing",
                                StairRailingParams {
                                    name: name.into(),
                                    stair: stair_id,
                                    railing_type,
                                    side,
                                },
                            );
                            if side == StairRailingSide::Left {
                                m.element_lifecycles
                                    .insert(rail.id(), m.element_lifecycles[&stair_id]);
                            }
                            m.railings.insert(rail.id(), rail);
                        }
                    }
                    std::fs::write(&path, WallIfc.export_report(&m).unwrap().value).unwrap();
                    // Independent expected source values; no Rust IFC parser is
                    // involved in the Python comparison or OCC boolean meshing.
                    let mut source = String::new();
                    for o in m.openings.values() {
                        let p = m.resolve_opening(&o.parameters).unwrap();
                        let wall = m.resolve_wall(p.host).unwrap();
                        let w = &wall.parameters;
                        let elevation = m.levels[&w.level].parameters.elevation;
                        let solids =
                            os_geometry::openings::component_solids(&p, w, elevation).unwrap();
                        let volume: f64 =
                            solids.iter().map(|solid| solid.signed_volume().abs()).sum();
                        let mut lower = [f64::INFINITY; 3];
                        let mut upper = [f64::NEG_INFINITY; 3];
                        for vertex in solids.iter().flat_map(|solid| &solid.vertices) {
                            for (axis, ordinate) in
                                [vertex.x, vertex.y, vertex.z].into_iter().enumerate()
                            {
                                lower[axis] = lower[axis].min(ordinate);
                                upper[axis] = upper[axis].max(ordinate);
                            }
                        }
                        let (operation_name, casement_fraction, mullion) = match operation {
                            Fixed => ("Fixed", String::new(), String::new()),
                            Casement => ("Casement", String::new(), String::new()),
                            Sliding => ("Sliding", String::new(), String::new()),
                            PairedCasement {
                                start_fraction,
                                mullion_width,
                            } => (
                                "PairedCasement",
                                start_fraction.to_string(),
                                mullion_width.to_string(),
                            ),
                        };
                        let material_color = |material: Option<Id>| {
                            material.map_or_else(
                                || "-".to_owned(),
                                |id| {
                                    let [r, g, b] = m.materials[&id].parameters.color;
                                    format!("{r:02X}{g:02X}{b:02X}")
                                },
                            )
                        };
                        let colors = solids
                            .iter()
                            .map(|solid| {
                                material_color(
                                    solid.surfaces.first().and_then(|surface| surface.material),
                                )
                            })
                            .collect::<Vec<_>>()
                            .join(",");
                        source.push_str(&format!("{}\t{}\t{}\t{:?}\t{}\t{}\t{}\t{}\t{:?}\t{:?}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                            o.id(), p.name, p.host, p.kind, p.offset, p.sill, p.width, p.height, p.hinge, p.swing,
                            p.type_id.map(|id| id.to_string()).unwrap_or_default(), p.type_name.unwrap_or_default(),
                            w.start().x, w.start().y, w.end().x, w.end().y, elevation,
                            m.opening_mark(o.id()).unwrap_or_default(), operation_name,
                            paired_fraction.map(|fraction| fraction.to_string()).unwrap_or_default(), casement_fraction, mullion,
                            solids.len(), volume, lower[0], lower[1], lower[2], upper[0], upper[1], upper[2],
                            if o.id() == posed_id { pose_text } else { "" },
                            colors, material_color(p.family.panel_material), material_color(p.family.frame_material),
                            material_color(w.material), w.material.map(|id| id.to_string()).unwrap_or_default()));
                        let (wall_type, flipped, layers) = if let Some(assignment) =
                            m.wall_type_assignments.get(&p.host)
                        {
                            let layers = m.wall_types[&assignment.type_id]
                                .parameters
                                .layers
                                .iter()
                                .map(|layer| {
                                    format!(
                                        "{},{},{},{:?},{}",
                                        layer.id,
                                        layer.name,
                                        layer.thickness,
                                        layer.function,
                                        layer.material.map(|id| id.to_string()).unwrap_or_default()
                                    )
                                })
                                .collect::<Vec<_>>()
                                .join("|");
                            (assignment.type_id.to_string(), assignment.flipped, layers)
                        } else {
                            (String::new(), false, String::new())
                        };
                        let cut = if p.family.host_cut == OpeningHostCut::Profile {
                            p.family
                                .cut_profile
                                .iter()
                                .map(|point| format!("{},{}", point.x, point.y))
                                .collect::<Vec<_>>()
                                .join("|")
                        } else {
                            String::new()
                        };
                        let construction = p
                            .type_id
                            .map(|id| {
                                let ty = &m.opening_types[&id].parameters;
                                format!(
                                    "{:?},{:?},{:?},{:?}",
                                    ty.family.depth,
                                    ty.family.frame_width,
                                    ty.family.frame_depth,
                                    ty.pane_position
                                )
                            })
                            .unwrap_or_default();
                        let pinned_pane = o
                            .parameters
                            .pane_position_override
                            .map(|position| format!("{position:?}"))
                            .unwrap_or_default();
                        let vec = (w.end().x - w.start().x, w.end().y - w.start().y);
                        let length = vec.0.hypot(vec.1);
                        let (nx, ny) = (-vec.1 / length, vec.0 / length);
                        let transverse = solids
                            .iter()
                            .map(|solid| {
                                let (min, max) = solid.vertices.iter().fold(
                                    (f64::INFINITY, f64::NEG_INFINITY),
                                    |(min, max), vertex| {
                                        let y = (vertex.x - w.start().x) * nx
                                            + (vertex.y - w.start().y) * ny;
                                        (min.min(y), max.max(y))
                                    },
                                );
                                format!("{min},{max}")
                            })
                            .collect::<Vec<_>>()
                            .join("|");
                        let lite_pin = o
                            .parameters
                            .lite_side_override
                            .map(|side| format!("{side:?}"))
                            .unwrap_or_default();
                        let lite_color = material_color(
                            p.family.side_lite.as_ref().and_then(|lite| lite.material),
                        );
                        let accessories = p
                            .family
                            .extrusions
                            .iter()
                            .map(|part| {
                                format!(
                                    "{},{:?},{}",
                                    part.id,
                                    part.attachment,
                                    material_color(part.material)
                                )
                            })
                            .collect::<Vec<_>>()
                            .join("|");
                        let evaluated =
                            os_model::evaluate_parameters(&m.length_parameters).unwrap();
                        let length_properties = m
                            .length_parameters
                            .values()
                            .map(|parameter| {
                                let v = &parameter.parameters;
                                format!(
                                    "{},{},{:?},{:?},{:?},{}",
                                    parameter.id(),
                                    v.name,
                                    v.unit,
                                    evaluated[&parameter.id()].value,
                                    v.value,
                                    v.formula.as_deref().unwrap_or_default()
                                )
                            })
                            .collect::<Vec<_>>()
                            .join("|");
                        let clearance = m
                            .opening_clearances
                            .get(&o.id())
                            .map(|lock| match lock.end {
                                ClearanceEnd::AlignedTo(id) => format!("Align:{id}"),
                                ClearanceEnd::Align(rule) => {
                                    let target = match rule.target {
                                        Target::Opening(Anchor::Start) => "Start",
                                        Target::Grid => "Grid",
                                        Target::WallAxis => "Axis",
                                        Target::LeftFace => "Left",
                                        Target::RightFace => "Right",
                                        _ => panic!("unexpected independent alignment fixture"),
                                    };
                                    format!("Anchor:{:?}:{target}:{}", rule.anchor, rule.reference)
                                }
                                ClearanceEnd::EqualGaps(member) => {
                                    format!("Gaps:{}:{}", member.index, member.count)
                                }
                                _ => format!("{:?}:{:?}", lock.end, lock.distance),
                            })
                            .unwrap_or_default();
                        let grids = m
                            .grids
                            .values()
                            .map(|grid| {
                                let p = &grid.parameters;
                                format!(
                                    "{},{},{},{},{},{},{}",
                                    grid.id(),
                                    p.name,
                                    p.building,
                                    p.start.x,
                                    p.start.y,
                                    p.end.x,
                                    p.end.y
                                )
                            })
                            .collect::<Vec<_>>()
                            .join("|");
                        let phases = m
                            .ordered_phases()
                            .into_iter()
                            .map(|phase| {
                                format!(
                                    "{},{},{}",
                                    phase.id(),
                                    phase.parameters.name,
                                    phase.parameters.order
                                )
                            })
                            .collect::<Vec<_>>()
                            .join("|");
                        let lifecycle = |id| {
                            m.element_lifecycles
                                .get(&id)
                                .map(|state| {
                                    format!(
                                        "{},{}",
                                        state.created_in,
                                        state
                                            .demolished_in
                                            .map(|id| id.to_string())
                                            .unwrap_or_default()
                                    )
                                })
                                .unwrap_or_default()
                        };
                        let wall_lifecycle = lifecycle(p.host);
                        let opening_lifecycle = lifecycle(o.id());
                        let floors = m
                            .floors
                            .values()
                            .map(|floor| {
                                let p = &floor.parameters;
                                let rings = std::iter::once(&p.boundary)
                                    .chain(&p.holes)
                                    .map(|ring| {
                                        ring.iter()
                                            .map(|point| format!("{},{}", point.x, point.y))
                                            .collect::<Vec<_>>()
                                            .join("/")
                                    })
                                    .collect::<Vec<_>>()
                                    .join("#");
                                format!(
                                    "{};{};{};{};{};{};{};{};{};{};{rings}",
                                    floor.id(),
                                    p.name,
                                    p.level,
                                    m.levels[&p.level].parameters.elevation,
                                    p.top_offset,
                                    p.thickness,
                                    p.area(),
                                    material_color(p.material),
                                    p.material.map(|id| id.to_string()).unwrap_or_default(),
                                    lifecycle(floor.id())
                                )
                            })
                            .collect::<Vec<_>>()
                            .join("|");
                        let columns = m
                            .columns
                            .values()
                            .map(|column| {
                                let p = &column.parameters;
                                format!(
                                    "{};{};{};{};{};{};{};{};{};{};{};{};{}",
                                    column.id(),
                                    p.name,
                                    p.level,
                                    m.levels[&p.level].parameters.elevation,
                                    p.center.x,
                                    p.center.y,
                                    p.width,
                                    p.depth,
                                    p.height,
                                    p.base_offset,
                                    material_color(p.material),
                                    p.material.map(|id| id.to_string()).unwrap_or_default(),
                                    lifecycle(column.id())
                                )
                            })
                            .collect::<Vec<_>>()
                            .join("|");
                        let flights = m.stairs.values().map(|stair| {
                            let p = &stair.parameters;
                            (stair.id(), "IfcStairFlight", &p.name, p.lower_level, p.upper_level,
                                p.start, p.end, p.width, p.structural_thickness, p.riser_count, p.material)
                        }).chain(m.ramps.values().map(|ramp| {
                            let p = &ramp.parameters;
                            (ramp.id(), "IfcRampFlight", &p.name, p.lower_level, p.upper_level,
                                p.start, p.end, p.width, p.structural_thickness, 0, p.material)
                        })).map(|(id, kind, name, lower, upper, start, end, width, depth, risers, material)| {
                            format!("{id};{kind};{name};{lower};{upper};{};{};{};{};{};{};{width};{depth};{risers};{};{};{}",
                                m.levels[&lower].parameters.elevation, m.levels[&upper].parameters.elevation,
                                start.x, start.y, end.x, end.y, material_color(material),
                                material.map(|id| id.to_string()).unwrap_or_default(), lifecycle(id))
                        }).collect::<Vec<_>>().join("|");
                        let railings = m
                            .railings
                            .values()
                            .map(|rail| {
                                let p = &rail.parameters;
                                let meshes = os_geometry::railings::railing_geometry(p, &m)
                                    .unwrap()
                                    .members;
                                let mut min = [f64::INFINITY; 3];
                                let mut max = [f64::NEG_INFINITY; 3];
                                for vertex in meshes.iter().flat_map(|mesh| &mesh.vertices) {
                                    for (axis, value) in
                                        [vertex.x, vertex.y, vertex.z].into_iter().enumerate()
                                    {
                                        min[axis] = min[axis].min(value);
                                        max[axis] = max[axis].max(value);
                                    }
                                }
                                format!(
                                    "{};{};{};{};{:?};{};{};{};{};{};{};{};{};{};{}",
                                    rail.id(),
                                    p.name,
                                    p.stair,
                                    p.railing_type,
                                    p.side,
                                    m.stairs[&p.stair].parameters.lower_level,
                                    meshes.len(),
                                    material_color(
                                        m.railing_types[&p.railing_type].parameters.material
                                    ),
                                    min[0],
                                    min[1],
                                    min[2],
                                    max[0],
                                    max[1],
                                    max[2],
                                    lifecycle(rail.id())
                                )
                            })
                            .collect::<Vec<_>>()
                            .join("|");
                        let railing_types = m
                            .railing_types
                            .values()
                            .map(|ty| {
                                let p = &ty.parameters;
                                format!(
                                    "{};{};{},{},{},{},{},{};{}",
                                    ty.id(),
                                    p.name,
                                    p.top_rail_height,
                                    p.top_rail_width,
                                    p.top_rail_depth,
                                    p.post_width,
                                    p.post_depth,
                                    p.max_post_spacing,
                                    p.material.map(|id| id.to_string()).unwrap_or_default()
                                )
                            })
                            .collect::<Vec<_>>()
                            .join("|");
                        source.push_str(&format!(
                            "\t{}\t{wall_type}\t{flipped}\t{layers}\t{cut}\t{construction}\t{pinned_pane}\t{transverse}\t{with_sidelight}\t{lite_pin}\t{lite_color}\t{accessories}\t{length_properties}\t{clearance}\t{unplaced}\t{grids}\t{phases}\t{wall_lifecycle}\t{opening_lifecycle}\t{floors}\t{columns}\t{flights}\t{railings}\t{railing_types}\n",
                            w.thickness
                        ));
                    }
                    std::fs::write(path.with_extension("tsv"), source).unwrap();
                    command.arg(path);
                    index += 1;
                }
            }
        }
    }
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "fixtures retained at {}\n{}\n{}",
        dir.display(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    println!(
        "{}\nFixtures: {}",
        String::from_utf8_lossy(&output.stdout),
        dir.display()
    );
}
