use super::*;
use os_document::Command;
mod lifecycle;
mod phases;

#[test]
fn configurable_csv_bounds_quotes_empty_and_stale_definition() {
    use os_model::ScheduleGroupField::Type;
    let (mut app, id) = saved(ScheduleCategory::All);
    let mut params = app.editor.document.model().schedules[&id]
        .parameters
        .clone();
    params.group_by = vec![Type];
    app.editor
        .command(
            "Group",
            Command::UpdateSchedule {
                id,
                parameters: params.clone(),
            },
        )
        .unwrap();
    let mut rows = defined_rows(app.editor.document.model(), Some(&params)).unwrap();
    rows[0].type_name = "=a,\"b\"\r\nc".into();
    let table = grouping::table(&rows, &params);
    let expected = table.rows.clone();
    assert_eq!(parse(&encode_grouped(table, 2).unwrap().0)[1..], expected);
    let empty = encode_grouped(grouping::table(&[], &params), 2).unwrap();
    assert_eq!(parse(&empty.0)[1], ["Grand count", "", "0"]);
    rows[0].type_name = "x".repeat(MAX_BYTES);
    assert!(encode_grouped(grouping::table(&rows, &params), 2).is_err());
    let draft = ExportDraft::with_kind(&app, id, ReportKind::Quantities).unwrap();
    assert!(draft.current(&app));
    params.group_by.clear();
    app.editor
        .command(
            "Ungroup",
            Command::UpdateSchedule {
                id,
                parameters: params,
            },
        )
        .unwrap();
    assert!(!draft.current(&app));
}

#[test]
fn configurable_summary_ui_paper_csv_parity_and_instance_bytes_unchanged() {
    use os_model::ScheduleGroupField::{Kind, Width};
    let (mut app, id) = saved(ScheduleCategory::All);
    let before = report(app.editor.document.model(), id).unwrap().0;
    let mut params = app.editor.document.model().schedules[&id]
        .parameters
        .clone();
    params.group_by = vec![Kind, Width];
    app.editor
        .command(
            "Group",
            Command::UpdateSchedule {
                id,
                parameters: params,
            },
        )
        .unwrap();
    assert_eq!(report(app.editor.document.model(), id).unwrap().0, before);
    let paper = paper_table(app.editor.document.model(), id).unwrap();
    let csv = quantity_report(app.editor.document.model(), id).unwrap();
    let decoded = parse(&csv.0);
    assert_eq!(decoded[0], paper.columns);
    assert_eq!(decoded[1..], paper.rows);
    assert_eq!(csv.2, 5);
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    let before_ui = app.editor.document.model().clone();
    let mut text = Vec::new();
    for frame in 0..12 {
        let events = if frame >= 3 {
            vec![
                egui::Event::PointerMoved(egui::pos2(400.0, 280.0)),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -120.0),
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        } else {
            vec![]
        };
        let output = ctx.run(
            egui::RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1800.0, 1400.0),
                )),
                ..Default::default()
            },
            |ctx| app.opening_schedule_window(ctx),
        );
        text.extend(output.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
            _ => None,
        }));
        if text.iter().any(|t| t == "Grand count") {
            for cell in paper.rows.iter().flatten().filter(|c| !c.is_empty()) {
                assert!(text.contains(cell), "UI missing {cell}");
            }
            assert_eq!(app.editor.document.model(), &before_ui);
            return;
        }
    }
    panic!("grouped summary not visible");
}

fn saved(category: ScheduleCategory) -> (DesktopApp, Id) {
    let (mut app, _, _) = super::super::tests::fixture();
    let schedule =
        os_model::Schedule::new("core.schedule", ScheduleParams::new("CSV report", category));
    let id = schedule.id();
    app.editor
        .command("Save schedule", Command::AddSchedule(schedule))
        .unwrap();
    app.opening_schedule.selected = Some(id);
    app.opening_schedule.session = Some(app.editor.document.session_id());
    (app, id)
}

// Independent small CSV reader for round-trip assertions (including embedded CRLF).
#[test]
fn project_units_fractional_groups_preserve_distinct_dimensions() {
    let (app, id) = saved(ScheduleCategory::All);
    let mut model = app.editor.document.model().clone();
    model
        .project
        .set_length_display(os_model::LengthDisplay::FeetInches)
        .unwrap();
    let mut rows = defined_rows(&model, None).unwrap();
    rows[0].width = 0.90001;
    rows[1].width = 0.90002;
    let mut definition = model.schedules[&id].parameters.clone();
    definition.group_by = vec![os_model::ScheduleGroupField::Width];
    let table = grouping::table_in(&rows, &definition, Units::project(&model));
    let labels = table.rows.iter().flatten().collect::<Vec<_>>();
    for v in ["0.90001 m", "0.90002 m"] {
        assert!(labels.iter().any(|s| s.contains(v)));
    }
}

#[test]
fn project_units_tables_convert_display_only_and_preserve_csv_bytes() {
    use os_model::{
        LengthDisplay, ScheduleCalculation, ScheduleColumnFormatting, ScheduleGroupField,
    };
    let (app, id) = saved(ScheduleCategory::All);
    let mut model = app.editor.document.model().clone();
    let params = &mut model.schedules.get_mut(&id).unwrap().parameters;
    params.columns = vec![
        ScheduleColumn::Name,
        ScheduleColumn::Width,
        ScheduleColumn::Height,
        ScheduleColumn::Sill,
    ];
    params.column_formatting.insert(
        ScheduleColumn::Width,
        ScheduleColumnFormatting {
            heading: Some("Clear width".into()),
            precision: Some(2),
            ..Default::default()
        },
    );
    let metric = report(&model, id).unwrap();
    let quantities = quantity_report(&model, id).unwrap();
    model
        .project
        .set_length_display(LengthDisplay::DecimalFeet)
        .unwrap();
    let table = paper_table(&model, id).unwrap();
    assert_eq!(table.columns[1], "Clear width (ft)");
    assert!(
        table
            .rows
            .iter()
            .any(|r| r[1] == "2.95" && r[2] == "6.890" && r[3] == "0.000")
    );
    assert!(
        table
            .rows
            .iter()
            .any(|r| r[1] == "3.94" && r[2] == "3.609" && r[3] == "2.953")
    );
    assert_eq!(report(&model, id).unwrap(), metric);
    assert_eq!(quantity_report(&model, id).unwrap(), quantities);
    let p = &mut model.schedules.get_mut(&id).unwrap().parameters;
    p.group_by = vec![ScheduleGroupField::Width];
    let grouped = quantity_report(&model, id).unwrap();
    model
        .project
        .set_length_display(LengthDisplay::Millimetres)
        .unwrap();
    assert_eq!(quantity_report(&model, id).unwrap(), grouped);
    let groups = paper_table(&model, id).unwrap();
    assert!(groups.rows.iter().flatten().any(|s| s == "Width (mm): 900"));
    model
        .schedules
        .get_mut(&id)
        .unwrap()
        .parameters
        .itemize_groups = true;
    model
        .schedules
        .get_mut(&id)
        .unwrap()
        .parameters
        .group_formatting[0]
        .header = true;
    let itemized = paper_table(&model, id).unwrap();
    assert!(
        itemized
            .rows
            .iter()
            .flatten()
            .any(|s| s == "Width (mm): 1200")
    );
    let p = &mut model.schedules.get_mut(&id).unwrap().parameters;
    p.itemize_groups = false;
    p.group_by = vec![ScheduleGroupField::Level];
    p.collapse_groups = true;
    p.column_formatting
        .get_mut(&ScheduleColumn::Width)
        .unwrap()
        .calculation = ScheduleCalculation::Range;
    model
        .project
        .set_length_display(LengthDisplay::Metres)
        .unwrap();
    let metric = collapsed_report_with_sources(&model, id, None).unwrap();
    model
        .project
        .set_length_display(LengthDisplay::FeetInches)
        .unwrap();
    assert_eq!(
        collapsed_report_with_sources(&model, id, None).unwrap(),
        metric
    );
    let collapsed = paper_table(&model, id).unwrap();
    let range = format!(
        "{} – {}",
        LengthDisplay::FeetInches.length(0.9),
        LengthDisplay::FeetInches.length(1.2)
    );
    assert!(collapsed.rows.iter().any(|r| r[1] == range));
    assert!(
        collapsed
            .rows
            .iter()
            .any(|r| r[0].contains(&range) && r[0].contains("Width (ft-in)"))
    );
}

