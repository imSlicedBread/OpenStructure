use super::*;

#[test]
fn group_headers_and_blank_lines_have_no_instance_action() {
    use os_model::ScheduleGroupField::{Kind, Width};
    let (app, _, _) = super::super::tests::fixture();
    let rows = super::super::rows(app.editor.document.model()).unwrap();
    let mut definition = ScheduleParams::new("Formatted openings", ScheduleCategory::All);
    definition.group_by = vec![Kind, Width];
    definition.group_formatting[0].header = true;
    definition.group_formatting[0].hide_subtotal = true;
    definition.group_formatting[0].blank_line = true;
    definition.hide_grand_total = true;
    let sorted = ordered(&rows, Some(&definition));
    let summary = summary_rows(&sorted, &definition);
    assert_eq!(
        summary
            .iter()
            .map(|row| row.cells[0].as_str())
            .collect::<Vec<_>>(),
        ["Header", "Group", "", "Header", "Group"]
    );
    assert_eq!(summary[0].cells, ["Header", "Kind: Door", "", ""]);
    assert_eq!(summary[2].cells, ["", "", "", ""]);
    for index in [0, 2, 3] {
        assert!(summary[index].members.is_none());
    }
    for index in [1, 4] {
        assert_eq!(summary[index].members.unwrap().len(), 1);
    }
    assert!(summary_rows(&[], &definition).is_empty());
}

#[test]
fn descending_opening_sort_keeps_missing_marks_and_phases_last() {
    let (app, _, _) = super::super::tests::fixture();
    let mut rows = super::super::rows(app.editor.document.model()).unwrap();
    let mut blank = rows[0].clone();
    blank.id = Id::new();
    blank.mark.clear();
    blank.demolished_order = None;
    rows[0].mark = "A".into();
    rows[0].demolished_order = Some(10);
    rows[1].mark = "B".into();
    rows[1].demolished_order = Some(20);
    let expected = [rows[1].id, rows[0].id, blank.id];
    rows.push(blank);
    let mut definition = ScheduleParams::new("Descending", ScheduleCategory::All);
    definition.sort_descending = true;
    for key in [ScheduleSort::Mark, ScheduleSort::DemolishedIn] {
        definition.sort = key;
        sort_rows(&mut rows, &definition);
        assert_eq!(rows.iter().map(|row| row.id).collect::<Vec<_>>(), expected);
    }
}

#[test]
fn two_group_keys_can_sort_in_opposite_directions_without_reversing_ties() {
    use os_model::ScheduleGroupField::{Kind, Width};
    let (app, _, _) = super::super::tests::fixture();
    let mut rows = super::super::rows(app.editor.document.model()).unwrap();
    let door = rows
        .iter_mut()
        .find(|row| row.kind == OpeningKind::Door)
        .unwrap();
    door.width = 0.9;
    let mut wide = door.clone();
    wide.id = Id::new();
    wide.width = 1.0;
    let mut equal = wide.clone();
    equal.id = Id::new();
    let ties = [wide.id, equal.id];
    rows.extend([wide, equal]);
    let mut definition = ScheduleParams::new("Mixed directions", ScheduleCategory::All);
    definition.group_by = vec![Kind, Width];
    definition.group_descending = [true, false, false, false];
    let result = table(&rows, &definition);
    assert_eq!(result.rows[0][1], "Kind: Window");
    assert_eq!(result.rows[2][2], "Width (m): 0.900");
    assert_eq!(result.rows[3][2], "Width (m): 1.000");
    definition.group_descending = [false, true, false, false];
    let result = table(&rows, &definition);
    assert_eq!(
        result.rows[0],
        ["Group", "Kind: Door", "Width (m): 1.000", "2"]
    );
    assert_eq!(result.rows[1][2], "Width (m): 0.900");
    let order = ordered(&rows, Some(&definition));
    assert_eq!([order[0].id, order[1].id], ties);
}

#[test]
fn nearby_heights_sills_and_equal_zero_are_exact_and_distinguishable() {
    let (app, _, _) = super::super::tests::fixture();
    let mut rows = super::super::rows(app.editor.document.model()).unwrap();
    rows[1].height = rows[0].height + 0.00001;
    rows[0].sill = 0.90001;
    rows[1].sill = 0.90002;
    let mut definition = ScheduleParams::new("Precise", ScheduleCategory::All);
    for key in [ScheduleGroupField::Height, ScheduleGroupField::Sill] {
        definition.group_by = vec![key];
        let result = table(&rows, &definition);
        assert_eq!(result.rows.len(), 3);
        assert_ne!(result.rows[0][1], result.rows[1][1]);
    }
    rows[0].sill = -0.0;
    rows[1].sill = 0.0;
    assert_eq!(
        table(&rows, &definition).rows[0],
        ["Group", "Sill (m): 0.000", "2"]
    );
}

