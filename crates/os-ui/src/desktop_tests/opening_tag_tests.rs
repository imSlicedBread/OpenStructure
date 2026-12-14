//! Opening-tag acceptance through the existing desktop egui frame harness.

#[test]
fn schedule_mark_cells_and_ad_hoc_rows_edit_live_instance_marks() {
    use os_model::{
        OpeningTag, OpeningTagLabelPreset, OpeningTagParams, Schedule, ScheduleCategory,
        ScheduleColumn, ScheduleParams,
    };

    let enter_text = |h: &mut Harness, text: &str| {
        let field = h
            .ctx
            .read_response(egui::Id::new("opening_schedule_text_value"))
            .unwrap();
        h.click_at(field.rect.center());
        h.frame(vec![
            egui::Event::Key {
                key: egui::Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            },
            egui::Event::Key {
                key: egui::Key::Backspace,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::Text(text.into()),
        ]);
    };

    for (size, scale) in PROFILES {
        let (mut h, view, opening) = setup(size, scale);
        let mut definition = ScheduleParams::new("Door mark schedule", ScheduleCategory::Door);
        definition.columns = vec![ScheduleColumn::Name, ScheduleColumn::Mark];
        let schedule = Schedule::new("core.schedule", definition);
        let schedule_id = schedule.id();
        let tag = OpeningTag::new(
            "core.opening_tag",
            OpeningTagParams {
                view,
                opening,
                label_preset: OpeningTagLabelPreset::Mark,
                position: Point2::new(1.5, 2.),
            },
        );
        h.app
            .editor
            .commands(
                "Mark schedule fixtures",
                vec![
                    Command::SetOpeningMark {
                        id: opening,
                        mark: Some("D-017".into()),
                    },
                    Command::AddSchedule(schedule),
                    Command::AddOpeningTag(tag.clone()),
                ],
            )
            .unwrap();
        h.app.select(Some(opening));
        h.settle_plan();
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        let scene = h.app.editor.scene.clone();

        h.click("View");
        h.click("Door/window schedule");
        h.click("All openings (live)");
        h.click("Door mark schedule");
        h.click("D-017");
        enter_text(&mut h, " padded");
        assert_eq!(h.app.editor.document.model(), &before);
        h.click("Apply mark");
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
        assert!(h.visible_text_rect("Cancel mark").is_some());

        enter_text(&mut h, "D-025");
        assert_eq!(h.app.editor.document.model(), &before);
        h.click("Apply mark");
        h.settle_plan();
        let after = h.app.editor.document.model().clone();
        assert_eq!(after.opening_mark(opening), Some("D-025"));
        assert_eq!(h.app.opening_mark_draft, "D-025");
        assert_eq!(after.openings, before.openings);
        assert_eq!(h.app.editor.scene, scene);
        assert_eq!(tag.parameters.label(&after).0, "D-025");
        let table = crate::opening_schedule::paper_table(&after, schedule_id).unwrap();
        assert_eq!(table.rows[0][1], "D-025");
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        h.app.editor.undo().unwrap();
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.editor.redo().unwrap();
        assert_eq!(h.app.editor.document.model(), &after);
        h.settle_plan();

        let edited_history = h.app.editor.document.history_stats();
        h.click("D-025");
        h.click("Apply mark");
        assert_eq!(h.app.editor.document.history_stats(), edited_history);
        if h.visible_text_rect("Cancel mark").is_some() {
            h.click("Cancel mark");
        }

        h.click("D-025");
        enter_text(&mut h, "Uncommitted");
        h.click("Door mark schedule");
        h.click("All openings (live)");
        assert_eq!(h.app.editor.document.model(), &after);
        assert!(h.visible_text_rect("Cancel mark").is_none());

        h.click("Edit mark");
        enter_text(&mut h, "");
        h.click("Apply mark");
        h.settle_plan();
        assert_eq!(h.app.editor.document.model().opening_mark(opening), None);
        assert_eq!(
            tag.parameters.label(h.app.editor.document.model()).0,
            "Unmarked"
        );
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 2
        );

        h.click("All openings (live)");
        h.click("Door mark schedule");
        h.click("Set mark…");
        assert!(h.visible_text_rect("Cancel mark").is_some());
        h.click("Cancel mark");
    }
}

#[test]
fn renumber_openings_preserves_unselected_marks_and_updates_live_labels() {
    use os_model::{
        Opening, OpeningDefinition, OpeningKind, OpeningTag, OpeningTagLabelPreset,
        OpeningTagParams, Schedule, ScheduleCategory, ScheduleColumn, ScheduleParams, Wall,
        WallPath,
    };

    for (size, scale) in PROFILES {
        let (mut h, view, left) = setup(size, scale);
        let wall = Wall::new(
            os_walls::WALL_TYPE,
            WallParams {
                name: "Numbering wall".into(),
                path: WallPath::Straight {
                    start: Point2::new(0., 6.),
                    end: Point2::new(16., 6.),
                },
                height: 3.,
                thickness: 0.2,
                level: h.app.active_level,
                material: None,
            },
        );
        let source = h.app.editor.document.model().openings[&left]
            .parameters
            .clone();
        let placed = |name: &str, offset, definition| {
            let mut p = source.clone();
            p.name = name.into();
            p.host = wall.id();
            p.offset = offset;
            p.definition = definition;
            Opening::new("core.opening", p)
        };
        let right = placed("Right door", 5., source.definition.clone());
        let hidden = placed("Hidden door", 9., source.definition.clone());
        let window = placed(
            "Window",
            13.,
            OpeningDefinition::Legacy {
                kind: OpeningKind::Window,
                width: 1.,
                height: 1.2,
                sill: 0.8,
            },
        );
        let right_id = right.id();
        let hidden_id = hidden.id();
        let window_id = window.id();
        let tag = OpeningTag::new(
            "core.opening_tag",
            OpeningTagParams {
                view,
                opening: left,
                position: Point2::new(1.5, 2.),
                label_preset: OpeningTagLabelPreset::Mark,
            },
        );
        let mut schedule_params = ScheduleParams::new("Door list", ScheduleCategory::Door);
        schedule_params.columns = vec![ScheduleColumn::Name, ScheduleColumn::Mark];
        let schedule = Schedule::new("core.schedule", schedule_params);
        let schedule_id = schedule.id();
        h.app
            .editor
            .commands(
                "Renumbering fixtures",
                vec![
                    Command::AddWall(wall),
                    Command::AddOpening(right),
                    Command::AddOpening(hidden),
                    Command::AddOpening(window),
                    Command::SetOpeningMark {
                        id: right_id,
                        mark: Some("D-002".into()),
                    },
                    Command::SetOpeningMark {
                        id: hidden_id,
                        mark: Some("d-001".into()),
                    },
                    Command::SetOpeningMark {
                        id: window_id,
                        mark: Some("D-002".into()),
                    },
                    Command::SetPlanHiddenOpenings {
                        view,
                        hidden: [hidden_id].into(),
                    },
                    Command::AddOpeningTag(tag.clone()),
                    Command::AddSchedule(schedule),
                ],
            )
            .unwrap();
        h.app.select(None);
        h.settle_plan();
        h.frame(vec![]);
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        let scene = h.app.editor.scene.clone();
        h.click("View");
        h.click("Renumber openings…");
        assert_eq!(h.app.editor.document.model(), &before);
        h.click("Cancel opening marks");
        assert_eq!(h.app.editor.document.history_stats(), history);

        h.click("Renumber openings…");
        h.app
            .editor
            .command(
                "Edit document during renumber preview",
                Command::RenameProject("Renumber stale preview".into()),
            )
            .unwrap();
        let after_external_edit = h.app.editor.document.model().clone();
        h.settle_plan();
        assert!(h.visible_text_rect("Apply opening marks").is_none());
        assert_eq!(h.app.editor.document.model(), &after_external_edit);
        h.app.editor.undo().unwrap();
        h.settle_plan();
        h.click("View");

        h.click("Renumber openings…");
        h.click("Apply opening marks");
        h.settle_plan();
        let after = h.app.editor.document.model().clone();
        assert_eq!(after.opening_mark(left), Some("D-002"));
        assert_eq!(after.opening_mark(right_id), Some("D-003"));
        assert_eq!(after.opening_mark(hidden_id), Some("d-001"));
        assert_eq!(after.opening_mark(window_id), Some("D-002"));
        assert_eq!(after.openings, before.openings);
        assert_eq!(after.opening_tags, before.opening_tags);
        assert_eq!(tag.parameters.label(&after).0, "D-002");
        let table = crate::opening_schedule::paper_table(&after, schedule_id).unwrap();
        assert_eq!(table.columns[1], "Mark");
        assert!(table.rows.iter().any(|row| row == &["Right door", "D-003"]));
        assert_eq!(h.app.editor.scene, scene);
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );

        h.click("View");
        h.click("Renumber openings…");
        let committed_history = h.app.editor.document.history_stats();
        if h.visible_text_rect("Apply opening marks").is_some() {
            h.click("Apply opening marks");
        }
        assert_eq!(h.app.editor.document.model(), &after);
        assert_eq!(h.app.editor.document.history_stats(), committed_history);
        h.frame(vec![escape()]);

        h.app.editor.undo().unwrap();
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.editor.redo().unwrap();
        assert_eq!(h.app.editor.document.model(), &after);

        h.app.select(Some(right_id));
        h.settle_plan();
        h.click("View");
        h.click("Renumber openings…");
        h.click("Selected openings");
        h.click("D-");
        h.replace_focused("N-");
        assert_eq!(h.app.editor.document.model(), &after);
        h.click("Apply opening marks");
        h.settle_plan();
        assert_eq!(
            h.app.editor.document.model().opening_mark(left),
            Some("D-002")
        );
        assert_eq!(
            h.app.editor.document.model().opening_mark(right_id),
            Some("N-001")
        );
    }
}

