use os_document::{Command, Document};
use os_model::{ClearanceEnd, Model, OpeningClearance};
use os_storage::{StorageBackend, ZipJsonStorage, migrate};
mod common;

fn old_model() -> serde_json::Value {
    let mut value: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/schema-53-straight-walls.json")).unwrap();
    migrate(&mut value, 53).unwrap();
    common::remove_door_leaves(&mut value);
    value.as_object_mut().unwrap().remove("sheet_sets");
    value.as_object_mut().unwrap().remove("drawing_issues");
    value.as_object_mut().unwrap().remove("plan_callouts");
    value.as_object_mut().unwrap().remove("section_callouts");
    value.as_object_mut().unwrap().remove("text_notes");
    value
        .as_object_mut()
        .unwrap()
        .remove("plan_hidden_openings");
    value.as_object_mut().unwrap().remove("group_definitions");
    value.as_object_mut().unwrap().remove("group_instances");
    for opening in value["openings"].as_object_mut().unwrap().values_mut() {
        opening["parameters"]
            .as_object_mut()
            .unwrap()
            .remove("open_state");
    }
    value.as_object_mut().unwrap().remove("opening_clearances");
    value.as_object_mut().unwrap().remove("length_parameters");
    value
        .as_object_mut()
        .unwrap()
        .remove("opening_type_length_bindings");
    set_schema(&mut value, 54);
    value
}

fn set_schema(value: &mut serde_json::Value, version: u32) {
    value["schema_version"] = version.into();
    for (name, data) in value.as_object_mut().unwrap() {
        if name == "project" {
            data["header"]["schema_version"] = version.into();
        } else if name != "extensions"
            && let Some(map) = data.as_object_mut()
        {
            for entity in map.values_mut().filter(|e| e.get("header").is_some()) {
                entity["header"]["schema_version"] = version.into();
            }
        }
    }
}

#[test]
fn opening_alignment_curved_face_reopens_and_responds_to_a_radius_edit() {
    use os_model::{AlignmentTarget, OpeningAlignment, OpeningAnchor, Wall, WallPath};
    let mut value = old_model();
    migrate(&mut value, 54).unwrap();
    let mut model: Model = serde_json::from_value(value).unwrap();
    let id = model
        .openings
        .values()
        .find(|o| o.parameters.name == "Removed door")
        .unwrap()
        .id();
    let p = model
        .resolve_opening(&model.openings[&id].parameters)
        .unwrap();
    let mut params = model.walls[&p.host].parameters.clone();
    let u = params.path.tangent(0.);
    let center = params.path.point(p.offset + p.width - 2.);
    params.name = "Arc reference".into();
    params.thickness = 0.2;
    params.path = WallPath::CircularArc {
        center,
        radius: 2.1,
        start_angle_rad: u.y.atan2(u.x) + 0.4,
        signed_sweep_rad: -0.8,
    };
    let arc = Wall::new("org.openstructure.walls.wall", params);
    let reference = arc.id();
    model.walls.insert(reference, arc);
    let rule = OpeningAlignment {
        anchor: OpeningAnchor::End,
        target: AlignmentTarget::RightFace,
        reference,
    };
    model.opening_clearances.insert(id, rule.clearance());
    let doc = Document::from_model(model).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("curved-face.osb");
    ZipJsonStorage.save(&doc, &path).unwrap();
    let mut opened = ZipJsonStorage.open(&path).unwrap();
    assert_eq!(opened.model(), doc.model());
    let mut parameters = opened.model().walls[&reference].parameters.clone();
    let WallPath::CircularArc { radius, .. } = &mut parameters.path else {
        panic!("lost reference sweep")
    };
    *radius += 0.1;
    opened
        .execute(
            "Edit radius",
            vec![Command::UpdateWall {
                id: reference,
                parameters,
            }],
        )
        .unwrap();
    assert!((opened.model().openings[&id].parameters.offset - p.offset - 0.1).abs() < 1e-8);
    assert_eq!(
        opened.model().opening_clearances[&id].alignment_rule(),
        Some(rule)
    );
    let mut stale = opened.model().clone();
    stale.openings.get_mut(&id).unwrap().parameters.offset = p.offset;
    assert!(Document::from_model(stale).is_err());
    assert!(opened.undo());
    assert_eq!(opened.model(), doc.model());
}