#[test]
fn selected_keys_exact_values_identity_legacy_and_stable_order() {
    let (app, _, _) = super::super::tests::fixture();
    let mut rows = super::super::rows(app.editor.document.model()).unwrap();
    let mut variant = rows[0].clone();
    variant.id = Id::new();
    variant.width = 0.90001;
    let mut same_name = variant.clone();
    same_name.id = Id::new();
    same_name.type_id = Some(Id::new());
    let mut legacy = rows[0].clone();
    legacy.id = Id::new();
    legacy.type_id = None;
    let mut legacy_variant = legacy.clone();
    legacy_variant.id = Id::new();
    legacy_variant.width = 0.90002;
    rows.extend([variant, same_name, legacy, legacy_variant]);
    let mut definition = ScheduleParams::new("Counts", ScheduleCategory::All);
    definition.group_by = vec![ScheduleGroupField::Type];
    let result = table(&rows, &definition);
    assert_eq!(result.rows.len(), 5);
    assert_eq!(result.rows[0], ["Group", "Type: Legacy Door", "2"]);
    assert_eq!(result.rows[1], ["Group", "Type: Legacy Window", "1"]);
    assert_eq!(result.rows.last().unwrap(), &["Grand count", "", "6"]);
    definition.group_by = vec![ScheduleGroupField::Type, ScheduleGroupField::Width];
    let result = table(&rows, &definition);
    assert_eq!(result.rows.iter().filter(|r| r[0] == "Group").count(), 6);
    assert_eq!(result.rows.iter().filter(|r| r[0] == "Subtotal").count(), 4);
    assert!(result.rows.iter().any(|r| r[2] == "Width (m): 0.90001"));
    assert!(result.rows.iter().any(|r| r[2] == "Width (m): 0.90002"));
    let subtotal: usize = result
        .rows
        .iter()
        .filter(|r| r[0] == "Subtotal")
        .map(|r| r[3].parse::<usize>().unwrap())
        .sum();
    assert_eq!(subtotal, rows.len());
    let mut reversed = rows.clone();
    reversed.reverse();
    assert_eq!(table(&reversed, &definition).rows, result.rows);
    definition.group_by = vec![ScheduleGroupField::Kind];
    let order = ordered(&rows, Some(&definition));
    assert_eq!(
        order
            .iter()
            .filter(|r| r.kind == OpeningKind::Door)
            .map(|r| r.id)
            .collect::<Vec<_>>(),
        rows.iter()
            .filter(|r| r.kind == OpeningKind::Door)
            .map(|r| r.id)
            .collect::<Vec<_>>()
    );
    definition.group_by = vec![ScheduleGroupField::Width];
    assert_eq!(
        table(&rows, &definition)
            .rows
            .iter()
            .filter(|r| r[0] == "Group")
            .count(),
        4
    );
    definition.group_by = vec![ScheduleGroupField::Level, ScheduleGroupField::Kind];
    assert_eq!(table(&rows, &definition).rows.len(), 4);
    assert_eq!(
        table(&[], &definition).rows,
        vec![vec!["Grand count", "", "", "0"]]
    );
}

#[test]
fn filtered_committed_rows_and_paper_pdf_share_counts_and_report_overflow() {
    let (app, _, _) = super::super::tests::fixture();
    let mut model = app.editor.document.model().clone();
    let mut definition = ScheduleParams::new("Grouped", ScheduleCategory::All);
    definition.group_by = vec![ScheduleGroupField::Kind, ScheduleGroupField::Width];
    definition.filters.push(ScheduleFilter::Numeric {
        field: ScheduleNumericField::Width,
        operator: os_model::ScheduleNumericOperator::Less,
        value: 1.0,
    });
    let schedule = os_model::Schedule::new("core.schedule", definition.clone());
    let id = schedule.id();
    model.schedules.insert(id, schedule);
    let rows = defined_rows(&model, Some(&definition)).unwrap();
    assert_eq!(rows.len(), 1);
    let summary = table(&rows, &definition);
    let paper = paper_table(&model, id).unwrap();
    assert_eq!(summary.columns, paper.columns);
    assert_eq!(summary.rows, paper.rows);
    use os_render::sheet::{PaperRect, SheetPage, append_schedule_table};
    let page = SheetPage::new(1000.0, 1000.0, vec![]).unwrap();
    let rect = PaperRect {
        min_mm: os_core::Point2::new(0.0, 0.0),
        max_mm: os_core::Point2::new(900.0, 900.0),
    };
    let pdf = String::from_utf8(
        append_schedule_table(page.clone(), rect, &paper)
            .unwrap()
            .to_pdf()
            .unwrap(),
    )
    .unwrap();
    for cell in paper.rows.iter().flatten().filter(|c| !c.is_empty()) {
        let hex = cell
            .as_bytes()
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<String>();
        assert!(pdf.contains(&format!("<{hex}> Tj")), "missing PDF {cell}");
    }
    let short = PaperRect {
        max_mm: os_core::Point2::new(900.0, 20.0),
        ..rect
    };
    assert!(
        append_schedule_table(page.clone(), short, &paper)
            .unwrap_err()
            .to_string()
            .contains("row overflow")
    );
    let narrow = PaperRect {
        max_mm: os_core::Point2::new(20.0, 900.0),
        ..rect
    };
    assert!(
        append_schedule_table(page, narrow, &paper)
            .unwrap_err()
            .to_string()
            .contains("overflow")
    );
}

