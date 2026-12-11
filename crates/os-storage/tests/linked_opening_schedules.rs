use os_model::{Model, Schedule, ScheduleCategory, ScheduleColumn, ScheduleParams};
use os_storage::migrate;
use serde_json::{Value, json};

fn native(schema: u32) -> (Value, String) {
    let mut model = Model::new("Linked schedules");
    let schedule = Schedule::new(
        "core.schedule",
        ScheduleParams::new("Openings", ScheduleCategory::All),
    );
    let id = schedule.id().to_string();
    model.schedules.insert(schedule.id(), schedule);
    let mut value = serde_json::to_value(model).unwrap();
    value["schema_version"] = schema.into();
    for (name, data) in value.as_object_mut().unwrap() {
        if name == "project" {
            data["header"]["schema_version"] = schema.into();
        } else if name != "extensions"
            && let Some(map) = data.as_object_mut()
        {
            for entity in map.values_mut().filter(|e| e.get("header").is_some()) {
                entity["header"]["schema_version"] = schema.into();
            }
        }
    }
    (value, id)
}

#[test]
fn legacy_schedules_default_to_host_only_and_reject_authored_link_options_atomically() {
    for schema in [93, 94, 95] {
        let (original, id) = native(schema);
        let mut value = original.clone();
        migrate(&mut value, schema).unwrap();
        let model: Model = serde_json::from_value(value).unwrap();
        assert_eq!(model.schema_version, os_model::SCHEMA_VERSION);
        assert!(
            !model
                .schedules
                .values()
                .next()
                .unwrap()
                .parameters
                .include_project_links
        );
        for authored in [json!(false), json!(true), Value::Null] {
            let mut bad = original.clone();
            bad["schedules"][&id]["parameters"]["include_project_links"] = authored;
            let before = bad.clone();
            assert!(
                migrate(&mut bad, schema)
                    .unwrap_err()
                    .to_string()
                    .contains("schema 96")
            );
            assert_eq!(bad, before);
        }
        let mut bad = original;
        bad["schedules"][&id]["parameters"]["columns"] = json!(["Source"]);
        let before = bad.clone();
        assert!(migrate(&mut bad, schema).is_err());
        assert_eq!(bad, before);
    }
}

#[test]
fn current_linked_schedule_storage_roundtrip_and_room_rejection() {
    use os_document::Document;
    use os_storage::{StorageBackend, ZipJsonStorage};
    for category in [
        ScheduleCategory::Door,
        ScheduleCategory::Window,
        ScheduleCategory::All,
    ] {
        let mut model = Model::new("Linked schedules");
        let mut params = ScheduleParams::new("Openings", category);
        params.include_project_links = true;
        params.columns.push(ScheduleColumn::Source);
        let schedule = Schedule::new("core.schedule", params);
        model.schedules.insert(schedule.id(), schedule);
        let document = Document::from_model(model).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("linked.osb");
        ZipJsonStorage.save(&document, &path).unwrap();
        assert_eq!(
            ZipJsonStorage.open(&path).unwrap().model(),
            document.model()
        );
    }
    let (original, id) = native(96);
    for authored in [json!(false), json!(true), Value::Null] {
        let mut value = original.clone();
        value["schedules"][&id]["parameters"]["include_project_links"] = authored.clone();
        assert_eq!(migrate(&mut value, 96).is_ok(), !authored.is_null());
    }
    let mut params = ScheduleParams::new("Rooms", ScheduleCategory::RoomFinish);
    params.include_project_links = true;
    assert!(params.validate().is_err());
    params.include_project_links = false;
    params.columns.push(ScheduleColumn::Source);
    assert!(params.validate().is_err());
}