#[test]
fn opening_mark_properties_apply_without_changing_name() {
    for (size, scale) in PROFILES {
        let (mut h, _, opening) = setup(size, scale);
        h.app
            .editor
            .command(
                "Seed mark",
                Command::SetOpeningMark {
                    id: opening,
                    mark: Some("Seed mark".into()),
                },
            )
            .unwrap();
        h.app.select(Some(opening));
        h.settle_plan();
        h.frame(vec![]);
        let original = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        h.click("Seed mark");
        h.frame(vec![
            egui::Event::Key {
                key: egui::Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers {
                    ctrl: true,
                    command: true,
                    ..Default::default()
                },
            },
            egui::Event::Text("Custom-015".into()),
        ]);
        assert_eq!(h.app.editor.document.model(), &original);
        assert_eq!(h.app.editor.document.history_stats(), history);
        h.click("Apply mark");
        h.settle_plan();
        let result = h.app.editor.document.model();
        assert_eq!(result.opening_mark(opening), Some("Custom-015"));
        assert_eq!(result.openings, original.openings);
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        h.app.history(false);
        h.settle_plan();
        assert_eq!(h.app.editor.document.model(), &original);
    }
}

#[test]
fn tag_by_example_copies_the_preset_and_updates_existing_in_one_step() {
    use os_model::{
        Opening, OpeningDefinition, OpeningKind, OpeningTag, OpeningTagLabelPreset,
        OpeningTagParams, Wall, WallPath,
    };

    for (size, scale) in PROFILES {
        let (mut h, view, example_opening) = setup(size, scale);
        let wall = Wall::new(
            os_walls::WALL_TYPE,
            WallParams {
                name: "Tag targets".into(),
                path: WallPath::Straight {
                    start: Point2::new(0., 8.),
                    end: Point2::new(30., 8.),
                },
                height: 3.,
                thickness: 0.2,
                level: h.app.active_level,
                material: None,
            },
        );
        let host = wall.id();
        let opening = h.app.editor.document.model().openings[&example_opening]
            .parameters
            .clone();
        let target_door = |name: &str, offset| {
            let mut params = opening.clone();
            params.host = host;
            params.name = name.into();
            params.offset = offset;
            Opening::new("core.opening", params)
        };
        let new_target = target_door("New target door", 13.);
        let existing_target = target_door("Existing target door", 4.);
        let hidden = target_door("Hidden target door", 22.);
        let mut window_params = opening;
        window_params.host = host;
        window_params.offset = 26.;
        window_params.name = "Window target".into();
        window_params.definition = OpeningDefinition::Legacy {
            kind: OpeningKind::Window,
            width: 1.,
            height: 1.2,
            sill: 0.8,
        };
        let window = Opening::new("core.opening", window_params);
        let new_target_id = new_target.id();
        let hidden_id = hidden.id();
        let example = OpeningTag::new(
            "core.opening_tag",
            OpeningTagParams {
                view,
                opening: example_opening,
                position: Point2::new(2., 2.),
                label_preset: OpeningTagLabelPreset::InstanceName,
            },
        );
        let existing = OpeningTag::new(
            "core.opening_tag",
            OpeningTagParams {
                view,
                opening: existing_target.id(),
                position: Point2::new(4.5, 10.),
                label_preset: OpeningTagLabelPreset::Full,
            },
        );
        h.app
            .editor
            .commands(
                "Tag by example fixtures",
                vec![
                    Command::AddWall(wall),
                    Command::AddOpening(new_target),
                    Command::AddOpening(existing_target),
                    Command::AddOpening(hidden),
                    Command::AddOpening(window),
                    Command::AddOpeningTag(example.clone()),
                    Command::AddOpeningTag(existing.clone()),
                    Command::SetPlanHiddenOpenings {
                        view,
                        hidden: [hidden_id].into(),
                    },
                ],
            )
            .unwrap();
        h.app.select(Some(example.id()));
        h.settle_plan();
        h.frame(vec![]);
        let before = h.app.editor.document.model().clone();
        let scene = h.app.editor.scene.clone();
        let history = h.app.editor.document.history_stats();

        h.click("Tag by Example…");
        assert_eq!(h.app.editor.document.model(), &before);
        h.click("Cancel opening tags");
        assert_eq!(h.app.editor.document.history_stats(), history);

        h.click("Tag by Example…");
        let mut changed_preset = example.parameters.clone();
        changed_preset.label_preset = OpeningTagLabelPreset::DimensionsOnly;
        h.app
            .editor
            .command(
                "Change the example during preview",
                Command::UpdateOpeningTag {
                    id: example.id(),
                    parameters: changed_preset,
                },
            )
            .unwrap();
        let after_source_change = h.app.editor.document.model().clone();
        h.settle_plan();
        assert!(h.visible_text_rect("Apply opening tags").is_none());
        assert_eq!(h.app.editor.document.model(), &after_source_change);
        h.app.editor.undo().unwrap();
        h.app.select(Some(example.id()));
        h.settle_plan();
        h.frame(vec![]);

        h.click("Tag by Example…");
        h.click("Clear selection");
        h.click("Update existing tags");
        let empty_batch_history = h.app.editor.document.history_stats();
        h.click("Apply opening tags");
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), empty_batch_history);

        h.click("Tag by Example…");
        h.click("Apply opening tags");
        h.settle_plan();
        assert_eq!(
            h.app.editor.document.model().opening_tags.len(),
            3,
            "{}",
            h.app.status
        );
        assert_eq!(
            h.app.editor.document.model().opening_tags[&existing.id()],
            existing
        );
        h.app.editor.undo().unwrap();
        h.app.select(Some(example.id()));
        h.settle_plan();
        h.frame(vec![]);

        h.click("Tag by Example…");
        h.click("Update existing tags");
        assert_eq!(h.app.editor.document.model(), &before);
        h.click("Apply opening tags");
        h.settle_plan();
        let after = h.app.editor.document.model().clone();
        assert_eq!(after.opening_tags.len(), 3);
        assert_eq!(after.opening_tags[&example.id()], example);
        let updated = &after.opening_tags[&existing.id()];
        assert_eq!(updated.parameters.position, existing.parameters.position);
        assert_eq!(updated.parameters.view, view);
        assert_eq!(updated.parameters.opening, existing.parameters.opening);
        assert_eq!(
            updated.parameters.label_preset,
            OpeningTagLabelPreset::InstanceName
        );
        let created = after
            .opening_tags
            .values()
            .find(|tag| tag.parameters.opening == new_target_id)
            .unwrap();
        assert_eq!(
            created.parameters.label_preset,
            OpeningTagLabelPreset::InstanceName
        );
        assert_eq!(created.parameters.label(&after).0, "New target door");
        assert_eq!(h.app.editor.scene, scene);
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        h.app.editor.undo().unwrap();
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.editor.redo().unwrap();
        assert_eq!(h.app.editor.document.model(), &after);
    }
}

#[test]
fn tag_all_avoids_an_existing_crossing_leader_at_both_dpis() {
    use os_model::{Opening, OpeningTag, OpeningTagLabelPreset, OpeningTagParams, Wall, WallPath};
    for (size, scale) in PROFILES {
        let (mut h, view, door) = setup(size, scale);
        let level = h.app.active_level;
        let model = h.app.editor.document.model();
        let mut settings = model.views[&view].parameters.plan.unwrap();
        settings.scale_denominator = 100.;
        let mut params = model.openings[&door].parameters.clone();
        // The default leader from (1.45, 0) runs up to y=0.5. The
        // pre-existing leader spans both sides of it at y=0.25.
        let wall = Wall::new(
            os_walls::WALL_TYPE,
            WallParams {
                name: "Return".into(),
                path: WallPath::Straight {
                    start: Point2::new(-6., 0.25),
                    end: Point2::new(-2., 0.25),
                },
                height: 3.,
                thickness: 0.2,
                level,
                material: None,
            },
        );
        params.host = wall.id();
        params.name = "Side".into();
        let other = Opening::new("core.opening", params);
        let fixed = OpeningTag::new(
            "core.opening_tag",
            OpeningTagParams {
                view,
                opening: other.id(),
                position: Point2::new(8., 0.25),
                label_preset: OpeningTagLabelPreset::InstanceName,
            },
        );
        h.app
            .editor
            .update_floor_plan(view, "Crossing", level, settings)
            .unwrap();
        h.app
            .editor
            .commands(
                "Fixed leader",
                vec![
                    Command::AddWall(wall),
                    Command::AddOpening(other),
                    Command::AddOpeningTag(fixed.clone()),
                ],
            )
            .unwrap();
        h.settle_plan();
        h.frame(vec![]);
        let before = h.app.editor.document.model().clone();
        h.click("View");
        h.click("Tag All Untagged…");
        assert_eq!(h.app.editor.document.model(), &before);
        h.click("Apply opening tags");
        h.settle_plan();
        let after = h.app.editor.document.model();
        assert_eq!(after.opening_tags[&fixed.id()], fixed);
        assert_eq!(after.opening_tags.len(), 2, "{}", h.app.status);
        let drawing = h.app.editor.native_drawing(view).unwrap();
        let ctx = h.app.editor.native_plan_context(view).unwrap();
        let tags = drawing.opening_tags(ctx).unwrap();
        let new = tags.iter().find(|tag| tag.opening == door).unwrap();
        assert!(new.anchor.y < 0., "{:?}", new.anchor);
        let existing = tags.iter().find(|tag| tag.entity == fixed.id()).unwrap();
        assert!(existing.leader_source.unwrap().x < new.leader_source.unwrap().x);
        assert!(existing.anchor.x > new.anchor.x);
        h.app.history(false);
        assert_eq!(h.app.editor.document.model(), &before);
    }
}