#[test]
fn grouped_schedule_row_actions_select_filtered_independent_members_both_dpis() {
    use os_core::Point2;
    use std::collections::BTreeSet;
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut app, door, _) = super::super::tests::fixture();
        let plan = app
            .editor
            .create_floor_plan("Ground plan", app.active_level)
            .unwrap();
        let mut model = app.editor.document.model().clone();
        let window = *model.openings.keys().find(|&&id| id != door).unwrap();
        let base = model.openings[&door].parameters.clone();
        model.plan_hidden_openings.insert(plan, [door].into());

        let upper = os_model::Level::new(
            "core.level",
            os_model::LevelParams {
                name: "Upper".into(),
                elevation: 6.,
                building: model.levels[&app.active_level].parameters.building,
            },
        );
        let upper_level = upper.id();
        model.levels.insert(upper_level, upper);
        let mut add_door = |level, y, width| {
            let mut wall = crate::default_wall(level);
            wall.path = os_model::WallPath::Straight {
                start: Point2::new(0., y),
                end: Point2::new(8., y),
            };
            let wall = os_model::Wall::new(os_walls::WALL_TYPE, wall);
            let host = wall.id();
            model.walls.insert(host, wall);
            let mut params = base.clone();
            params.host = host;
            params.width_override = Some(width);
            let instance = os_model::Opening::new("core.opening", params);
            let id = instance.id();
            model.openings.insert(id, instance);
            (host, id)
        };
        let (_, upstairs) = add_door(upper_level, 0., 1.);
        let (group_wall, grouped) = add_door(app.active_level, 3., 0.9);
        let (_, excluded) = add_door(app.active_level, 6., 1.6);
        let (definition, members) = os_model::GroupDefinitionParams::capture_wall_assembly(
            &model,
            &[group_wall].into(),
            plan,
            "Grouped door",
        )
        .unwrap();
        let definition = os_model::GroupDefinition::create(definition);
        let instance = os_model::GroupInstance::from_members(definition.id(), members);
        model.group_definitions.insert(definition.id(), definition);
        model.group_instances.insert(instance.id(), instance);

        let mut params = ScheduleParams::new("Filtered openings", ScheduleCategory::All);
        params.columns = vec![ScheduleColumn::Name];
        params.group_by = vec![ScheduleGroupField::Kind, ScheduleGroupField::Width];
        params.filters.push(ScheduleFilter::Numeric {
            field: ScheduleNumericField::Width,
            operator: os_model::ScheduleNumericOperator::Less,
            value: 1.5,
        });
        let schedule = os_model::Schedule::new("core.schedule", params);
        let schedule_id = schedule.id();
        model.schedules.insert(schedule_id, schedule);
        app.editor.document = os_document::Document::from_model(model.clone()).unwrap();
        app.opening_schedule.session = Some(app.editor.document.session_id());
        app.opening_schedule.selected = Some(schedule_id);
        app.focus_plan(Some(plan));
        app.plans.canvas_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size));
        let screen_origin = app
            .plans
            .test_screen_point(plan, Point2::default())
            .unwrap();
        let history = app.editor.document.history_stats();
        let revision = app.editor.document.revision();

        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let frame = |app: &mut DesktopApp, events| {
            let mut input = egui::RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(scale);
            ctx.run(input, |ctx| app.opening_schedule_window(ctx))
        };
        let mut saw_action_header = false;
        for (label, qualifier, count, expected) in [
            ("Group", "Width (m): 0.900", "2", BTreeSet::from([door])),
            (
                "Subtotal",
                "Kind: Door",
                "3",
                BTreeSet::from([door, upstairs]),
            ),
            (
                "Grand count",
                "",
                "4",
                BTreeSet::from([door, upstairs, window]),
            ),
        ] {
            let mut button = None;
            for _ in 0..20 {
                frame(&mut app, vec![]);
                let output = frame(&mut app, vec![]);
                let text: Vec<_> = output
                    .shapes
                    .iter()
                    .filter_map(|shape| {
                        let egui::Shape::Text(t) = &shape.shape else {
                            return None;
                        };
                        let center = egui::Rect::from_min_size(t.pos, t.galley.size()).center();
                        shape
                            .clip_rect
                            .contains(center)
                            .then_some((t.galley.job.text.as_str(), center))
                    })
                    .collect();
                let on_row = |wanted: &str, y: f32| {
                    text.iter()
                        .find(|(s, p)| *s == wanted && (p.y - y).abs() < 5.)
                        .map(|(_, p)| *p)
                };
                saw_action_header |= text
                    .iter()
                    .any(|(s, p)| *s == "Count" && on_row("Action", p.y).is_some());
                button = text.iter().filter(|(s, _)| *s == label).find_map(|(_, p)| {
                    if (!qualifier.is_empty() && on_row(qualifier, p.y).is_none())
                        || on_row(count, p.y).is_none()
                    {
                        return None;
                    }
                    on_row("Select instances", p.y)
                });
                if button.is_some() {
                    break;
                }
                let pointer = text
                    .iter()
                    .find(|(s, _)| {
                        matches!(
                            *s,
                            "Edit name"
                                | "Openings"
                                | "Select instances"
                                | "Grouped quantity summary"
                        )
                    })
                    .map(|(_, p)| *p)
                    .expect("scrollable schedule content");
                frame(
                    &mut app,
                    vec![
                        egui::Event::PointerMoved(pointer),
                        egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: egui::vec2(0., -45.),
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                );
                // Let smooth scrolling settle before measuring the next row.
                for _ in 0..12 {
                    frame(&mut app, vec![]);
                }
            }
            let pos = button.unwrap_or_else(|| {
                panic!("missing {label} {qualifier} action at {scale} DPI scale")
            });
            for pressed in [true, false] {
                frame(
                    &mut app,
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
            assert_eq!(app.selected_ids, expected, "{label} {qualifier}");
            assert!(!app.selected_ids.contains(&grouped) && !app.selected_ids.contains(&excluded));
            assert_eq!(app.plans.active, Some(plan));
            assert_eq!(app.active_level, model.walls[&base.host].parameters.level);
            assert_eq!(
                app.plans.test_screen_point(plan, Point2::default()),
                Some(screen_origin)
            );
            assert_eq!(app.editor.document.model(), &model);
            assert_eq!(app.editor.document.history_stats(), history);
            assert_eq!(app.editor.document.revision(), revision);
        }
        assert!(
            saw_action_header,
            "grouped summary must label its Action column"
        );
    }
}

#[test]
fn default_quantity_action_selects_exact_type_and_effective_dimensions_both_dpis() {
    use os_core::Point2;
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut app, door, ty) = super::super::tests::fixture();
        let level = app.active_level;
        let plan = app.editor.create_floor_plan("Ground", level).unwrap();
        let mut model = app.editor.document.model().clone();
        model.plan_hidden_openings.insert(plan, [door].into());
        let base = model.openings[&door].parameters.clone();
        let upper = os_model::Level::new(
            "core.level",
            os_model::LevelParams {
                name: "Upper".into(),
                elevation: 3.,
                building: model.levels[&level].parameters.building,
            },
        );
        let upper_level = upper.id();
        model.levels.insert(upper_level, upper);
        let wall = os_model::Wall::new(os_walls::WALL_TYPE, crate::default_wall(upper_level));
        let upper_wall = wall.id();
        model.walls.insert(upper_wall, wall);
        let other = os_model::OpeningType::new(
            "core.opening_type",
            model.opening_types[&ty].parameters.clone(),
        );
        let other_type = other.id();
        model.opening_types.insert(other_type, other);

        let mut add = |host, offset, type_id, width_override| {
            let mut params = base.clone();
            params.host = host;
            params.offset = offset;
            params.definition = OpeningDefinition::Typed { type_id };
            params.width_override = width_override;
            let opening = os_model::Opening::new("core.opening", params);
            let id = opening.id();
            model.openings.insert(id, opening);
            id
        };
        // A pin equal to the type default belongs in the inherited door's row.
        let upstairs = add(upper_wall, 1., ty, Some(0.9));
        let lookalike = add(base.host, 3., other_type, None);
        let near_width = add(base.host, 7., ty, Some(0.90001));

        let definition = ScheduleParams::new("Default quantities", ScheduleCategory::Door);
        assert!(definition.group_by.is_empty());
        let schedule = os_model::Schedule::new("core.schedule", definition);
        let schedule_id = schedule.id();
        model.schedules.insert(schedule_id, schedule);
        app.editor.document = os_document::Document::from_model(model.clone()).unwrap();
        app.opening_schedule.session = Some(app.editor.document.session_id());
        app.opening_schedule.selected = Some(schedule_id);
        app.focus_plan(Some(plan));
        app.plans.canvas_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size));
        let screen_origin = app
            .plans
            .test_screen_point(plan, Point2::default())
            .unwrap();
        let history = app.editor.document.history_stats();
        let revision = app.editor.document.revision();

        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let frame = |app: &mut DesktopApp, events| {
            let mut input = egui::RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(scale);
            ctx.run(input, |ctx| app.opening_schedule_window(ctx))
        };
        let type_label = ty.to_string();
        let mut button = None;
        frame(&mut app, vec![]);
        for _ in 0..20 {
            let output = frame(&mut app, vec![]);
            let text: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|s| {
                    let egui::Shape::Text(t) = &s.shape else {
                        return None;
                    };
                    let pos = egui::Rect::from_min_size(t.pos, t.galley.size()).center();
                    Some((t.galley.job.text.as_str(), pos, s.clip_rect.contains(pos)))
                })
                .collect();
            button = text.iter().find_map(|&(label, pos, visible)| {
                (visible
                    && label == "Select instances"
                    && [type_label.as_str(), "0.900", "2"].iter().all(|wanted| {
                        text.iter().any(|&(cell, cell_pos, _)| {
                            cell == *wanted && (cell_pos.y - pos.y).abs() < 5.
                        })
                    }))
                .then_some(pos)
            });
            if button.is_some() {
                break;
            }
            let pointer = text
                .iter()
                .find(|&&(label, _, visible)| {
                    visible
                        && matches!(
                            label,
                            "Edit name" | "Openings" | "Quantity summary" | "Select instances"
                        )
                })
                .map(|&(_, pos, _)| pos)
                .expect("visible schedule scroll area");
            frame(
                &mut app,
                vec![
                    egui::Event::PointerMoved(pointer),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0., -55.),
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            for _ in 0..12 {
                frame(&mut app, vec![]);
            }
        }
        let pos = button.expect("Select instances on the 0.900 m row with two matching doors");
        for pressed in [true, false] {
            frame(
                &mut app,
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
        assert_eq!(app.selected_ids, [door, upstairs].into());
        assert!(!app.selected_ids.contains(&lookalike) && !app.selected_ids.contains(&near_width));
        assert_eq!(app.opening_schedule.selected, Some(schedule_id));
        assert_eq!(app.plans.active, Some(plan));
        assert_eq!(app.active_level, level);
        assert_eq!(
            app.plans.test_screen_point(plan, Point2::default()),
            Some(screen_origin)
        );
        assert_eq!(app.editor.document.model(), &model);
        assert_eq!(app.editor.document.revision(), revision);
        assert_eq!(app.editor.document.history_stats(), history);
    }
}

#[test]
fn repeated_link_placements_count_together_and_colliding_host_ids_stay_separate() {
    let (app, _, _) = super::super::tests::fixture();
    let host = super::super::rows(app.editor.document.model())
        .unwrap()
        .remove(0);
    let mut linked = host.clone();
    linked.source_project = Some(Id::new());
    linked.instance = Some(Id::new());
    let mut repeated = linked.clone();
    repeated.instance = Some(Id::new());
    let rows = [host, linked, repeated];
    let counts = quantities(&rows);
    assert_eq!(counts.len(), 2);
    assert_eq!(counts[1].members.len(), 2);
    assert_ne!(counts[0].cells()[2], counts[1].cells()[2]);
    let mut definition = ScheduleParams::new("Counts", ScheduleCategory::All);
    definition.group_by = vec![ScheduleGroupField::Type];
    let groups = table(&rows, &definition);
    assert_eq!(groups.rows.len(), 3);
    assert_ne!(groups.rows[0][1], groups.rows[1][1]);
    assert_eq!(groups.rows[1][2], "2");
}
