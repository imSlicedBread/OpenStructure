mod common;

use os_core::{Id, Point2};
use os_document::{Command, Document};
use os_model::*;
use os_storage::{StorageBackend, ZipJsonStorage, migrate};
use serde_json::{Value, json};

fn schema16() -> Value {
    let mut model = Model::new("Tables");
    let schedule = Schedule::new(
        "core.schedule",
        ScheduleParams::new("Doors", ScheduleCategory::Door),
    );
    model.schedules.insert(schedule.id(), schedule);
    let sheet = Sheet::new("core.sheet", SheetParams::new("A101", "Plan"));
    model.sheets.insert(sheet.id(), sheet);
    let mut value = serde_json::to_value(model).unwrap();
    common::remove_phase_fields(&mut value);
    value.as_object_mut().unwrap().remove("stairs");
    value.as_object_mut().unwrap().remove("roofs");
    value.as_object_mut().unwrap().remove("opening_tags");
    value.as_object_mut().unwrap().remove("detail_lines");
    value
        .as_object_mut()
        .unwrap()
        .remove("room_separation_lines");
    value.as_object_mut().unwrap().remove("wall_joins");
    value.as_object_mut().unwrap().remove("wall_types");
    value
        .as_object_mut()
        .unwrap()
        .remove("wall_type_assignments");
    value.as_object_mut().unwrap().remove("columns");
    value
        .as_object_mut()
        .unwrap()
        .remove("plan_graphics_templates");
    value.as_object_mut().unwrap().remove("plan_graphics");
    value["schema_version"] = json!(16);
    value["project"]["header"]["schema_version"] = json!(16);
    for map in [
        "sites",
        "buildings",
        "levels",
        "walls",
        "openings",
        "opening_types",
        "rooms",
        "room_tags",
        "dimensions",
        "grids",
        "materials",
        "views",
        "floors",
        "sheets",
        "schedules",
    ] {
        for entity in value[map].as_object_mut().unwrap().values_mut() {
            entity["header"]["schema_version"] = json!(16);
            if map == "sheets" {
                entity["parameters"]
                    .as_object_mut()
                    .unwrap()
                    .remove("schedule_placements");
            } else if map == "schedules" {
                assert_eq!(entity["parameters"]["filters"], json!([]));
                entity["parameters"]
                    .as_object_mut()
                    .unwrap()
                    .remove("filters");
            }
        }
    }
    value
}

#[test]
fn schema16_migrates_tables_and_schedule_headers_rejecting_ambiguous_shapes() {
    let original = schema16();
    let mut value = original.clone();
    migrate(&mut value, 16).unwrap();
    let model: Model = serde_json::from_value(value).unwrap();
    assert_eq!(model.schema_version, SCHEMA_VERSION);
    assert!(
        model
            .sheets
            .values()
            .all(|s| s.header.schema_version == SCHEMA_VERSION
                && s.parameters.schedule_placements.is_empty())
    );
    assert!(
        model
            .schedules
            .values()
            .all(|s| s.header.schema_version == SCHEMA_VERSION)
    );
    for shape in [Value::Null, json!([]), json!({})] {
        let mut ambiguous = original.clone();
        let sheet = ambiguous["sheets"]
            .as_object_mut()
            .unwrap()
            .values_mut()
            .next()
            .unwrap();
        sheet["parameters"]["schedule_placements"] = shape;
        let before = ambiguous.clone();
        assert!(
            migrate(&mut ambiguous, 16)
                .unwrap_err()
                .to_string()
                .contains("ambiguous schema 16")
        );
        assert_eq!(ambiguous, before);
    }
}

