use super::*;
mod filters;
mod phases;

#[test]
fn grouping_controls_choose_swap_remove_and_switch_to_room_keys() {
    use os_model::ScheduleGroupField::{Kind, Width};
    for (size, scale) in [
        (egui::vec2(1280.0, 800.0), 1.0),
        (egui::vec2(1000.0, 650.0), 1.5),
    ] {
        let (mut app, _, _) = super::super::tests::fixture();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        app.begin_definition(Some(ScheduleCategory::All));
        click(&mut app, &ctx, size, scale, "Group Kind");
        click(&mut app, &ctx, size, scale, "Group Width");
        click(&mut app, &ctx, size, scale, "Rows descending");
        click(&mut app, &ctx, size, scale, "2. Width descending");
        assert_eq!(
            app.opening_schedule
                .definition_draft
                .as_ref()
                .unwrap()
                .parameters
                .group_by,
            [Kind, Width]
        );
        click(&mut app, &ctx, size, scale, "Swap grouping order");
        assert_eq!(
            app.opening_schedule
                .definition_draft
                .as_ref()
                .unwrap()
                .parameters
                .group_by,
            [Width, Kind]
        );
        click(&mut app, &ctx, size, scale, "Group Kind");
        assert_eq!(
            app.opening_schedule
                .definition_draft
                .as_ref()
                .unwrap()
                .parameters
                .group_by,
            [Width]
        );
        let params = &app
            .opening_schedule
            .definition_draft
            .as_ref()
            .unwrap()
            .parameters;
        assert!(params.sort_descending);
        assert_eq!(params.group_descending, [true, false, false, false]);
        click(&mut app, &ctx, size, scale, "RoomFinish");
        let params = &app
            .opening_schedule
            .definition_draft
            .as_ref()
            .unwrap()
            .parameters;
        assert!(!params.sort_descending);
        assert_eq!(params.group_descending, [false; 4]);
        assert!(
            app.opening_schedule
                .definition_draft
                .as_ref()
                .unwrap()
                .parameters
                .group_by
                .is_empty()
        );
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            },
            |ctx| app.opening_schedule_window(ctx),
        );
        assert!(!output.shapes.iter().any(
            |s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text == "Group Kind")
        ));
    }
}

#[test]
fn room_finish_grouping_controls_save_and_undo_at_both_display_scales() {
    use os_model::ScheduleGroupField::{FloorFinish, Name};
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut app, _, id, _, _) = super::super::rooms::tests::fixture();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let original = app.editor.document.model().clone();
        app.begin_definition(None);
        click(&mut app, &ctx, size, scale, "Room grouping");
        click(&mut app, &ctx, size, scale, "Group Name");
        click(&mut app, &ctx, size, scale, "Group Floor finish");
        click(&mut app, &ctx, size, scale, "Rows descending");
        click(&mut app, &ctx, size, scale, "1. Name descending");
        click(&mut app, &ctx, size, scale, "Swap grouping order");
        assert_eq!(app.editor.document.model(), &original);
        click(&mut app, &ctx, size, scale, "Save definition");
        assert_eq!(
            app.editor.document.model().schedules[&id]
                .parameters
                .group_by,
            [FloorFinish, Name]
        );
        let params = &app.editor.document.model().schedules[&id].parameters;
        assert!(params.sort_descending);
        assert_eq!(params.group_descending, [false, true, false, false]);
        let grouped = app.editor.document.model().clone();
        app.editor.undo().unwrap();
        assert_eq!(app.editor.document.model(), &original);
        app.editor.redo().unwrap();
        assert_eq!(app.editor.document.model(), &grouped);
        click(&mut app, &ctx, size, scale, "Export grouped CSV");
        assert!(app.opening_schedule.csv_export.is_some());
    }
}