#[test]
fn quantity_exact_variants_identity_legacy_filter_order_and_csv_parity() {
    let (app, id) = saved(ScheduleCategory::All);
    let mut model = app.editor.document.model().clone();
    let door = model
        .openings
        .values()
        .find(|o| matches!(o.parameters.definition, OpeningDefinition::Typed { .. }))
        .unwrap()
        .parameters
        .clone();
    let window = model
        .openings
        .values()
        .find(|o| matches!(o.parameters.definition, OpeningDefinition::Legacy { .. }))
        .unwrap()
        .parameters
        .clone();
    let original_type = model.opening_types.values().next().unwrap().clone();
    let other_type =
        os_model::OpeningType::new("core.opening_type", original_type.parameters.clone());
    let other_id = other_type.id();
    model.opening_types.insert(other_id, other_type);
    for (definition, width, height, sill) in [
        (door.definition.clone(), None, None, None),
        (door.definition.clone(), Some(0.90001), None, None),
        (door.definition.clone(), Some(0.90002), None, None),
        (door.definition.clone(), None, Some(2.10001), None),
        (
            OpeningDefinition::Typed { type_id: other_id },
            None,
            None,
            None,
        ),
        (window.definition.clone(), None, None, None),
        (
            OpeningDefinition::Legacy {
                kind: OpeningKind::Window,
                width: 1.2,
                height: 1.1,
                sill: 0.90001,
            },
            None,
            None,
            None,
        ),
        (
            OpeningDefinition::Legacy {
                kind: OpeningKind::Door,
                width: 1.2,
                height: 1.1,
                sill: 0.0,
            },
            None,
            None,
            None,
        ),
    ] {
        let mut params = door.clone();
        params.definition = definition;
        params.width_override = width;
        params.height_override = height;
        params.sill_override = sill;
        let opening = os_model::Opening::new("core.opening", params);
        model.openings.insert(opening.id(), opening);
    }
    let (baseline, _, count) = quantity_report(&model, id).unwrap();
    assert_eq!(count, 8);
    let parsed = parse(&baseline);
    assert_eq!(
        parsed
            .iter()
            .skip(1)
            .map(|r| r[6].parse::<usize>().unwrap())
            .sum::<usize>(),
        10
    );
    assert!(parsed.iter().any(|r| r[3] == "0.90001"));
    assert!(parsed.iter().any(|r| r[3] == "0.90002"));
    assert!(parsed.iter().any(|r| r[2] == "Legacy" && r[6] == "2"));
    for sort in ScheduleSort::ALL {
        model.schedules.get_mut(&id).unwrap().parameters.sort = sort;
        assert_eq!(quantity_report(&model, id).unwrap().0, baseline);
    }
    for category in [
        ScheduleCategory::Door,
        ScheduleCategory::Window,
        ScheduleCategory::All,
    ] {
        for threshold in [0.0, 1.0, 99.0] {
            let def = &mut model.schedules.get_mut(&id).unwrap().parameters;
            def.category = category;
            def.filters = vec![ScheduleFilter::Numeric {
                field: ScheduleNumericField::Width,
                operator: os_model::ScheduleNumericOperator::Greater,
                value: threshold,
            }];
            let rows = defined_rows(&model, Some(&model.schedules[&id].parameters)).unwrap();
            let groups = quantities(&rows);
            let (bytes, columns, count) = quantity_report(&model, id).unwrap();
            let parsed = parse(&bytes);
            assert_eq!(parsed[0], columns);
            assert_eq!(
                parsed[1..],
                groups.iter().map(QuantityRow::cells).collect::<Vec<_>>()
            );
            assert_eq!(
                groups.iter().map(|g| g.members.len()).sum::<usize>(),
                rows.len()
            );
            assert_eq!(count, groups.len());
            if threshold == 99.0 {
                assert_eq!(parsed.len(), 1);
            }
        }
    }
    assert!(quantity_report(&model, Id::new()).is_err());
    let (rooms, id) = saved(ScheduleCategory::RoomFinish);
    assert!(quantity_report(rooms.editor.document.model(), id).is_err());
}

#[test]
fn quantity_precision_escaping_history_reopen_and_replace() {
    let (mut app, id) = saved(ScheduleCategory::Door);
    let ty = app
        .editor
        .document
        .model()
        .opening_types
        .values()
        .next()
        .unwrap()
        .clone();
    let before = quantity_report(app.editor.document.model(), id).unwrap().0;
    let mut parameters = ty.parameters.clone();
    parameters.width = 0.90001;
    parameters.name = "=café, \"東京\"".into();
    app.editor
        .command(
            "Type edit",
            Command::UpdateOpeningType {
                id: ty.id(),
                parameters,
            },
        )
        .unwrap();
    let after = quantity_report(app.editor.document.model(), id).unwrap().0;
    let parsed = parse(&after);
    assert_eq!(parsed[0], QUANTITY_COLUMNS);
    assert_eq!(parsed[1][1], "'=café, \"東京\"");
    assert_eq!(parsed[1][3], "0.90001");
    assert_eq!(parsed[1][4], "2.100");
    app.editor.document.undo();
    assert_eq!(
        quantity_report(app.editor.document.model(), id).unwrap().0,
        before
    );
    app.editor.document.redo();
    assert_eq!(
        quantity_report(app.editor.document.model(), id).unwrap().0,
        after
    );
    let dir = tempfile::tempdir().unwrap();
    use os_storage::StorageBackend;
    let archive = dir.path().join("quantity.osb");
    os_storage::ZipJsonStorage
        .save(&app.editor.document, &archive)
        .unwrap();
    let restored = os_storage::ZipJsonStorage.open(&archive).unwrap();
    assert_eq!(quantity_report(restored.model(), id).unwrap().0, after);
    let mut draft = ExportDraft::with_kind(&app, id, ReportKind::Quantities).unwrap();
    draft.path = dir.path().join("quantity.csv").to_string_lossy().into();
    std::fs::write(&draft.path, b"old").unwrap();
    assert!(draft.write(&app).is_err());
    assert_eq!(std::fs::read(&draft.path).unwrap(), b"old");
    draft.replace = true;
    draft.write(&app).unwrap();
    assert_eq!(std::fs::read(&draft.path).unwrap(), after);
    draft.bytes = vec![0; MAX_BYTES + 1];
    assert!(draft.write(&app).is_err());
    assert_eq!(std::fs::read(&draft.path).unwrap(), after);
}

fn parse(bytes: &[u8]) -> Vec<Vec<String>> {
    let text = std::str::from_utf8(bytes).unwrap();
    assert!(!text.starts_with('\u{feff}'));
    let mut chars = text.chars().peekable();
    let mut quoted = false;
    let mut value = String::new();
    let mut row = Vec::new();
    let mut rows = Vec::new();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                value.push('"');
            }
            '"' => quoted = !quoted,
            ',' if !quoted => row.push(std::mem::take(&mut value)),
            '\r' if !quoted => {
                assert_eq!(chars.next(), Some('\n'));
                row.push(std::mem::take(&mut value));
                rows.push(std::mem::take(&mut row));
            }
            '\n' if !quoted => panic!("bare LF record"),
            _ => value.push(c),
        }
    }
    assert!(!quoted && value.is_empty() && row.is_empty());
    rows
}

#[test]
fn csv_escaping_unicode_and_formula_safety_only_changes_text() {
    let values = [
        "café 東京",
        "a,b",
        "a\"b",
        "a\r\nb\nc",
        "",
        "  =SUM(1,2)",
        "\t+1",
        "\u{2003}-2",
        "@cmd",
    ];
    let csv = values
        .iter()
        .map(|v| cell(v, true))
        .collect::<Vec<_>>()
        .join(",")
        + "\r\n";
    let rows = parse(csv.as_bytes());
    for (i, value) in values.iter().enumerate() {
        assert_eq!(
            rows[0][i],
            if i >= 5 {
                format!("'{value}")
            } else {
                value.to_string()
            }
        );
    }
    assert_eq!(cell("-1.250", false), "-1.250");
    assert_eq!(cell("  safe=1", true), "  safe=1");
}

#[test]
fn csv_saved_categories_match_report_filters_sort_columns_and_effective_values() {
    for category in [
        ScheduleCategory::Door,
        ScheduleCategory::Window,
        ScheduleCategory::All,
    ] {
        let (app, id) = saved(category);
        let mut model = app.editor.document.model().clone();
        let typed = model
            .openings
            .values_mut()
            .find(|o| matches!(o.parameters.definition, OpeningDefinition::Typed { .. }))
            .unwrap();
        typed.parameters.width_override = Some(1.123456);
        for sort in ScheduleSort::ALL {
            for filtered in [false, true] {
                let def = &mut model.schedules.get_mut(&id).unwrap().parameters;
                def.sort = sort;
                def.columns = vec![
                    ScheduleColumn::Id,
                    ScheduleColumn::Sill,
                    ScheduleColumn::Width,
                    ScheduleColumn::Name,
                    ScheduleColumn::Height,
                    ScheduleColumn::Type,
                ];
                def.filters = if filtered {
                    vec![ScheduleFilter::Numeric {
                        field: ScheduleNumericField::Width,
                        operator: os_model::ScheduleNumericOperator::Greater,
                        value: 1.15,
                    }]
                } else {
                    vec![]
                };
                let table = paper_table(&model, id).unwrap();
                let (bytes, columns, count) = report(&model, id).unwrap();
                let parsed = parse(&bytes);
                assert_eq!(parsed[0], columns);
                assert_eq!(&parsed[1..], table.rows);
                assert_eq!(count, table.rows.len());
                assert_eq!(&columns[1..3], ["Sill (m)", "Width (m)"]);
                assert_eq!(columns[4], "Height (m)");
                if !filtered && category != ScheduleCategory::Window {
                    assert!(parsed[1..].iter().any(|r| r[2] == "1.123"));
                }
                assert_eq!(
                    count,
                    if filtered {
                        usize::from(category != ScheduleCategory::Door)
                    } else if category == ScheduleCategory::All {
                        2
                    } else {
                        1
                    }
                );
            }
        }
    }
    let (app, id) = saved(ScheduleCategory::RoomFinish);
    let draft = ExportDraft::new(&app, id).unwrap();
    assert_eq!(draft.path, "room-finish-schedule.csv");
    assert_eq!(draft.rows, 0);
    assert_eq!(parse(&draft.bytes), vec![draft.columns]);
    assert!(ExportDraft::with_kind(&app, id, ReportKind::Quantities).is_err());
    assert!(report(app.editor.document.model(), Id::new()).is_err());
}

#[test]
fn csv_export_uses_committed_values_and_preserves_document_state() {
    for kind in [ReportKind::Instances, ReportKind::Quantities] {
        committed_values(kind);
    }
}

fn committed_values(kind: ReportKind) {
    let (mut app, id) = saved(ScheduleCategory::Door);
    let door = app
        .editor
        .document
        .model()
        .openings
        .values()
        .find(|o| matches!(o.parameters.definition, OpeningDefinition::Typed { .. }))
        .unwrap()
        .id();
    app.begin_schedule_cell(id, door, ScheduleNumericField::Width);
    app.opening_schedule.draft.as_mut().unwrap().value = "9.999".into();
    let before = app.editor.document.model().clone();
    let history = app.editor.document.history_stats();
    let dirty = app.editor.is_dirty();
    let temp = tempfile::tempdir().unwrap();
    let mut draft = ExportDraft::with_kind(&app, id, kind).unwrap();
    draft.path = temp.path().join("report.csv").to_string_lossy().into();
    draft.write(&app).unwrap();
    let rows = parse(&std::fs::read(&draft.path).unwrap());
    assert!(rows[1].iter().any(|c| c == "0.900"));
    assert!(!rows[1].iter().any(|c| c == "9.999"));
    assert_eq!(app.editor.document.model(), &before);
    assert_eq!(app.editor.document.history_stats(), history);
    assert_eq!(app.editor.is_dirty(), dirty);
}