#[test]
fn schema_98_defaults_and_rejects_injected_schedule_exclusions() {
    let (original, id) = native(98);
    let mut upgraded = original.clone();
    migrate(&mut upgraded, 98).unwrap();
    let model: Model = serde_json::from_value(upgraded).unwrap();
    assert!(
        model
            .schedules
            .values()
            .next()
            .unwrap()
            .parameters
            .excluded_project_links
            .is_empty()
    );

    for authored in [Value::Null, json!([]), json!([[os_core::Id::new()]])] {
        let mut bad = original.clone();
        bad["schedules"][&id]["parameters"]["excluded_project_links"] = authored;
        let before = bad.clone();
        assert!(
            migrate(&mut bad, 98)
                .unwrap_err()
                .to_string()
                .contains("schema 99")
        );
        assert_eq!(bad, before);
    }
}

#[test]
fn room_perimeter_is_opt_in_and_requires_schema_102() {
    use os_model::ScheduleSort;
    let (mut legacy, id) = native(101);
    let params = ScheduleParams::new("Room finishes", ScheduleCategory::RoomFinish);
    legacy["schedules"][&id]["parameters"] = serde_json::to_value(&params).unwrap();
    let mut migrated = legacy.clone();
    migrate(&mut migrated, 101).unwrap();
    let model: Model = serde_json::from_value(migrated).unwrap();
    assert_eq!(model.schedules.values().next().unwrap().parameters, params);

    for (key, value) in [
        ("columns", json!(["Perimeter"])),
        ("sort", json!("Perimeter")),
    ] {
        let mut injected = legacy.clone();
        injected["schedules"][&id]["parameters"][key] = value;
        let original = injected.clone();
        assert!(
            migrate(&mut injected, 101)
                .unwrap_err()
                .to_string()
                .contains("schema 102")
        );
        assert_eq!(injected, original);
    }
    let mut current = params;
    current.columns.push(ScheduleColumn::Perimeter);
    current.sort = ScheduleSort::Perimeter;
    let mut model = Model::new("Room perimeter");
    let schedule = Schedule::new("core.schedule", current);
    model.schedules.insert(schedule.id(), schedule);
    let doc = os_document::Document::from_model(model).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("perimeter.osb");
    use os_storage::{StorageBackend, ZipJsonStorage};
    ZipJsonStorage.save(&doc, &path).unwrap();
    assert_eq!(ZipJsonStorage.open(&path).unwrap().model(), doc.model());
}

#[test]
fn schedule_conditional_formats_roundtrip_and_validate_schema_112() {
    use os_model::{ScheduleConditionalFormat, ScheduleFilter};
    use os_storage::{StorageBackend, ZipJsonStorage};

    let (legacy, id) = native(111);
    let mut migrated = legacy.clone();
    migrate(&mut migrated, 111).unwrap();
    let mut model: Model = serde_json::from_value(migrated).unwrap();
    let p = &mut model.schedules.values_mut().next().unwrap().parameters;
    assert!(p.conditional_formatting.is_empty());
    assert!(!p.conditional_format_on_sheets);
    for (field, value) in [
        ("conditional_formatting", json!([])),
        ("conditional_format_on_sheets", json!(false)),
    ] {
        let mut injected = legacy.clone();
        injected["schedules"][&id]["parameters"][field] = value;
        let before = injected.clone();
        assert!(
            migrate(&mut injected, 111)
                .unwrap_err()
                .to_string()
                .contains("schema 112")
        );
        assert_eq!(injected, before);
    }

    p.conditional_formatting.push(ScheduleConditionalFormat {
        target: ScheduleColumn::Count,
        condition: ScheduleFilter::CreatedIn {
            phase: os_core::Id::new(),
        },
        background: [252, 160, 50],
    });
    p.conditional_format_on_sheets = true;
    assert!(p.validate().is_err());
    p.conditional_formatting[0].target = ScheduleColumn::Name;
    assert!(model.validate().is_err());
    let phase = model.existing_phase().unwrap();
    model
        .schedules
        .values_mut()
        .next()
        .unwrap()
        .parameters
        .conditional_formatting[0]
        .condition = ScheduleFilter::CreatedIn { phase };
    let doc = os_document::Document::from_model(model).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("schedule-conditional.osb");
    ZipJsonStorage.save(&doc, &path).unwrap();
    assert_eq!(ZipJsonStorage.open(&path).unwrap().model(), doc.model());
}