#[test]
fn tag_all_mixed_categories_apply_live_presets_and_undo_at_both_dpis() {
    use os_model::{Opening, OpeningDefinition, OpeningKind, OpeningTagLabelPreset};
    for (size, scale) in PROFILES {
        let (mut h, view, door) = setup(size, scale);
        let mut p = h.app.editor.document.model().openings[&door]
            .parameters
            .clone();
        p.name = "W-02".into();
        p.offset = 2.6;
        p.definition = OpeningDefinition::Legacy {
            kind: OpeningKind::Window,
            width: 1.,
            height: 1.2,
            sill: 0.8,
        };
        let window = Opening::new("core.opening", p);
        let window_id = window.id();
        h.app
            .editor
            .command("Window", Command::AddOpening(window))
            .unwrap();
        h.settle_plan();
        h.click("Room");
        h.click_at(h.plan_point(view, Point2::new(1., 1.5)));
        h.frame(vec![escape()]);
        h.settle_plan();
        let before = h.app.editor.document.model().clone();
        let room = *before.rooms.keys().next().unwrap();
        let history = h.app.editor.document.history_stats();
        h.app.select(Some(room));
        h.frame(vec![]);
        h.click("View");
        h.click("Tag All Untagged…");
        h.click("Rooms");
        h.frame(vec![]);
        h.click("Selected elements");
        h.click("Include room area");
        h.frame(vec![]);
        assert!(h.visible_text_rect("1 proposed · 0 skipped").is_some());
        h.click("Cancel tags");
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
        h.click("View");
        h.click("Tag All Untagged…");
        h.click("Elbow");
        h.click("Door · Full");
        h.frame(vec![]);
        h.click("Instance name");
        h.frame(vec![]);
        h.click("Window · Full");
        h.frame(vec![]);
        h.click("Dimensions only");
        h.click("Rooms");
        h.frame(vec![]);
        assert!(h.visible_text_rect("3 proposed · 0 skipped").is_some());
        assert_eq!(h.app.editor.document.model(), &before);
        h.click("Apply tags");
        h.settle_plan();
        let after = h.app.editor.document.model().clone();
        assert_eq!(after.room_tags.len(), 1, "{}", h.app.status);
        assert_eq!(after.opening_tags.len(), 2);
        let tag = after.room_tags.values().next().unwrap();
        assert!(tag.shows_area());
        assert_eq!(tag.parameters.room, room);
        let preset = |id| {
            after
                .opening_tags
                .values()
                .find(|t| t.parameters.opening == id)
                .unwrap()
                .parameters
                .label_preset
        };
        assert!(
            after
                .opening_tags
                .values()
                .all(|tag| tag.leader_style() == os_model::OpeningTagLeader::Elbow)
        );
        assert_eq!(preset(door), OpeningTagLabelPreset::InstanceName);
        assert_eq!(preset(window_id), OpeningTagLabelPreset::DimensionsOnly);
        let drawing = h.app.editor.native_drawing(view).unwrap();
        let context = h.app.editor.native_plan_context(view).unwrap();
        assert!(
            drawing.room_tags(context).unwrap()[0]
                .label
                .ends_with("12.00 m²")
        );
        assert!(
            drawing
                .opening_tags(context)
                .unwrap()
                .iter()
                .any(|t| t.label == "D-01")
        );
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        h.click("View");
        h.click("Tag All Untagged…");
        h.click("Rooms");
        h.frame(vec![]);
        assert!(h.visible_text_rect("0 proposed · 3 skipped").is_some());
        h.click("Apply tags");
        assert_eq!(h.app.editor.document.model(), &after);
        h.app.history(false);
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.history(true);
        assert_eq!(h.app.editor.document.model(), &after);
    }
}

#[test]
fn tag_all_untagged_respects_view_and_selection_and_commits_one_batch() {
    use os_model::{
        Opening, OpeningDefinition, OpeningKind, OpeningTag, OpeningTagParams, PlanViewCrop, Wall,
        WallPath,
    };

    for (size, scale) in PROFILES {
        let (mut h, view, door) = setup(size, scale);
        let level = h.app.active_level;
        let host = Wall::new(
            os_walls::WALL_TYPE,
            WallParams {
                name: "Window wall".into(),
                path: WallPath::Straight {
                    start: Point2::new(0., 8.),
                    end: Point2::new(16., 8.),
                },
                height: 3.,
                thickness: 0.2,
                level,
                material: None,
            },
        );
        let mut window_params = h.app.editor.document.model().openings[&door]
            .parameters
            .clone();
        window_params.host = host.id();
        window_params.definition = OpeningDefinition::Legacy {
            kind: OpeningKind::Window,
            width: 1.,
            height: 1.2,
            sill: 0.8,
        };
        let window = |name: &str, offset| {
            let mut params = window_params.clone();
            params.name = name.into();
            params.offset = offset;
            Opening::new("core.opening", params)
        };
        let shown = window("W-visible", 2.);
        let hidden = window("W-hidden", 5.);
        let tagged = window("W-tagged", 8.);
        let cropped = window("W-cropped", 13.);
        let shown_id = shown.id();
        let hidden_id = hidden.id();
        let existing = OpeningTag::new(
            "core.opening_tag",
            OpeningTagParams {
                view,
                opening: tagged.id(),
                position: Point2::new(30., 8.),
                label_preset: Default::default(),
            },
        );
        let mut settings = h.app.editor.document.model().views[&view]
            .parameters
            .plan
            .unwrap();
        settings.crop = Some(PlanViewCrop {
            min: Point2::new(-2., -2.),
            max: Point2::new(11., 10.),
        });
        settings.annotation_crop = Some(PlanViewCrop {
            min: Point2::new(-4., -3.),
            max: Point2::new(12., 13.),
        });
        h.app
            .editor
            .update_floor_plan(view, "Batch tags", level, settings)
            .unwrap();
        h.app
            .editor
            .commands(
                "Batch tag fixtures",
                vec![
                    Command::AddWall(host),
                    Command::AddOpening(shown),
                    Command::AddOpening(hidden),
                    Command::AddOpening(tagged),
                    Command::AddOpening(cropped),
                    Command::AddOpeningTag(existing.clone()),
                    Command::SetPlanHiddenOpenings {
                        view,
                        hidden: [hidden_id].into(),
                    },
                ],
            )
            .unwrap();
        h.app.select(None);
        h.settle_plan();
        let before = h.app.editor.document.model().clone();
        let scene = h.app.editor.scene.clone();
        let history = h.app.editor.document.history_stats();

        h.click("View");
        h.click("Tag All Untagged…");
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
        h.click("Cancel opening tags");
        assert_eq!(h.app.editor.document.model(), &before);
        h.click("View");
        h.click("Tag All Untagged…");
        h.frame(vec![escape()]);
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);

        h.click("View");
        h.click("Tag All Untagged…");
        h.click("Apply opening tags");
        h.settle_plan();
        let committed = h.app.editor.document.model().clone();
        assert_eq!(committed.opening_tags.len(), 3, "{}", h.app.status);
        assert_eq!(committed.opening_tags[&existing.id()], existing);
        let added: std::collections::BTreeSet<_> = committed
            .opening_tags
            .values()
            .filter(|tag| tag.id() != existing.id())
            .map(|tag| tag.parameters.opening)
            .collect();
        assert_eq!(added, [door, shown_id].into());
        assert_eq!(h.app.editor.scene, scene);
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        let context = h.app.editor.native_plan_context(view).unwrap();
        let drawing = h.app.editor.native_drawing(view).unwrap();
        let viewport = os_render::sheet::PaperViewport {
            center_mm: Point2::new(210., 145.),
            width_mm: 390.,
            height_mm: 230.,
            model_center_m: Point2::new(5., 5.),
            scale_denominator: settings.scale_denominator,
        };
        let paper = os_render::sheet::compose_view_sheet(
            os_render::sheet::PaperSheetInfo {
                width_mm: 420.,
                height_mm: 297.,
                number: "A101",
                name: "Batch tags",
            },
            "Batch tags",
            viewport,
            context,
            &drawing,
        )
        .unwrap();
        let annotation_graphics = os_render::sheet::annotation_graphics(
            context,
            &drawing,
            viewport,
            context.annotation_crop.unwrap(),
        )
        .unwrap();
        for opening in added {
            let graphic = drawing
                .opening_tags(context)
                .unwrap()
                .iter()
                .find(|tag| tag.opening == opening)
                .unwrap();
            assert!(graphic.leader_source.is_some());
            let position = settings.annotation_crop.unwrap();
            assert!(
                graphic.anchor.x >= position.min.x
                    && graphic.anchor.x <= position.max.x
                    && graphic.anchor.y >= position.min.y
                    && graphic.anchor.y <= position.max.y
            );
            let marks = &annotation_graphics
                .iter()
                .find(|annotation| annotation.entity == graphic.entity)
                .unwrap()
                .marks;
            let label: String = marks
                .iter()
                .filter_map(|mark| match &mark.kind {
                    os_render::sheet::PaperMarkKind::Text { text, .. } => Some(text.as_str()),
                    _ => None,
                })
                .collect();
            assert_eq!(label, graphic.label);
            assert_eq!(
                marks
                    .iter()
                    .filter(|mark| matches!(
                        mark.kind,
                        os_render::sheet::PaperMarkKind::Path { .. }
                    ))
                    .count(),
                5
            );
            assert!(marks.iter().all(|mark| paper.marks().contains(mark)));
        }
        assert!(annotation_graphics.iter().all(|annotation| {
            annotation.entity != existing.id()
                || annotation
                    .marks
                    .iter()
                    .all(|mark| !matches!(mark.kind, os_render::sheet::PaperMarkKind::Text { .. }))
        }));

        h.click("View");
        h.click("Tag All Untagged…");
        h.click("Apply opening tags");
        assert_eq!(h.app.editor.document.model(), &committed);
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        h.frame(vec![escape()]);

        h.app.editor.undo().unwrap();
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.editor.redo().unwrap();
        assert_eq!(h.app.editor.document.model(), &committed);
        h.app.editor.undo().unwrap();
        h.app.select(Some(shown_id));
        h.settle_plan();

        h.click("View");
        h.click("Tag All Untagged…");
        h.click("Selected openings");
        h.click("Apply opening tags");
        h.settle_plan();
        let selected = h.app.editor.document.model();
        assert_eq!(selected.opening_tags.len(), 2);
        assert!(
            selected
                .opening_tags
                .values()
                .any(|tag| tag.parameters.opening == shown_id)
        );
        assert!(
            selected
                .opening_tags
                .values()
                .all(|tag| tag.parameters.opening != door)
        );

        h.click("View");
        h.click("Tag All Untagged…");
        h.app
            .editor
            .command(
                "Change visibility while previewing",
                Command::SetPlanHiddenOpenings {
                    view,
                    hidden: [hidden_id, door].into(),
                },
            )
            .unwrap();
        let after_visibility = h.app.editor.document.model().clone();
        let after_visibility_history = h.app.editor.document.history_stats();
        h.settle_plan();
        assert!(!h.output.shapes.iter().any(|shape| matches!(
            &shape.shape,
            egui::Shape::Text(text) if text.galley.job.text == "Apply opening tags"
        )));
        assert_eq!(h.app.editor.document.model(), &after_visibility);
        assert_eq!(
            h.app.editor.document.history_stats(),
            after_visibility_history
        );
    }
}

