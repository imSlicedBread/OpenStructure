//! Native tag-on-placement acceptance through real plan input frames.
use super::*;

fn assert_tagged(h: &Harness, opening: Id) {
    let context = h.app.editor.native_plan_context(h.view).unwrap();
    let drawing = h.app.editor.native_drawing(h.view).unwrap();
    let tags: Vec<_> = drawing
        .opening_tags(context)
        .unwrap()
        .iter()
        .filter(|tag| tag.opening == opening)
        .collect();
    assert_eq!(tags.len(), 1);
    let tag = tags[0];
    assert_eq!(tag.view, h.view);
    assert!(tag.diagnostic.is_none());
    assert!(tag.leader_source.is_some());
}

#[test]
fn number_on_placement_commits_the_mark_and_live_tag_together() {
    for (size, scale) in PROFILES {
        for (kind, prefix) in [(OpeningKind::Door, "D"), (OpeningKind::Window, "W")] {
            let mut h = Harness::new(size, scale);
            let initial = h.app.editor.document.model().clone();
            let history = h.app.editor.document.history_stats();
            h.begin(kind);
            h.text_click("Number on placement");
            h.text_click("Tag on placement");
            let first_position = h.point(Point2::new(-2., 0.));
            h.hover(first_position);
            assert_eq!(h.app.editor.document.model(), &initial);
            assert_eq!(h.app.editor.document.history_stats(), history);

            h.click(first_position);
            h.settle();
            let first = h.app.selected.unwrap();
            let after_first = h.app.editor.document.model().clone();
            let first_mark = format!("{prefix}-001");
            assert_eq!(after_first.opening_mark(first), Some(first_mark.as_str()));
            assert_ne!(after_first.openings[&first].parameters.name, first_mark);
            assert_eq!(after_first.opening_tags.len(), 1);
            let tag = after_first.opening_tags.values().next().unwrap();
            assert_eq!(tag.parameters.opening, first);
            assert_eq!(tag.parameters.label(&after_first).0, first_mark);
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );

            h.click(h.point(Point2::new(2., 0.)));
            h.settle();
            let second = h.app.selected.unwrap();
            assert_ne!(first, second);
            let after_second = h.app.editor.document.model().clone();
            let second_mark = format!("{prefix}-002");
            assert_eq!(
                after_second.opening_mark(second),
                Some(second_mark.as_str())
            );
            assert_eq!(after_second.opening_tags.len(), 2);
            let tag = after_second
                .opening_tags
                .values()
                .find(|tag| tag.parameters.opening == second)
                .unwrap();
            assert_eq!(tag.parameters.label(&after_second).0, second_mark);
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 2
            );

            h.frame(vec![escape()]);
            h.app.history(false);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &after_first);
            h.app.history(true);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &after_second);

            let mut definition =
                os_model::ScheduleParams::new("Opening marks", os_model::ScheduleCategory::All);
            definition.columns = vec![
                os_model::ScheduleColumn::Mark,
                os_model::ScheduleColumn::Name,
            ];
            let schedule = os_model::Schedule::new("core.schedule", definition);
            let schedule_id = schedule.id();
            h.app
                .editor
                .command("Opening marks schedule", Command::AddSchedule(schedule))
                .unwrap();
            let table =
                crate::opening_schedule::paper_table(h.app.editor.document.model(), schedule_id)
                    .unwrap();
            assert_eq!(table.columns[0], "Mark");
            assert!(table.rows.iter().any(|row| row[0] == first_mark));
            assert!(table.rows.iter().any(|row| row[0] == second_mark));
        }
    }
}

