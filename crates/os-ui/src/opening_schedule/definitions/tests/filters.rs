use super::*;
use os_model::{ScheduleNumericOperator as N, ScheduleTextOperator as T};

fn text(field: ScheduleTextField, operator: T, value: &str) -> ScheduleFilter {
    ScheduleFilter::Text {
        field,
        operator,
        value: value.into(),
    }
}
fn number(field: ScheduleNumericField, operator: N, value: f64) -> ScheduleFilter {
    ScheduleFilter::Numeric {
        field,
        operator,
        value,
    }
}
fn fixture() -> (DesktopApp, Id, Id) {
    crate::opening_schedule::tests::fixture()
}

#[test]
fn opening_filters_and_category_case_and_unrounded_boundaries() {
    let (app, door, _) = fixture();
    let model = app.editor.document.model();
    let mut p = ScheduleParams::new("Filtered", ScheduleCategory::All);
    assert_eq!(defined_rows(model, Some(&p)).unwrap().len(), 2);
    p.filters = vec![
        text(ScheduleTextField::Name, T::Contains, "SCHEDULE"),
        number(ScheduleNumericField::Width, N::Less, 1.0),
    ];
    assert_eq!(defined_rows(model, Some(&p)).unwrap()[0].id, door);
    p.category = ScheduleCategory::Window;
    assert!(defined_rows(model, Some(&p)).unwrap().is_empty());
    p.category = ScheduleCategory::Door;
    p.filters
        .push(text(ScheduleTextField::Type, T::NotEquals, "D-900"));
    assert!(defined_rows(model, Some(&p)).unwrap().is_empty());
    for (operator, threshold, expected) in [
        (N::Equals, 0.9, 1),
        (N::NotEquals, 0.9, 0),
        (N::Less, 0.9, 0),
        (N::LessOrEqual, 0.9, 1),
        (N::Greater, 0.9, 0),
        (N::GreaterOrEqual, 0.9, 1),
        (N::Less, 0.9000001, 1),
        (N::Greater, 0.8999999, 1),
        (N::Equals, 0.9000001, 0),
    ] {
        p.filters = vec![number(ScheduleNumericField::Width, operator, threshold)];
        assert_eq!(defined_rows(model, Some(&p)).unwrap().len(), expected);
    }
    p.category = ScheduleCategory::All;
    p.filters = vec![text(ScheduleTextField::Type, T::StartsWith, "LEGACY")];
    assert_eq!(
        defined_rows(model, Some(&p)).unwrap()[0].kind,
        OpeningKind::Window
    );
}