#[test]
fn conditional_rules_save_color_and_undo_at_both_display_scales() {
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut app, _, id, _, _) = super::super::rooms::tests::fixture();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let before = app.editor.document.model().clone();
        app.begin_definition(None);
        for label in [
            "Conditional formatting",
            "Add conditional rule",
            "Show conditional formatting on sheets",
            "Save definition",
        ] {
            click(&mut app, &ctx, size, scale, label);
        }
        let p = app.editor.document.model().schedules[&id]
            .parameters
            .clone();
        assert!(p.conditional_format_on_sheets);
        assert_eq!(p.conditional_formatting.len(), 1);
        assert_eq!(p.conditional_formatting[0].target, ScheduleColumn::Level);
        let egui_color = egui::Color32::from_rgb(255, 231, 158);
        let out = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                app.room_schedule_rows(ui, &p);
            });
        });
        assert!(out.shapes.iter().any(
            |shape| matches!(&shape.shape, egui::Shape::Rect(rect) if rect.fill == egui_color)
        ));
        app.editor.undo().unwrap();
        assert_eq!(app.editor.document.model(), &before);
    }
}

#[test]
fn column_display_options_save_for_instance_schedules_at_both_display_scales() {
    use os_model::ScheduleColumnAlignment;
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut app, _, id, _, _) = super::super::rooms::tests::fixture();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let before = app.editor.document.model().clone();
        app.begin_definition(None);
        for label in [
            "Column formatting",
            "Column: Level",
            "Format Area (m²)",
            "Alignment: Left",
            "Right",
            "Decimal places: Default",
            "4 places",
            "Column heading",
        ] {
            click(&mut app, &ctx, size, scale, label);
        }
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events: vec![egui::Event::Text("Measured area".into())],
            ..Default::default()
        };
        input
            .viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .native_pixels_per_point = Some(scale);
        let _ = ctx.run(input, |ctx| app.opening_schedule_window(ctx));
        assert_eq!(app.editor.document.model(), &before);
        click(&mut app, &ctx, size, scale, "Save definition");
        let p = &app.editor.document.model().schedules[&id].parameters;
        assert!(!p.collapse_groups);
        assert_eq!(
            p.column_alignment(ScheduleColumn::Area),
            ScheduleColumnAlignment::Right
        );
        assert_eq!(p.column_precision(ScheduleColumn::Area), Some(4));
        assert_eq!(
            p.column_formatting[&ScheduleColumn::Area]
                .heading
                .as_deref(),
            Some("Measured area")
        );
        app.editor.undo().unwrap();
        assert_eq!(app.editor.document.model(), &before);
    }
}

#[test]
fn collapsed_column_formatting_edits_and_removes_fields_at_both_display_scales() {
    use os_model::{ScheduleCalculation, ScheduleMixedValues};
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut app, _, id, _, _) = super::super::rooms::tests::fixture();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let before = app.editor.document.model().clone();
        app.begin_definition(None);
        for label in [
            "Room grouping",
            "Collapse matching instances",
            "Column formatting",
            "Column: Level",
            "Format Area (m²)",
            "Calculation: None",
            "Total",
            "Field mixed values: Schedule default",
            "Blank",
            "Save definition",
        ] {
            click(&mut app, &ctx, size, scale, label);
        }
        let p = &app.editor.document.model().schedules[&id].parameters;
        assert_eq!(
            p.calculation(ScheduleColumn::Area),
            ScheduleCalculation::Total
        );
        assert_eq!(
            p.mixed_values_for(ScheduleColumn::Area),
            &ScheduleMixedValues::Blank
        );
        let after = app.editor.document.model().clone();
        app.editor.undo().unwrap();
        assert_eq!(app.editor.document.model(), &before);
        app.editor.redo().unwrap();
        assert_eq!(app.editor.document.model(), &after);
        app.begin_definition(None);
        click(&mut app, &ctx, size, scale, "Area (m²)");
        click(&mut app, &ctx, size, scale, "Save definition");
        let p = &app.editor.document.model().schedules[&id].parameters;
        assert!(!p.columns.contains(&ScheduleColumn::Area));
        assert!(p.column_formatting.is_empty());
    }
}

