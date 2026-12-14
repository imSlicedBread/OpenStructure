use super::*;
use egui::{Event, Key, Pos2, pos2, vec2};
use os_render::SectionBox;

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}
fn escape() -> Event {
    Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}
fn grips(h: &Harness) -> Vec<Pos2> {
    let r = rect(h);
    h.output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Circle(c)
                if c.fill == theme::ACCENT
                    && r.contains(c.center)
                    && (c.radius == 6. || c.radius == 8.) =>
            {
                Some(c.center)
            }
            _ => None,
        })
        .collect()
}
fn state(h: &mut Harness) -> (SectionBox, Camera) {
    h.app
        .box_state()
        .unwrap_or_else(|| panic!("missing box: {}", h.app.status))
}
fn start(h: &mut Harness, p: Pos2, q: Pos2) {
    h.frame(vec![Event::PointerMoved(p)]);
    h.frame(vec![button(p, true)]);
    h.frame(vec![Event::PointerMoved(q)]);
    h.frame(vec![]);
}
#[test]
fn section_box_selection_includes_clipped_host_without_changing_plan_or_history() {
    for (size, dpi) in PROFILES {
        let (mut h, _, walls, _, o) = model(size, dpi, true);
        let snapshot = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        let drawing = h.app.plans.drawing.as_ref().unwrap().identity();
        let camera = h.app.camera;
        h.app.select(Some(o[1]));
        h.frame(vec![]);
        menu(&mut h, "Hide/Isolate", "Selection box");
        assert!(
            h.visible_text_rect("Section box").is_some(),
            "{}",
            h.app.status
        );
        let (bounds, _) = state(&mut h);
        assert!((bounds.size()[0] - 1.4).abs() < 1e-6);
        assert!(contains(&h, walls[0]) && contains(&h, o[1]));
        assert!(!contains(&h, walls[1]) && !contains(&h, o[2]));
        assert_eq!(h.app.plans.drawing.as_ref().unwrap().identity(), drawing);
        let p = pick_point(&h, o[1]).unwrap();
        h.app.select(None);
        h.frame(vec![]);
        h.click_at(p);
        assert_eq!(h.app.selected, Some(o[1]));
        menu(&mut h, "3D visibility", "Hide elements");
        assert!(contains(&h, walls[0]) && !contains(&h, o[1]));
        assert_eq!(state(&mut h).0, bounds);
        menu(&mut h, "3D visibility", "Remove section box");
        assert!(h.app.box_state().is_none());
        assert!(contains(&h, walls[1]) && !contains(&h, o[1]));
        h.click("Reset 3D");
        assert!(contains(&h, o[1]) && contains(&h, o[2]));
        assert_eq!(h.app.camera, camera);
        assert_eq!(h.app.editor.document.model(), &snapshot);
        assert_eq!(h.app.editor.document.history_stats(), history);
    }
}

#[test]
fn section_box_grips_preview_commit_cancel_and_keep_orbit_separate() {
    for (size, dpi) in PROFILES {
        let (mut h, _, _, _, o) = model(size, dpi, true);
        h.app.select(Some(o[1]));
        h.frame(vec![]);
        menu(&mut h, "3D visibility", "Selection box");
        let before = state(&mut h);
        let history = h.app.editor.document.history_stats();
        let original = h.app.viewport_cache.as_ref().unwrap().frame.rgba.clone();
        let points = grips(&h);
        assert_eq!(points.len(), 6, "{points:?}");
        let p = *points.iter().min_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
        let q = p + vec2(0., 48.);
        start(&mut h, p, q);
        assert_eq!(state(&mut h), before);
        assert!(
            h.app.viewport_cache.as_ref().unwrap().frame.rgba != original,
            "preview did not clip"
        );
        h.frame(vec![escape()]);
        h.frame(vec![Event::PointerMoved(q + vec2(20., 0.))]);
        h.frame(vec![button(q, false)]);
        h.frame(vec![]);
        assert_eq!(state(&mut h), before);
        assert!(h.app.viewport_cache.as_ref().unwrap().frame.rgba == original);
        start(&mut h, p, q);
        h.frame(vec![button(pos2(20., 20.), false)]);
        h.frame(vec![]);
        assert_eq!(state(&mut h), before);
        h.drag(p, q);
        let (after, cam) = state(&mut h);
        assert_eq!(cam, before.1);
        assert!(after.size()[2] < before.0.size()[2]);
        assert!(
            (after.center().z
                - after.size()[2] / 2.
                - (before.0.center().z - before.0.size()[2] / 2.))
                .abs()
                < 1e-8
        );
        assert_eq!(h.app.selected, Some(o[1]));
        menu(&mut h, "3D visibility", "Show box grips");
        assert!(grips(&h).is_empty());
        let center = rect(&h).center();
        h.drag(center, center + vec2(30., -10.));
        let next = state(&mut h);
        assert_eq!(next.0, after);
        assert_ne!(next.1.yaw, cam.yaw);
        assert_eq!(h.app.editor.document.history_stats(), history);
    }
}