#[test]
fn csv_stale_contexts_and_escape_or_close_never_write() {
    for kind in [ReportKind::Instances, ReportKind::Quantities] {
        stale_contexts(kind);
    }
}

fn stale_contexts(kind: ReportKind) {
    for change in 0..6 {
        let (mut app, id) = saved(ScheduleCategory::All);
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("cancel.csv");
        let mut draft = ExportDraft::with_kind(&app, id, kind).unwrap();
        draft.path = path.to_string_lossy().into();
        match change {
            0 => draft.session = Id::new(),
            1 => draft.revision += 1,
            2 => draft.definition.name = "different".into(),
            3 => app.opening_schedule.selected = None,
            4 => app.opening_schedule.open = false,
            _ => {}
        }
        if change < 5 {
            assert!(draft.write(&app).is_err());
        }
        app.opening_schedule.csv_export = Some(draft);
        let ctx = egui::Context::default();
        let _ = ctx.run(
            egui::RawInput {
                events: if change == 5 {
                    vec![egui::Event::Key {
                        key: egui::Key::Escape,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }]
                } else {
                    vec![]
                },
                ..Default::default()
            },
            |ctx| app.schedule_csv_window(ctx),
        );
        assert!(app.opening_schedule.csv_export.is_none());
        assert!(!path.exists());
    }
}

#[test]
fn csv_atomic_no_clobber_replace_and_failure_preserve_destinations() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("report.csv");
    write_report(&path, b"old\r\n", false).unwrap();
    assert!(write_report(&path, b"racing writer\r\n", false).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"old\r\n");
    write_report(&path, b"new\r\n", true).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"new\r\n");
    assert!(write_report(&path, &vec![0; MAX_BYTES + 1], true).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"new\r\n");
    let folder = dir.path().join("folder.csv");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("keep"), b"keep").unwrap();
    assert!(write_report(&folder, b"replacement", true).is_err());
    assert_eq!(std::fs::read(folder.join("keep")).unwrap(), b"keep");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    assert!(write_report(&dir.path().join("missing/report.csv"), b"x", false).is_err());
    assert!(csv_path("report.txt").is_err());
    assert!(csv_path("report.CSV").is_ok());
}

#[test]
fn csv_dialog_cancel_and_path_edits_clear_consent() {
    for kind in [ReportKind::Instances, ReportKind::Quantities] {
        dialog_cancel(kind);
    }
}

fn dialog_cancel(kind: ReportKind) {
    let (mut app, id) = saved(ScheduleCategory::All);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dialog.csv");
    std::fs::write(&path, b"original").unwrap();
    let mut draft = ExportDraft::with_kind(&app, id, kind).unwrap();
    draft.path = path.to_string_lossy().into();
    draft.replace = true;
    app.opening_schedule.csv_export = Some(draft);
    let ctx = egui::Context::default();
    let frame = |app: &mut DesktopApp, events| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 800.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| app.schedule_csv_window(ctx),
        )
    };
    let _ = frame(&mut app, vec![]);
    let output = frame(&mut app, vec![]);
    let text_position = |output: &egui::FullOutput, label: &str| {
        output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == label => {
                    Some(text.pos + egui::vec2(4.0, 5.0))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("Missing {label}"))
    };
    let click = |app: &mut DesktopApp, pos| {
        for pressed in [true, false] {
            let _ = frame(
                app,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
    };
    click(&mut app, text_position(&output, &path.to_string_lossy()));
    let _ = frame(&mut app, vec![egui::Event::Text("x".into())]);
    assert!(!app.opening_schedule.csv_export.as_ref().unwrap().replace);
    let output = frame(&mut app, vec![]);
    click(&mut app, text_position(&output, "Cancel"));
    assert!(app.opening_schedule.csv_export.is_none());
    assert_eq!(std::fs::read(path).unwrap(), b"original");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn csv_actions_offer_instances_for_saved_definitions_and_quantities_for_openings() {
    for category in [
        ScheduleCategory::Door,
        ScheduleCategory::Window,
        ScheduleCategory::All,
        ScheduleCategory::RoomFinish,
    ] {
        let (mut app, _) = saved(category);
        for live in [false, true] {
            if live {
                app.opening_schedule.selected = None;
            }
            let ctx = egui::Context::default();
            let output = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.schedule_csv_action(ui));
            });
            let visible = output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == "Export CSV"));
            assert_eq!(visible, !live);
            let quantities = output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == "Export quantity CSV"));
            assert_eq!(
                quantities,
                !live && category != ScheduleCategory::RoomFinish
            );
        }
    }
}

#[test]
fn quantity_summary_follows_instances_and_is_read_only_and_saved_only() {
    for category in [
        ScheduleCategory::Door,
        ScheduleCategory::Window,
        ScheduleCategory::All,
        ScheduleCategory::RoomFinish,
    ] {
        for live in [false, true] {
            let (mut app, _) = saved(category);
            if live {
                app.opening_schedule.selected = None;
            }
            let before = app.editor.document.model().clone();
            let history = app.editor.document.history_stats();
            let dirty = app.editor.is_dirty();
            let ctx = egui::Context::default();
            let mut output = None;
            for _ in 0..3 {
                output = Some(ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1600.0, 1200.0),
                        )),
                        ..Default::default()
                    },
                    |ctx| app.opening_schedule_window(ctx),
                ));
            }
            let output = output.unwrap();
            let position = |label: &str| {
                output.shapes.iter().find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == label => Some(text.pos.y),
                    _ => None,
                })
            };
            let summary = position("Quantity summary");
            assert_eq!(
                summary.is_some(),
                !live && category != ScheduleCategory::RoomFinish
            );
            if let Some(summary) = summary {
                let instance = if category == ScheduleCategory::Window {
                    "Schedule window"
                } else {
                    "Schedule door"
                };
                assert!(position(instance).unwrap() < summary);
            }
            assert_eq!(app.editor.document.model(), &before);
            assert_eq!(app.editor.document.history_stats(), history);
            assert_eq!(app.editor.is_dirty(), dirty);
        }
    }
}

#[test]
fn quantity_report_caps_encoded_output_and_escapes_line_breaks() {
    let (app, id) = saved(ScheduleCategory::Door);
    let model = app.editor.document.model();
    let mut rows = defined_rows(model, Some(&model.schedules[&id].parameters)).unwrap();
    // Exercise the encoder's bounds/quoting independently of model name validation.
    rows[0].type_name = "  @a,\"b\"\r\nc".into();
    let (bytes, _, _) = encode_quantities(&rows).unwrap();
    assert_eq!(parse(&bytes)[1][1], "'  @a,\"b\"\r\nc");
    rows[0].type_name = "x".repeat(MAX_BYTES);
    assert!(
        encode_quantities(&rows)
            .unwrap_err()
            .to_string()
            .contains("16 MiB")
    );
}

#[test]
fn room_finish_csv_uses_shared_phase_order_area_and_safe_text() {
    use os_model::{ElementLifecycle, PhaseFilter, SchedulePhase};
    let (app, first, id, _, _) = super::super::rooms::tests::fixture();
    let mut model = app.editor.document.model().clone();
    let second = *model.rooms.keys().find(|&&room| room != first).unwrap();
    let prior = model.existing_phase().unwrap();
    let target = model.latest_phase().unwrap();
    for (room, created_in) in [(first, target), (second, prior)] {
        model.element_lifecycles.insert(
            room,
            ElementLifecycle {
                created_in,
                demolished_in: None,
            },
        );
    }
    let p = &mut model.rooms.get_mut(&first).unwrap().parameters;
    p.name = "Zulu".into();
    p.floor_finish = Some("=Stone, \"A\"".into());
    let p = &mut model.rooms.get_mut(&second).unwrap().parameters;
    p.name = "Alpha".into();
    p.seed = os_core::Point2::new(-2., -2.);
    for (filter, sort, names) in [
        (
            PhaseFilter::ShowAll,
            ScheduleSort::Area,
            vec!["Zulu", "Alpha"],
        ),
        (
            PhaseFilter::ShowAll,
            ScheduleSort::Name,
            vec!["Alpha", "Zulu"],
        ),
        (
            PhaseFilter::ShowComplete,
            ScheduleSort::Name,
            vec!["Alpha", "Zulu"],
        ),
        (
            PhaseFilter::ShowExistingAndDemolished,
            ScheduleSort::Name,
            vec!["Alpha"],
        ),
        (
            PhaseFilter::ShowNewAndDemolished,
            ScheduleSort::Name,
            vec!["Zulu"],
        ),
        (PhaseFilter::ShowNew, ScheduleSort::Name, vec!["Zulu"]),
        (PhaseFilter::ShowExisting, ScheduleSort::Name, vec!["Alpha"]),
    ] {
        let def = &mut model.schedules.get_mut(&id).unwrap().parameters;
        def.phase = SchedulePhase::PhaseAware {
            target: Some(target),
            filter,
        };
        def.columns = vec![
            ScheduleColumn::Area,
            ScheduleColumn::Name,
            ScheduleColumn::FloorFinish,
        ];
        def.sort = sort;
        let table = instance_table(&model, id).unwrap();
        let (bytes, columns, count) = report(&model, id).unwrap();
        let decoded = parse(&bytes);
        assert_eq!(columns, table.columns);
        assert_eq!(decoded[0], columns);
        assert_eq!(count, names.len());
        assert_eq!(
            decoded[1..]
                .iter()
                .map(|r| r[1].as_str())
                .collect::<Vec<_>>(),
            names
        );
        let mut expected = table.rows;
        for row in &mut expected {
            if row[1] == "Zulu" {
                assert_eq!(row[0], "12.00");
                assert_eq!(row[2], "=Stone, \"A\"");
                row[2].insert(0, '\'');
            } else {
                assert!(row[0].is_empty());
            }
        }
        assert_eq!(decoded[1..], expected);
    }
}