#[test]
fn schedule_display_formats_roundtrip_and_require_schema_111() {
    use os_model::{ScheduleColumnAlignment, ScheduleColumnFormatting};
    use os_storage::{StorageBackend, ZipJsonStorage};
    let (mut legacy, id) = native(110);
    legacy["schedules"][&id]["parameters"]["column_formatting"] =
        json!({"Width":{"calculation":"maximum"}});
    let mut migrated = legacy.clone();
    migrate(&mut migrated, 110).unwrap();
    let mut model: Model = serde_json::from_value(migrated).unwrap();
    let p = &mut model.schedules.values_mut().next().unwrap().parameters;
    assert_eq!(
        p.column_alignment(ScheduleColumn::Width),
        ScheduleColumnAlignment::Left
    );
    assert_eq!(p.column_precision(ScheduleColumn::Width), None);
    assert!(
        p.column_formatting[&ScheduleColumn::Width]
            .heading
            .is_none()
    );
    for (field, value) in [
        ("heading", json!("Width (m)")),
        ("alignment", json!("right")),
        ("precision", json!(4)),
    ] {
        let mut injected = legacy.clone();
        injected["schedules"][&id]["parameters"]["column_formatting"]["Width"][field] = value;
        let before = injected.clone();
        assert!(
            migrate(&mut injected, 110)
                .unwrap_err()
                .to_string()
                .contains("schema 111")
        );
        assert_eq!(injected, before);
    }
    p.column_formatting.insert(
        ScheduleColumn::Name,
        ScheduleColumnFormatting {
            precision: Some(1),
            ..Default::default()
        },
    );
    assert!(p.validate().is_err());
    p.column_formatting.remove(&ScheduleColumn::Name);
    let format = p.column_formatting.get_mut(&ScheduleColumn::Width).unwrap();
    format.heading = Some("Opening width (m)".into());
    format.alignment = ScheduleColumnAlignment::Right;
    format.precision = Some(8);
    assert!(p.validate().is_err());
    p.column_formatting
        .get_mut(&ScheduleColumn::Width)
        .unwrap()
        .precision = Some(4);
    let doc = os_document::Document::from_model(model).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("schedule-display.osb");
    ZipJsonStorage.save(&doc, &path).unwrap();
    assert_eq!(ZipJsonStorage.open(&path).unwrap().model(), doc.model());
}

#[test]
fn per_column_schedule_formats_roundtrip_and_require_schema_110() {
    use os_model::{ScheduleCalculation, ScheduleColumnFormatting, ScheduleMixedValues};
    use os_storage::{StorageBackend, ZipJsonStorage};
    let (mut legacy, id) = native(109);
    let mut upgraded = legacy.clone();
    migrate(&mut upgraded, 109).unwrap();
    let mut model: Model = serde_json::from_value(upgraded).unwrap();
    let p = &mut model.schedules.values_mut().next().unwrap().parameters;
    assert!(p.column_formatting.is_empty());
    legacy["schedules"][&id]["parameters"]["column_formatting"] =
        json!({"Width": {"calculation": "minimum"}});
    let before = legacy.clone();
    assert!(
        migrate(&mut legacy, 109)
            .unwrap_err()
            .to_string()
            .contains("schema 110")
    );
    assert_eq!(legacy, before);
    let format = ScheduleColumnFormatting {
        calculation: ScheduleCalculation::Minimum,
        mixed_values: Some(ScheduleMixedValues::Custom("Different".into())),
        ..Default::default()
    };
    p.column_formatting
        .insert(ScheduleColumn::Name, format.clone());
    assert!(p.validate().is_err());
    p.column_formatting.clear();
    p.column_formatting
        .insert(ScheduleColumn::Perimeter, format.clone());
    assert!(p.validate().is_err());
    p.column_formatting.clear();
    p.column_formatting.insert(ScheduleColumn::Width, format);
    p.collapse_groups = true;
    let doc = os_document::Document::from_model(model).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("column-formats.osb");
    ZipJsonStorage.save(&doc, &path).unwrap();
    assert_eq!(ZipJsonStorage.open(&path).unwrap().model(), doc.model());
}