#[test]
fn tag_on_placement_repeats_and_shares_each_opening_history_entry() {
    for (size, scale) in PROFILES {
        for kind in KINDS {
            let mut h = Harness::new(size, scale);
            let original = h.app.editor.document.model().clone();
            let original_scene = h.app.editor.scene.clone();
            let history = h.app.editor.document.history_stats();
            h.begin(kind);
            h.text_click("Tag on placement");
            let first = h.point(Point2::new(-2., 0.));
            h.hover(first);
            assert_eq!(h.app.editor.document.model(), &original);
            assert_eq!(h.app.editor.scene, original_scene);
            assert_eq!(h.app.editor.document.history_stats(), history);
            h.frame(vec![escape()]);
            assert_eq!(h.app.editor.document.model(), &original);
            assert_eq!(h.app.editor.document.history_stats(), history);

            h.begin(kind);
            h.text_click("Tag on placement");
            h.click(h.point(Point2::new(-2., 0.)));
            h.settle();
            let first_id = h.app.selected.unwrap();
            assert_tagged(&h, first_id);
            let after_first = h.app.editor.document.model().clone();
            assert_eq!(after_first.opening_types.len(), 1);
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );

            h.click(h.point(Point2::new(2., 0.)));
            h.settle();
            let second_id = h.app.selected.unwrap();
            assert_ne!(first_id, second_id);
            assert_tagged(&h, first_id);
            assert_tagged(&h, second_id);
            let after_second = h.app.editor.document.model().clone();
            assert_eq!(after_second.opening_types, after_first.opening_types);
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 2
            );

            h.frame(vec![escape()]);
            h.app.history(false);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &after_first);
            h.app.history(false);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &original);
            assert_eq!(h.app.editor.scene, original_scene);
            h.app.history(true);
            h.app.history(true);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &after_second);
        }
    }
}

#[test]
fn tag_on_placement_works_with_drawn_width_and_copy() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        h.begin_width(OpeningKind::Window);
        h.text_click("Tag on placement");
        h.drag(h.width_point(2.), h.width_point(3.5));
        h.settle();
        let source = h.app.selected.unwrap();
        assert_tagged(&h, source);
        let width = h.app.editor.document.model().openings[&source]
            .parameters
            .width_override
            .unwrap();
        assert!((width - 1.5).abs() < 1e-5);
        assert_eq!(h.app.editor.document.history_stats().undo_entries, 1);

        h.frame(vec![escape()]);
        h.text_click("Copy opening");
        h.text_click("Tag on placement");
        h.click(h.width_point(6.));
        h.settle();
        let copy = h.app.selected.unwrap();
        assert_ne!(source, copy);
        assert_tagged(&h, copy);
        assert_eq!(h.app.editor.document.model().opening_tags.len(), 2);
        assert_eq!(h.app.editor.document.history_stats().undo_entries, 2);
    }
}

#[test]
fn tag_on_placement_no_fit_leaves_opening_and_first_type_uncommitted() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let level = h.app.active_level;
        let mut settings = h.app.editor.document.model().views[&h.view]
            .parameters
            .plan
            .unwrap();
        settings.crop = Some(os_model::PlanViewCrop {
            min: Point2::new(-3.5, -0.18),
            max: Point2::new(3.5, 0.18),
        });
        settings.annotation_crop = settings.crop;
        h.app
            .editor
            .update_floor_plan(h.view, "Narrow annotation crop", level, settings)
            .unwrap();
        h.settle();
        let before = h.app.editor.document.model().clone();
        let scene = h.app.editor.scene.clone();
        let history = h.app.editor.document.history_stats();
        h.begin(OpeningKind::Door);
        h.text_click("Tag on placement");
        h.click(h.point(Point2::new(0., 0.)));
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
        assert_eq!(h.app.editor.scene, scene);
        h.assert_active(OpeningKind::Door);
        assert!(
            h.app.status.to_lowercase().contains("tag"),
            "{}",
            h.app.status
        );

        h.text_click("Tag on placement");
        h.click(h.point(Point2::new(0., 0.)));
        h.settle();
        assert_eq!(h.app.editor.document.model().openings.len(), 1);
        assert!(h.app.editor.document.model().opening_tags.is_empty());
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
    }
}