#[test]
fn opening_alignment_grid_reopens_responds_and_rejects_disguised_schema_117() {
    use os_model::{AlignmentTarget, Grid, GridParams, OpeningAlignment, OpeningAnchor};
    let mut value = old_model();
    migrate(&mut value, 54).unwrap();
    set_schema(&mut value, 117);
    migrate(&mut value, 117).unwrap();
    let mut model: Model = serde_json::from_value(value).unwrap();
    let id = model
        .openings
        .values()
        .find(|o| o.parameters.name == "Removed door")
        .unwrap()
        .id();
    let p = model
        .resolve_opening(&model.openings[&id].parameters)
        .unwrap();
    let wall = &model.walls[&p.host].parameters;
    let end = p.offset + p.width;
    let grid = Grid::new(
        "core.grid",
        GridParams {
            name: "A".into(),
            building: model.levels[&wall.level].parameters.building,
            start: wall.path.offset_point(end, -3.),
            end: wall.path.offset_point(end, 3.),
        },
    );
    let translation = wall.path.tangent(end);
    let reference = grid.id();
    model.grids.insert(reference, grid);
    let rule = OpeningAlignment {
        anchor: OpeningAnchor::End,
        target: AlignmentTarget::Grid,
        reference,
    };
    model.opening_clearances.insert(id, rule.clearance());
    let doc = Document::from_model(model).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("grid-locked.osb");
    ZipJsonStorage.save(&doc, &path).unwrap();
    let mut opened = ZipJsonStorage.open(&path).unwrap();
    assert_eq!(opened.model(), doc.model());
    let mut parameters = opened.model().grids[&reference].parameters.clone();
    for point in [&mut parameters.start, &mut parameters.end] {
        point.x += 0.1 * translation.x;
        point.y += 0.1 * translation.y;
    }
    opened
        .execute(
            "Move grid",
            vec![Command::UpdateGrid {
                id: reference,
                parameters,
            }],
        )
        .unwrap();
    assert!((opened.model().openings[&id].parameters.offset - p.offset - 0.1).abs() < 1e-8);
    let mut legacy = serde_json::to_value(doc.model()).unwrap();
    set_schema(&mut legacy, 117);
    let original = legacy.clone();
    assert!(
        migrate(&mut legacy, 117)
            .unwrap_err()
            .to_string()
            .contains("schema 118")
    );
    assert_eq!(legacy, original);
}

#[test]
fn opening_alignment_between_storeys_reopens_and_follows_the_reference_wall() {
    use os_core::Point2;
    use os_model::{AlignmentTarget, Level, OpeningAlignment, OpeningAnchor, Wall, WallPath};
    let mut value = old_model();
    migrate(&mut value, 54).unwrap();
    let mut model: Model = serde_json::from_value(value).unwrap();
    let (&id, opening) = model.openings.iter().next().unwrap();
    let mut wall = model.walls[&opening.parameters.host].parameters.clone();
    let mut level = model.levels[&wall.level].parameters.clone();
    level.name = "Upper".into();
    level.elevation += 4.;
    let level = Level::new("core.level", level);
    wall.level = level.id();
    model.levels.insert(level.id(), level);
    let p = wall.path.point(opening.parameters.offset);
    let t = wall.path.tangent(0.);
    let n = Point2::new(-t.y, t.x);
    wall.path = WallPath::Straight {
        start: Point2::new(p.x - n.x, p.y - n.y),
        end: Point2::new(p.x + n.x, p.y + n.y),
    };
    let wall = Wall::new("org.openstructure.walls.wall", wall);
    let reference = wall.id();
    model.walls.insert(reference, wall);
    model.opening_clearances.insert(
        id,
        OpeningAlignment {
            anchor: OpeningAnchor::Start,
            reference,
            target: AlignmentTarget::WallAxis,
        }
        .clearance(),
    );
    let doc = Document::from_model(model).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("storeys.osb");
    ZipJsonStorage.save(&doc, &path).unwrap();
    let mut opened = ZipJsonStorage.open(&path).unwrap();
    assert_eq!(doc.model(), opened.model());
    let mut parameters = opened.model().walls[&reference].parameters.clone();
    parameters.path = parameters
        .path
        .translated(Point2::new(0.01 * t.x, 0.01 * t.y));
    opened
        .execute(
            "Move upper datum",
            vec![Command::UpdateWall {
                id: reference,
                parameters,
            }],
        )
        .unwrap();
    let shift = opened.model().openings[&id].parameters.offset
        - doc.model().openings[&id].parameters.offset;
    assert!((shift - 0.01).abs() < 1e-8);
    assert!(opened.undo());
    assert_eq!(doc.model(), opened.model());
}