#[test]
fn shared_lengths_parameter_only_changes_reach_canvas_tags_sheet_and_scene() {
    use os_model::*;
    for (size, scale) in PROFILES {
        let (mut h, view, opening) = setup(size, scale);
        let ty = OpeningType::new(
            "core.opening_type",
            OpeningTypeParams {
                name: "Shared window".into(),
                kind: OpeningKind::Window,
                width: 0.9,
                height: 1.2,
                sill: 0.8,
                family: Default::default(),
                window_operation: Default::default(),
                pane_position: Default::default(),
            },
        );
        let type_id = ty.id();
        let p = LengthParameter::new(
            "core.length_parameter",
            LengthParameterParams {
                formula: Some("0.3m * 3".into()),
                name: "Width".into(),
                unit: LengthUnit::Metres,
                value: 0.9,
            },
        );
        let pid = p.id();
        let mut params = h.app.editor.document.model().openings[&opening]
            .parameters
            .clone();
        params.definition = OpeningDefinition::Typed { type_id };
        h.app
            .editor
            .document
            .execute(
                "Shared type",
                vec![
                    Command::AddOpeningType(ty),
                    Command::AddLengthParameter(p),
                    Command::SetOpeningTypeLengthBindings {
                        id: type_id,
                        bindings: OpeningTypeLengthBindings {
                            width: Some(pid),
                            ..Default::default()
                        },
                    },
                    Command::UpdateOpening {
                        id: opening,
                        parameters: params,
                    },
                ],
            )
            .unwrap();
        h.app.editor.regenerate().unwrap();
        h.settle_plan();
        place(&mut h, view, opening);
        h.app.create_sheet_from_active_view();
        h.settle_plan();
        let before = h.app.editor.scene[&opening].clone();
        let before_label = tag_graphic(&h, view).label;
        h.app
            .editor
            .command(
                "Shared width",
                Command::UpdateLengthParameter {
                    id: pid,
                    parameters: LengthParameterParams {
                        formula: Some("1m + 0.1m".into()),
                        name: "Width".into(),
                        unit: LengthUnit::Metres,
                        value: 1.1,
                    },
                },
            )
            .unwrap();
        h.settle_plan();
        let label = tag_graphic(&h, view).label;
        assert_ne!(label, before_label);
        assert!(label.contains("1.100 × 1.200"));
        assert_ne!(h.app.editor.scene[&opening], before);
        let schedule = Schedule::new(
            "core.schedule",
            ScheduleParams::new("Formula schedule", ScheduleCategory::Window),
        );
        let schedule_id = schedule.id();
        h.app
            .editor
            .command("Schedule", Command::AddSchedule(schedule))
            .unwrap();
        let table =
            crate::opening_schedule::paper_table(h.app.editor.document.model(), schedule_id)
                .unwrap();
        assert!(table.rows.iter().flatten().any(|v| v == "1.100"));
        h.settle_plan();
        let page = h.app.sheet_page().unwrap();
        assert!(page.marks().iter().any(|m| matches!(&m.kind, os_render::sheet::PaperMarkKind::Text { text, .. } if text == &label)));
    }
}

#[test]
fn opening_tag_only_orphan_plan_has_no_empty_geometry_warning() {
    for (size, scale) in PROFILES {
        let (mut h, view, opening) = setup(size, scale);
        let tag = place(&mut h, view, opening);
        let mut commands = vec![Command::RemoveOpening(opening)];
        commands.extend(
            h.app
                .editor
                .document
                .model()
                .walls
                .keys()
                .copied()
                .map(Command::RemoveWall),
        );
        h.app
            .editor
            .document
            .execute("Remove geometry", commands)
            .unwrap();
        h.settle_plan();
        assert!(h.app.editor.document.model().walls.is_empty());
        assert_eq!(canvas_text(&h, "Opening tag · Missing opening"), 1);
        assert_eq!(
            canvas_text(&h, "No visible plan geometry with these settings"),
            0
        );
        h.app.select(None);
        h.frame(vec![]);
        h.click_at(h.plan_point(view, Point2::new(2., 1.5)));
        assert_eq!(h.app.selected, Some(tag));
    }
}

