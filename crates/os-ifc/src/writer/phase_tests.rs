use super::*;
use crate::{WallIfc, step};
use os_core::Point2;
use os_model::{
    ElementLifecycle, Material, MaterialParams, Opening, OpeningDefinition, OpeningParams,
    OpeningType, OpeningTypeParams, Wall, WallParams,
};

fn fixture() -> (Model, [Id; 3], Id, Id, [Id; 2], [Id; 2]) {
    let mut model = Model::new("Renovation export");
    let phases = [
        model.existing_phase().unwrap(),
        model.latest_phase().unwrap(),
        {
            let phase = os_model::new_phase("After renovation", 2);
            let id = phase.id();
            model.phases.insert(id, phase);
            id
        },
    ];
    let level = *model.levels.keys().next().unwrap();
    let materials = ["Shared", "Historical wall only"].map(|name| {
        let material = Material::new(
            "core.material",
            MaterialParams {
                name: name.into(),
                density_kg_m3: 800.,
                color: [120, 130, 140],
                cut_pattern: None,
            },
        );
        let id = material.id();
        model.materials.insert(id, material);
        id
    });
    let walls = [0., 20.]
        .into_iter()
        .enumerate()
        .map(|(i, start)| {
            let wall = Wall::new(
                os_walls::WALL_TYPE,
                WallParams {
                    name: format!("Wall {i}"),
                    level,
                    material: Some(materials[i]),
                    height: 3.,
                    thickness: 0.2,
                    path: os_model::WallPath::Straight {
                        start: Point2::new(start, 0.),
                        end: Point2::new(start + 7., 0.),
                    },
                },
            );
            let id = wall.id();
            model.walls.insert(id, wall);
            id
        })
        .collect::<Vec<_>>();
    let (host, historical_wall) = (walls[0], walls[1]);
    model.element_lifecycles.insert(
        historical_wall,
        ElementLifecycle {
            created_in: phases[0],
            demolished_in: Some(phases[1]),
        },
    );
    let openings = [
        (OpeningKind::Door, 0.9, 2.1, 0., 1.),
        (OpeningKind::Window, 1.4, 1.1, 0.9, 3.5),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (kind, width, height, sill, offset))| {
        let family = OpeningFamily {
            panel_material: Some(materials[0]),
            ..Default::default()
        };
        let ty = OpeningType::new(
            "core.opening_type",
            OpeningTypeParams {
                name: format!("Type {i}"),
                kind,
                width,
                height,
                sill,
                family,
                pane_position: Default::default(),
                window_operation: Default::default(),
            },
        );
        let type_id = ty.id();
        model.opening_types.insert(type_id, ty);
        let opening = Opening::new(
            "core.opening",
            OpeningParams {
                name: format!("Filling {i}"),
                host,
                offset,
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
        model.openings.insert(id, opening);
        model.element_lifecycles.insert(
            id,
            if i == 0 {
                ElementLifecycle {
                    created_in: phases[0],
                    demolished_in: Some(phases[1]),
                }
            } else {
                ElementLifecycle {
                    created_in: phases[1],
                    demolished_in: None,
                }
            },
        );
        id
    })
    .collect::<Vec<_>>();
    model.validate().unwrap();
    (
        model,
        phases,
        host,
        historical_wall,
        [openings[0], openings[1]],
        materials,
    )
}

fn assert_roundtrip_scope(
    model: &Model,
    phase: Id,
    host: Id,
    walls: &[Id],
    filling: Id,
    area: f64,
) {
    let report = WallIfc.export_report_at_phase(model, phase).unwrap();
    let warning = report
        .warnings
        .iter()
        .find(|w| w.starts_with("Physical phase snapshot:"))
        .unwrap();
    assert!(warning.contains(&model.phases[&phase].parameters.name));
    assert!(warning.contains(&phase.to_string()));
    let rows = step::parse(&report.value).unwrap();
    let count = |kind: &str| rows.values().filter(|row| row.kind == kind).count();
    assert_eq!(count("IFCWALL"), walls.len());
    assert_eq!(count("IFCDOOR") + count("IFCWINDOW"), 1);
    assert_eq!(count("IFCOPENINGELEMENT"), 1);
    assert_eq!(count("IFCRELVOIDSELEMENT"), 1);
    assert_eq!(count("IFCRELFILLSELEMENT"), 1);
    assert_eq!(count("IFCDOORTYPE"), 1);
    assert_eq!(count("IFCWINDOWTYPE"), 1);
    let void_rel = rows
        .values()
        .find(|r| r.kind == "IFCRELVOIDSELEMENT")
        .unwrap();
    let fill_rel = rows
        .values()
        .find(|r| r.kind == "IFCRELFILLSELEMENT")
        .unwrap();
    assert_eq!(
        rows[&void_rel.at(4).unwrap().reference().unwrap()]
            .at(0)
            .unwrap()
            .text()
            .unwrap(),
        guid(host)
    );
    assert_eq!(
        void_rel.at(5).unwrap().reference().unwrap(),
        fill_rel.at(4).unwrap().reference().unwrap()
    );
    assert_eq!(
        rows[&fill_rel.at(5).unwrap().reference().unwrap()]
            .at(0)
            .unwrap()
            .text()
            .unwrap(),
        guid(filling)
    );
    let phase_set = rows
        .values()
        .find(|r| {
            r.kind == "IFCPROPERTYSET" && r.at(2).unwrap().text().unwrap() == crate::PHASE_SET_NAME
        })
        .unwrap();
    assert_eq!(
        phase_set.at(4).unwrap().list().unwrap().len(),
        model.phases.len()
    );
    let containment = rows
        .values()
        .filter(|r| r.kind == "IFCRELCONTAINEDINSPATIALSTRUCTURE")
        .flat_map(|r| r.at(4).unwrap().list().unwrap())
        .map(|r| r.reference().unwrap())
        .collect::<BTreeSet<_>>();
    assert_eq!(containment.len(), walls.len() + 1);
    let imported = WallIfc.import_report(&report.value).unwrap().value;
    assert_eq!(
        imported.walls.keys().copied().collect::<BTreeSet<_>>(),
        walls.iter().copied().collect()
    );
    assert_eq!(
        imported.openings.keys().copied().collect::<Vec<_>>(),
        vec![filling]
    );
    assert_eq!(imported.openings[&filling], model.openings[&filling]);
    assert_eq!(imported.opening_types, model.opening_types);
    assert_eq!(imported.phases, model.phases);
    assert_eq!(
        imported.element_lifecycles,
        model
            .element_lifecycles
            .iter()
            .filter(|(id, _)| **id == filling || walls.contains(id))
            .map(|(id, lifecycle)| (*id, *lifecycle))
            .collect()
    );
    assert!(
        !imported.element_lifecycles.contains_key(&host),
        "implicit earliest must remain implicit"
    );
    let wall = os_geometry::walls::NativeWall::from_model(&imported, host).unwrap();
    assert!((wall.net_volume().unwrap() - (4.2 - area * 0.2)).abs() < 1e-8);
    assert!((wall.mesh().unwrap().signed_volume() - wall.net_volume().unwrap()).abs() < 1e-8);
}

#[test]
fn overlapping_historical_replacements_roundtrip_at_each_phase() {
    let (mut model, phases, host, old_wall, openings, _) = fixture();
    let offset = model.openings[&openings[0]].parameters.offset;
    model
        .openings
        .get_mut(&openings[1])
        .unwrap()
        .parameters
        .offset = offset;
    model.validate().unwrap();
    assert!(
        WallIfc
            .export_report(&model)
            .unwrap_err()
            .to_string()
            .contains("export a physical phase")
    );
    assert_roundtrip_scope(
        &model,
        phases[0],
        host,
        &[host, old_wall],
        openings[0],
        0.9 * 2.1,
    );
    assert_roundtrip_scope(&model, phases[1], host, &[host], openings[1], 1.4 * 1.1);
}

#[test]
fn phase_export_roundtrips_unequal_voids_fillings_catalog_and_material_dependencies() {
    let (model, phases, host, old_wall, openings, materials) = fixture();
    let source = model.clone();
    let all_before = WallIfc.export_report(&model).unwrap();
    assert_roundtrip_scope(
        &model,
        phases[0],
        host,
        &[host, old_wall],
        openings[0],
        0.9 * 2.1,
    );
    assert_roundtrip_scope(&model, phases[1], host, &[host], openings[1], 1.4 * 1.1);
    let scoped = WallIfc
        .import_report(
            &WallIfc
                .export_report_at_phase(&model, phases[1])
                .unwrap()
                .value,
        )
        .unwrap()
        .value;
    assert!(scoped.materials.contains_key(&materials[0]));
    assert!(!scoped.materials.contains_key(&materials[1]));
    let all_after = WallIfc.export_report(&model).unwrap();
    assert_eq!(all_before.warnings, all_after.warnings);
    let before = WallIfc.import_report(&all_before.value).unwrap().value;
    let after = WallIfc.import_report(&all_after.value).unwrap().value;
    assert_eq!(before.walls, after.walls);
    assert_eq!(before.openings, after.openings);
    assert_eq!(before.opening_types, after.opening_types);
    assert_eq!(before.materials, after.materials);
    assert_eq!(before.phases, after.phases);
    assert_eq!(before.element_lifecycles, after.element_lifecycles);
    assert_eq!(before.walls.len(), 2);
    assert_eq!(before.openings.len(), 2);
    assert!(
        !all_after
            .warnings
            .iter()
            .any(|w| w.starts_with("Physical phase snapshot:"))
    );
    assert!(
        WallIfc
            .export_report_at_phase(&model, Id::new())
            .unwrap_err()
            .to_string()
            .contains("target phase is missing")
    );
    assert_eq!(model, source);
}

#[test]
fn scoped_hand_selection_and_auxiliary_warning_leave_all_conflicts_unchanged() {
    let (mut model, phases, _, _, openings, _) = fixture();
    let old_definition = model.openings[&openings[0]].parameters.definition.clone();
    let new = &mut model.openings.get_mut(&openings[1]).unwrap().parameters;
    new.definition = old_definition;
    new.width_override = Some(1.4);
    new.height_override = Some(1.1);
    new.hinge = DoorHinge::End;
    model.validate().unwrap();
    let source = model.clone();
    assert!(
        WallIfc
            .export_report(&model)
            .unwrap_err()
            .to_string()
            .contains("conflicting IFC hands")
    );
    let plain = WallIfc.export_report_at_phase(&model, phases[1]).unwrap();
    let report = WallIfc
        .export_report_with_files_at_phase(&model, phases[1], ["folder/", "memo.txt"])
        .unwrap();
    assert_eq!(report.warnings[..plain.warnings.len()], plain.warnings);
    assert!(
        report
            .warnings
            .last()
            .unwrap()
            .starts_with("1 native auxiliary file(s)")
    );
    let imported = WallIfc.import_report(&report.value).unwrap().value;
    assert_eq!(imported.openings.len(), 1);
    assert_eq!(
        imported.openings[&openings[1]],
        model.openings[&openings[1]]
    );
    assert_eq!(model, source);
}

#[test]
fn absent_host_excludes_implicit_filling_and_temporary_is_physical_only_at_its_phase() {
    let (mut model, phases, host, _, openings, _) = fixture();
    model.element_lifecycles.insert(
        openings[0],
        ElementLifecycle {
            created_in: phases[1],
            demolished_in: Some(phases[1]),
        },
    );
    let report = WallIfc.export_report_at_phase(&model, phases[1]).unwrap();
    assert_eq!(
        WallIfc
            .import_report(&report.value)
            .unwrap()
            .value
            .openings
            .len(),
        2
    );
    let report = WallIfc.export_report_at_phase(&model, phases[2]).unwrap();
    assert_eq!(
        WallIfc
            .import_report(&report.value)
            .unwrap()
            .value
            .openings
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        vec![openings[1]]
    );
    model.element_lifecycles.remove(&openings[0]);
    model.element_lifecycles.remove(&openings[1]);
    model.element_lifecycles.insert(
        host,
        ElementLifecycle {
            created_in: phases[0],
            demolished_in: Some(phases[1]),
        },
    );
    model.validate().unwrap();
    let report = WallIfc.export_report_at_phase(&model, phases[1]).unwrap();
    let imported = WallIfc.import_report(&report.value).unwrap().value;
    assert!(imported.walls.is_empty());
    assert!(imported.openings.is_empty());
    assert_eq!(imported.phases, model.phases);
}