#[test]
fn section_box_keyboard_routes_plan_and_model_reset_between_named_views() {
    for (size, dpi) in PROFILES {
        let (mut h, view, walls, _, o) = model(size, dpi, true);
        h.app.select(Some(o[1]));
        h.frame(vec![]);
        let p = h.plan_point(view, Point2::new(2., 0.));
        h.frame(vec![Event::PointerMoved(p)]);
        chord(&mut h, Key::B, Key::X);
        let saved = state(&mut h);
        h.app.focus_plan(None);
        h.frame(vec![]);
        assert!(h.app.box_state().is_none());
        menu(&mut h, "3D visibility", "Box entire model");
        assert!(contains(&h, walls[0]) && contains(&h, walls[1]));
        assert!(state(&mut h).0.size()[0] > 6.);
        h.app.select(Some(o[1]));
        let p = rect(&h).center();
        h.frame(vec![Event::PointerMoved(p)]);
        chord(&mut h, Key::B, Key::X);
        assert!((state(&mut h).0.size()[0] - 1.4).abs() < 1e-6);
        chord(&mut h, Key::H, Key::R);
        assert!(h.app.box_state().is_none());
        h.app.focus_plan(Some(view));
        h.app.plans.split = true;
        h.settle_plan();
        assert_eq!(state(&mut h), saved);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("box.osb");
        h.app.editor.save(&path).unwrap();
        h.app.editor.open(&path).unwrap();
        h.frame(vec![]);
        h.app.focus_plan(Some(view));
        h.app.plans.split = true;
        h.settle_plan();
        assert!(h.app.box_state().is_none());
    }
}

#[test]
fn section_box_review_hidden_window_phase_refusal_and_revision_during_drag() {
    for (size, dpi) in PROFILES {
        let (mut h, view, walls, phases, o) = model(size, dpi, true);
        h.app.plans.split = false;
        h.app
            .editor
            .command(
                "Hide",
                Command::SetPlanHiddenOpenings {
                    view,
                    hidden: [o[1]].into(),
                },
            )
            .unwrap();
        h.settle_plan();
        assert!(h.app.box_plan_selection(&[o[3]].into()).is_err());
        assert!(!h.app.plans.split);
        menu(&mut h, "Hide/Isolate", "Why hidden?");
        h.click("Search by mark, name or ID");
        h.frame(vec![Event::Text(o[1].to_string())]);
        h.frame(vec![]);
        h.click("Selection box");
        h.settle_plan();
        assert!(h.app.plans.split && contains(&h, o[1]) && contains(&h, walls[0]));
        assert!(!h.app.plans.drawing.as_ref().unwrap().is_native_line(o[1]));
        let original = state(&mut h);
        let p = grips(&h)[0];
        let q = p.lerp(rect(&h).center(), 0.6);
        start(&mut h, p, q);
        set_phase(&mut h.app.editor, view, phases[0], PhaseFilter::ShowAll);
        h.frame(vec![]);
        h.frame(vec![button(q, false)]);
        h.settle_plan();
        assert_eq!(state(&mut h).0, original.0);
        assert!(!contains(&h, o[1]) && contains(&h, walls[0]));
        h.app.editor.undo().unwrap();
        h.settle_plan();
        assert!(contains(&h, o[1]));
    }
}
#[test]
fn section_box_exact_values_rotate_translate_reject_collapse_and_recover_an_empty_cut() {
    for (size, dpi) in PROFILES {
        let (mut h, _, walls, _, o) = model(size, dpi, false);
        let history = h.app.editor.document.history_stats();
        h.app.select(Some(o[1]));
        h.frame(vec![]);
        menu(&mut h, "3D visibility", "Selection box");
        let initial = state(&mut h);
        menu(&mut h, "3D visibility", "Edit section box…");
        h.frame(vec![]);
        assert!(h.visible_text_rect("Apply box").is_some());
        h.click("1400");
        h.replace_focused("0");
        h.click("Apply box");
        h.frame(vec![]);
        assert!(h.visible_text_rect("Apply box").is_some());
        assert_eq!(state(&mut h), initial);
        h.frame(vec![escape()]);
        h.frame(vec![]);
        assert_eq!(state(&mut h), initial);
        menu(&mut h, "3D visibility", "Edit section box…");
        h.frame(vec![]);
        h.click("1400");
        h.replace_focused("1860");
        h.click("2200");
        h.replace_focused("35000");
        let rotation = h.text_rect("Rotation (°)");
        h.click_at(pos2(rotation.left() + 160., rotation.center().y));
        h.replace_focused("30");
        h.click("Apply box");
        h.frame(vec![]);
        let b = state(&mut h).0;
        assert!(
            (b.size()[0] - 1.86).abs() < 1e-9 && (b.center().x - 35.).abs() < 1e-9,
            "{b:?}"
        );
        assert!((b.yaw().to_degrees() - 30.).abs() < 1e-9);
        assert!(h.visible_text_rect("No geometry inside box").is_some());
        assert!(!contains(&h, walls[0]));
        h.click("Reset 3D");
        h.frame(vec![]);
        assert!(contains(&h, walls[0]));
        assert_eq!(h.app.editor.document.history_stats(), history);
    }
}