#[test]
fn opening_tag_typed_window_live_rehost_orphan_and_sheet_vector_output() {
    use os_model::{
        OpeningDefinition, OpeningFamily, OpeningKind, OpeningType, OpeningTypeParams,
        WindowPanePosition,
    };
    use os_render::sheet::PaperMarkKind;
    for (size, scale) in PROFILES {
        let (mut h, view, opening) = setup(size, scale);
        let ty = OpeningType::new(
            "core.opening_type",
            OpeningTypeParams {
                window_operation: Default::default(),
                name: "W900".into(),
                family: OpeningFamily::default(),
                kind: OpeningKind::Window,
                width: 0.9,
                height: 1.2,
                sill: 0.8,
                pane_position: WindowPanePosition::Center,
            },
        );
        let type_id = ty.id();
        let mut parameters = h.app.editor.document.model().openings[&opening]
            .parameters
            .clone();
        parameters.name = "W-01".into();
        parameters.definition = OpeningDefinition::Typed { type_id };
        h.app
            .editor
            .document
            .execute(
                "Window",
                vec![
                    Command::AddOpeningType(ty),
                    Command::UpdateOpening {
                        id: opening,
                        parameters,
                    },
                ],
            )
            .unwrap();
        h.settle_plan();
        let tag = place(&mut h, view, opening);
        let mut saved = h.app.editor.document.model().opening_tags[&tag].clone();
        assert_eq!(
            tag_graphic(&h, view).leader_source,
            Some(Point2::new(1.45, 0.))
        );
        let mut parameters = h.app.editor.document.model().opening_types[&type_id]
            .parameters
            .clone();
        parameters.name = "W1000".into();
        parameters.width = 1.;
        h.app
            .editor
            .command(
                "Type",
                Command::UpdateOpeningType {
                    id: type_id,
                    parameters,
                },
            )
            .unwrap();
        h.settle_plan();
        let label = "W-01 · W1000 · 1.000 × 1.200 m";
        assert_eq!(canvas_text(&h, label), 1);
        assert_eq!(
            tag_graphic(&h, view).leader_source,
            Some(Point2::new(1.5, 0.))
        );
        assert_tag_leader(&h, view, &tag_graphic(&h, view));
        let target = h
            .app
            .editor
            .document
            .model()
            .walls
            .values()
            .find(|w| w.parameters.start() == Point2::new(4., 3.))
            .unwrap()
            .id();
        let mut parameters = h.app.editor.document.model().openings[&opening]
            .parameters
            .clone();
        parameters.host = target;
        h.app
            .editor
            .command(
                "Rehost",
                Command::UpdateOpening {
                    id: opening,
                    parameters,
                },
            )
            .unwrap();
        h.settle_plan();
        assert_eq!(canvas_text(&h, label), 1);
        assert_eq!(h.app.editor.document.model().opening_tags[&tag], saved);
        assert_eq!(
            tag_graphic(&h, view).leader_source,
            Some(Point2::new(2.5, 3.))
        );
        assert_tag_leader(&h, view, &tag_graphic(&h, view));
        h.app.create_sheet_from_active_view();
        h.settle_plan();
        let page = h.app.sheet_page().unwrap();
        assert!(page.marks().iter().any(|m| m.clip.is_some()
            && matches!(&m.kind, PaperMarkKind::Text { text, .. } if text == label)));
        let index = page
            .marks()
            .iter()
            .position(|m| {
                matches!(&m.kind,
            PaperMarkKind::Text { text, .. } if text == label)
            })
            .unwrap();
        let leader = &page.marks()[index - 1];
        let PaperMarkKind::Path {
            points_mm,
            closed: false,
            stroke: Some(_),
            fill: None,
        } = &leader.kind
        else {
            panic!("tag vector path must precede text")
        };
        assert_eq!(points_mm.len(), 2);
        assert!(!page.marks()[index].clip.unwrap().contains(points_mm[1]));
        let vector_path = format!(
            "{:.6} {:.6} m\n{:.6} {:.6} l",
            points_mm[0].x * 72. / 25.4,
            (page.height_mm - points_mm[0].y) * 72. / 25.4,
            points_mm[1].x * 72. / 25.4,
            (page.height_mm - points_mm[1].y) * 72. / 25.4
        );
        let pdf = String::from_utf8(page.to_pdf().unwrap()).unwrap();
        assert!(pdf.find(&vector_path).unwrap() < pdf.find("572D3031").unwrap());
        assert!(
            pdf.contains("572D3031"),
            "opening tag text must be emitted into vector PDF"
        );
        let mut parameters = h.app.editor.document.model().opening_tags[&tag]
            .parameters
            .clone();
        parameters.label_preset = os_model::OpeningTagLabelPreset::DimensionsOnly;
        h.app
            .editor
            .command(
                "Short tag label",
                Command::UpdateOpeningTag {
                    id: tag,
                    parameters,
                },
            )
            .unwrap();
        h.settle_plan();
        let short_label = "1.000 × 1.200 m";
        assert_eq!(tag_graphic(&h, view).label, short_label);
        let short_page = h.app.sheet_page().unwrap();
        assert!(short_page.marks().iter().any(|mark| matches!(
            &mark.kind,
            PaperMarkKind::Text { text, .. } if text == short_label
        )));
        let short_pdf = String::from_utf8(short_page.to_pdf().unwrap()).unwrap();
        assert!(short_pdf.contains("<312E30303020D720312E323030206D> Tj"));
        saved = h.app.editor.document.model().opening_tags[&tag].clone();
        h.app.history(false);
        h.settle_plan();
        assert_eq!(tag_graphic(&h, view).label, label);
        h.app.history(true);
        h.settle_plan();
        assert_eq!(tag_graphic(&h, view).label, short_label);
        h.app
            .editor
            .command("Delete", Command::RemoveOpening(opening))
            .unwrap();
        h.settle_plan();
        let page = h.app.sheet_page().unwrap();
        assert!(tag_graphic(&h, view).leader_source.is_none());
        assert!(page.marks().iter().any(|m|
            matches!(&m.kind, PaperMarkKind::Text { text, .. } if text == "Opening tag · Missing opening")));
        assert_eq!(h.app.editor.document.model().opening_tags[&tag], saved);
        h.app.history(false);
        h.settle_plan();
        assert!(
            h.app.sheet_page().unwrap().marks().iter().any(
                |m| matches!(&m.kind, PaperMarkKind::Text { text, .. } if text == short_label)
            )
        );
    }
}
use super::*;

const PROFILES: [(egui::Vec2, f32); 2] = [
    (egui::vec2(1280., 800.), 1.),
    (egui::vec2(1000., 650.), 1.5),
];

fn button(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        pressed,
        button: egui::PointerButton::Primary,
        modifiers: egui::Modifiers::NONE,
    }
}
fn escape() -> egui::Event {
    egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}
pub(super) fn setup(size: egui::Vec2, scale: f32) -> (Harness, Id, Id) {
    let mut h = Harness::at_size(size, scale);
    let level = h.app.active_level;
    for (start, end) in [
        (Point2::new(0., 0.), Point2::new(4., 0.)),
        (Point2::new(4., 0.), Point2::new(4., 3.)),
        (Point2::new(4., 3.), Point2::new(0., 3.)),
        (Point2::new(0., 3.), Point2::new(0., 0.)),
    ] {
        h.app
            .editor
            .command(
                "Boundary",
                Command::AddWall(os_model::Wall::new(
                    "org.openstructure.walls.wall",
                    WallParams {
                        name: "Boundary".into(),
                        path: os_model::WallPath::Straight { start, end },
                        height: 3.,
                        thickness: 0.2,
                        level,
                        material: None,
                    },
                )),
            )
            .unwrap();
    }
    let view = h.app.editor.create_floor_plan("Tag plan", level).unwrap();
    h.app.focus_plan(Some(view));
    h.settle_plan();
    let host = h
        .app
        .editor
        .document
        .model()
        .walls
        .values()
        .find(|w| {
            w.parameters.start() == Point2::new(0., 0.) && w.parameters.end() == Point2::new(4., 0.)
        })
        .unwrap()
        .id();
    let opening = os_model::Opening::new(
        "core.opening",
        os_model::OpeningParams {
            open_state: Default::default(),
            name: "D-01".into(),
            host,
            offset: 1.,
            definition: os_model::OpeningDefinition::Legacy {
                kind: os_model::OpeningKind::Door,
                width: 0.9,
                height: 2.1,
                sill: 0.,
            },
            width_override: None,
            height_override: None,
            sill_override: None,
            pane_position_override: None,
            lite_side_override: None,
            hinge: Default::default(),
            swing: Default::default(),
        },
    );
    let opening = {
        let id = opening.id();
        h.app
            .editor
            .command("Opening", Command::AddOpening(opening))
            .unwrap();
        id
    };
    h.frame(vec![escape()]);
    h.settle_plan();
    h.frame(vec![]);
    assert_eq!(h.ctx.pixels_per_point(), scale);
    (h, view, opening)
}
fn place(h: &mut Harness, view: Id, opening: Id) -> Id {
    h.app.select(Some(opening));
    h.frame(vec![]);
    h.click("Opening Tag");
    h.click_at(h.plan_point(view, Point2::new(2., 1.5)));
    h.settle_plan();
    h.frame(vec![]);
    assert_eq!(
        h.app.editor.document.model().opening_tags.len(),
        1,
        "{}",
        h.app.status
    );
    *h.app
        .editor
        .document
        .model()
        .opening_tags
        .keys()
        .next()
        .unwrap()
}
fn start_drag(h: &mut Harness, view: Id, tag: Id) -> egui::Pos2 {
    let position = h.app.editor.document.model().opening_tags[&tag]
        .parameters
        .position;
    let from = h.plan_point(view, position);
    h.frame(vec![egui::Event::PointerMoved(from)]);
    h.frame(vec![button(from, true)]);
    from
}
fn canvas_text(h: &Harness, text: &str) -> usize {
    let canvas = h.app.plans.canvas_rect.unwrap();
    h.output
        .shapes
        .iter()
        .filter(|shape| match &shape.shape {
            egui::Shape::Text(t) => t.galley.job.text == text && canvas.contains(t.pos),
            _ => false,
        })
        .count()
}

fn tag_graphic(h: &Harness, view: Id) -> os_render::plan::PlanOpeningTag {
    let context = h.app.editor.native_plan_context(view).unwrap();
    h.app
        .plans
        .drawing
        .as_ref()
        .unwrap()
        .opening_tags(context)
        .unwrap()[0]
        .clone()
}

fn assert_tag_leader(h: &Harness, view: Id, graphic: &os_render::plan::PlanOpeningTag) {
    assert_tag_leader_count(h, view, graphic, 1);
}

fn assert_tag_leader_count(
    h: &Harness,
    view: Id,
    graphic: &os_render::plan::PlanOpeningTag,
    count: usize,
) {
    let context = h.app.editor.native_plan_context(view).unwrap();
    let rect = h.app.plans.canvas_rect.unwrap();
    let size = [f64::from(rect.width()), f64::from(rect.height())];
    let origin = h
        .app
        .plans
        .test_screen_point(view, Point2::default())
        .unwrap()
        - rect.min;
    let unit = h
        .app
        .plans
        .test_screen_point(view, Point2::new(1., 0.))
        .unwrap()
        - rect.min;
    let ppm = f64::from(unit.x - origin.x);
    let camera = os_render::plan::PlanCamera {
        center: Point2::new(
            (size[0] * 0.5 - f64::from(origin.x)) / ppm,
            (f64::from(origin.y) - size[1] * 0.5) / ppm,
        ),
        pixels_per_metre: ppm,
    };
    let legs = graphic.leader_segments(context, camera, size).unwrap();
    assert!(legs[0].is_some(), "visible leader");
    for (a, b) in legs.into_iter().flatten() {
        let expected = [
            rect.min + egui::vec2(a.x as f32, a.y as f32),
            rect.min + egui::vec2(b.x as f32, b.y as f32),
        ];
        assert_eq!(
            h.output
                .shapes
                .iter()
                .filter(|shape| matches!(&shape.shape,
        egui::Shape::LineSegment { points, .. } if points[0].distance(expected[0]) < 0.05
            && points[1].distance(expected[1]) < 0.05))
                .count(),
            count,
            "derived leader paint count"
        );
        assert!(expected.iter().all(|p| rect.contains(*p)));
        let midpoint = Point2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
        assert!(
            !graphic.hit(context, camera, size, midpoint).unwrap(),
            "leader must not pick the tag"
        );
        assert_eq!(
            h.app
                .plans
                .drawing
                .as_ref()
                .unwrap()
                .pick_opening_tag_screen(context, camera, size, midpoint)
                .unwrap(),
            None
        );
    }
}