#[test]
fn conditional_opening_cells_use_full_precision_and_first_matching_rule() {
    use os_model::ScheduleConditionalFormat;
    use os_render::sheet::PaperColor;
    let (mut app, id) = saved(ScheduleCategory::All);
    let model = app.editor.document.model();
    let doors = defined_rows(model, None).unwrap();
    let door = doors
        .iter()
        .find(|row| row.kind == OpeningKind::Door)
        .unwrap();
    let mut params = model.schedules[&id].parameters.clone();
    params.columns = vec![ScheduleColumn::Name, ScheduleColumn::Width];
    params.sort = ScheduleSort::Width;
    let red = [183, 35, 42];
    let blue = [20, 83, 142];
    for (background, value) in [(red, door.width - 0.0001), (blue, 0.0)] {
        params
            .conditional_formatting
            .push(ScheduleConditionalFormat {
                target: ScheduleColumn::Name,
                condition: ScheduleFilter::Numeric {
                    field: ScheduleNumericField::Width,
                    operator: os_model::ScheduleNumericOperator::Greater,
                    value,
                },
                background,
            });
    }
    let mut model = model.clone();
    model.schedules.get_mut(&id).unwrap().parameters = params.clone();
    let baseline = report(&model, id).unwrap().0;
    assert!(paper_table(&model, id).unwrap().cell_backgrounds.is_empty());
    params.conditional_format_on_sheets = true;
    model.schedules.get_mut(&id).unwrap().parameters = params;
    let table = paper_table(&model, id).unwrap();
    assert_eq!(table.cell_backgrounds.len(), 2);
    assert_eq!(
        table.cell_backgrounds[&(0, 0)],
        PaperColor {
            red: red[0],
            green: red[1],
            blue: red[2]
        }
    );
    assert_eq!(report(&model, id).unwrap().0, baseline);
    app.editor
        .command(
            "Set conditional rules",
            Command::UpdateSchedule {
                id,
                parameters: model.schedules[&id].parameters.clone(),
            },
        )
        .unwrap();
    assert_eq!(
        paper_table_for_editor(&app.editor, id)
            .unwrap()
            .cell_backgrounds,
        table.cell_backgrounds
    );
}

#[test]
fn conditional_room_cells_follow_collapsed_calculations_and_ignore_missing_measurements() {
    use os_model::{ScheduleCalculation, ScheduleColumnFormatting, ScheduleConditionalFormat};
    let (app, first, id, _, _) = super::super::rooms::tests::fixture();
    let mut model = app.editor.document.model().clone();
    let params = &mut model.schedules.get_mut(&id).unwrap().parameters;
    params.columns = vec![ScheduleColumn::Name, ScheduleColumn::Area];
    params.collapse_groups = true;
    params.conditional_format_on_sheets = true;
    params.column_formatting.insert(
        ScheduleColumn::Area,
        ScheduleColumnFormatting {
            calculation: ScheduleCalculation::Total,
            ..Default::default()
        },
    );
    params
        .conditional_formatting
        .push(ScheduleConditionalFormat {
            target: ScheduleColumn::Area,
            condition: ScheduleFilter::Numeric {
                field: ScheduleNumericField::Area,
                operator: os_model::ScheduleNumericOperator::Greater,
                value: 23.999,
            },
            background: [60, 112, 131],
        });
    let table = paper_table(&model, id).unwrap();
    assert_eq!(table.rows[0][1], "24.00");
    assert!(table.cell_backgrounds.contains_key(&(0, 1)));
    assert!(!table.cell_backgrounds.contains_key(&(0, 0)));
    let csv = collapsed_report_with_sources(&model, id, None).unwrap().0;
    model
        .schedules
        .get_mut(&id)
        .unwrap()
        .parameters
        .conditional_format_on_sheets = false;
    assert_eq!(
        collapsed_report_with_sources(&model, id, None).unwrap().0,
        csv
    );
    model
        .schedules
        .get_mut(&id)
        .unwrap()
        .parameters
        .conditional_format_on_sheets = true;

    model
        .rooms
        .get_mut(&first)
        .unwrap()
        .parameters
        .boundary_signature[0]
        .0 = Id::new().into();
    let table = paper_table(&model, id).unwrap();
    assert_eq!(table.rows[0][1], "12.00");
    assert!(table.cell_backgrounds.is_empty());
}

#[test]
fn custom_headings_and_precision_apply_to_itemized_and_collapsed_exports() {
    use os_model::{
        ScheduleCalculation, ScheduleColumnAlignment, ScheduleColumnFormatting, ScheduleGroupField,
    };
    let (app, _, id, _, _) = super::super::rooms::tests::fixture();
    let mut model = app.editor.document.model().clone();
    let p = &mut model.schedules.get_mut(&id).unwrap().parameters;
    p.columns = vec![ScheduleColumn::Area, ScheduleColumn::Count];
    p.group_by = vec![ScheduleGroupField::Level];
    p.itemize_groups = true;
    p.group_formatting[0].hide_subtotal = true;
    p.hide_grand_total = true;
    p.column_formatting.insert(
        ScheduleColumn::Area,
        ScheduleColumnFormatting {
            heading: Some("=Area, measured (m²)".into()),
            alignment: ScheduleColumnAlignment::Right,
            precision: Some(4),
            calculation: ScheduleCalculation::Total,
            ..Default::default()
        },
    );
    let table = paper_table(&model, id).unwrap();
    assert_eq!(table.columns, ["=Area, measured (m²)", "Count"]);
    assert_eq!(
        table.column_alignments,
        [
            ScheduleColumnAlignment::Right,
            ScheduleColumnAlignment::Left
        ]
    );
    assert_eq!(table.rows, [vec!["12.0000", "1"], vec!["12.0000", "1"]]);
    let exported = parse(&report(&model, id).unwrap().0);
    assert_eq!(exported[0], ["'=Area, measured (m²)", "Count"]);
    assert_eq!(exported[1..], table.rows);

    let p = &mut model.schedules.get_mut(&id).unwrap().parameters;
    p.itemize_groups = false;
    p.collapse_groups = true;
    let table = paper_table(&model, id).unwrap();
    assert_eq!(table.columns, ["=Area, measured (m²) · Total", "Count"]);
    assert_eq!(table.rows, [vec!["24.0000", "2"]]);
    let exported = parse(&collapsed_report_with_sources(&model, id, None).unwrap().0);
    assert_eq!(exported[0], ["'=Area, measured (m²) · Total", "Count"]);
    assert_eq!(exported[1..], table.rows);
}

#[test]
fn project_units_room_instances_groups_and_metric_exports() {
    use os_model::{LengthDisplay::*, ScheduleGroupField};
    let (app, _, id, _, _) = super::super::rooms::tests::fixture();
    let mut model = app.editor.document.model().clone();
    let p = &mut model.schedules.get_mut(&id).unwrap().parameters;
    p.columns = vec![ScheduleColumn::Area, ScheduleColumn::Perimeter];
    let csv = report(&model, id).unwrap();
    for (units, area, perimeter, value, length, total) in [
        (Metres, "m²", "m", "12.00", "14.00", "24.00"),
        (Millimetres, "m²", "mm", "12.00", "14000", "24.00"),
        (DecimalFeet, "ft²", "ft", "129.17", "45.93", "258.33"),
        (
            FeetInches,
            "ft²",
            "ft-in",
            "129.17",
            "45'-11 3/16\"",
            "258.33",
        ),
    ] {
        model.project.set_length_display(units).unwrap();
        let table = paper_table(&model, id).unwrap();
        assert_eq!(
            table.columns,
            [format!("Area ({area})"), format!("Perimeter ({perimeter})")]
        );
        assert_eq!(table.rows[0], [value, length]);
        assert_eq!(table.footer, [format!("Area subtotal: {total} {area}")]);
        assert_eq!(report(&model, id).unwrap(), csv);
    }
    model.project.set_length_display(Metres).unwrap();
    let p = &mut model.schedules.get_mut(&id).unwrap().parameters;
    p.group_by = vec![ScheduleGroupField::Name];
    let grouped = quantity_report(&model, id).unwrap();
    model.project.set_length_display(DecimalFeet).unwrap();
    let table = paper_table(&model, id).unwrap();
    assert!(
        table
            .columns
            .ends_with(&["Area (ft²)".into(), "Perimeter (ft)".into()])
    );
    assert!(
        table
            .rows
            .last()
            .unwrap()
            .ends_with(&["258.33".into(), "91.86".into()])
    );
    assert_eq!(quantity_report(&model, id).unwrap(), grouped);
    let p = &mut model.schedules.get_mut(&id).unwrap().parameters;
    p.itemize_groups = true;
    p.column_formatting
        .entry(ScheduleColumn::Area)
        .or_default()
        .precision = Some(1);
    let table = paper_table(&model, id).unwrap();
    assert!(table.rows.last().unwrap()[0].contains("Area: 258.3 ft²"));
}