#[test]
fn collapsed_schedule_settings_roundtrip_and_require_schema_109() {
    use os_model::{ScheduleGroupField, ScheduleMixedValues};
    use os_storage::{StorageBackend, ZipJsonStorage};

    let (legacy, id) = native(108);
    let mut migrated = legacy.clone();
    migrate(&mut migrated, 108).unwrap();
    let mut model: Model = serde_json::from_value(migrated).unwrap();
    let p = &mut model.schedules.values_mut().next().unwrap().parameters;
    assert!(!p.collapse_groups);
    assert_eq!(p.mixed_values, ScheduleMixedValues::Varies);
    for (key, value) in [
        ("collapse_groups", json!(true)),
        ("mixed_values", json!("blank")),
        ("columns", json!(["Count"])),
    ] {
        let mut invalid = legacy.clone();
        invalid["schedules"][&id]["parameters"][key] = value;
        let before = invalid.clone();
        assert!(
            migrate(&mut invalid, 108)
                .unwrap_err()
                .to_string()
                .contains("schema 109")
        );
        assert_eq!(invalid, before);
    }
    p.group_by = vec![ScheduleGroupField::Kind];
    p.itemize_groups = true;
    p.collapse_groups = true;
    assert!(p.validate().is_err());
    p.itemize_groups = false;
    p.mixed_values = ScheduleMixedValues::Custom(" ".into());
    assert!(p.validate().is_err());
    p.mixed_values = ScheduleMixedValues::Custom("Mixed".into());
    p.columns = vec![ScheduleColumn::Name, ScheduleColumn::Count];
    let doc = os_document::Document::from_model(model).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("collapsed-schedule.osb");
    ZipJsonStorage.save(&doc, &path).unwrap();
    assert_eq!(ZipJsonStorage.open(&path).unwrap().model(), doc.model());
}

#[test]
fn group_itemization_roundtrips_and_older_archives_keep_summary_mode() {
    use os_model::ScheduleGroupField::Kind;
    use os_storage::{StorageBackend, ZipJsonStorage};
    let (mut legacy, id) = native(107);
    legacy["schedules"][&id]["parameters"]["group_by"] = json!(["kind"]);
    let mut migrated = legacy.clone();
    migrate(&mut migrated, 107).unwrap();
    let mut model: Model = serde_json::from_value(migrated).unwrap();
    let p = &mut model.schedules.values_mut().next().unwrap().parameters;
    assert!(!p.itemize_groups);
    legacy["schedules"][&id]["parameters"]["itemize_groups"] = json!(true);
    let before = legacy.clone();
    assert!(
        migrate(&mut legacy, 107)
            .unwrap_err()
            .to_string()
            .contains("schema 108")
    );
    assert_eq!(legacy, before);

    p.group_by.clear();
    p.itemize_groups = true;
    assert!(p.validate().is_err());
    p.group_by.push(Kind);
    let doc = os_document::Document::from_model(model).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("itemized-groups.osb");
    ZipJsonStorage.save(&doc, &path).unwrap();
    assert_eq!(ZipJsonStorage.open(&path).unwrap().model(), doc.model());
}