fn reveal_browser(h: &mut Harness, label: &str) -> egui::Rect {
    for _ in 0..20 {
        if let Some(rect) = h.visible_text_rect(label) {
            return rect;
        }
        let pointer = h.text_rect("Project Browser").center() + egui::vec2(0., 75.);
        h.frame(vec![
            egui::Event::PointerMoved(pointer),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0., -90.),
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        for _ in 0..8 {
            h.frame(vec![]);
        }
    }
    panic!("Browser entry is not reachable: {label}");
}

#[test]
fn opening_tag_real_frames_place_move_live_label_select_and_pan_at_both_dpis() {
    for (size, scale) in PROFILES {
        let (mut h, view, opening) = setup(size, scale);
        h.app.select(Some(opening));
        h.frame(vec![]);
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        h.click("Opening Tag");
        h.frame(vec![egui::Event::PointerMoved(
            h.plan_point(view, Point2::new(2., 1.5)),
        )]);
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
        let label = "D-01 · Legacy · 0.900 × 2.100 m".to_owned();
        assert!(canvas_text(&h, &label) > 0, "placement preview missing");
        let preview = crate::plan::opening_tag_graphic(
            h.app.editor.document.model(),
            opening,
            &os_model::OpeningTagParams {
                label_preset: Default::default(),
                view,
                opening,
                position: Point2::new(2., 1.5),
            },
            h.app.editor.native_plan_context(view).unwrap(),
        )
        .unwrap();
        assert_tag_leader(&h, view, &preview);
        h.click_at(h.plan_point(view, Point2::new(2., 1.5)));
        h.settle_plan();
        h.frame(vec![]);
        let tag = *h
            .app
            .editor
            .document
            .model()
            .opening_tags
            .keys()
            .next()
            .unwrap();
        let placed = h.app.editor.document.model().clone();
        assert_tag_leader(&h, view, &tag_graphic(&h, view));
        assert_eq!(placed.opening_tags[&tag].parameters.opening, opening);
        assert_eq!(placed.opening_tags[&tag].parameters.view, view);
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        assert_eq!(
            canvas_text(&h, &label),
            1,
            "explicit tag suppresses automatic name/number"
        );
        h.app.history(false);
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.history(true);
        assert_eq!(h.app.editor.document.model(), &placed);
        h.settle_plan();
        h.frame(vec![]);
        h.app.select(None);
        h.frame(vec![]);
        h.click_at(h.plan_point(view, placed.opening_tags[&tag].parameters.position));
        assert_eq!(h.app.selected, Some(tag));
        assert_eq!(h.app.editor.document.model(), &placed);
        h.frame(vec![]);
        let camera_probe = h.plan_point(view, Point2::new(0., 0.));
        let from = start_drag(&mut h, view, tag);
        let to = from + egui::vec2(25., -18.);
        h.frame(vec![egui::Event::PointerMoved(to)]);
        let mut preview = tag_graphic(&h, view);
        let ppm = (h.plan_point(view, Point2::new(1., 0.)) - camera_probe).x;
        preview.anchor.x += f64::from((to.x - from.x) / ppm);
        preview.anchor.y -= f64::from((to.y - from.y) / ppm);
        assert_tag_leader(&h, view, &preview);
        assert_eq!(h.app.editor.document.model(), &placed);
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        assert_eq!(
            h.plan_point(view, Point2::new(0., 0.)),
            camera_probe,
            "tag preview must not pan"
        );
        h.frame(vec![button(to, false)]);
        h.settle_plan();
        h.frame(vec![]);
        let moved = h.app.editor.document.model().clone();
        assert_tag_leader(&h, view, &tag_graphic(&h, view));
        assert_ne!(
            moved.opening_tags[&tag].parameters.position,
            placed.opening_tags[&tag].parameters.position
        );
        assert_eq!(
            moved.opening_tags[&tag].header,
            placed.opening_tags[&tag].header
        );
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 2
        );
        assert_eq!(h.plan_point(view, Point2::new(0., 0.)), camera_probe);
        h.app.history(false);
        assert_eq!(h.app.editor.document.model(), &placed);
        h.app.history(true);
        assert_eq!(h.app.editor.document.model(), &moved);
        h.settle_plan();
        h.frame(vec![]);
        h.app.select(Some(opening));
        h.frame(vec![]);
        let mut parameters = h.app.editor.document.model().openings[&opening]
            .parameters
            .clone();
        parameters.name = "D-02".into();
        h.app
            .editor
            .command(
                "Rename",
                Command::UpdateOpening {
                    id: opening,
                    parameters,
                },
            )
            .unwrap();
        h.settle_plan();
        h.frame(vec![]);
        let ctx = h.app.editor.native_plan_context(view).unwrap();
        let tags = h
            .app
            .plans
            .drawing
            .as_ref()
            .unwrap()
            .opening_tags(ctx)
            .unwrap();
        assert_eq!(tags[0].label, "D-02 · Legacy · 0.900 × 2.100 m");
        assert_eq!(tags[0].entity, tag);
        assert_eq!(canvas_text(&h, "D-02 · Legacy · 0.900 × 2.100 m"), 1);
        assert_eq!(
            h.app.editor.document.model().opening_tags,
            moved.opening_tags
        );
        h.app.select(None);
        h.frame(vec![]);
        let probe = h.plan_point(view, Point2::new(0., 0.));
        let ordinary = h.plan_point(view, Point2::new(0.5, 0.5));
        let before_pan = h.app.editor.document.model().clone();
        h.drag(ordinary, ordinary + egui::vec2(35., 20.));
        assert_ne!(h.plan_point(view, Point2::new(0., 0.)), probe);
        assert_eq!(h.app.editor.document.model(), &before_pan);
    }
}

#[test]
fn opening_tag_real_frames_invalid_release_escape_and_stale_cancel_through_release() {
    for (size, scale) in PROFILES {
        for case in [
            "outside", "escape", "revision", "session", "drawing", "view", "crop", "provider",
        ] {
            if case == "provider" && !cfg!(feature = "external-plugins") {
                continue;
            }
            let (mut h, view, opening) = setup(size, scale);
            let tag = place(&mut h, view, opening);
            let before = h.app.editor.document.model().opening_tags.clone();
            let from = start_drag(&mut h, view, tag);
            let mut to = from + egui::vec2(30., 20.);
            h.frame(vec![egui::Event::PointerMoved(to)]);
            match case {
                "outside" => {
                    to = h.app.plans.canvas_rect.unwrap().right_bottom() + egui::vec2(10., 10.);
                }
                "escape" => h.frame(vec![escape()]),
                "revision" => h
                    .app
                    .editor
                    .command("External edit", Command::RenameProject("Changed".into()))
                    .unwrap(),
                "session" => {
                    h.app.editor.document =
                        Document::from_model(h.app.editor.document.model().clone()).unwrap()
                }
                "drawing" => {
                    h.app.plans.drawing = Some(h.app.editor.native_wall_plan(view).unwrap())
                }
                "view" => h.app.focus_plan(None),
                "provider" => {
                    h.app.editor.host.unload(os_walls::PLUGIN_ID).unwrap();
                }
                "crop" => {
                    let v = h.app.editor.document.model().views[&view]
                        .parameters
                        .clone();
                    let mut settings = v.plan.unwrap();
                    settings.crop = Some(os_model::PlanViewCrop {
                        min: Point2::new(0., 0.),
                        max: Point2::new(4., 3.),
                    });
                    h.app
                        .editor
                        .update_floor_plan(view, "Tag plan", v.level.unwrap(), settings)
                        .unwrap();
                }
                _ => unreachable!(),
            }
            let history = h.app.editor.document.history_stats();
            let model = h.app.editor.document.model().clone();
            h.frame(vec![egui::Event::PointerMoved(to)]);
            let probe =
                (h.app.plans.active == Some(view)).then(|| h.plan_point(view, Point2::new(0., 0.)));
            h.frame(vec![egui::Event::PointerMoved(to + egui::vec2(5., 0.))]);
            h.frame(vec![button(to + egui::vec2(5., 0.), false)]);
            assert_eq!(h.app.editor.document.model(), &model, "{case} at {scale}");
            assert_eq!(h.app.editor.document.model().opening_tags, before);
            assert_eq!(h.app.editor.document.history_stats(), history, "{case}");
            if let Some(probe) = probe {
                assert_eq!(
                    h.plan_point(view, Point2::new(0., 0.)),
                    probe,
                    "cancelled press became pan: {case}"
                );
            }
        }
    }
}