#[test]
fn opening_filters_resolve_live_names_host_level_type_and_dimensions_with_history() {
    // Each change moves a row across a persisted rule; undo and redo recompute membership.
    for field in 0..7 {
        let (mut app, door, ty) = fixture();
        let host = app.editor.document.model().openings[&door].parameters.host;
        let level = app.editor.document.model().walls[&host].parameters.level;
        let model = app.editor.document.model();
        let (rule, command) = match field {
            0 => {
                let mut parameters = model.openings[&door].parameters.clone();
                parameters.name = "Entry".into();
                (
                    text(ScheduleTextField::Name, T::Equals, "ENTRY"),
                    Command::UpdateOpening {
                        id: door,
                        parameters,
                    },
                )
            }
            1 => {
                let mut parameters = model.opening_types[&ty].parameters.clone();
                parameters.name = "Entry type".into();
                (
                    text(ScheduleTextField::Type, T::Equals, "ENTRY TYPE"),
                    Command::UpdateOpeningType { id: ty, parameters },
                )
            }
            2 => {
                let mut parameters = model.walls[&host].parameters.clone();
                parameters.name = "Entry wall".into();
                (
                    text(ScheduleTextField::Host, T::Equals, "ENTRY WALL"),
                    Command::UpdateWall {
                        id: host,
                        parameters,
                    },
                )
            }
            3 => {
                let mut parameters = model.levels[&level].parameters.clone();
                parameters.name = "Entry level".into();
                (
                    text(ScheduleTextField::Level, T::Equals, "ENTRY LEVEL"),
                    Command::UpdateLevel {
                        id: level,
                        parameters,
                    },
                )
            }
            4 | 5 => {
                let mut parameters = model.openings[&door].parameters.clone();
                let dimension = if field == 4 {
                    parameters.width_override = Some(1.0000001);
                    ScheduleNumericField::Width
                } else {
                    parameters.height_override = Some(2.2000001);
                    ScheduleNumericField::Height
                };
                (
                    number(dimension, N::Greater, if field == 4 { 1.0 } else { 2.2 }),
                    Command::UpdateOpening {
                        id: door,
                        parameters,
                    },
                )
            }
            _ => {
                let window = model.openings.values().find(|o| o.id() != door).unwrap();
                let mut parameters = window.parameters.clone();
                if let os_model::OpeningDefinition::Legacy { sill, .. } = &mut parameters.definition
                {
                    *sill = 1.0000001;
                }
                (
                    number(ScheduleNumericField::Sill, N::Greater, 1.0),
                    Command::UpdateOpening {
                        id: window.id(),
                        parameters,
                    },
                )
            }
        };
        let category = if matches!(field, 4 | 5) {
            ScheduleCategory::Door
        } else {
            ScheduleCategory::All
        };
        let mut p = ScheduleParams::new("Live filter", category);
        p.filters.push(rule);
        let s = Schedule::new("core.schedule", p.clone());
        let id = s.id();
        app.editor
            .command("Filter", Command::AddSchedule(s))
            .unwrap();
        assert!(
            paper_table(app.editor.document.model(), id)
                .unwrap()
                .rows
                .is_empty()
        );
        app.editor.command("Change source", command).unwrap();
        let after = defined_rows(app.editor.document.model(), Some(&p)).unwrap();
        assert_eq!(
            after.len(),
            if matches!(field, 2 | 3) { 2 } else { 1 },
            "field {field}"
        );
        assert_eq!(
            paper_table(app.editor.document.model(), id)
                .unwrap()
                .rows
                .len(),
            after.len()
        );
        app.editor.undo().unwrap();
        assert!(
            defined_rows(app.editor.document.model(), Some(&p))
                .unwrap()
                .is_empty()
        );
        app.editor.redo().unwrap();
        assert_eq!(
            defined_rows(app.editor.document.model(), Some(&p)).unwrap(),
            after
        );
    }
    // Shared type dimensions also propagate to inherited rows.
    let (mut app, _, ty) = fixture();
    let mut p = ScheduleParams::new("Typed", ScheduleCategory::Door);
    p.filters = vec![
        number(ScheduleNumericField::Width, N::Greater, 1.0),
        number(ScheduleNumericField::Height, N::Greater, 2.2),
    ];
    assert!(
        defined_rows(app.editor.document.model(), Some(&p))
            .unwrap()
            .is_empty()
    );
    let mut parameters = app.editor.document.model().opening_types[&ty]
        .parameters
        .clone();
    parameters.width = 1.0000001;
    parameters.height = 2.2000001;
    app.editor
        .command(
            "Type dimensions",
            Command::UpdateOpeningType { id: ty, parameters },
        )
        .unwrap();
    assert_eq!(
        defined_rows(app.editor.document.model(), Some(&p))
            .unwrap()
            .len(),
        1
    );
    app.editor.undo().unwrap();
    assert!(
        defined_rows(app.editor.document.model(), Some(&p))
            .unwrap()
            .is_empty()
    );
    app.editor.redo().unwrap();
    assert_eq!(
        defined_rows(app.editor.document.model(), Some(&p))
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn opening_filter_draft_add_edit_remove_save_cancel_stale_and_category_reset() {
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut app, _, _) = fixture();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let original = app.editor.document.model().clone();
        let history = app.editor.document.history_stats();
        click(&mut app, &ctx, size, scale, "New Door schedule");
        click(&mut app, &ctx, size, scale, "Add filter");
        click(&mut app, &ctx, size, scale, "Save definition");
        assert!(
            app.opening_schedule
                .definition_draft
                .as_ref()
                .unwrap()
                .error
                .is_some()
        );
        assert_eq!(app.editor.document.model(), &original);
        assert_eq!(app.editor.document.history_stats(), history);
        click(&mut app, &ctx, size, scale, "Text");
        click(&mut app, &ctx, size, scale, "Number");
        click(&mut app, &ctx, size, scale, "Greater or equal");
        click(&mut app, &ctx, size, scale, "Greater");
        let draft = app.opening_schedule.definition_draft.as_mut().unwrap();
        assert_eq!(
            draft.parameters.filters,
            vec![number(ScheduleNumericField::Width, N::Greater, 0.0)]
        );
        // Keep a precise threshold that rounds to the same displayed cell value.
        draft.parameters.filters[0] = number(ScheduleNumericField::Width, N::Greater, 0.8999999);
        click(&mut app, &ctx, size, scale, "Add filter");
        let draft = app.opening_schedule.definition_draft.as_mut().unwrap();
        draft.parameters.filters[1] = text(ScheduleTextField::Name, T::Contains, "DOOR");
        click(&mut app, &ctx, size, scale, "↑ 2");
        assert!(matches!(
            app.opening_schedule
                .definition_draft
                .as_ref()
                .unwrap()
                .parameters
                .filters[0],
            ScheduleFilter::Text { .. }
        ));
        click(&mut app, &ctx, size, scale, "Remove filter");
        assert_eq!(
            app.opening_schedule
                .definition_draft
                .as_ref()
                .unwrap()
                .parameters
                .filters
                .len(),
            1
        );
        click(&mut app, &ctx, size, scale, "Save definition");
        assert!(app.opening_schedule.definition_draft.is_none());
        let id = app.opening_schedule.selected.unwrap();
        let saved = app.editor.document.model().clone();
        assert_eq!(
            saved.schedules[&id].parameters.filters,
            vec![number(ScheduleNumericField::Width, N::Greater, 0.8999999)]
        );
        app.editor.undo().unwrap();
        assert_eq!(app.editor.document.model(), &original);
        app.editor.redo().unwrap();
        assert_eq!(app.editor.document.model(), &saved);
        click(&mut app, &ctx, size, scale, "Configure schedule");
        click(&mut app, &ctx, size, scale, "RoomFinish");
        assert!(
            app.opening_schedule
                .definition_draft
                .as_ref()
                .unwrap()
                .parameters
                .filters
                .is_empty()
        );
        click(&mut app, &ctx, size, scale, "Cancel definition");
        assert_eq!(app.editor.document.model(), &saved);
        click(&mut app, &ctx, size, scale, "Configure schedule");
        app.editor
            .command("Stale", Command::RenameProject("Changed".into()))
            .unwrap();
        app.apply_definition();
        assert!(app.opening_schedule.definition_draft.is_none());
        assert_eq!(
            app.editor.document.model().schedules[&id],
            saved.schedules[&id]
        );
    }
}