#[test]
fn collapse_and_select_rooms_without_group_keys_at_both_display_scales() {
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut app, _, id, _, _) = super::super::rooms::tests::fixture();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let before = app.editor.document.model().clone();
        app.begin_definition(None);
        for label in [
            "Enclosure Status",
            "Count",
            "Room grouping",
            "Collapse matching instances",
            "Save definition",
        ] {
            click(&mut app, &ctx, size, scale, label);
        }
        let definition = &app.editor.document.model().schedules[&id].parameters;
        assert!(definition.collapse_groups);
        assert!(definition.group_by.is_empty());
        assert!(definition.columns.contains(&ScheduleColumn::Count));
        let after = app.editor.document.model().clone();
        click(&mut app, &ctx, size, scale, "Select rooms");
        assert_eq!(app.selected_ids.len(), 2);
        assert_eq!(app.editor.document.model(), &after);
        click(&mut app, &ctx, size, scale, "Export collapsed CSV");
        assert!(app.opening_schedule.csv_export.is_some());
        app.editor.undo().unwrap();
        assert_eq!(app.editor.document.model(), &before);
        app.editor.redo().unwrap();
        assert_eq!(app.editor.document.model(), &after);
    }
}

#[test]
fn room_group_formatting_follows_keys_and_undo_at_both_display_scales() {
    use os_model::ScheduleGroupField::{FloorFinish, Name};
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut app, _, id, _, _) = super::super::rooms::tests::fixture();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let before = app.editor.document.model().clone();
        app.begin_definition(None);
        for label in [
            "Room grouping",
            "Group Name",
            "Group Floor finish",
            "Itemize every instance",
            "Group formatting",
            "Name header",
            "Name blank line",
            "Name subtotal",
            "Show grand total",
            "Swap grouping order",
        ] {
            click(&mut app, &ctx, size, scale, label);
        }
        assert_eq!(app.editor.document.model(), &before);
        click(&mut app, &ctx, size, scale, "Save definition");
        let params = &app.editor.document.model().schedules[&id].parameters;
        assert_eq!(params.group_by, [FloorFinish, Name]);
        assert!(params.group_formatting[1].header);
        assert!(params.group_formatting[1].blank_line);
        assert!(params.group_formatting[1].hide_subtotal);
        assert!(params.hide_grand_total);
        assert!(params.itemize_groups);
        let after = app.editor.document.model().clone();
        app.editor.undo().unwrap();
        assert_eq!(app.editor.document.model(), &before);
        app.editor.redo().unwrap();
        assert_eq!(app.editor.document.model(), &after);
        app.begin_definition(None);
        click(&mut app, &ctx, size, scale, "Group Name");
        click(&mut app, &ctx, size, scale, "Group Floor finish");
        click(&mut app, &ctx, size, scale, "Save definition");
        let params = &app.editor.document.model().schedules[&id].parameters;
        assert!(params.group_by.is_empty());
        assert!(!params.hide_grand_total);
        assert!(!params.itemize_groups);
        assert_eq!(
            params.group_formatting,
            [os_model::ScheduleGroupFormatting::default(); os_model::MAX_SCHEDULE_GROUP_FIELDS]
        );
    }
}

#[test]
fn four_room_group_keys_reorder_and_save_at_both_display_scales() {
    use os_model::ScheduleGroupField::{CeilingFinish, EnclosureStatus, Name, WallFinish};
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut app, _, id, _, _) = super::super::rooms::tests::fixture();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let before = app.editor.document.model().clone();
        app.begin_definition(None);
        for label in [
            "Room grouping",
            "Group Name",
            "Group Floor finish",
            "Group Wall finish",
            "Group Ceiling finish",
            "Group Level",
            "4. Ceiling finish descending",
            "Move Ceiling finish up",
            "Group Floor finish",
            "Group Enclosure status",
        ] {
            click(&mut app, &ctx, size, scale, label);
        }
        assert_eq!(app.editor.document.model(), &before);
        click(&mut app, &ctx, size, scale, "Save definition");
        let params = &app.editor.document.model().schedules[&id].parameters;
        assert_eq!(
            params.group_by,
            [Name, CeilingFinish, WallFinish, EnclosureStatus]
        );
        assert_eq!(params.group_descending, [false, true, false, false]);
        let after = app.editor.document.model().clone();
        app.editor.undo().unwrap();
        assert_eq!(app.editor.document.model(), &before);
        app.editor.redo().unwrap();
        assert_eq!(app.editor.document.model(), &after);
    }
}

