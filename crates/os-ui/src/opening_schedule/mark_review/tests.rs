use super::duplicate_marks;
use crate::{DesktopApp, egui};
use os_core::{Id, Point2};
use os_document::{Command, Document};
use os_model::{
    Opening, OpeningKind, Schedule, ScheduleCategory, ScheduleFilter, ScheduleNumericField,
    ScheduleNumericOperator, ScheduleParams,
};

#[test]
fn duplicate_mark_review_selects_project_conflict_and_tracks_mark_edits_both_dpis() {
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut app, door, _) = super::super::tests::fixture();
        let level = app.active_level;
        let plan = app.editor.create_floor_plan("Ground floor", level).unwrap();
        let mut model = app.editor.document.model().clone();
        let window = *model.openings.keys().find(|&&id| id != door).unwrap();
        let upper = os_model::Level::new(
            "core.level",
            os_model::LevelParams {
                name: "Upper".into(),
                elevation: 4.,
                building: model.levels[&level].parameters.building,
            },
        );
        let upper_level = upper.id();
        model.levels.insert(upper_level, upper);
        let upper_wall = os_model::Wall::new(os_walls::WALL_TYPE, crate::default_wall(upper_level));
        let mut params = model.openings[&door].parameters.clone();
        params.host = upper_wall.id();
        model.walls.insert(upper_wall.id(), upper_wall);
        let upstairs = Opening::new("core.opening", params);
        let upper_door = upstairs.id();
        model.openings.insert(upper_door, upstairs);
        model.plan_hidden_openings.insert(plan, [door].into());
        model.opening_marks.insert(door, "Bay-7".into());
        model.opening_marks.insert(upper_door, "bAY-7".into());
        model.opening_marks.insert(window, "BAY-7".into());

        // An empty filtered schedule leaves only the duplicate review's action.
        let mut params = ScheduleParams::new("Wide openings", ScheduleCategory::All);
        params.filters.push(ScheduleFilter::Numeric {
            field: ScheduleNumericField::Width,
            operator: ScheduleNumericOperator::Greater,
            value: 9.,
        });
        assert!(
            super::super::defined_rows(&model, Some(&params))
                .unwrap()
                .is_empty()
        );
        let schedule = Schedule::new("core.schedule", params);
        let schedule_id = schedule.id();
        model.schedules.insert(schedule_id, schedule);
        app.editor.document = Document::from_model(model.clone()).unwrap();
        app.opening_schedule.selected = Some(schedule_id);
        app.opening_schedule.session = Some(app.editor.document.session_id());
        app.focus_plan(Some(plan));
        app.plans.canvas_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size));
        let screen_origin = app
            .plans
            .test_screen_point(plan, Point2::default())
            .unwrap();
        let history = app.editor.document.history_stats();
        let revision = app.editor.document.revision();
        let members = [door, upper_door].into();
        let conflicts = duplicate_marks(&model).unwrap();
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].kind, OpeningKind::Door);
        assert_eq!(conflicts[0].mark, "BAY-7");
        assert_eq!(conflicts[0].ids, members);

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
        let visible = |out: &egui::FullOutput, label: &str| {
            out.shapes.iter().find_map(|s| {
                let egui::Shape::Text(t) = &s.shape else {
                    return None;
                };
                let pos = egui::Rect::from_min_size(t.pos, t.galley.size()).center();
                (t.galley.job.text == label && s.clip_rect.contains(pos)).then_some(pos)
            })
        };
        let settle = |app: &mut DesktopApp| {
            for _ in 0..16 {
                frame(app, vec![]);
            }
            frame(app, vec![])
        };
        let click = |app: &mut DesktopApp, label| {
            let pos = visible(&settle(app), label)
                .unwrap_or_else(|| panic!("missing {label} at scale {scale}"));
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
        assert!(visible(&settle(&mut app), "Select instances").is_none());
        click(&mut app, "Review duplicate marks");
        click(&mut app, "Select instances");
        assert_eq!(app.selected_ids, members);
        assert_eq!(app.plans.active, Some(plan));
        assert_eq!(
            app.plans.test_screen_point(plan, Point2::default()),
            Some(screen_origin)
        );
        assert_eq!(app.opening_schedule.selected, Some(schedule_id));
        assert_eq!(app.editor.document.model(), &model);
        assert_eq!(app.editor.document.history_stats(), history);
        assert_eq!(app.editor.document.revision(), revision);

        app.editor
            .command(
                "Clear upper door mark",
                Command::SetOpeningMark {
                    id: upper_door,
                    mark: None,
                },
            )
            .unwrap();
        // A door and a window still have the same normalized mark.
        assert!(
            duplicate_marks(app.editor.document.model())
                .unwrap()
                .is_empty()
        );
        assert!(visible(&settle(&mut app), "Select instances").is_none());
        app.editor.undo().unwrap();
        assert_eq!(app.editor.document.model(), &model);
        assert!(visible(&settle(&mut app), "Select instances").is_some());
    }
}

#[test]
fn duplicate_mark_review_separates_two_conflicts_with_the_same_normalized_mark() {
    let (app, door, _) = super::super::tests::fixture();
    let mut model = app.editor.document.model().clone();
    let window = *model.openings.keys().find(|&&id| id != door).unwrap();
    let mut add_match = |id: Id, offset| {
        let mut params = model.openings[&id].parameters.clone();
        params.offset = offset;
        let other = Opening::new("core.opening", params);
        let other_id = other.id();
        model.openings.insert(other_id, other);
        model.opening_marks.insert(id, "a-12".into());
        model.opening_marks.insert(other_id, "A-12".into());
        [id, other_id]
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>()
    };
    let doors = add_match(door, 3.);
    let windows = add_match(window, 7.);
    model.validate().unwrap();
    let conflicts = duplicate_marks(&model).unwrap();
    assert_eq!(conflicts.len(), 2);
    for (kind, ids) in [(OpeningKind::Door, doors), (OpeningKind::Window, windows)] {
        let conflict = conflicts.iter().find(|c| c.kind == kind).unwrap();
        assert_eq!(conflict.mark, "A-12");
        assert_eq!(conflict.ids, ids);
    }
}