#[test]
fn aligned_opening_round_trip_and_schema_116_boundary() {
    let mut value = old_model();
    migrate(&mut value, 54).unwrap();
    set_schema(&mut value, 116);
    migrate(&mut value, 116).unwrap();
    let mut model: Model = serde_json::from_value(value).unwrap();
    assert!(model.opening_clearances.is_empty());
    let (&reference, source) = model.openings.iter().next().unwrap();
    let mut opening = source.parameters.clone();
    let mut wall = model.walls[&opening.host].parameters.clone();
    wall.path = wall.path.translated(os_core::Point2::new(0., 8.));
    let wall = os_model::Wall::new("org.openstructure.walls.wall", wall);
    opening.host = wall.id();
    let opening = os_model::Opening::new("core.opening", opening);
    let id = opening.id();
    model.walls.insert(wall.id(), wall);
    model.openings.insert(id, opening);
    model
        .opening_clearances
        .insert(id, OpeningClearance::aligned_to(reference));
    let doc = Document::from_model(model).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("aligned.osb");
    ZipJsonStorage.save(&doc, &path).unwrap();
    let opened = ZipJsonStorage.open(&path).unwrap();
    assert_eq!(doc.model(), opened.model());
    let mut legacy = serde_json::to_value(doc.model()).unwrap();
    set_schema(&mut legacy, 116);
    let before = legacy.clone();
    assert!(
        migrate(&mut legacy, 116)
            .unwrap_err()
            .to_string()
            .contains("schema 117")
    );
    assert_eq!(legacy, before);
}