#[test]
fn collapsed_room_column_calculations_and_mixed_overrides_match_paper_and_csv() {
    use os_core::Point2;
    use os_model::{
        ScheduleCalculation, ScheduleColumnFormatting, ScheduleGroupField, ScheduleMixedValues,
    };
    let (app, _, id, _, separator) = super::super::rooms::tests::fixture();
    let mut model = app.editor.document.model().clone();
    let boundary = &mut model
        .room_separation_lines
        .get_mut(&separator)
        .unwrap()
        .parameters;
    boundary.start.x = 3.0;
    boundary.end.x = 3.0;
    for entry in model.rooms.values_mut() {
        entry.parameters.name = "Office".into();
    }
    let p = &mut model.schedules.get_mut(&id).unwrap().parameters;
    p.columns = vec![
        ScheduleColumn::Name,
        ScheduleColumn::Number,
        ScheduleColumn::Area,
        ScheduleColumn::Perimeter,
        ScheduleColumn::Count,
    ];
    p.group_by = vec![ScheduleGroupField::Name];
    p.collapse_groups = true;
    p.mixed_values = ScheduleMixedValues::Custom("Mixed".into());
    p.column_formatting.insert(
        ScheduleColumn::Number,
        ScheduleColumnFormatting {
            mixed_values: Some(ScheduleMixedValues::Blank),
            ..Default::default()
        },
    );
    p.column_formatting.insert(
        ScheduleColumn::Area,
        ScheduleColumnFormatting {
            calculation: ScheduleCalculation::Total,
            ..Default::default()
        },
    );
    p.column_formatting.insert(
        ScheduleColumn::Perimeter,
        ScheduleColumnFormatting {
            calculation: ScheduleCalculation::Range,
            ..Default::default()
        },
    );
    let table = paper_table(&model, id).unwrap();
    assert_eq!(
        table.columns,
        [
            "Name",
            "Number",
            "Area (m²) · Total",
            "Perimeter (m) · Min–max",
            "Count"
        ]
    );
    assert_eq!(table.rows[0], ["Office", "", "24.00", "12.00 – 16.00", "2"]);
    assert_eq!(
        table.rows[1][0],
        "Subtotal · Name: Office · Count: 2 · Total Area (m²): 24.00 · Min–max Perimeter (m): 12.00 – 16.00"
    );
    assert_eq!(
        table.rows[2][0],
        "Grand total · Count: 2 · Total Area (m²): 24.00 · Min–max Perimeter (m): 12.00 – 16.00"
    );
    let collapsed = parse(&collapsed_report_with_sources(&model, id, None).unwrap().0);
    assert_eq!(collapsed[0], table.columns);
    assert_eq!(collapsed[1..], table.rows);
    let instances = parse(&report(&model, id).unwrap().0);
    assert_eq!(
        instances[0],
        ["Name", "Number", "Area (m²)", "Perimeter (m)", "Count"]
    );
    assert_ne!(instances[1][1], instances[2][1]);
    let page = os_render::sheet::append_schedule_table(
        os_render::sheet::SheetPage::new(390., 170., vec![]).unwrap(),
        os_render::sheet::PaperRect {
            min_mm: Point2::new(8., 8.),
            max_mm: Point2::new(382., 162.),
        },
        &table,
    )
    .unwrap();
    let pdf = String::from_utf8(page.to_pdf().unwrap()).unwrap();
    assert!(pdf.contains("<31322E303020962031362E3030> Tj"));
    model
        .project
        .set_length_display(os_model::LengthDisplay::DecimalFeet)
        .unwrap();
    let converted = paper_table(&model, id).unwrap();
    assert_eq!(
        converted.rows[0],
        ["Office", "", "258.33", "39.37 – 52.49", "2"]
    );
    assert!(converted.rows[2][0].contains("Total Area (ft²): 258.33"));
    assert_eq!(
        parse(&collapsed_report_with_sources(&model, id, None).unwrap().0),
        collapsed
    );
    let converted_page = os_render::sheet::append_schedule_table(
        os_render::sheet::SheetPage::new(390., 170., vec![]).unwrap(),
        os_render::sheet::PaperRect {
            min_mm: Point2::new(8., 8.),
            max_mm: Point2::new(382., 162.),
        },
        &converted,
    )
    .unwrap();
    let pdf = String::from_utf8(converted_page.to_pdf().unwrap()).unwrap();
    assert!(pdf.contains("<3235382E3333> Tj"));
    assert!(pdf.contains("4172656120286674B229"));
}

#[test]
fn collapsed_room_columns_preserve_shared_values_count_and_safe_csv() {
    use os_core::Point2;
    use os_model::{ScheduleGroupField, ScheduleMixedValues};
    let (app, _, id, _, _) = super::super::rooms::tests::fixture();
    let mut model = app.editor.document.model().clone();
    for entry in model.rooms.values_mut() {
        entry.parameters.name = "Office".into();
    }
    let p = &mut model.schedules.get_mut(&id).unwrap().parameters;
    p.columns = vec![
        ScheduleColumn::Name,
        ScheduleColumn::Number,
        ScheduleColumn::Area,
        ScheduleColumn::Count,
    ];
    p.group_by = vec![ScheduleGroupField::Name];
    p.group_formatting[0].header = true;
    p.group_formatting[0].hide_subtotal = true;
    p.hide_grand_total = true;
    p.collapse_groups = true;
    p.mixed_values = ScheduleMixedValues::Custom("=Mixed values".into());
    let table = paper_table(&model, id).unwrap();
    assert_eq!(
        table.rows,
        [
            vec!["Name: Office", "", "", ""],
            vec!["Office", "=Mixed values", "12.00", "2"],
        ]
    );
    assert_eq!(table.spanning_rows, [0].into());
    let report_rows = parse(&collapsed_report_with_sources(&model, id, None).unwrap().0);
    assert_eq!(report_rows[0], table.columns);
    assert_eq!(report_rows[2], ["Office", "'=Mixed values", "12.00", "2"]);
    let instances = parse(&report(&model, id).unwrap().0);
    assert_eq!(instances.len(), 3);
    assert!(instances[1..].iter().all(|row| row[3] == "1"));
    assert_ne!(instances[1][1], instances[2][1]);
    let page = os_render::sheet::append_schedule_table(
        os_render::sheet::SheetPage::new(280., 160., vec![]).unwrap(),
        os_render::sheet::PaperRect {
            min_mm: Point2::new(8., 8.),
            max_mm: Point2::new(272., 152.),
        },
        &table,
    )
    .unwrap();
    let pdf = String::from_utf8(page.to_pdf().unwrap()).unwrap();
    assert!(pdf.contains("<3D4D697865642076616C756573> Tj"));
}

#[test]
fn collapsed_openings_distinguish_exact_dimensions_and_same_name_identities() {
    use os_model::ScheduleMixedValues;
    let (app, id) = saved(ScheduleCategory::All);
    let model = app.editor.document.model();
    let mut definition = model.schedules[&id].parameters.clone();
    definition.collapse_groups = true;
    definition.columns = vec![
        ScheduleColumn::Type,
        ScheduleColumn::Host,
        ScheduleColumn::Width,
        ScheduleColumn::Level,
        ScheduleColumn::Count,
    ];
    let mut rows = defined_rows(model, Some(&definition)).unwrap();
    rows[0].width = 0.90001;
    rows[1].width = 0.90002;
    let name = rows[0].type_name.clone();
    rows[1].type_name = name;
    rows[1].type_id = Some(Id::new());
    rows[1].host = Id::new();
    let sorted = grouping::ordered(&rows, Some(&definition));
    let groups = collapsed::openings(&sorted, &definition);
    let [collapsed::CollapsedRow::Values { cells, members }] = &groups[..] else {
        panic!("expected a single group without grouping keys");
    };
    assert_eq!(&cells[..3], ["<varies>", "<varies>", "<varies>"]);
    assert_eq!(cells[3], rows[0].level_name);
    assert_eq!(cells[4], "2");
    assert_eq!(members.len(), 2);
    definition.mixed_values = ScheduleMixedValues::Blank;
    let groups = collapsed::openings(&sorted, &definition);
    let [collapsed::CollapsedRow::Values { cells, .. }] = &groups[..] else {
        panic!("expected a single group");
    };
    assert_eq!(&cells[..3], ["", "", ""]);
    assert!(collapsed::openings(&[], &definition).is_empty());

    use os_model::{ScheduleCalculation, ScheduleColumnFormatting};
    definition.column_formatting.insert(
        ScheduleColumn::Width,
        ScheduleColumnFormatting {
            calculation: ScheduleCalculation::Total,
            ..Default::default()
        },
    );
    definition
        .columns
        .extend([ScheduleColumn::Height, ScheduleColumn::Sill]);
    definition.column_formatting.insert(
        ScheduleColumn::Height,
        ScheduleColumnFormatting {
            calculation: ScheduleCalculation::Minimum,
            ..Default::default()
        },
    );
    definition.column_formatting.insert(
        ScheduleColumn::Sill,
        ScheduleColumnFormatting {
            calculation: ScheduleCalculation::Maximum,
            ..Default::default()
        },
    );
    rows[0].width = 0.9004;
    rows[1].width = 0.9004;
    rows[0].height = 1.1234;
    rows[1].height = 2.0;
    rows[0].sill = 0.0;
    rows[1].sill = 0.5678;
    let sorted = grouping::ordered(&rows, Some(&definition));
    let groups = collapsed::openings(&sorted, &definition);
    let [collapsed::CollapsedRow::Values { cells, .. }] = &groups[..] else {
        panic!("expected one collapsed group");
    };
    assert_eq!(cells[2], "1.801");
    assert_eq!(cells[5..], ["1.123", "0.568"]);
    assert_eq!(
        calculations::value(
            &[&None::<f64>, &None],
            ScheduleColumn::Area,
            ScheduleCalculation::Total,
            |row, _| *row,
            None,
        ),
        None,
    );
    assert_eq!(
        calculations::value(
            &[&None, &Some(3.126)],
            ScheduleColumn::Area,
            ScheduleCalculation::Range,
            |row, _| *row,
            None,
        ),
        Some("3.13 – 3.13".into()),
    );
}

#[test]
fn itemized_room_groups_keep_instance_columns_and_order_in_paper_pdf_and_csv() {
    use os_core::Point2;
    use os_model::ScheduleGroupField::Name;
    let (app, first, id, _, _) = super::super::rooms::tests::fixture();
    let mut model = app.editor.document.model().clone();
    for (room, entry) in &mut model.rooms {
        entry.parameters.name = if *room == first { "Office" } else { "Storage" }.into();
    }
    let p = &mut model.schedules.get_mut(&id).unwrap().parameters;
    p.columns = vec![ScheduleColumn::Name, ScheduleColumn::Area];
    p.group_by = vec![Name];
    p.group_descending[0] = true;
    p.group_formatting[0].header = true;
    p.group_formatting[0].blank_line = true;
    p.itemize_groups = true;
    let table = paper_table(&model, id).unwrap();
    assert_eq!(table.columns, ["Name", "Area (m²)"]);
    assert_eq!(
        table.rows,
        [
            vec!["Name: Storage", ""],
            vec!["Storage", "12.00"],
            vec!["Subtotal · Name: Storage · Count: 1 · Area: 12.00 m²", ""],
            vec!["", ""],
            vec!["Name: Office", ""],
            vec!["Office", "12.00"],
            vec!["Subtotal · Name: Office · Count: 1 · Area: 12.00 m²", ""],
            vec!["Grand total · Count: 2 · Area: 24.00 m²", ""],
        ]
    );
    assert_eq!(table.spanning_rows, [0, 2, 3, 4, 6, 7].into());
    let instance_csv = parse(&report(&model, id).unwrap().0);
    assert_eq!(instance_csv[0], table.columns);
    assert_eq!(
        instance_csv[1..],
        [vec!["Storage", "12.00"], vec!["Office", "12.00"]]
    );
    assert_eq!(parse(&quantity_report(&model, id).unwrap().0)[0][0], "Row");
    let page = os_render::sheet::append_schedule_table(
        os_render::sheet::SheetPage::new(300., 160., vec![]).unwrap(),
        os_render::sheet::PaperRect {
            min_mm: Point2::new(8., 8.),
            max_mm: Point2::new(292., 152.),
        },
        &table,
    )
    .unwrap();
    let pdf = String::from_utf8(page.to_pdf().unwrap()).unwrap();
    assert!(pdf.contains("<4E616D653A2053746F72616765> Tj"));
    assert!(pdf.find("<53746F72616765> Tj").unwrap() < pdf.find("<4F6666696365> Tj").unwrap());
}