#[test]
fn split_schedule_roundtrip_validates_series_and_rejects_legacy_segment_keys_atomically() {
    let mut value = schema16();
    migrate(&mut value, 16).unwrap();
    let mut model: Model = serde_json::from_value(value).unwrap();
    let schedule = *model.schedules.keys().next().unwrap();
    let first = *model.sheets.keys().next().unwrap();
    let second = Sheet::new("core.sheet", SheetParams::new("A102", "Second"));
    let next = second.id();
    model.sheets.insert(next, second);
    let series = Id::new();
    for (order, id) in [(0, first), (1, next)] {
        model
            .sheets
            .get_mut(&id)
            .unwrap()
            .parameters
            .schedule_placements
            .push(SheetSchedulePlacement {
                id: Id::new(),
                schedule,
                paper_rect_mm: SheetPaperRect {
                    min_mm: Point2::new(10., 10.),
                    max_mm: Point2::new(200., 120.),
                },
                segment: Some(SheetScheduleSegment {
                    series,
                    order,
                    rows_per_segment: Some(12),
                }),
            });
    }
    let doc = Document::from_model(model.clone()).unwrap();
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("segments.osb");
    ZipJsonStorage.save(&doc, &path).unwrap();
    assert_eq!(ZipJsonStorage.open(&path).unwrap().model(), &model);
    for case in 0..5 {
        let mut bad = model.clone();
        let other = Schedule::new(
            "core.schedule",
            ScheduleParams::new("Windows", ScheduleCategory::Window),
        );
        let other_id = other.id();
        bad.schedules.insert(other_id, other);
        let placement = &mut bad
            .sheets
            .get_mut(&next)
            .unwrap()
            .parameters
            .schedule_placements[0];
        let segment = placement.segment.as_mut().unwrap();
        match case {
            0 => segment.series = Id(Default::default()),
            1 => segment.order = 1000,
            2 => segment.rows_per_segment = Some(0),
            3 => segment.rows_per_segment = None,
            _ => placement.schedule = other_id,
        }
        assert!(
            bad.validate()
                .unwrap_err()
                .to_string()
                .contains("schedule segment")
        );
    }
    let mut legacy = versioned(&model, 113);
    let mut injected = legacy.clone();
    injected["sheets"][next.to_string()]["parameters"]["schedule_placements"][0]["segment"]["rows_per_segment"] =
        7.into();
    let original = injected.clone();
    assert!(
        migrate(&mut injected, 113)
            .unwrap_err()
            .to_string()
            .contains("schema 114")
    );
    assert_eq!(injected, original);
    migrate(&mut legacy, 113).unwrap();
    assert_eq!(serde_json::from_value::<Model>(legacy).unwrap(), model);

    let mut varied = model.clone();
    let placement = &mut varied
        .sheets
        .get_mut(&next)
        .unwrap()
        .parameters
        .schedule_placements[0];
    placement.segment.as_mut().unwrap().rows_per_segment = Some(7);
    let mut mirror = placement.clone();
    mirror.id = Id::new();
    let mut copy = SheetParams::new("A103", "Copy");
    copy.schedule_placements.push(mirror);
    let copy = Sheet::new("core.sheet", copy);
    let copy_id = copy.id();
    varied.sheets.insert(copy_id, copy);
    let doc = Document::from_model(varied.clone()).unwrap();
    let second_path = temp.path().join("varied.osb");
    ZipJsonStorage.save(&doc, &second_path).unwrap();
    assert_eq!(ZipJsonStorage.open(&second_path).unwrap().model(), &varied);
    varied
        .sheets
        .get_mut(&copy_id)
        .unwrap()
        .parameters
        .schedule_placements[0]
        .segment
        .as_mut()
        .unwrap()
        .rows_per_segment = Some(6);
    assert!(
        varied
            .validate()
            .unwrap_err()
            .to_string()
            .contains("copies of a schedule segment")
    );

    fn versioned(model: &Model, schema: u32) -> Value {
        let mut old = serde_json::to_value(model).unwrap();
        old["schema_version"] = schema.into();
        for (key, data) in old.as_object_mut().unwrap() {
            if key == "project" {
                data["header"]["schema_version"] = schema.into();
            } else if key != "extensions"
                && let Some(map) = data.as_object_mut()
            {
                for entity in map.values_mut().filter(|e| e.get("header").is_some()) {
                    entity["header"]["schema_version"] = schema.into();
                }
            }
        }
        old
    }
    let mut old = versioned(&model, 112);
    let before = old.clone();
    assert!(
        migrate(&mut old, 112)
            .unwrap_err()
            .to_string()
            .contains("schema 113")
    );
    assert_eq!(old, before);
    for sheet in old["sheets"].as_object_mut().unwrap().values_mut() {
        sheet["parameters"]["schedule_placements"][0]
            .as_object_mut()
            .unwrap()
            .remove("segment");
    }
    migrate(&mut old, 112).unwrap();
    let migrated: Model = serde_json::from_value(old).unwrap();
    assert!(
        migrated
            .sheets
            .values()
            .all(|s| s.parameters.schedule_placements[0].segment.is_none())
    );
}