#[test]
fn grouping_definition_save_cancel_stale_and_one_step_undo() {
    use os_model::ScheduleGroupField::{Kind, Width};
    let (mut app, _, _) = super::super::tests::fixture();
    app.begin_definition(Some(ScheduleCategory::All));
    app.apply_definition();
    let id = app.opening_schedule.selected.unwrap();
    let before = app.editor.document.model().clone();
    let revision = app.editor.document.revision();
    app.begin_definition(None);
    app.opening_schedule
        .definition_draft
        .as_mut()
        .unwrap()
        .parameters
        .group_by = vec![Width, Kind];
    assert_eq!(app.editor.document.model(), &before);
    app.apply_definition();
    assert_eq!(app.editor.document.revision(), revision + 1);
    assert_eq!(
        app.editor.document.model().schedules[&id]
            .parameters
            .group_by,
        [Width, Kind]
    );
    app.editor.undo().unwrap();
    assert_eq!(app.editor.document.model(), &before);
    app.editor.redo().unwrap();
    let grouped = app.editor.document.model().clone();
    app.begin_definition(None);
    app.opening_schedule
        .definition_draft
        .as_mut()
        .unwrap()
        .parameters
        .group_by
        .clear();
    app.opening_schedule.definition_draft = None;
    assert_eq!(app.editor.document.model(), &grouped);
    app.begin_definition(None);
    app.opening_schedule
        .definition_draft
        .as_mut()
        .unwrap()
        .parameters
        .group_by
        .clear();
    app.editor.undo().unwrap();
    app.apply_definition();
    assert!(app.status.contains("document changed"));
    assert_eq!(app.editor.document.model(), &before);
}

#[test]
fn room_finish_definition_creation_and_category_switch_at_both_dpis() {
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut app, _, _, _, _) = super::super::rooms::tests::fixture();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        click(&mut app, &ctx, size, scale, "New Room Finish schedule");
        let draft = app.opening_schedule.definition_draft.as_ref().unwrap();
        assert_eq!(draft.parameters.columns, ScheduleColumn::ROOM);
        assert_eq!(draft.parameters.sort, ScheduleSort::LevelNumber);
        let before = app.editor.document.model().clone();
        click(&mut app, &ctx, size, scale, "Door");
        assert_eq!(
            app.opening_schedule
                .definition_draft
                .as_ref()
                .unwrap()
                .parameters
                .columns,
            ScheduleColumn::ALL
        );
        click(&mut app, &ctx, size, scale, "RoomFinish");
        assert_eq!(app.editor.document.model(), &before);
        click(&mut app, &ctx, size, scale, "Save definition");
        assert!(
            app.opening_schedule.definition_draft.is_none(),
            "{}",
            app.status
        );
        let id = app.opening_schedule.selected.unwrap();
        assert_eq!(
            app.editor.document.model().schedules[&id]
                .parameters
                .category,
            ScheduleCategory::RoomFinish
        );
        app.editor.undo().unwrap();
        assert_eq!(app.editor.document.model(), &before);
    }
}