#[test]
fn itemized_openings_paper_and_csv_preserve_hosted_instances_and_group_direction() {
    use os_model::ScheduleGroupField::Kind;
    let (app, id) = saved(ScheduleCategory::All);
    let mut model = app.editor.document.model().clone();
    let p = &mut model.schedules.get_mut(&id).unwrap().parameters;
    p.columns = vec![ScheduleColumn::Name, ScheduleColumn::Level];
    p.group_by = vec![Kind];
    p.group_descending[0] = true;
    p.group_formatting[0].header = true;
    p.group_formatting[0].hide_subtotal = true;
    p.hide_grand_total = true;
    p.itemize_groups = true;
    let table = paper_table(&model, id).unwrap();
    assert_eq!(table.rows.len(), 4);
    assert_eq!(table.rows[0], ["Kind: Window", ""]);
    assert_eq!(table.rows[1][0], "Schedule window");
    assert_eq!(table.rows[2], ["Kind: Door", ""]);
    assert_eq!(table.rows[3][0], "Schedule door");
    assert_eq!(
        parse(&report(&model, id).unwrap().0)[1..],
        [table.rows[1].clone(), table.rows[3].clone()]
    );
}

#[test]
fn formatted_room_groups_keep_headers_spacing_and_hidden_totals_on_paper_and_csv() {
    use os_core::Point2;
    use os_model::ScheduleGroupField::{EnclosureStatus, Name};
    let (app, first, id, _, _) = super::super::rooms::tests::fixture();
    let mut model = app.editor.document.model().clone();
    for (room, entry) in &mut model.rooms {
        entry.parameters.name = if *room == first { "Office" } else { "Storage" }.into();
    }
    let instances = report(&model, id).unwrap().0;
    let p = &mut model.schedules.get_mut(&id).unwrap().parameters;
    p.group_by = vec![Name, EnclosureStatus];
    p.group_formatting[0].header = true;
    p.group_formatting[0].hide_subtotal = true;
    p.group_formatting[0].blank_line = true;
    p.hide_grand_total = true;
    let table = paper_table(&model, id).unwrap();
    assert_eq!(
        table.rows,
        [
            vec!["Header", "Office", "", "", "", ""],
            vec!["Group", "Office", "Enclosed", "1", "12.00", "14.00"],
            vec!["", "", "", "", "", ""],
            vec!["Header", "Storage", "", "", "", ""],
            vec!["Group", "Storage", "Enclosed", "1", "12.00", "14.00"],
        ]
    );
    let grouped = parse(&quantity_report(&model, id).unwrap().0);
    assert_eq!(grouped[0], table.columns);
    assert_eq!(grouped[1..], table.rows);
    assert_eq!(report(&model, id).unwrap().0, instances);

    let page = os_render::sheet::append_schedule_table(
        os_render::sheet::SheetPage::new(350., 200., vec![]).unwrap(),
        os_render::sheet::PaperRect {
            min_mm: Point2::new(8., 8.),
            max_mm: Point2::new(342., 192.),
        },
        &table,
    )
    .unwrap();
    let pdf = String::from_utf8(page.to_pdf().unwrap()).unwrap();
    assert_eq!(pdf.matches("<486561646572> Tj").count(), 2);
    assert!(!pdf.contains("<537562746F74616C> Tj"));
    assert!(!pdf.contains("<4772616E6420746F74616C> Tj"));
}

#[test]
fn four_room_group_keys_share_nested_subtotals_between_sheet_pdf_and_csv() {
    use os_core::Point2;
    use os_model::ScheduleGroupField::{CeilingFinish, FloorFinish, Name, WallFinish};

    let (app, first, id, _, _) = super::super::rooms::tests::fixture();
    let mut model = app.editor.document.model().clone();
    for (room, entry) in &mut model.rooms {
        let p = &mut entry.parameters;
        p.name = "Office".into();
        p.floor_finish = Some("F1".into());
        p.wall_finish = Some(if *room == first { "W1" } else { "W2" }.into());
        p.ceiling_finish = Some("C1".into());
    }
    let instances = report(&model, id).unwrap().0;
    let p = &mut model.schedules.get_mut(&id).unwrap().parameters;
    p.group_by = vec![Name, FloorFinish, WallFinish, CeilingFinish];
    p.group_descending = [false, false, true, false];
    let table = paper_table(&model, id).unwrap();
    assert_eq!(table.columns.len(), 8);
    assert_eq!(
        table.rows,
        [
            vec![
                "Group",
                "Office",
                "F1 [code]",
                "W2 [code]",
                "C1 [code]",
                "1",
                "12.00",
                "14.00"
            ],
            vec![
                "Subtotal",
                "Office",
                "F1 [code]",
                "W2 [code]",
                "",
                "1",
                "12.00",
                "14.00"
            ],
            vec![
                "Group",
                "Office",
                "F1 [code]",
                "W1 [code]",
                "C1 [code]",
                "1",
                "12.00",
                "14.00"
            ],
            vec![
                "Subtotal",
                "Office",
                "F1 [code]",
                "W1 [code]",
                "",
                "1",
                "12.00",
                "14.00"
            ],
            vec![
                "Subtotal",
                "Office",
                "F1 [code]",
                "",
                "",
                "2",
                "24.00",
                "28.00"
            ],
            vec!["Subtotal", "Office", "", "", "", "2", "24.00", "28.00"],
            vec!["Grand total", "", "", "", "", "2", "24.00", "28.00"],
        ]
    );
    let grouped = parse(&quantity_report(&model, id).unwrap().0);
    assert_eq!(grouped[0], table.columns);
    assert_eq!(grouped[1..], table.rows);
    assert_eq!(report(&model, id).unwrap().0, instances);
    let page = os_render::sheet::append_schedule_table(
        os_render::sheet::SheetPage::new(380., 200., vec![]).unwrap(),
        os_render::sheet::PaperRect {
            min_mm: Point2::new(8., 8.),
            max_mm: Point2::new(372., 192.),
        },
        &table,
    )
    .unwrap();
    let pdf = String::from_utf8(page.to_pdf().unwrap()).unwrap();
    assert_eq!(pdf.matches("<537562746F74616C> Tj").count(), 4);
    assert!(
        pdf.find("<5732205B636F64655D> Tj").unwrap() < pdf.find("<5731205B636F64655D> Tj").unwrap()
    );
}

#[test]
fn schedule_sort_directions_report_room_instances_and_groups_independently() {
    use os_model::ScheduleGroupField::Name;
    let (app, first, id, _, _) = super::super::rooms::tests::fixture();
    let mut model = app.editor.document.model().clone();
    let second = *model.rooms.keys().find(|&&room| room != first).unwrap();
    model.rooms.get_mut(&first).unwrap().parameters.name = "Office".into();
    let storage = &mut model.rooms.get_mut(&second).unwrap().parameters;
    storage.name = "Storage".into();
    storage.boundary_signature[0].0 = Id::new().into();
    let p = &mut model.schedules.get_mut(&id).unwrap().parameters;
    p.columns = vec![ScheduleColumn::Name, ScheduleColumn::Area];
    p.sort = ScheduleSort::Name;
    p.sort_descending = true;
    let table = paper_table(&model, id).unwrap();
    assert_eq!(table.rows, [vec!["Storage", ""], vec!["Office", "12.00"]]);
    assert_eq!(parse(&report(&model, id).unwrap().0)[1..], table.rows);

    let p = &mut model.schedules.get_mut(&id).unwrap().parameters;
    p.sort = ScheduleSort::Area;
    p.group_by = vec![Name];
    p.group_descending = [true, false, false, false];
    assert_eq!(
        instance_table(&model, id).unwrap().rows,
        [vec!["Office", "12.00"], vec!["Storage", ""]]
    );
    let table = paper_table(&model, id).unwrap();
    assert_eq!(table.rows[0][1], "Storage");
    assert_eq!(table.rows[1][1], "Office");
    assert_eq!(
        parse(&quantity_report(&model, id).unwrap().0)[1..],
        table.rows
    );
}