#[test]
fn placements_update_sheet_history_references_and_archive_roundtrip() {
    let mut value = schema16();
    migrate(&mut value, 16).unwrap();
    let mut doc = Document::from_model(serde_json::from_value(value).unwrap()).unwrap();
    let sheet_id = *doc.model().sheets.keys().next().unwrap();
    let schedule = *doc.model().schedules.keys().next().unwrap();
    for action in 0..3 {
        let before = doc.model().clone();
        let revision = doc.revision();
        let mut parameters = before.sheets[&sheet_id].parameters.clone();
        match action {
            0 => parameters.schedule_placements.push(SheetSchedulePlacement {
                id: Id::new(),
                schedule,
                segment: None,
                paper_rect_mm: SheetPaperRect {
                    min_mm: Point2::new(18.0, 154.0),
                    max_mm: Point2::new(402.0, 238.0),
                },
            }),
            1 => parameters.schedule_placements[0].paper_rect_mm.min_mm.y = 160.0,
            _ => parameters.schedule_placements.clear(),
        }
        doc.execute(
            "Table layout",
            vec![Command::UpdateSheet {
                id: sheet_id,
                parameters,
            }],
        )
        .unwrap();
        assert_eq!(doc.revision(), revision + 1);
        let after = doc.model().clone();
        assert!(doc.undo());
        assert_eq!(doc.model(), &before);
        assert!(doc.redo());
        assert_eq!(doc.model(), &after);
        if action < 2 {
            assert!(
                doc.execute(
                    "Delete referenced schedule",
                    vec![Command::RemoveSchedule(schedule)]
                )
                .is_err()
            );
            assert_eq!(doc.model(), &after);
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("table.osb");
        ZipJsonStorage.save(&doc, &path).unwrap();
        assert_eq!(ZipJsonStorage.open(&path).unwrap().model(), &after);
    }
}

#[test]
fn mixed_plan_and_section_viewports_round_trip_with_independent_scales() {
    let mut model = Model::new("Mixed view sheet");
    let level = *model.levels.keys().next().unwrap();
    let plan = View::new("core.view", ViewParams::floor_plan("Ground plan", level));
    let section = View::new(
        "core.view",
        ViewParams {
            perspective: None,
            drafting: None,
            facade: None,
            elevation: None,
            name: "Building section".into(),
            kind: ViewKind::Section,
            level: Some(level),
            settings_revision: 0,
            plan: None,
            section: Some(SectionViewSettings::new(
                Point2::new(0.0, 0.0),
                Point2::new(8.0, 0.0),
                -0.5,
                4.0,
            )),
        },
    );
    let plan_id = plan.id();
    let section_id = section.id();
    model.views.insert(plan_id, plan);
    model.views.insert(section_id, section);

    let mut parameters = SheetParams::new("A101", "Plan and section");
    parameters.viewports = vec![
        SheetViewport {
            id: Id::new(),
            view: plan_id,
            model_center_m: Point2::new(12.0, 7.0),
            paper_center_mm: Point2::new(100.0, 80.0),
            width_mm: 180.0,
            height_mm: 124.0,
            scale_denominator: 100.0,
            detail_number: "1".into(),
            title_override: None,
        },
        SheetViewport {
            id: Id::new(),
            view: section_id,
            model_center_m: Point2::new(4.0, 1.75),
            paper_center_mm: Point2::new(310.0, 80.0),
            width_mm: 180.0,
            height_mm: 124.0,
            scale_denominator: 50.0,
            detail_number: "2".into(),
            title_override: None,
        },
    ];
    let sheet = Sheet::new("core.sheet", parameters);
    let sheet_id = sheet.id();
    model.sheets.insert(sheet_id, sheet);
    let doc = Document::from_model(model).unwrap();

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mixed-viewports.osb");
    ZipJsonStorage.save(&doc, &path).unwrap();
    let reopened = ZipJsonStorage.open(&path).unwrap();
    assert_eq!(reopened.model(), doc.model());
    let viewports = &reopened.model().sheets[&sheet_id].parameters.viewports;
    assert_eq!(viewports.len(), 2);
    assert_eq!(viewports[0].view, plan_id);
    assert_eq!(viewports[0].scale_denominator, 100.0);
    assert_eq!(viewports[1].view, section_id);
    assert_eq!(viewports[1].scale_denominator, 50.0);
}