#[test]
fn opening_filtered_rows_are_visible_in_schedule_window() {
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut app, door, _) = fixture();
        app.opening_schedule.session = Some(app.editor.document.session_id());
        app.begin_definition(Some(ScheduleCategory::All));
        app.opening_schedule
            .definition_draft
            .as_mut()
            .unwrap()
            .parameters
            .filters = vec![text(ScheduleTextField::Name, T::Contains, "DOOR")];
        app.apply_definition();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let frame = |app: &mut DesktopApp| {
            let mut input = egui::RawInput {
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
        frame(&mut app);
        let output = frame(&mut app);
        let has = |output: &egui::FullOutput, label: &str| {
            output
                .shapes
                .iter()
                .any(|s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text == label))
        };
        assert!(has(&output, "Schedule door"));
        assert!(!has(&output, "Schedule window"));
        let mut parameters = app.editor.document.model().openings[&door]
            .parameters
            .clone();
        parameters.name = "Excluded".into();
        app.editor
            .command(
                "Rename",
                Command::UpdateOpening {
                    id: door,
                    parameters,
                },
            )
            .unwrap();
        let output = frame(&mut app);
        assert!(!has(&output, "Schedule door"));
        assert!(!has(&output, "Excluded"));
        app.editor.undo().unwrap();
        assert!(has(&frame(&mut app), "Schedule door"));
        app.editor.redo().unwrap();
        assert!(!has(&frame(&mut app), "Schedule door"));
    }
}