#[test]
fn schedule_group_formatting_roundtrips_and_defaults_for_older_archives() {
    use os_model::ScheduleGroupField::{Kind, Width};
    use os_storage::{StorageBackend, ZipJsonStorage};
    let (mut legacy, id) = native(106);
    legacy["schedules"][&id]["parameters"]["group_by"] = json!(["kind", "width"]);
    let mut migrated = legacy.clone();
    migrate(&mut migrated, 106).unwrap();
    let mut model: Model = serde_json::from_value(migrated).unwrap();
    let p = &mut model.schedules.values_mut().next().unwrap().parameters;
    assert_eq!(p.group_by, [Kind, Width]);
    assert_eq!(
        p.group_formatting,
        [os_model::ScheduleGroupFormatting::default(); os_model::MAX_SCHEDULE_GROUP_FIELDS]
    );
    assert!(!p.hide_grand_total);
    for (key, payload) in [
        ("group_formatting", json!([{"header": true}, {}, {}, {}])),
        ("hide_grand_total", json!(false)),
    ] {
        let mut invalid = legacy.clone();
        invalid["schedules"][&id]["parameters"][key] = payload;
        let before = invalid.clone();
        assert!(
            migrate(&mut invalid, 106)
                .unwrap_err()
                .to_string()
                .contains("schema 107")
        );
        assert_eq!(invalid, before);
    }
    p.group_formatting[0].header = true;
    p.group_formatting[0].hide_subtotal = true;
    p.group_formatting[1].blank_line = true;
    p.hide_grand_total = true;
    p.group_formatting[3].header = true;
    assert!(p.validate().is_err());
    p.group_formatting[3].header = false;

    let doc = os_document::Document::from_model(model).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("group-formatting.osb");
    ZipJsonStorage.save(&doc, &path).unwrap();
    assert_eq!(ZipJsonStorage.open(&path).unwrap().model(), doc.model());
}

#[test]
fn four_schedule_group_keys_roundtrip_and_schema_105_directions_upgrade() {
    use os_model::ScheduleGroupField::{Height, Kind, Level, Width};
    use os_storage::{StorageBackend, ZipJsonStorage};
    let (mut previous, id) = native(105);
    let params = &mut previous["schedules"][&id]["parameters"];
    params["group_by"] = json!(["kind", "width"]);
    params["group_descending"] = json!([true, true]);
    let mut migrated = previous.clone();
    migrate(&mut migrated, 105).unwrap();
    let mut model: Model = serde_json::from_value(migrated).unwrap();
    let p = &mut model.schedules.values_mut().next().unwrap().parameters;
    assert_eq!(p.group_descending, [true, true, false, false]);
    assert_eq!(p.group_by, [Kind, Width]);

    for (key, value) in [
        ("group_by", json!(["kind", "width", "height"])),
        ("group_descending", json!([true, true, true, false])),
        ("group_descending", json!([true, "descending"])),
    ] {
        let mut invalid = previous.clone();
        invalid["schedules"][&id]["parameters"][key] = value;
        let before = invalid.clone();
        assert!(migrate(&mut invalid, 105).is_err());
        assert_eq!(invalid, before);
    }

    p.group_by = vec![Kind, Width, Height, Level];
    p.group_descending[3] = true;
    let doc = os_document::Document::from_model(model).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("four-groups.osb");
    ZipJsonStorage.save(&doc, &path).unwrap();
    assert_eq!(ZipJsonStorage.open(&path).unwrap().model(), doc.model());
}

#[test]
fn schedule_sort_directions_roundtrip_and_reject_old_schema_fields() {
    use os_model::ScheduleGroupField::{Kind, Width};
    use os_storage::{StorageBackend, ZipJsonStorage};
    let (legacy, id) = native(104);
    let mut migrated = legacy.clone();
    migrate(&mut migrated, 104).unwrap();
    let mut model: Model = serde_json::from_value(migrated).unwrap();
    let p = &mut model.schedules.values_mut().next().unwrap().parameters;
    assert!(!p.sort_descending);
    assert_eq!(p.group_descending, [false; 4]);
    for (key, value) in [
        ("sort_descending", json!(true)),
        ("group_descending", json!([true, false])),
    ] {
        let mut injected = legacy.clone();
        injected["schedules"][&id]["parameters"][key] = value;
        let before = injected.clone();
        assert!(
            migrate(&mut injected, 104)
                .unwrap_err()
                .to_string()
                .contains("schema 105")
        );
        assert_eq!(injected, before);
    }
    p.sort_descending = true;
    p.group_descending = [false, true, false, false];
    p.group_by = vec![Kind];
    assert!(p.validate().is_err());
    p.group_by.push(Width);
    let doc = os_document::Document::from_model(model).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("schedule-directions.osb");
    ZipJsonStorage.save(&doc, &path).unwrap();
    assert_eq!(ZipJsonStorage.open(&path).unwrap().model(), doc.model());
}