#[test]
fn opening_tag_phase_presets_apply_undo_and_update_canvas_sheet_and_pdf_at_both_dpis() {
    use os_model::{ElementLifecycle, OpeningTagLabelPreset};
    use os_render::sheet::PaperMarkKind;

    for (size, scale) in PROFILES {
        let (mut h, view, opening) = setup(size, scale);
        let model = h.app.editor.document.model();
        let existing = model.existing_phase().unwrap();
        let target = model.views[&view]
            .parameters
            .plan
            .unwrap()
            .target_phase
            .unwrap();
        let host = model.openings[&opening].parameters.host;
        let lifecycle = |element, demolished_in| Command::SetElementLifecycle {
            element,
            lifecycle: ElementLifecycle {
                created_in: existing,
                demolished_in,
            },
        };
        h.app
            .editor
            .commands(
                "Set existing door and host",
                vec![lifecycle(host, None), lifecycle(opening, None)],
            )
            .unwrap();
        h.settle_plan();
        let tag = place(&mut h, view, opening);
        h.app.properties_fraction = 0.45;
        h.app.select(Some(tag));
        h.frame(vec![]);
        let mut current = "Full";
        for (option, preset, expected) in [
            (
                "Created in",
                OpeningTagLabelPreset::CreatedPhase,
                "Existing",
            ),
            (
                "Demolished in",
                OpeningTagLabelPreset::DemolishedPhase,
                "No demolition",
            ),
            (
                "Phase status",
                OpeningTagLabelPreset::PhaseStatus,
                "Existing",
            ),
        ] {
            let before = h.app.editor.document.model().clone();
            let history = h.app.editor.document.history_stats();
            h.reveal_property(current);
            h.click(current);
            let row = h
                .visible_text_rect(option)
                .unwrap_or_else(|| panic!("{option} is clipped at scale {scale}"));
            h.click_at(row.center());
            assert_eq!(h.app.editor.document.model(), &before);
            h.reveal_property("Apply tag label");
            h.click("Apply tag label");
            h.settle_plan();
            assert_eq!(
                h.app.editor.document.model().opening_tags[&tag]
                    .parameters
                    .label_preset,
                preset
            );
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );
            assert_eq!(tag_graphic(&h, view).label, expected);
            assert_eq!(canvas_text(&h, expected), 1);
            current = option;
            if preset == OpeningTagLabelPreset::DemolishedPhase {
                h.app.history(false);
                h.settle_plan();
                assert_eq!(h.app.editor.document.model(), &before);
                assert_eq!(tag_graphic(&h, view).label, "Existing");
                h.app.history(true);
                h.settle_plan();
                assert_eq!(tag_graphic(&h, view).label, "No demolition");
            }
        }
        let saved_tag = h.app.editor.document.model().opening_tags[&tag].clone();
        h.app
            .editor
            .command(
                "Demolish door at the plan phase",
                lifecycle(opening, Some(target)),
            )
            .unwrap();
        h.settle_plan();
        assert_eq!(canvas_text(&h, "Demolished"), 1);
        assert_eq!(h.app.editor.document.model().opening_tags[&tag], saved_tag);
        h.app.create_sheet_from_active_view();
        h.settle_plan();
        let page = h.app.sheet_page().unwrap();
        assert!(page.marks().iter().any(|m| m.clip.is_some()
            && matches!(&m.kind,
            PaperMarkKind::Text {text,..} if text == "Demolished")));
        let pdf = String::from_utf8(page.to_pdf().unwrap()).unwrap();
        let hex: String = "Demolished".bytes().map(|b| format!("{b:02X}")).collect();
        assert!(pdf.contains(&format!("<{hex}> Tj")));
    }
}

#[test]
fn opening_tag_leader_choice_paints_both_legs_and_round_trips_at_both_dpis() {
    use os_model::OpeningTagLeader::*;
    for (size, scale) in PROFILES {
        let (mut h, view, opening) = setup(size, scale);
        let tag = place(&mut h, view, opening);
        h.app.properties_fraction = 0.5;
        h.app.select(Some(tag));
        h.frame(vec![]);
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        let original = tag_graphic(&h, view);
        assert_eq!(original.leader_style, Straight);
        h.reveal_property("Elbow");
        h.click("Elbow");
        h.settle_plan();
        h.frame(vec![]);
        let elbow = tag_graphic(&h, view);
        assert_eq!(elbow.leader_style, Elbow);
        assert_eq!(elbow.anchor, original.anchor);
        assert_eq!(elbow.leader_source, original.leader_source);
        assert_eq!(elbow.label, original.label);
        assert_tag_leader(&h, view, &elbow);
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("elbow.osb");
        h.app.editor.save(&path).unwrap();
        h.reveal_property("Hidden");
        h.click("Hidden");
        h.settle_plan();
        h.frame(vec![]);
        let hidden = tag_graphic(&h, view);
        assert_eq!(hidden.leader_style, Hidden);
        assert_eq!(hidden.leader_source, original.leader_source);
        assert_eq!(hidden.label, original.label);
        assert_tag_leader_count(&h, view, &elbow, 0);
        h.app.history(false);
        assert_eq!(
            h.app.editor.document.model().opening_tags[&tag].leader_style(),
            Elbow
        );
        h.app.history(false);
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.history(true);
        assert_eq!(
            h.app.editor.document.model().opening_tags[&tag].leader_style(),
            Elbow
        );
        h.app
            .editor
            .document
            .set_opening_tag_leader(tag, Straight)
            .unwrap();
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.editor.open(&path).unwrap();
        assert_eq!(
            h.app.editor.document.model().opening_tags[&tag].leader_style(),
            Elbow
        );
    }
}

#[test]
fn opening_tag_browser_focus_properties_position_delete_and_orphan_access() {
    for (size, scale) in PROFILES {
        let (mut h, view, opening) = setup(size, scale);
        let tag = place(&mut h, view, opening);
        h.app.properties_fraction = 0.45;
        h.app.select(None);
        h.app.focus_plan(None);
        h.frame(vec![]);
        h.frame(vec![]);
        let label = "D-01 · Legacy · 0.900 × 2.100 m".to_owned();
        // Collapse preceding groups to expose the tag in the existing browser scroll area.
        for label in ["Walls (4)", "Rooms (1)"] {
            if let Some(rect) = h.visible_text_rect(label) {
                h.click_at(rect.center());
            }
        }
        h.frame(vec![]);
        let rect = reveal_browser(&mut h, &label);
        h.click_at(rect.center());
        assert_eq!(h.app.selected, Some(tag));
        assert_eq!(h.app.plans.active, Some(view));
        h.settle_plan();
        h.frame(vec![]);
        assert!(h.visible_text_rect("Opening tag · live label").is_some());
        let original = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        h.click("Full");
        h.click("Instance name");
        assert_eq!(h.app.editor.document.model(), &original);
        h.reveal_property("Label preview");
        assert!(h.visible_text_rect("D-01").is_some());
        h.reveal_property("Apply tag label");
        h.click("Apply tag label");
        h.settle_plan();
        h.frame(vec![]);
        let styled = h.app.editor.document.model().clone();
        assert_eq!(
            styled.opening_tags[&tag].parameters.label_preset,
            os_model::OpeningTagLabelPreset::InstanceName
        );
        assert_eq!(canvas_text(&h, "D-01"), 1);
        assert_eq!(
            styled.opening_tags[&tag].header,
            original.opening_tags[&tag].header
        );
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        h.app.history(false);
        h.settle_plan();
        assert_eq!(h.app.editor.document.model(), &original);
        h.app.history(true);
        h.settle_plan();
        assert_eq!(h.app.editor.document.model(), &styled);
        let before = h.app.editor.document.model().clone();
        h.dimension("X (m)", "2.5");
        assert_eq!(h.app.editor.document.model(), &before);
        h.click("Apply tag position");
        assert_eq!(
            h.app.editor.document.model().opening_tags[&tag]
                .parameters
                .position
                .x,
            2.5
        );
        assert_eq!(
            h.app.editor.document.model().opening_tags[&tag].header,
            before.opening_tags[&tag].header
        );
        let moved = h.app.editor.document.model().clone();
        assert_eq!(
            moved.opening_tags[&tag].parameters.label_preset,
            os_model::OpeningTagLabelPreset::InstanceName
        );
        h.app.history(false);
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.history(true);
        assert_eq!(h.app.editor.document.model(), &moved);
        h.settle_plan();
        h.frame(vec![]);
        h.reveal_property("Delete opening tag");
        h.click("Delete opening tag");
        assert!(h.app.editor.document.model().opening_tags.is_empty());
        h.app.history(false);
        assert_eq!(h.app.editor.document.model(), &moved);
        h.app
            .editor
            .command("Delete opening", Command::RemoveOpening(opening))
            .unwrap();
        h.settle_plan();
        h.frame(vec![]);
        h.app.select(None);
        h.frame(vec![]);
        let rect = reveal_browser(&mut h, "Opening tag · Missing opening");
        h.click_at(rect.center());
        h.frame(vec![]);
        assert_eq!(h.app.selected, Some(tag));
        assert!(h.visible_text_rect("Missing opening").is_some());
        let ctx = h.app.editor.native_plan_context(view).unwrap();
        assert_eq!(
            h.app
                .plans
                .drawing
                .as_ref()
                .unwrap()
                .opening_tags(ctx)
                .unwrap()[0]
                .diagnostic
                .as_deref(),
            Some("Missing opening")
        );
        let orphan = h.app.editor.document.model().clone();
        let orphan_history = h.app.editor.document.history_stats();
        let from = start_drag(&mut h, view, tag);
        let to = from + egui::vec2(20., -10.);
        h.frame(vec![egui::Event::PointerMoved(to)]);
        assert_eq!(h.app.editor.document.model(), &orphan);
        assert_eq!(h.app.editor.document.history_stats(), orphan_history);
        assert_eq!(canvas_text(&h, "Opening tag · Missing opening"), 1);
        h.frame(vec![button(to, false)]);
        let orphan_moved = h.app.editor.document.model().clone();
        assert_eq!(orphan_moved.openings, orphan.openings);
        assert_eq!(
            orphan_moved.opening_tags[&tag].header,
            orphan.opening_tags[&tag].header
        );
        assert_eq!(
            orphan_moved.opening_tags[&tag].parameters.opening,
            orphan.opening_tags[&tag].parameters.opening
        );
        assert_eq!(
            orphan_moved.opening_tags[&tag].parameters.view,
            orphan.opening_tags[&tag].parameters.view
        );
        assert_ne!(
            orphan_moved.opening_tags[&tag].parameters.position,
            orphan.opening_tags[&tag].parameters.position
        );
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            orphan_history.undo_entries + 1
        );
        h.app.history(false);
        assert_eq!(h.app.editor.document.model(), &orphan);
        h.app.history(true);
        assert_eq!(h.app.editor.document.model(), &orphan_moved);
        h.settle_plan();
        h.frame(vec![]);
        let v = h.app.editor.document.model().views[&view]
            .parameters
            .clone();
        let mut settings = v.plan.unwrap();
        settings.crop = Some(os_model::PlanViewCrop {
            min: Point2::new(0., 0.),
            max: Point2::new(0.5, 0.5),
        });
        h.app
            .editor
            .update_floor_plan(view, "Tag plan", v.level.unwrap(), settings)
            .unwrap();
        h.settle_plan();
        h.frame(vec![]);
        assert_eq!(canvas_text(&h, "Opening tag · Missing opening"), 0);
        h.app.select(None);
        h.frame(vec![]);
        let rect = reveal_browser(&mut h, "Opening tag · Missing opening");
        h.click_at(rect.center());
        assert_eq!(
            h.app.selected,
            Some(tag),
            "cropped orphan remains selectable in Browser"
        );
    }
}