fn click(app: &mut DesktopApp, ctx: &egui::Context, size: egui::Vec2, scale: f32, label: &str) {
    let frame = |app: &mut DesktopApp, events| {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        input
            .viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .native_pixels_per_point = Some(scale);
        ctx.run(input, |ctx| app.opening_schedule_window(ctx))
    };
    frame(app, vec![]);
    let output = frame(app, vec![]);
    let pos = output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.job.text == label => Some(t.pos + egui::vec2(4., 4.)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing {label}"));
    for pressed in [true, false] {
        frame(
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
}

#[test]
fn window_sill_schedule_uses_effective_values_sorting_and_instance_edit_at_both_dpis() {
    use os_model::{OpeningDefinition, OpeningKind, OpeningType, OpeningTypeParams};
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut app, door, _) = super::super::tests::fixture();
        let plan = app
            .editor
            .create_floor_plan("Plan", app.active_level)
            .unwrap();
        let mut model = app.editor.document.model().clone();
        let window = *model.openings.keys().find(|id| **id != door).unwrap();
        let ty = OpeningType::new(
            "core.opening_type",
            OpeningTypeParams {
                window_operation: Default::default(),
                name: "Shared window".into(),
                kind: OpeningKind::Window,
                width: 1.2,
                height: 1.1,
                sill: 0.9,
                family: Default::default(),
                pane_position: Default::default(),
            },
        );
        let type_id = ty.id();
        model.opening_types.insert(type_id, ty);
        model
            .openings
            .get_mut(&window)
            .unwrap()
            .parameters
            .definition = OpeningDefinition::Typed { type_id };
        model
            .openings
            .get_mut(&window)
            .unwrap()
            .parameters
            .sill_override = Some(1.4);
        let mut inherited = model.openings[&window].clone();
        inherited.header.id = Id::new();
        inherited.parameters.offset = 7.;
        inherited.parameters.sill_override = None;
        let inherited_id = inherited.id();
        model.openings.insert(inherited_id, inherited);
        let pinned = &mut model.openings.get_mut(&window).unwrap().parameters;
        pinned.width_override = Some(1.4);
        pinned.height_override = Some(1.3);
        app.editor.document = os_document::Document::from_model(model).unwrap();
        app.editor.regenerate().unwrap();
        let mut definition = ScheduleParams::new("Sills", ScheduleCategory::Window);
        definition.sort = ScheduleSort::Sill;
        let rows =
            super::super::defined_rows(app.editor.document.model(), Some(&definition)).unwrap();
        assert_eq!(
            rows.iter().map(|r| (r.id, r.sill)).collect::<Vec<_>>(),
            vec![(inherited_id, 0.9), (window, 1.4)]
        );
        assert_eq!(rows[1].cell(ScheduleColumn::Sill), "1.400");
        for (sort, column, expected) in [
            (ScheduleSort::Width, ScheduleColumn::Width, "1.400"),
            (ScheduleSort::Height, ScheduleColumn::Height, "1.300"),
        ] {
            definition.sort = sort;
            let rows =
                super::super::defined_rows(app.editor.document.model(), Some(&definition)).unwrap();
            assert_eq!(
                rows.iter().map(|r| r.id).collect::<Vec<_>>(),
                vec![inherited_id, window]
            );
            assert_eq!(rows[1].cell(column), expected);
        }
        app.select_schedule_opening(window);
        let before = app.editor.document.model().clone();
        let history = app.editor.document.history_stats();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        click(&mut app, &ctx, size, scale, "Edit window properties");
        assert_eq!(app.plans.active, Some(plan));
        assert_eq!(app.selected, Some(window));
        assert!(app.opening_draft.is_some());
        assert_eq!(app.editor.document.model(), &before);
        assert_eq!(app.editor.document.history_stats(), history);
    }
}

#[test]
fn saved_schedule_create_configure_reopen_and_navigate_profiles() {
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut app, door, _) = super::super::tests::fixture();
        let plan = app
            .editor
            .create_floor_plan("Plan", app.active_level)
            .unwrap();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let original = app.editor.document.model().clone();
        click(&mut app, &ctx, size, scale, "New Door schedule");
        assert_eq!(app.editor.document.model(), &original);
        click(&mut app, &ctx, size, scale, "Save definition");
        let id = app.opening_schedule.selected.unwrap();
        assert_eq!(
            app.editor.document.model().schedules[&id]
                .parameters
                .category,
            ScheduleCategory::Door
        );
        click(&mut app, &ctx, size, scale, "Configure schedule");
        click(&mut app, &ctx, size, scale, "All");
        let draft = app.opening_schedule.definition_draft.as_mut().unwrap();
        draft.parameters.name = "Doors and windows".into();
        draft.parameters.columns = vec![ScheduleColumn::Name, ScheduleColumn::Width];
        draft.parameters.sort = ScheduleSort::Width;
        let before = app.editor.document.model().clone();
        click(&mut app, &ctx, size, scale, "Save definition");
        let configured = app.editor.document.model().clone();
        assert_eq!(
            configured.schedules[&id].parameters.category,
            ScheduleCategory::All
        );
        assert!(app.editor.document.undo());
        assert_eq!(app.editor.document.model(), &before);
        assert!(app.editor.document.redo());
        assert_eq!(app.editor.document.model(), &configured);
        click(&mut app, &ctx, size, scale, "New Window schedule");
        click(&mut app, &ctx, size, scale, "Save definition");
        assert_eq!(app.editor.document.model().schedules.len(), 2);
        // Reopen from the explicit View-workspace picker.
        click(&mut app, &ctx, size, scale, "Window schedule 1");
        click(&mut app, &ctx, size, scale, "Doors and windows");
        assert_eq!(app.opening_schedule.selected, Some(id));
        click(&mut app, &ctx, size, scale, "Schedule door");
        assert_eq!(app.selected, Some(door));
        assert_eq!(app.plans.active, Some(plan));
    }
}