#[test]
fn room_finish_grouped_csv_matches_sheet_and_preserves_instance_csv() {
    use os_core::Point2;
    use os_model::{ScheduleGroupField, ScheduleTextField, ScheduleTextOperator};
    let (app, first, id, _, _) = super::super::rooms::tests::fixture();
    let mut model = app.editor.document.model().clone();
    let second = *model.rooms.keys().find(|&&room| room != first).unwrap();
    for (room, name) in [(first, "Office"), (second, "Storage")] {
        model.rooms.get_mut(&room).unwrap().parameters.name = name.into();
    }
    model
        .rooms
        .get_mut(&second)
        .unwrap()
        .parameters
        .boundary_signature[0]
        .0 = Id::new().into();
    let instances = report(&model, id).unwrap().0;
    let definition = &mut model.schedules.get_mut(&id).unwrap().parameters;
    definition.group_by = vec![
        ScheduleGroupField::Name,
        ScheduleGroupField::EnclosureStatus,
    ];
    let table = paper_table(&model, id).unwrap();
    assert_eq!(
        table.columns,
        [
            "Row",
            "Name",
            "Enclosure status",
            "Count",
            "Area (m²)",
            "Perimeter (m)"
        ]
    );
    assert_eq!(
        table.rows[0],
        ["Group", "Office", "Enclosed", "1", "12.00", "14.00"]
    );
    assert_eq!(
        table.rows[1],
        ["Subtotal", "Office", "", "1", "12.00", "14.00"]
    );
    assert_eq!(table.rows[2][3..], ["1", "", ""]);
    assert_eq!(table.rows[3], ["Subtotal", "Storage", "", "1", "", ""]);
    assert_eq!(
        table.rows[4],
        ["Grand total", "", "", "2", "12.00", "14.00"]
    );
    let grouped = parse(&quantity_report(&model, id).unwrap().0);
    assert_eq!(grouped[0], table.columns);
    assert_eq!(grouped[1..], table.rows);
    assert_eq!(report(&model, id).unwrap().0, instances);

    let page = os_render::sheet::append_schedule_table(
        os_render::sheet::SheetPage::new(350., 200., vec![]).unwrap(),
        os_render::sheet::PaperRect {
            min_mm: Point2::new(8., 8.),
            max_mm: Point2::new(342., 192.),
        },
        &table,
    )
    .unwrap();
    let pdf = String::from_utf8(page.to_pdf().unwrap()).unwrap();
    for hex in ["4772616E6420746F74616C", "31322E3030", "31342E3030"] {
        assert!(pdf.contains(&format!("<{hex}> Tj")));
    }

    let definition = &mut model.schedules.get_mut(&id).unwrap().parameters;
    definition.filters.push(ScheduleFilter::Text {
        field: ScheduleTextField::Name,
        operator: ScheduleTextOperator::Equals,
        value: "Storage".into(),
    });
    let table = paper_table(&model, id).unwrap();
    assert_eq!(table.rows[2], ["Grand total", "", "", "1", "", ""]);
    assert_eq!(
        parse(&quantity_report(&model, id).unwrap().0)[1..],
        table.rows
    );

    let ScheduleFilter::Text { value, .. } =
        &mut model.schedules.get_mut(&id).unwrap().parameters.filters[0]
    else {
        unreachable!();
    };
    *value = "No matching room".into();
    let table = paper_table(&model, id).unwrap();
    assert_eq!(table.rows, [vec!["Grand total", "", "", "0", "", ""]]);
    assert_eq!(
        parse(&quantity_report(&model, id).unwrap().0)[1..],
        table.rows
    );
}

#[test]
fn room_finish_csv_shares_analytic_semicircle_measurements_with_paper() {
    use os_core::Point2;
    use os_model::{Room, RoomSeparationLine, RoomSeparationLineParams, Wall, WallPath};
    let (app, first, id, _, _) = super::super::rooms::tests::fixture();
    let mut model = app.editor.document.model().clone();
    let center = Point2::new(20., 0.);
    let arc = WallPath::CircularArc {
        center,
        radius: 2.5,
        start_angle_rad: 0.,
        signed_sweep_rad: std::f64::consts::PI,
    };
    let level = model.rooms[&first].parameters.level;
    let mut wall = crate::default_wall(level);
    wall.path = arc;
    let wall = Wall::new(os_walls::WALL_TYPE, wall);
    model.walls.insert(wall.id(), wall);
    for (start, end) in [(arc.end(), center), (center, arc.start())] {
        let line = RoomSeparationLine::new(
            "core.room_separation_line",
            RoomSeparationLineParams { level, start, end },
        );
        model.room_separation_lines.insert(line.id(), line);
    }
    let mut room = model.rooms[&first].parameters.clone();
    room.name = "Apse".into();
    room.number = "301".into();
    room.seed = Point2::new(20., 1.);
    let faces =
        os_geometry::rooms::derive_path_faces(&model.room_boundary_paths(level).unwrap()).unwrap();
    let face = faces.assign_seed(room.seed).unwrap();
    assert_ne!(format!("{:.2}", face.polygon_area_m2.unwrap()), "9.82");
    assert!((face.perimeter_m - (2.5 * std::f64::consts::PI + 5.)).abs() < 2e-6);
    room.boundary_signature = face.key.host_signature();
    let room = Room::new("core.room", room);
    model.rooms.insert(room.id(), room);
    model.schedules.get_mut(&id).unwrap().parameters.columns = vec![
        ScheduleColumn::Name,
        ScheduleColumn::Area,
        ScheduleColumn::Perimeter,
    ];
    let params = &mut model.schedules.get_mut(&id).unwrap().parameters;
    params.sort = ScheduleSort::Perimeter;
    params.filters.push(os_model::ScheduleFilter::Numeric {
        field: os_model::ScheduleNumericField::Perimeter,
        operator: os_model::ScheduleNumericOperator::Less,
        value: 12.854,
    });
    let table = instance_table(&model, id).unwrap();
    assert_eq!(table.rows.len(), 1);
    let decoded = parse(&report(&model, id).unwrap().0);
    assert_eq!(decoded[1..], table.rows);
    assert_eq!(decoded[0][2], "Perimeter (m)");
    assert_eq!(decoded[1], ["Apse", "9.82", "12.85"]);
    let page = os_render::sheet::append_schedule_table(
        os_render::sheet::SheetPage::new(280., 200., vec![]).unwrap(),
        os_render::sheet::PaperRect {
            min_mm: Point2::new(8., 8.),
            max_mm: Point2::new(272., 192.),
        },
        &table,
    )
    .unwrap();
    let pdf = String::from_utf8(page.to_pdf().unwrap()).unwrap();
    assert!(pdf.contains("<31322E3835> Tj"));
}