#[test]
fn mark_filters_and_raw_mark_order_follow_live_edits_and_history() {
    let (mut app, door, _) = fixture();
    let window = *app
        .editor
        .document
        .model()
        .openings
        .keys()
        .find(|&&id| id != door)
        .unwrap();
    let base = app.editor.document.model().openings[&door]
        .parameters
        .clone();
    let mut extra = Vec::new();
    for offset in [2.5, 7., 8.5] {
        let mut p = base.clone();
        p.offset = offset;
        let opening = os_model::Opening::new("core.opening", p);
        extra.push(opening.id());
        app.editor
            .command("Add opening", Command::AddOpening(opening))
            .unwrap();
    }
    let set_mark = |id, value: &str| Command::SetOpeningMark {
        id,
        mark: Some(value.into()),
    };
    app.editor
        .document
        .execute(
            "Mark three openings",
            vec![
                set_mark(door, "Z-2"),
                set_mark(window, "Z-2"),
                set_mark(extra[0], "a-10"),
            ],
        )
        .unwrap();
    let mut schedule = ScheduleParams::new("Marks", ScheduleCategory::All);
    schedule.sort = ScheduleSort::Mark;
    let row_ids = |app: &DesktopApp, p: &ScheduleParams| {
        defined_rows(app.editor.document.model(), Some(p))
            .unwrap()
            .into_iter()
            .map(|row| row.id)
            .collect::<Vec<_>>()
    };
    let mut tied = vec![door, window];
    tied.sort();
    let mut blank = extra[1..].to_vec();
    blank.sort();
    let marked = [tied.as_slice(), &[extra[0]]].concat();
    assert_eq!(
        row_ids(&app, &schedule),
        [marked.as_slice(), blank.as_slice()].concat()
    );
    for (operator, value, expected) in [
        (T::Equals, "z-2", tied.clone()),
        (T::Contains, "A-1", vec![extra[0]]),
        (T::StartsWith, "z-", tied.clone()),
        (
            T::NotEquals,
            "Z-2",
            [&[extra[0]][..], blank.as_slice()].concat(),
        ),
        (T::Equals, "", blank.clone()),
        (T::NotEquals, "", marked.clone()),
    ] {
        schedule.filters = vec![text(ScheduleTextField::Mark, operator, value)];
        assert_eq!(row_ids(&app, &schedule), expected);
    }
    for operator in [T::Contains, T::StartsWith] {
        assert!(
            text(ScheduleTextField::Mark, operator, "")
                .validate()
                .is_err()
        );
    }
    for operator in [T::Equals, T::NotEquals] {
        assert!(
            text(ScheduleTextField::Name, operator, "")
                .validate()
                .is_err()
        );
    }

    // Keep the nonblank filter and Mark sort on the saved definition while source marks change.
    let saved = Schedule::new("core.schedule", schedule);
    let id = saved.id();
    app.editor
        .command("Save marked schedule", Command::AddSchedule(saved))
        .unwrap();
    let saved_ids =
        |app: &DesktopApp| row_ids(app, &app.editor.document.model().schedules[&id].parameters);
    app.editor
        .document
        .execute(
            "Clear and reassign marks",
            vec![
                Command::SetOpeningMark {
                    id: door,
                    mark: None,
                },
                set_mark(extra[1], "A-1"),
            ],
        )
        .unwrap();
    let edited = vec![extra[1], window, extra[0]];
    assert_eq!(saved_ids(&app), edited);
    app.editor.undo().unwrap();
    assert_eq!(saved_ids(&app), marked);
    app.editor.redo().unwrap();
    assert_eq!(saved_ids(&app), edited);
}