#[test]
fn definition_validation_stale_and_escape_guards() {
    let (mut app, _, _) = super::super::tests::fixture();
    app.begin_definition(Some(ScheduleCategory::Door));
    app.opening_schedule
        .definition_draft
        .as_mut()
        .unwrap()
        .parameters
        .columns
        .clear();
    app.apply_definition();
    assert!(app.editor.document.model().schedules.is_empty());
    assert!(
        app.opening_schedule
            .definition_draft
            .as_ref()
            .unwrap()
            .error
            .is_some()
    );
    app.editor
        .document
        .execute("Change", vec![Command::RenameProject("Changed".into())])
        .unwrap();
    app.apply_definition();
    assert!(app.opening_schedule.definition_draft.is_none());
    assert!(app.editor.document.model().schedules.is_empty());
    app.begin_definition(Some(ScheduleCategory::Window));
    let ctx = egui::Context::default();
    let _ = ctx.run(
        egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        },
        |ctx| app.opening_schedule_window(ctx),
    );
    assert!(app.opening_schedule.definition_draft.is_none());
    assert!(app.editor.document.model().schedules.is_empty());
}

#[test]
fn saved_definition_derives_category_columns_sort_and_live_edits() {
    let (mut app, door, ty) = super::super::tests::fixture();
    let mut p = ScheduleParams::new("All", ScheduleCategory::All);
    p.columns = vec![ScheduleColumn::Width, ScheduleColumn::Name];
    p.sort = ScheduleSort::Width;
    let s = Schedule::new("core.schedule", p.clone());
    app.editor
        .command("Add schedule", Command::AddSchedule(s))
        .unwrap();
    let before = defined_rows(app.editor.document.model(), Some(&p)).unwrap();
    assert_eq!(before[0].id, door);
    assert_eq!(
        p.columns
            .iter()
            .map(|c| before[0].cell(*c))
            .collect::<Vec<_>>(),
        vec!["0.900", "Schedule door"]
    );
    let mut parameters = app.editor.document.model().opening_types[&ty]
        .parameters
        .clone();
    parameters.width = 1.4;
    app.editor
        .command(
            "Wider door",
            Command::UpdateOpeningType { id: ty, parameters },
        )
        .unwrap();
    let edited = defined_rows(app.editor.document.model(), Some(&p)).unwrap();
    assert_eq!(edited[1].id, door);
    app.editor.document.undo();
    assert_eq!(
        defined_rows(app.editor.document.model(), Some(&p)).unwrap(),
        before
    );
    app.editor.document.redo();
    assert_eq!(
        defined_rows(app.editor.document.model(), Some(&p)).unwrap(),
        edited
    );
    let mut parameters = app.editor.document.model().openings[&door]
        .parameters
        .clone();
    parameters.name = "Renamed live".into();
    app.editor
        .command(
            "Rename",
            Command::UpdateOpening {
                id: door,
                parameters,
            },
        )
        .unwrap();
    assert_eq!(
        defined_rows(app.editor.document.model(), Some(&p)).unwrap()[1].name,
        "Renamed live"
    );
    app.editor.document.undo();
    assert_eq!(
        defined_rows(app.editor.document.model(), Some(&p)).unwrap(),
        edited
    );
    for (category, expected) in [
        (ScheduleCategory::Door, OpeningKind::Door),
        (ScheduleCategory::Window, OpeningKind::Window),
    ] {
        p.category = category;
        for sort in ScheduleSort::ALL {
            p.sort = sort;
            let r = defined_rows(app.editor.document.model(), Some(&p)).unwrap();
            assert_eq!(r.len(), 1);
            assert_eq!(r[0].kind, expected);
        }
    }
}

