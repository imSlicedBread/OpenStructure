use super::*;
use os_model::WallPath;

fn arc_at(x: f64) -> WallPath {
    WallPath::CircularArc {
        center: Point2::new(x, 0.0),
        radius: 0.9,
        start_angle_rad: 0.0,
        signed_sweep_rad: 1.25 * std::f64::consts::PI,
    }
}

fn add_target(h: &mut Harness, path: WallPath) {
    let mut p = h.app.editor.document.model().walls[&h.wall]
        .parameters
        .clone();
    p.path = path;
    h.app
        .editor
        .wall_command("Add snap reference", Request::CreateWall(p))
        .unwrap();
}

fn marker(h: &Harness, name: &str) -> bool {
    h.output.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t)
        if t.galley.job.text == name && s.clip_rect.contains_rect(egui::Rect::from_min_size(t.pos, t.galley.size()))))
}

#[test]
fn arc_snaps_endpoint_preview_commit_undo_redo_at_both_dpis() {
    for (size, scale) in PROFILES {
        for (label, expected, extra) in [
            ("Center", Point2::new(0.5, 0.), None),
            ("Tangent", Point2::new(-0.04, 0.72), None),
            ("Quadrant", Point2::new(0.5, 0.9), None),
            (
                "Intersection",
                Point2::new(1.22, 0.54),
                Some(WallPath::Straight {
                    start: Point2::new(0.7, 0.54),
                    end: Point2::new(1.75, 0.54),
                }),
            ),
            ("Intersection", Point2::new(1.04, 0.72), Some(arc_at(1.58))),
        ] {
            let mut h = Harness::new(size, scale);
            add_target(&mut h, arc_at(0.5));
            if let Some(path) = extra {
                add_target(&mut h, path);
            }
            h.settle();
            let before = h.app.editor.document.model().clone();
            let history = h.app.editor.document.history_stats();
            let camera = h.app.plans.cameras[&h.view];
            h.press(h.point(Point2::new(1., 0.)));
            let near = h.point(expected) + egui::vec2(3., -2.);
            h.frame(vec![egui::Event::PointerMoved(near)]);
            assert!(
                marker(&h, label),
                "missing {label} at {size:?}, target {expected:?}, {}",
                h.app.status
            );
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.history_stats(), history);
            assert_eq!(h.app.plans.cameras[&h.view], camera);
            h.release(near);
            h.settle();
            h.clean();
            let after = h.app.editor.document.model().clone();
            let params = &after.walls[&h.wall].parameters;
            assert!(
                params.end().distance(expected) < 1e-10,
                "{label} at {:?}, {}",
                params.end(),
                h.app.status
            );
            let mut edited = before.clone();
            *edited
                .walls
                .get_mut(&h.wall)
                .unwrap()
                .parameters
                .path
                .straight_end_mut()
                .unwrap() = params.end();
            assert_eq!(edited, after);
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );
            h.app.history(false);
            assert_eq!(h.app.editor.document.model(), &before);
            h.app.history(true);
            assert_eq!(h.app.editor.document.model(), &after);
        }
    }
}

#[test]
fn arc_snaps_menu_toggles_change_acquisition_without_changing_history_at_both_dpis() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        add_target(&mut h, arc_at(0.5));
        h.settle();
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        for (toggle, target, label) in [
            ("Tangents", Point2::new(-0.04, 0.72), "Tangent"),
            ("Centers", Point2::new(0.5, 0.), "Center"),
            ("Quadrants", Point2::new(0.5, 0.9), "Quadrant"),
        ] {
            for enabled in [false, true] {
                h.click_text_in_band("Snaps", 0., size.y);
                h.frame(vec![]);
                assert!(marker(&h, toggle), "{toggle} at {size:?}");
                h.click_text_in_band(toggle, 0., size.y);
                h.frame(vec![]);
                if marker(&h, toggle) {
                    h.click_text_in_band("Snaps", 0., size.y);
                }
                h.press(h.point(Point2::new(1., 0.)));
                let near = h.point(target) + egui::vec2(2., -1.);
                h.frame(vec![egui::Event::PointerMoved(near)]);
                assert_eq!(marker(&h, label), enabled, "{toggle} at {size:?}");
                if !enabled && label != "Center" {
                    assert!(marker(&h, "Nearest"), "{toggle} fallback at {size:?}");
                }
                h.frame(vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }]);
                h.release(near);
                h.clean();
                assert_eq!(h.app.editor.document.model(), &before);
                assert_eq!(h.app.editor.document.history_stats(), history);
            }
        }
    }
}

fn key(h: &mut Harness, key: egui::Key) {
    let event = |pressed| egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    h.frame(vec![event(true), event(false)]);
}

fn shortcut(h: &mut Harness, second: egui::Key) {
    key(h, egui::Key::S);
    key(h, second);
}