#[test]
fn room_grouping_roundtrips_and_older_schema_cannot_author_it() {
    use os_model::ScheduleGroupField::{FloorFinish, Level};
    use os_storage::{StorageBackend, ZipJsonStorage};
    let (mut legacy, id) = native(103);
    let mut room = ScheduleParams::new("Grouped rooms", ScheduleCategory::RoomFinish);
    legacy["schedules"][&id]["parameters"] = serde_json::to_value(&room).unwrap();
    let mut upgraded = legacy.clone();
    migrate(&mut upgraded, 103).unwrap();
    let model: Model = serde_json::from_value(upgraded).unwrap();
    assert_eq!(model.schedules.values().next().unwrap().parameters, room);

    for keys in [json!(["level"]), json!(["name", "floor_finish"])] {
        let mut injected = legacy.clone();
        injected["schedules"][&id]["parameters"]["group_by"] = keys;
        let before = injected.clone();
        assert!(
            migrate(&mut injected, 103)
                .unwrap_err()
                .to_string()
                .contains("schema 104")
        );
        assert_eq!(injected, before);
    }
    room.group_by = vec![FloorFinish, Level];
    let mut model = Model::new("Grouped rooms");
    let schedule = Schedule::new("core.schedule", room);
    model.schedules.insert(schedule.id(), schedule);
    let doc = os_document::Document::from_model(model).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("grouped-rooms.osb");
    ZipJsonStorage.save(&doc, &path).unwrap();
    assert_eq!(ZipJsonStorage.open(&path).unwrap().model(), doc.model());
}

#[test]
fn room_filter_definitions_roundtrip_and_are_rejected_in_schema_102() {
    use os_model::{
        ScheduleFilter, ScheduleNumericField, ScheduleNumericOperator, ScheduleTextField,
        ScheduleTextOperator,
    };
    let (mut legacy, id) = native(102);
    let mut room = ScheduleParams::new("Filtered rooms", ScheduleCategory::RoomFinish);
    legacy["schedules"][&id]["parameters"] = serde_json::to_value(&room).unwrap();
    let mut migrated = legacy.clone();
    migrate(&mut migrated, 102).unwrap();
    let model: Model = serde_json::from_value(migrated).unwrap();
    assert_eq!(model.schedules.values().next().unwrap().parameters, room);

    for rule in [
        ScheduleFilter::Text {
            field: ScheduleTextField::Name,
            operator: ScheduleTextOperator::Contains,
            value: "Office".into(),
        },
        ScheduleFilter::Numeric {
            field: ScheduleNumericField::Perimeter,
            operator: ScheduleNumericOperator::Greater,
            value: 13.5,
        },
    ] {
        let mut invalid = legacy.clone();
        invalid["schedules"][&id]["parameters"]["filters"] = json!([rule]);
        let before = invalid.clone();
        assert!(
            migrate(&mut invalid, 102)
                .unwrap_err()
                .to_string()
                .contains("schema 103")
        );
        assert_eq!(invalid, before);
        room.filters.push(rule);
    }
    let mut model = Model::new("Room scope");
    let schedule = Schedule::new("core.schedule", room);
    model.schedules.insert(schedule.id(), schedule);
    let doc = os_document::Document::from_model(model).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("room-filter.osb");
    use os_storage::{StorageBackend, ZipJsonStorage};
    ZipJsonStorage.save(&doc, &path).unwrap();
    assert_eq!(ZipJsonStorage.open(&path).unwrap().model(), doc.model());
}