#[test]
fn schedule_link_visibility_is_staged_and_undoable_at_both_dpis() {
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut app, _, _) = super::super::tests::fixture();
        let link = os_model::ProjectLink::new(
            "core.project_link",
            os_model::ProjectLinkParams {
                relative_path: "unavailable.osb".into(),
                source_project: Id::new(),
                source_sha256: "0".repeat(64),
                phase_map: Default::default(),
                translation: [0.; 3],
                yaw: 0.,
                room_bounding: false,
                room_level_map: Default::default(),
            },
        );
        let link_id = link.id();
        app.editor
            .command("Link", Command::AddProjectLink(link))
            .unwrap();
        app.begin_definition(Some(ScheduleCategory::Door));
        app.apply_definition();
        let id = app.opening_schedule.selected.unwrap();
        let original = app.editor.document.model().clone();
        app.opening_schedule.session = Some(app.editor.document.session_id());

        let edit = |app: &mut DesktopApp| {
            let ctx = egui::Context::default();
            crate::theme::apply(&ctx);
            app.begin_definition(None);
            click(app, &ctx, size, scale, "Include project links");
            click(app, &ctx, size, scale, "Project link visibility");
            click(
                app,
                &ctx,
                size,
                scale,
                "unavailable.osb #1 (source unavailable)",
            );
            assert_eq!(
                app.opening_schedule
                    .definition_draft
                    .as_ref()
                    .unwrap()
                    .parameters
                    .excluded_project_links,
                std::collections::BTreeSet::from([vec![link_id]])
            );
        };
        edit(&mut app);
        assert_eq!(app.editor.document.model(), &original);
        app.opening_schedule.definition_draft = None;
        assert_eq!(app.editor.document.model(), &original);
        edit(&mut app);
        let revision = app.editor.document.revision();
        app.apply_definition();
        assert_eq!(
            app.editor.document.revision(),
            revision + 1,
            "{}",
            app.status
        );
        let params = &app.editor.document.model().schedules[&id].parameters;
        assert!(params.include_project_links);
        assert!(params.excluded_project_links.contains(&[link_id][..]));
        app.editor.undo().unwrap();
        assert_eq!(app.editor.document.model(), &original);
        app.editor.redo().unwrap();
        assert!(
            app.editor.document.model().schedules[&id]
                .parameters
                .excluded_project_links
                .contains(&[link_id][..])
        );
    }
}

#[test]
fn room_filter_controls_stage_and_save_at_both_display_scales() {
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut app, _, id, _, _) = super::super::rooms::tests::fixture();
        let before = app.editor.document.model().clone();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        app.begin_definition(None);
        click(&mut app, &ctx, size, scale, "Room filters");
        click(&mut app, &ctx, size, scale, "Add filter");
        let draft = app.opening_schedule.definition_draft.as_mut().unwrap();
        assert_eq!(draft.parameters.filters.len(), 1);
        let rule = os_model::ScheduleFilter::Numeric {
            field: os_model::ScheduleNumericField::Area,
            operator: os_model::ScheduleNumericOperator::Greater,
            value: 15.,
        };
        draft.parameters.filters[0] = rule.clone();
        assert_eq!(app.editor.document.model(), &before);
        app.apply_definition();
        assert_eq!(
            app.editor.document.model().schedules[&id]
                .parameters
                .filters,
            [rule]
        );
        app.editor.undo().unwrap();
        assert_eq!(app.editor.document.model(), &before);
    }
}