#[test]
fn arc_snaps_one_pick_menu_rejects_a_miss_and_restores_disabled_session() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        add_target(&mut h, arc_at(0.5));
        h.settle();
        h.app.plans.snaps.enabled = false;
        let before = h.app.editor.document.model().clone();
        h.app.begin_plan_wall(h.view);
        h.frame(vec![]);
        h.click_text_in_band("Snaps off", 0., size.y);
        h.frame(vec![]);
        h.click_text_in_band("Next wall point", 0., size.y);
        h.frame(vec![]);
        h.click_text_in_band("Center", 0., size.y);
        h.frame(vec![]);
        if marker(&h, "Enable snapping") {
            h.click_text_in_band("Snaps off", 0., size.y);
        }
        h.click(h.point(Point2::new(-0.5, -0.5)));
        assert!(h.app.wall_gesture.as_ref().unwrap().start.is_none());
        assert_eq!(h.app.editor.document.model(), &before);
        let center = Point2::new(0.5, 0.);
        h.click(h.point(center) + egui::vec2(4., 1.));
        assert_eq!(h.app.wall_gesture.as_ref().unwrap().start, Some(center));
        assert!(!h.app.plans.snaps.enabled);
        let raw = h.point(Point2::new(-1., 0.)) + egui::vec2(5., -3.);
        h.click(raw);
        h.settle();
        let added = h
            .app
            .editor
            .document
            .model()
            .walls
            .iter()
            .find(|(k, _)| !before.walls.contains_key(k))
            .unwrap()
            .1;
        assert_eq!(added.parameters.start(), center);
        assert!(added.parameters.end().distance(Point2::new(-1., 0.)) > 0.05);
        assert!(!h.app.plans.snaps.enabled);
        h.app.history(false);
        assert_eq!(h.app.editor.document.model(), &before);
    }
}

#[test]
fn arc_snaps_shortcut_selects_tangent_over_endpoint_and_reset_restores_priority() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        add_target(&mut h, arc_at(0.5));
        add_target(
            &mut h,
            WallPath::Straight {
                start: Point2::new(0.03, 0.72),
                end: Point2::new(0.03, 1.75),
            },
        );
        h.settle();
        let before = h.app.editor.document.model().clone();
        let tangent = Point2::new(-0.04, 0.72);
        let near = h.point(tangent) + egui::vec2(3., -2.);
        h.press(h.point(Point2::new(1., 0.)));
        h.frame(vec![egui::Event::PointerMoved(near)]);
        assert!(marker(&h, "Endpoint"));
        shortcut(&mut h, egui::Key::T);
        assert!(marker(&h, "Tangent"));
        shortcut(&mut h, egui::Key::S);
        assert!(marker(&h, "Endpoint"));
        shortcut(&mut h, egui::Key::T);
        h.release(near);
        h.clean();
        let params = &h.app.editor.document.model().walls[&h.wall].parameters;
        assert!(params.end().distance(tangent) < 1e-10);
        h.app.history(false);
        assert_eq!(h.app.editor.document.model(), &before);
        h.settle();
        h.press(h.point(Point2::new(1., 0.)));
        shortcut(&mut h, egui::Key::T);
        h.release(h.point(Point2::new(-0.25, -0.5)));
        h.clean();
        assert_eq!(h.app.editor.document.model(), &before);
        h.press(h.point(Point2::new(1., 0.)));
        h.frame(vec![egui::Event::PointerMoved(near)]);
        assert!(marker(&h, "Endpoint"));
        shortcut(&mut h, egui::Key::C);
        let g = h.app.wall_gesture.as_mut().unwrap();
        g.length = "1".into();
        g.angle_degrees = "90".into();
        h.release(near);
        assert!(
            h.app.editor.document.model().walls[&h.wall]
                .parameters
                .end()
                .distance(Point2::new(-1., 1.))
                < 1e-10
        );
    }
}

#[test]
fn arc_snaps_keyboard_one_raw_pick_then_center_after_anchor() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        add_target(&mut h, arc_at(0.5));
        h.settle();
        let before = h.app.editor.document.model().clone();
        h.app.begin_plan_wall(h.view);
        h.frame(vec![]);
        let near = h.point(Point2::new(-1., 0.)) + egui::vec2(4., -3.);
        h.frame(vec![egui::Event::PointerMoved(near)]);
        assert!(marker(&h, "Endpoint"));
        shortcut(&mut h, egui::Key::O);
        h.click(near);
        let start = h.app.wall_gesture.as_ref().unwrap().start.unwrap();
        assert!(start.distance(Point2::new(-1., 0.)) > 0.04);
        let target = h.point(Point2::new(0.5, 0.)) + egui::vec2(4., 1.);
        h.frame(vec![egui::Event::PointerMoved(target)]);
        shortcut(&mut h, egui::Key::C);
        assert!(marker(&h, "Center"));
        h.click(target);
        h.settle();
        let added = h
            .app
            .editor
            .document
            .model()
            .walls
            .iter()
            .find(|(k, _)| !before.walls.contains_key(k))
            .unwrap()
            .1;
        assert_eq!(added.parameters.start(), start);
        assert_eq!(added.parameters.end(), Point2::new(0.5, 0.));
        assert!(h.app.plans.snaps.enabled);
    }
}