#[test]
fn section_box_floor_cutaway_tracks_floor_crop_range_rotation_and_undo_until_manually_edited() {
    for (size, dpi) in PROFILES {
        let (mut h, view, walls, _, o) = model(size, dpi, true);
        h.app.plans.split = false;
        h.settle_plan();
        let history = h.app.editor.document.history_stats();
        menu(&mut h, "Hide/Isolate", "Floor cutaway");
        h.settle_plan();
        assert!(h.app.plans.split);
        let (original, _) = state(&mut h);
        assert!(grips(&h).is_empty());
        assert!(
            (original.center().z - 0.1).abs() < 1e-8 && (original.size()[2] - 2.2).abs() < 1e-8
        );
        menu(&mut h, "3D visibility", "Look down");
        let front = pick_point(&h, walls[0]).unwrap();
        let north = pick_point(&h, walls[1]).unwrap();
        let left = pick_point(&h, o[1]).unwrap();
        let right = pick_point(&h, o[2]).unwrap();
        assert!(
            north.y < front.y && left.x < right.x,
            "reversed view {front:?} {north:?} {left:?} {right:?}"
        );
        assert_eq!(history, h.app.editor.document.history_stats());
        let mut parameters = h.app.editor.document.model().views[&view]
            .parameters
            .clone();
        let plan = parameters.plan.as_mut().unwrap();
        plan.basis.origin = Point2::new(2.2, 0.);
        plan.basis.rotation = std::f64::consts::FRAC_PI_2;
        plan.crop = Some(os_model::PlanViewCrop {
            min: Point2::new(-0.3, -0.7),
            max: Point2::new(0.3, 0.7),
        });
        plan.range.depth = -0.2;
        plan.range.cut = 0.75;
        h.app
            .editor
            .command(
                "Rotate, crop and lower the cut",
                Command::UpdateView {
                    id: view,
                    parameters,
                },
            )
            .unwrap();
        h.settle_plan();
        let (updated, cam) = state(&mut h);
        assert!((updated.center().x - 2.2).abs() < 1e-8 && updated.center().y.abs() < 1e-8);
        assert!((updated.size()[0] - 0.6).abs() < 1e-8 && (updated.size()[1] - 1.4).abs() < 1e-8);
        assert!((updated.yaw() - std::f64::consts::FRAC_PI_2).abs() < 1e-8);
        assert!((cam.yaw - updated.yaw() - std::f64::consts::PI).abs() < 1e-8);
        assert!((updated.size()[2] - 0.95).abs() < 1e-8);
        assert!(contains(&h, walls[0]) && !contains(&h, o[1]) && !contains(&h, walls[1]));
        h.app.editor.undo().unwrap();
        h.settle_plan();
        assert_eq!(state(&mut h).0, original);
        assert!(contains(&h, o[1]));
        h.app.editor.redo().unwrap();
        h.settle_plan();
        assert_eq!(state(&mut h).0, updated);
        menu(&mut h, "3D visibility", "Show box grips");
        let g = grips(&h);
        assert_eq!(g.len(), 4);
        let p = g[1];
        let q = p.lerp(rect(&h).center(), 0.3);
        h.drag(p, q);
        let custom = state(&mut h).0;
        assert_ne!(custom, updated);
        h.app.editor.undo().unwrap();
        h.settle_plan();
        assert_eq!(state(&mut h).0, custom);
        menu(&mut h, "3D visibility", "Floor cutaway");
        assert_eq!(state(&mut h).0, original);
    }
}
