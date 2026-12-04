use super::*;

fn demolition_fixture(size: egui::Vec2, scale: f32) -> (Harness, Id, Id) {
    let (mut h, opening) = Harness::movable(OpeningKind::Door, false, false, size, scale);
    let model = h.app.editor.document.model();
    let existing = model.existing_phase().unwrap();
    let target = model.latest_phase().unwrap();
    let commands = [h.wall, opening]
        .into_iter()
        .map(|element| Command::SetElementLifecycle {
            element,
            lifecycle: os_model::ElementLifecycle {
                created_in: existing,
                demolished_in: None,
            },
        })
        .collect();
    h.app
        .editor
        .commands("Prepare demolition fixture", commands)
        .unwrap();
    h.settle();
    (h, opening, target)
}

#[test]
fn demolition_selected_mixed_hosts_and_openings_commit_once_at_both_dpis() {
    for (size, scale) in PROFILES {
        let (mut h, door, phase) = demolition_fixture(size, scale);
        let model = h.app.editor.document.model();
        let mut sibling = model.openings[&door].clone();
        sibling.header.id = Id::new();
        sibling.parameters.offset = 4.;
        let sibling_id = sibling.id();
        let mut other_wall = model.walls[&h.wall].clone();
        other_wall.header.id = Id::new();
        other_wall.parameters.path.straight_start_mut().unwrap().y += 2.;
        other_wall.parameters.path.straight_end_mut().unwrap().y += 2.;
        let other_host = other_wall.id();
        let mut other = sibling.clone();
        other.header.id = Id::new();
        other.parameters.host = other_host;
        let other_id = other.id();
        h.app
            .editor
            .commands(
                "Prepare mixed demolition selection",
                vec![
                    Command::AddWall(other_wall),
                    Command::AddOpening(sibling),
                    Command::AddOpening(other),
                ],
            )
            .unwrap();
        h.settle();
        h.app.select_area([h.wall, door, other_id].into());
        h.frame(vec![]);
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        h.text_click("Demolish selected");
        assert!(!h.app.status_error, "{}", h.app.status);
        let after = h.app.editor.document.model().clone();
        for id in [h.wall, door, sibling_id, other_id] {
            assert_eq!(
                after.element_lifecycle(id).unwrap().demolished_in,
                Some(phase)
            );
        }
        assert_eq!(
            after.element_lifecycle(other_host),
            before.element_lifecycle(other_host)
        );
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        h.settle();
        let revision = h.app.editor.document.revision();
        h.text_click("Demolish selected");
        assert!(
            h.app.status.contains("Already demolished"),
            "{}",
            h.app.status
        );
        assert_eq!(h.app.editor.document.revision(), revision);
        h.app.editor.undo().unwrap();
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.editor.redo().unwrap();
        assert_eq!(h.app.editor.document.model(), &after);
    }
}

#[test]
fn demolition_selected_rejects_filtered_cropped_and_stale_targets_at_both_dpis() {
    use crate::plan_workspace::selection_filters::Category;
    for (size, scale) in PROFILES {
        let (mut h, door, _) = demolition_fixture(size, scale);
        h.app.select_area([h.wall, door].into());
        h.app
            .plans
            .selection_filters
            .set_enabled(Category::Door, false);
        h.frame(vec![]);
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        h.text_click("Demolish selected");
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);

        h.app
            .plans
            .selection_filters
            .set_enabled(Category::Door, true);
        h.frame(vec![]);
        let pos = h
            .output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if t.galley.job.text == "Demolish selected" => {
                    Some(egui::Rect::from_min_size(t.pos, t.galley.size()).center())
                }
                _ => None,
            })
            .unwrap();
        h.hover(pos);
        h.frame(vec![button(pos, true)]);
        h.app
            .editor
            .command(
                "Change revision during press",
                Command::RenameProject("Revised demolition plan".into()),
            )
            .unwrap();
        h.settle();
        let revised = h.app.editor.document.model().clone();
        let revised_history = h.app.editor.document.history_stats();
        h.frame(vec![button(pos, false)]);
        assert_eq!(h.app.editor.document.model(), &revised);
        assert_eq!(h.app.editor.document.history_stats(), revised_history);

        let mut parameters = before.views[&h.view].parameters.clone();
        parameters.plan.as_mut().unwrap().crop = Some(os_model::PlanViewCrop {
            min: Point2::new(0.8, 0.5),
            max: Point2::new(2.4, 2.0),
        });
        h.app
            .editor
            .command(
                "Crop out selected door",
                Command::UpdateView {
                    id: h.view,
                    parameters,
                },
            )
            .unwrap();
        h.settle();
        h.app.select_area([h.wall, door].into());
        h.frame(vec![]);
        let hidden = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        h.text_click("Demolish selected");
        assert_eq!(h.app.editor.document.model(), &hidden);
        assert_eq!(h.app.editor.document.history_stats(), history);
    }
}