#[test]
fn nested_linked_schedule_acceptance_shared_outputs_and_fail_closed_sources() {
    use os_core::Point2;
    use os_model::{
        ElementLifecycle, PhaseFilter, ProjectLink, ProjectLinkParams, Schedule, ScheduleFilter,
        ScheduleGroupField, SchedulePhase,
    };
    use os_render::sheet::{PaperRect, SheetPage, append_schedule_table};
    fn attach(
        owner: &mut crate::Editor,
        source: &Model,
        path: &str,
        digest: String,
        phase: Id,
        attachment: bool,
    ) {
        let link = ProjectLink::new(
            "core.project_link",
            ProjectLinkParams {
                relative_path: path.into(),
                source_project: source.project.id(),
                source_sha256: digest,
                // Both edges compose beyond drawing bounds; schedules need no geometry transform.
                translation: [600_000., 0., 0.],
                yaw: 0.,
                room_bounding: false,
                room_level_map: Default::default(),
                phase_map: [(owner.document.model().latest_phase().unwrap(), phase)].into(),
            },
        );
        let id = link.id();
        owner
            .document
            .execute(
                "Acceptance attachment",
                vec![
                    Command::AddProjectLink(link),
                    Command::SetProjectLinkAttachment { id, attachment },
                ],
            )
            .unwrap();
    }
    fn settle(app: &mut DesktopApp) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            app.sync_project_links();
            if !app.restoring_project_links() {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "nested source restore timed out"
            );
            std::thread::yield_now();
        }
    }
    fn pdf(table: &os_render::sheet::PaperTable) -> Vec<u8> {
        append_schedule_table(
            SheetPage::new(1200., 600., vec![]).unwrap(),
            PaperRect {
                min_mm: Point2::new(5., 5.),
                max_mm: Point2::new(1195., 595.),
            },
            table,
        )
        .unwrap()
        .to_pdf()
        .unwrap()
    }
    let dir = tempfile::tempdir().unwrap();
    let leaf_path = dir.path().join("leaf.osb");
    let parent_path = dir.path().join("parent.osb");
    let host_path = dir.path().join("host.osb");
    let (mut leaf, _, _) = crate::opening_schedule::tests::fixture();
    let mut model = leaf.editor.document.model().clone();
    let leaf_phase = model.latest_phase().unwrap();
    let future = os_model::new_phase("Leaf future", 2);
    let future_id = future.id();
    model.phases.insert(future_id, future);
    let mut leaf_ids = Vec::new();
    for opening in model.openings.values_mut() {
        let kind = leaf
            .editor
            .document
            .model()
            .resolve_opening(&opening.parameters)
            .unwrap()
            .kind;
        opening.parameters.name = if kind == OpeningKind::Door {
            "Nested leaf door"
        } else {
            "Nested leaf window"
        }
        .into();
        leaf_ids.push(opening.id());
        model.element_lifecycles.insert(
            opening.id(),
            ElementLifecycle {
                created_in: leaf_phase,
                demolished_in: (kind == OpeningKind::Window).then_some(future_id),
            },
        );
    }
    leaf.editor.document = os_document::Document::from_model(model).unwrap();
    leaf.editor.save(&leaf_path).unwrap();
    let leaf_bytes = std::fs::read(&leaf_path).unwrap();
    let mut parent = crate::Editor::new().unwrap();
    attach(
        &mut parent,
        leaf.editor.document.model(),
        "leaf.osb",
        os_model::sha256(&leaf_bytes),
        leaf_phase,
        true,
    );
    attach(
        &mut parent,
        leaf.editor.document.model(),
        "missing-overlay.osb",
        "0".repeat(64),
        leaf_phase,
        false,
    );
    parent.save(&parent_path).unwrap();
    let parent_bytes = std::fs::read(&parent_path).unwrap();
    let (mut app, host_only) = saved(ScheduleCategory::All);
    let target = app.editor.document.model().latest_phase().unwrap();
    for _ in 0..2 {
        attach(
            &mut app.editor,
            parent.document.model(),
            "parent.osb",
            os_model::sha256(&parent_bytes),
            parent.document.model().latest_phase().unwrap(),
            true,
        );
    }
    let mut definition = ScheduleParams::new("Nested acceptance", ScheduleCategory::All);
    definition.include_project_links = true;
    definition.columns = vec![
        ScheduleColumn::Name,
        ScheduleColumn::Source,
        ScheduleColumn::Id,
        ScheduleColumn::CreatedIn,
        ScheduleColumn::DemolishedIn,
    ];
    definition.sort = ScheduleSort::Name;
    definition.phase = SchedulePhase::PhaseAware {
        target: Some(target),
        filter: PhaseFilter::ShowComplete,
    };
    definition.filters = vec![ScheduleFilter::CreatedIn { phase: target }];
    let schedule = Schedule::new("core.schedule", definition.clone());
    let id = schedule.id();
    app.editor
        .command("Nested acceptance schedule", Command::AddSchedule(schedule))
        .unwrap();
    app.editor.save(&host_path).unwrap();
    app.opened_path = Some(host_path.clone());
    settle(&mut app);
    let host_bytes = report_with_sources(app.editor.document.model(), host_only, Some(&app.editor))
        .unwrap()
        .0;
    assert_eq!(parse(&host_bytes).len(), 3);
    let rows = schedule_rows(
        app.editor.document.model(),
        Some(&definition),
        Some(&app.editor),
    )
    .unwrap();
    let linked = rows
        .iter()
        .filter(|row| row.source_project == Some(leaf.editor.document.model().project.id()))
        .collect::<Vec<_>>();
    assert_eq!(
        linked.len(),
        4,
        "two placements each contain the leaf door and window"
    );
    assert_eq!(rows.iter().filter(|row| row.instance.is_some()).count(), 4);
    assert!(
        linked
            .iter()
            .all(|row| row.instance.is_some() && row.created_in == leaf_phase)
    );
    let labels = linked
        .iter()
        .map(|row| row.source.clone())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(labels.len(), 2);
    assert!(
        labels
            .iter()
            .all(|label| label.contains("parent.osb") && label.contains("leaf.osb"))
    );
    for source_id in leaf_ids {
        let placed = linked
            .iter()
            .filter(|row| row.id == source_id)
            .collect::<Vec<_>>();
        assert_eq!(placed.len(), 2);
        assert_ne!(placed[0].instance, placed[1].instance);
        assert_ne!(placed[0].source, placed[1].source);
    }
    let table = paper_table_for_editor(&app.editor, id).unwrap();
    let instances =
        report_with_sources(app.editor.document.model(), id, Some(&app.editor)).unwrap();
    assert_eq!(parse(&instances.0)[0], table.columns);
    assert_eq!(parse(&instances.0)[1..], table.rows);
    let page = String::from_utf8(pdf(&table)).unwrap();
    for name in ["Nested leaf door", "Nested leaf window"] {
        let hex = name.bytes().map(|b| format!("{b:02X}")).collect::<String>();
        assert!(page.contains(&format!("<{hex}> Tj")), "{name}");
    }
    assert_eq!(
        quantity_report_with_sources(app.editor.document.model(), id, Some(&app.editor))
            .unwrap()
            .0,
        encode_quantities(&rows).unwrap().0
    );
    definition.group_by = vec![ScheduleGroupField::Kind];
    app.editor
        .command(
            "Group nested acceptance",
            Command::UpdateSchedule {
                id,
                parameters: definition.clone(),
            },
        )
        .unwrap();
    let grouped = paper_table_for_editor(&app.editor, id).unwrap();
    assert_eq!(
        grouped.rows,
        [
            ["Group", "Kind: Door", "3"],
            ["Group", "Kind: Window", "3"],
            ["Grand count", "", "6"],
        ]
    );
    assert_eq!(
        parse(
            &quantity_report_with_sources(app.editor.document.model(), id, Some(&app.editor))
                .unwrap()
                .0
        )[1..],
        grouped.rows
    );
    assert!(pdf(&grouped).starts_with(b"%PDF"));
    assert_eq!(
        report_with_sources(app.editor.document.model(), id, Some(&app.editor))
            .unwrap()
            .0,
        instances.0
    );
    app.opening_schedule.open = true;
    app.opening_schedule.selected = Some(id);
    app.opening_schedule.session = Some(app.editor.document.session_id());
    let before = app.editor.document.model().clone();
    let history = app.editor.document.history_stats();
    let selected = app.selected;
    let ctx = egui::Context::default();
    crate::theme::apply(&ctx);
    let mut click = None;
    let mut read_only_labels = 0;
    for frame in 0..4 {
        let events = if frame >= 2 {
            let pos = click.expect("leaf schedule name must be visible for read-only click");
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: frame == 2,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        } else {
            vec![]
        };
        let output = ctx.run(
            egui::RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1800., 1400.),
                )),
                ..Default::default()
            },
            |ctx| app.opening_schedule_window(ctx),
        );
        if frame == 1 {
            for shape in &output.shapes {
                if let egui::Shape::Text(text) = &shape.shape {
                    if text.galley.job.text == "Read-only" {
                        read_only_labels += 1;
                    }
                    if text.galley.job.text == "Nested leaf door" {
                        click = Some(text.pos + text.galley.size() * 0.5);
                    }
                }
            }
        }
    }
    assert!(read_only_labels >= 2);
    assert!(app.opening_schedule.draft.is_none());
    assert!(app.opening_schedule.text_draft.is_none());
    assert_eq!(app.editor.document.model(), &before);
    assert_eq!(app.editor.document.history_stats(), history);
    assert_eq!(app.selected, selected);
    app.editor.save(&host_path).unwrap();
    app.editor.open(&host_path).unwrap();
    settle(&mut app);
    assert_eq!(
        report_with_sources(app.editor.document.model(), id, Some(&app.editor))
            .unwrap()
            .0,
        instances.0
    );
    let paths: Vec<_> = app
        .editor
        .schedule_link_choices()
        .into_iter()
        .filter(|choice| choice.path.len() == 2)
        .collect();
    assert_eq!(paths.len(), 2);
    assert!(paths.iter().all(|choice| !choice.unavailable));
    let mut scoped = definition.clone();
    scoped.name = "Scoped nested schedule".into();
    scoped.excluded_project_links.insert(paths[0].path.clone());
    let scoped_schedule = Schedule::new("core.schedule", scoped.clone());
    let scoped_id = scoped_schedule.id();
    app.editor
        .command("Add scoped schedule", Command::AddSchedule(scoped_schedule))
        .unwrap();
    let scoped_report = |app: &DesktopApp| {
        report_with_sources(app.editor.document.model(), scoped_id, Some(&app.editor))
    };
    let scoped_instances = scoped_report(&app).unwrap().0;
    let scoped_rows = parse(&scoped_instances);
    assert_eq!(
        scoped_rows.len(),
        5,
        "header, two host rows, one linked door and window"
    );
    assert!(
        scoped_rows
            .iter()
            .skip(1)
            .all(|row| row[1] != paths[0].label)
    );
    assert_eq!(
        scoped_rows
            .iter()
            .filter(|row| row[1] == paths[1].label)
            .count(),
        2
    );
    assert_eq!(
        paper_table_for_editor(&app.editor, scoped_id)
            .unwrap()
            .rows
            .last()
            .unwrap(),
        &["Grand count", "", "4"]
    );
    assert_eq!(
        report_with_sources(app.editor.document.model(), id, Some(&app.editor))
            .unwrap()
            .0,
        instances.0,
    );
    app.editor.save(&host_path).unwrap();
    app.editor.open(&host_path).unwrap();
    settle(&mut app);
    assert_eq!(scoped_report(&app).unwrap().0, scoped_instances);
    for changed_digest in [false, true] {
        if changed_digest {
            leaf.editor
                .command(
                    "Change leaf archive",
                    Command::RenameProject("Changed leaf".into()),
                )
                .unwrap();
            leaf.editor.save(&leaf_path).unwrap();
        } else {
            std::fs::remove_file(&leaf_path).unwrap();
        }
        app.editor.open(&host_path).unwrap();
        settle(&mut app);
        assert!(
            schedule_rows(
                app.editor.document.model(),
                Some(&definition),
                Some(&app.editor)
            )
            .is_err()
        );
        assert!(report_with_sources(app.editor.document.model(), id, Some(&app.editor)).is_err());
        assert!(
            quantity_report_with_sources(app.editor.document.model(), id, Some(&app.editor))
                .is_err()
        );
        let issue = paper_table_for_editor(&app.editor, id)
            .err()
            .expect("Incomplete linked paper table must fail")
            .to_string();
        assert!(
            issue.contains("parent.osb") && issue.contains("leaf.osb"),
            "{issue}"
        );
        let expected = if changed_digest {
            "digest changed"
        } else {
            "Cannot resolve"
        };
        assert!(issue.contains(expected), "{issue}");
        assert_eq!(
            report_with_sources(app.editor.document.model(), host_only, Some(&app.editor))
                .unwrap()
                .0,
            host_bytes
        );
        assert!(pdf(&paper_table_for_editor(&app.editor, host_only).unwrap()).starts_with(b"%PDF"));
        assert!(
            scoped_report(&app).is_err(),
            "included broken sibling must still block"
        );
        assert!(
            app.editor
                .schedule_link_choices()
                .iter()
                .filter(|choice| choice.path.len() == 2)
                .all(|choice| choice.unavailable)
        );
        let mut neither = scoped.clone();
        neither
            .excluded_project_links
            .insert(paths[1].path[..1].to_vec());
        app.editor
            .command(
                "Exclude second root and its tree",
                Command::UpdateSchedule {
                    id: scoped_id,
                    parameters: neither,
                },
            )
            .unwrap();
        let available_only = parse(&scoped_report(&app).unwrap().0);
        assert_eq!(available_only.len(), 3);
        assert!(available_only.iter().skip(1).all(|row| row[1] == "Host"));
        let complete_table = paper_table_for_editor(&app.editor, scoped_id).unwrap();
        assert_eq!(
            complete_table.rows.last().unwrap(),
            &["Grand count", "", "2"]
        );
        assert!(pdf(&complete_table).starts_with(b"%PDF"));
        let quantities =
            quantity_report_with_sources(app.editor.document.model(), scoped_id, Some(&app.editor))
                .unwrap();
        assert_eq!(parse(&quantities.0)[1..], complete_table.rows);
        app.editor.undo().unwrap();
        assert!(scoped_report(&app).is_err());
        std::fs::write(&leaf_path, &leaf_bytes).unwrap();
    }
    assert_eq!(std::fs::read(&parent_path).unwrap(), parent_bytes);
    std::fs::remove_file(&parent_path).unwrap();
    app.editor.open(&host_path).unwrap();
    settle(&mut app);
    assert!(scoped_report(&app).is_err());
    scoped.excluded_project_links = paths.iter().map(|choice| vec![choice.path[0]]).collect();
    app.editor
        .command(
            "Exclude unavailable roots",
            Command::UpdateSchedule {
                id: scoped_id,
                parameters: scoped,
            },
        )
        .unwrap();
    assert_eq!(parse(&scoped_report(&app).unwrap().0).len(), 3);
    assert!(report_with_sources(app.editor.document.model(), id, Some(&app.editor)).is_err());
    std::fs::write(&parent_path, &parent_bytes).unwrap();
    assert_eq!(std::fs::read(leaf_path).unwrap(), leaf_bytes);
}