#[test]
fn opening_tag_crop_rejects_drag_release_and_properties_outside_crop() {
    for (size, scale) in PROFILES {
        let (mut h, view, opening) = setup(size, scale);
        let tag = place(&mut h, view, opening);
        let v = h.app.editor.document.model().views[&view]
            .parameters
            .clone();
        let mut settings = v.plan.unwrap();
        settings.crop = Some(os_model::PlanViewCrop {
            min: Point2::new(1., 0.5),
            max: Point2::new(3., 2.5),
        });
        h.app
            .editor
            .update_floor_plan(view, "Tag plan", v.level.unwrap(), settings)
            .unwrap();
        h.settle_plan();
        h.frame(vec![]);
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        start_drag(&mut h, view, tag);
        let outside = h.plan_point(view, Point2::new(3.5, 1.5));
        assert!(h.app.plans.canvas_rect.unwrap().contains(outside));
        h.frame(vec![egui::Event::PointerMoved(outside)]);
        h.frame(vec![button(outside, false)]);
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
        h.frame(vec![]);
        h.dimension("X (m)", "3.5");
        h.click("Apply tag position");
        assert_eq!(
            h.app.editor.document.model(),
            &before,
            "Properties must reject positions outside owning view crop"
        );
        assert_eq!(h.app.editor.document.history_stats(), history);
        assert!(h.app.status_error);
    }
}

#[test]
fn opening_tag_placement_escape_stale_and_duplicate_leave_model_and_history_intact() {
    for (size, scale) in PROFILES {
        for case in ["escape", "revision", "drawing", "duplicate"] {
            let (mut h, view, opening) = setup(size, scale);
            if case == "duplicate" {
                place(&mut h, view, opening);
            }
            h.app.select(Some(opening));
            h.frame(vec![]);
            h.click("Opening Tag");
            let p = h.plan_point(view, Point2::new(2., 1.5));
            h.frame(vec![egui::Event::PointerMoved(p)]);
            match case {
                "escape" => h.frame(vec![escape()]),
                "revision" => h
                    .app
                    .editor
                    .command("Edit", Command::RenameProject("Changed".into()))
                    .unwrap(),
                "drawing" => {
                    h.app.plans.drawing = Some(h.app.editor.native_wall_plan(view).unwrap())
                }
                _ => (),
            }
            let before = h.app.editor.document.model().clone();
            let history = h.app.editor.document.history_stats();
            h.frame(vec![]);
            h.click_at(h.plan_point(view, Point2::new(2.5, 1.5)));
            assert_eq!(h.app.editor.document.model(), &before, "{case}");
            assert_eq!(h.app.editor.document.history_stats(), history, "{case}");
        }
    }
}

#[test]
fn opening_tag_drag_wins_over_overlapping_selected_wall_endpoint() {
    for (size, scale) in PROFILES {
        let (mut h, view, opening) = setup(size, scale);
        let tag = place(&mut h, view, opening);
        let wall = h
            .app
            .editor
            .document
            .model()
            .walls
            .values()
            .find(|w| w.parameters.start() == Point2::new(0., 0.))
            .unwrap()
            .id();
        h.app.opening_tag_position = Point2::new(0., 0.);
        h.click("Apply tag position");
        h.settle_plan();
        h.app.select(Some(wall));
        h.frame(vec![]);
        let before = h.app.editor.document.model().clone();
        let from = start_drag(&mut h, view, tag);
        let to = from + egui::vec2(30., -25.);
        h.frame(vec![egui::Event::PointerMoved(to)]);
        assert_eq!(h.app.editor.document.model(), &before);
        h.frame(vec![button(to, false)]);
        let after = h.app.editor.document.model();
        assert_eq!(after.walls, before.walls);
        assert_ne!(
            after.opening_tags[&tag].parameters.position,
            before.opening_tags[&tag].parameters.position
        );
        assert_eq!(h.app.selected, Some(tag));
    }
}

#[test]
fn opening_tag_source_move_rotated_plane_crop_and_orphan_at_both_dpis() {
    for (size, scale) in PROFILES {
        let (mut h, view, opening) = setup(size, scale);
        let tag = place(&mut h, view, opening);
        let saved = h.app.editor.document.model().opening_tags[&tag].clone();
        let mut parameters = h.app.editor.document.model().openings[&opening]
            .parameters
            .clone();
        parameters.offset = 2.;
        h.app
            .editor
            .command(
                "Move opening",
                Command::UpdateOpening {
                    id: opening,
                    parameters,
                },
            )
            .unwrap();
        h.settle_plan();
        assert_eq!(
            tag_graphic(&h, view).leader_source,
            Some(Point2::new(2.45, 0.))
        );
        assert_tag_leader(&h, view, &tag_graphic(&h, view));
        assert_eq!(h.app.editor.document.model().opening_tags[&tag], saved);

        let mut settings = h.app.editor.document.model().views[&view]
            .parameters
            .plan
            .unwrap();
        settings.basis.origin = Point2::new(1., -2.);
        settings.basis.rotation = 0.63;
        h.app
            .editor
            .update_floor_plan(view, "Tag plan", h.app.active_level, settings)
            .unwrap();
        h.settle_plan();
        let context = h.app.editor.native_plan_context(view).unwrap();
        let graphic = tag_graphic(&h, view);
        assert_eq!(
            graphic.leader_source,
            Some(context.basis.world_to_plane(Point2::new(2.45, 0.)).unwrap())
        );
        assert_eq!(
            graphic.anchor,
            context
                .basis
                .world_to_plane(saved.parameters.position)
                .unwrap()
        );
        assert_tag_leader(&h, view, &graphic);

        // Exercise an oblique host independently of the rectangle fixture.
        let mut model = h.app.editor.document.model().clone();
        let host = model.openings[&opening].parameters.host;
        let wall = &mut model.walls.get_mut(&host).unwrap().parameters;
        *wall.path.straight_start_mut().unwrap() = Point2::new(1., 1.);
        *wall.path.straight_end_mut().unwrap() = Point2::new(4., 5.);
        let derived =
            crate::plan::opening_tag_graphic(&model, tag, &saved.parameters, context).unwrap();
        assert!(
            derived.leader_source.unwrap().distance(
                context
                    .basis
                    .world_to_plane(Point2::new(1. + 0.6 * 2.45, 1. + 0.8 * 2.45))
                    .unwrap()
            ) < 1e-12
        );
        model.walls.remove(&host);
        let orphan =
            crate::plan::opening_tag_graphic(&model, tag, &saved.parameters, context).unwrap();
        assert_eq!(orphan.diagnostic.as_deref(), Some("Missing host wall"));
        assert!(orphan.leader_source.is_none());

        settings.basis = Default::default();
        settings.crop = Some(os_model::PlanViewCrop {
            min: Point2::new(1., 0.5),
            max: Point2::new(3., 2.5),
        });
        h.app
            .editor
            .update_floor_plan(view, "Tag plan", h.app.active_level, settings)
            .unwrap();
        h.settle_plan();
        assert_tag_leader(&h, view, &tag_graphic(&h, view));
        h.app
            .editor
            .command("Delete opening", Command::RemoveOpening(opening))
            .unwrap();
        h.settle_plan();
        assert!(tag_graphic(&h, view).leader_source.is_none());
        assert_eq!(canvas_text(&h, "Opening tag · Missing opening"), 1);
        let mut phantom = tag_graphic(&h, view);
        phantom.diagnostic = None;
        phantom.leader_source = Some(Point2::new(2.45, 0.));
        assert_tag_leader_count(&h, view, &phantom, 0);
        assert_eq!(h.app.editor.document.model().opening_tags[&tag], saved);
    }
}