#[test]
fn demolition_click_uses_visible_opening_or_host_and_one_undo_at_both_dpis() {
    for (size, scale) in PROFILES {
        let (mut h, opening, phase) = demolition_fixture(size, scale);
        for target in [opening, h.wall] {
            h.app.plans.split = target == h.wall;
            h.frame(vec![]);
            let before = h.app.editor.document.model().clone();
            let history = h.app.editor.document.history_stats();
            h.text_click("Demolish");
            assert!(h.app.plans.demolition.is_some());
            let point = if target == opening {
                let context = h.app.editor.native_plan_context(h.view).unwrap();
                let drawing = h.app.plans.drawing.as_ref().unwrap();
                let rect = h.app.plans.canvas_rect.unwrap();
                drawing
                    .provider_lines(context)
                    .unwrap()
                    .iter()
                    .filter(|line| line.entity == opening)
                    .find_map(|line| {
                        let point = h.point(Point2::new(
                            (line.start.x + line.end.x) * 0.5,
                            (line.start.y + line.end.y) * 0.5,
                        ));
                        let local = Point2::new(
                            (point.x - rect.left()) as f64,
                            (point.y - rect.top()) as f64,
                        );
                        let hits = drawing
                            .hits_screen(
                                context,
                                h.app.plans.cameras[&h.view],
                                [rect.width() as f64, rect.height() as f64],
                                local,
                                6.,
                            )
                            .unwrap();
                        (hits.first() == Some(&opening)).then_some(point)
                    })
                    .expect("visible door symbol has a pickable edge")
            } else {
                h.point(Point2::new(1.6, 1.2))
            };
            h.hover(point);
            assert_eq!(h.app.editor.document.model(), &before);
            h.click(point);
            assert!(!h.app.status_error, "{}", h.app.status);
            assert!(h.app.plans.demolition.is_none());
            let model = h.app.editor.document.model();
            assert_eq!(
                model.element_lifecycles[&opening].demolished_in,
                Some(phase)
            );
            assert_eq!(
                model.element_lifecycles[&h.wall].demolished_in,
                (target == h.wall).then_some(phase)
            );
            assert_eq!(h.app.selected, Some(opening));
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );
            let after = model.clone();
            h.app.editor.undo().unwrap();
            assert_eq!(h.app.editor.document.model(), &before);
            h.app.editor.redo().unwrap();
            assert_eq!(h.app.editor.document.model(), &after);
            h.app.editor.undo().unwrap();
            h.settle();
        }
    }
}

#[test]
fn demolition_drag_escape_and_stale_release_preserve_selection_and_camera_at_both_dpis() {
    for (size, scale) in PROFILES {
        let (mut h, opening, _) = demolition_fixture(size, scale);
        for stale in [false, true] {
            h.text_click("Demolish");
            let camera = h.app.plans.cameras[&h.view];
            let from = h.point(Point2::new(1.6, 1.2));
            let to = from + egui::vec2(20., 15.);
            let before = h.app.editor.document.model().clone();
            let history = h.app.editor.document.history_stats();
            h.drag(from, to);
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.history_stats(), history);
            assert!(h.app.plans.demolition.is_some());
            h.hover(from);
            h.frame(vec![button(from, true)]);
            if stale {
                let mut parameters = before.views[&h.view].parameters.clone();
                parameters.name.push_str(" revised");
                h.app
                    .editor
                    .command(
                        "Revise plan",
                        Command::UpdateView {
                            id: h.view,
                            parameters,
                        },
                    )
                    .unwrap();
                h.frame(vec![]);
            } else {
                h.frame(vec![escape()]);
            }
            let cancelled = h.app.editor.document.model().clone();
            let history = h.app.editor.document.history_stats();
            h.frame(vec![egui::Event::PointerMoved(to)]);
            h.frame(vec![button(to, false)]);
            h.settle();
            assert!(h.app.plans.demolition.is_none());
            assert_eq!(h.app.selected, Some(opening));
            assert_eq!(h.app.plans.cameras[&h.view], camera);
            assert_eq!(h.app.editor.document.model(), &cancelled);
            assert_eq!(h.app.editor.document.history_stats(), history);
        }
    }
}

#[test]
fn demolition_respects_plan_pick_filters_and_disarms_when_the_view_changes() {
    use crate::plan_workspace::selection_filters::Category;

    let (mut h, opening, _) = demolition_fixture(PROFILES[0].0, PROFILES[0].1);
    let before = h.app.editor.document.model().clone();
    let history = h.app.editor.document.history_stats();
    assert!(
        h.app
            .plans
            .selection_filters
            .set_enabled(Category::Wall, false)
    );
    h.text_click("Demolish");
    let point = h.point(Point2::new(1.6, 1.2));
    h.click(point);
    assert_eq!(h.app.editor.document.model(), &before);
    assert_eq!(h.app.editor.document.history_stats(), history);
    assert!(h.app.plans.demolition.is_some());

    h.app.focus_plan(None);
    h.app.focus_plan(Some(h.view));
    h.settle();
    assert!(h.app.plans.demolition.is_none());
    assert_eq!(h.app.selected, Some(opening));
}