#[test]
fn mark_filter_and_sort_can_be_chosen_in_definition_controls_both_dpis() {
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut app, _, _) = fixture();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let before = app.editor.document.model().clone();
        click(&mut app, &ctx, size, scale, "New Door schedule");
        // Column checkboxes also use "Name" and "Mark". Match the filter field
        // on its own row and pick the topmost visible option in each combo.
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
        let click_control = |app: &mut DesktopApp, label: &str, row: Option<&str>| {
            frame(app, vec![]);
            let out = frame(app, vec![]);
            let visible: Vec<_> = out
                .shapes
                .iter()
                .filter_map(|shape| {
                    let egui::Shape::Text(t) = &shape.shape else {
                        return None;
                    };
                    let pos = egui::Rect::from_min_size(t.pos, t.galley.size()).center();
                    shape
                        .clip_rect
                        .contains(pos)
                        .then_some((t.galley.job.text.as_str(), pos))
                })
                .collect();
            let pos = visible
                .iter()
                .rev()
                .find(|&&(s, pos)| {
                    s == label
                        && row.is_none_or(|anchor| {
                            visible
                                .iter()
                                .any(|&(s, p)| s == anchor && (p.y - pos.y).abs() < 4.)
                        })
                })
                .unwrap_or_else(|| panic!("missing {label} on row {row:?} at scale {scale}"))
                .1;
            for pressed in [true, false] {
                frame(
                    app,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ],
                );
            }
        };
        click_control(&mut app, "Sort: LevelKindName", None);
        click_control(&mut app, "Mark", None);
        click(&mut app, &ctx, size, scale, "Add filter");
        click_control(&mut app, "Name", Some("Text"));
        click_control(&mut app, "Mark", None);
        click_control(&mut app, "Contains", Some("Text"));
        click_control(&mut app, "Equals", None);
        assert_eq!(app.editor.document.model(), &before);
        click(&mut app, &ctx, size, scale, "Save definition");
        assert!(app.opening_schedule.definition_draft.is_none());
        let saved = &app.editor.document.model().schedules[&app.opening_schedule.selected.unwrap()]
            .parameters;
        assert_eq!(saved.sort, ScheduleSort::Mark);
        assert_eq!(
            saved.filters,
            vec![text(ScheduleTextField::Mark, T::Equals, "")]
        );
    }
}

#[test]
fn lifecycle_filter_controls_render_phase_names_and_empty_demolition_without_mutation() {
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (app, _, _) = fixture();
        let model = app.editor.document.model();
        let phase = model.existing_phase().unwrap();
        let mut parameters = ScheduleParams::new("Lifecycle filters", ScheduleCategory::All);
        parameters.filters = vec![
            ScheduleFilter::CreatedIn { phase },
            ScheduleFilter::DemolishedIn { phase: None },
        ];
        let before = parameters.clone();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let mut labels = Vec::new();
        for _ in 0..3 {
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(scale);
            let output = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    super::super::filters::controls(ui, &mut parameters, model);
                });
            });
            labels = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>();
        }
        for text in [
            "Created in",
            "Demolished in",
            "No demolition",
            model.phases[&phase].parameters.name.as_str(),
        ] {
            assert!(labels.iter().any(|label| label == text), "Missing {text}");
        }
        assert_eq!(parameters, before);
    }
}