#[test]
fn equal_gaps_reopen_and_reject_legacy_or_incomplete_records() {
    let mut value = old_model();
    migrate(&mut value, 54).unwrap();
    set_schema(&mut value, 115);
    migrate(&mut value, 115).unwrap();
    let model: Model = serde_json::from_value(value).unwrap();
    let ids = model
        .openings
        .values()
        .filter(|o| o.parameters.name.starts_with("Legacy"))
        .map(|o| o.id())
        .collect();
    let locks = model
        .equal_gap_locks(&ids, os_model::GapExtent::WallEnds)
        .unwrap();
    let mut doc = Document::from_model(model).unwrap();
    doc.execute(
        "Link gaps",
        locks
            .into_iter()
            .map(|(id, c)| Command::SetOpeningClearance {
                id,
                clearance: Some(c),
            })
            .collect(),
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("equal-gaps.osb");
    ZipJsonStorage.save(&doc, &path).unwrap();
    let opened = ZipJsonStorage.open(&path).unwrap();
    assert_eq!(doc.model(), opened.model());
    let mut legacy = serde_json::to_value(doc.model()).unwrap();
    set_schema(&mut legacy, 115);
    let before = legacy.clone();
    assert!(
        migrate(&mut legacy, 115)
            .unwrap_err()
            .to_string()
            .contains("schema 116")
    );
    assert_eq!(legacy, before);
    let mut partial = serde_json::to_value(doc.model()).unwrap();
    partial["opening_clearances"]
        .as_object_mut()
        .unwrap()
        .remove(&ids.first().unwrap().to_string());
    assert!(migrate(&mut partial, os_model::SCHEMA_VERSION).is_err());
}

#[test]
fn equal_clearance_round_trip_and_schema_114_boundary() {
    let mut value = old_model();
    migrate(&mut value, 54).unwrap();
    set_schema(&mut value, 114);
    let previous = value.clone();
    migrate(&mut value, 114).unwrap();
    let model: Model = serde_json::from_value(value).unwrap();
    assert!(model.opening_clearances.is_empty());
    let id = model
        .openings
        .values()
        .find(|o| o.parameters.name == "Removed door")
        .unwrap()
        .id();
    let mut doc = Document::from_model(model).unwrap();
    doc.execute(
        "Keep centered",
        vec![Command::SetOpeningClearance {
            id,
            clearance: Some(OpeningClearance::EQUAL),
        }],
    )
    .unwrap();
    assert_eq!(doc.model().openings[&id].parameters.offset, 1.55);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("centered.osb");
    ZipJsonStorage.save(&doc, &path).unwrap();
    assert_eq!(ZipJsonStorage.open(&path).unwrap().model(), doc.model());

    for grouped in [false, true] {
        let mut legacy = previous.clone();
        let owner = if grouped {
            &mut legacy["group_definitions"][os_core::Id::new().to_string()]["parameters"]["template"]
        } else {
            &mut legacy
        };
        owner["opening_clearances"][id.to_string()] = serde_json::json!(OpeningClearance::EQUAL);
        let before = legacy.clone();
        assert!(
            migrate(&mut legacy, 114)
                .unwrap_err()
                .to_string()
                .contains("schema 115")
        );
        assert_eq!(legacy, before);
    }
    let mut alternate = previous;
    alternate["opening_clearances"][id.to_string()] = serde_json::json!([{"Equal":null}, 0.0]);
    assert!(migrate(&mut alternate, 114).is_err());
    let mut corrupt = serde_json::to_value(doc.model()).unwrap();
    corrupt["opening_clearances"][id.to_string()]["distance"] = 0.25.into();
    assert!(migrate(&mut corrupt, os_model::SCHEMA_VERSION).is_err());
}

#[test]
fn clearance_lock_schema54_migration_and_save_reopen() {
    let mut value = old_model();
    let openings = value["openings"].clone();
    migrate(&mut value, 54).unwrap();
    assert!(value["opening_clearances"].as_object().unwrap().is_empty());
    for (id, opening) in openings.as_object().unwrap() {
        let mut expected = opening["parameters"].clone();
        expected["open_state"] = "Default".into();
        assert_eq!(value["openings"][id]["parameters"], expected);
    }
    let model: Model = serde_json::from_value(value).unwrap();
    let mut doc = Document::from_model(model).unwrap();
    let opening = doc
        .model()
        .openings
        .values()
        .next()
        .expect("frozen fixture opening");
    let id = opening.id();
    let distance = opening.parameters.offset;
    doc.execute(
        "Lock",
        vec![Command::SetOpeningClearance {
            id,
            clearance: Some(OpeningClearance {
                end: ClearanceEnd::Start,
                distance,
            }),
        }],
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("locked.osb");
    ZipJsonStorage.save(&doc, &path).unwrap();
    let opened = ZipJsonStorage.open(&path).unwrap();
    assert_eq!(opened.model(), doc.model());
}

#[test]
fn clearance_lock_ambiguous_migration_and_invalid_current_reference_are_rejected() {
    let mut old = old_model();
    old["opening_clearances"] = serde_json::json!({});
    let before = old.clone();
    assert!(migrate(&mut old, 54).is_err());
    assert_eq!(old, before);
    let mut current = old_model();
    migrate(&mut current, 54).unwrap();
    current["opening_clearances"][os_core::Id::new().to_string()] =
        serde_json::json!({"end":"End", "distance":1.});
    let model: Model = serde_json::from_value(current).unwrap();
    assert!(model.validate().is_err());
}
