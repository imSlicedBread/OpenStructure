//! Exercise real menu input and visible pixels in each desktop layout.
use super::*;
mod section_box;
use crate::plan::phase_tests::set_phase;
use os_model::PhaseFilter;

const PROFILES: [(egui::Vec2, f32); 2] = [
    (egui::vec2(1280., 800.), 1.),
    (egui::vec2(1000., 650.), 1.5),
];

fn model(size: egui::Vec2, dpi: f32, split: bool) -> (Harness, Id, [Id; 6], [Id; 3], [Id; 4]) {
    let mut h = Harness::at_size(size, dpi);
    let (editor, view, walls, phases, openings) = crate::viewport::split_phase_fixture();
    h.app.editor = editor;
    h.app.active_level = h.app.editor.document.model().views[&view]
        .parameters
        .level
        .unwrap();
    h.frame(vec![]);
    h.app.focus_plan(split.then_some(view));
    h.app.plans.split = split;
    h.app.camera.yaw = std::f64::consts::PI;
    h.app.camera.pitch = 0.2;
    h.app.fit_requested = true;
    if split {
        h.settle_plan();
    }
    h.frame(vec![]);
    (h, view, walls, phases, openings)
}

fn menu(h: &mut Harness, button: &str, option: &str) {
    h.click(button);
    h.frame(vec![]);
    assert!(
        h.visible_text_rect(option).is_some(),
        "missing {option} at {}x{}",
        h.size.x,
        h.size.y
    );
    h.click(option);
    h.frame(vec![]);
}

fn contains(h: &Harness, id: Id) -> bool {
    h.app
        .viewport_cache
        .as_ref()
        .unwrap()
        .contains_rendered_entity(id)
}

fn rect(h: &Harness) -> egui::Rect {
    let texture = h.app.viewport_cache.as_ref().unwrap().texture.id();
    h.output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Mesh(mesh) if mesh.texture_id == texture => Some(mesh.calc_bounds()),
            _ => None,
        })
        .unwrap()
}

fn pick_point(h: &Harness, id: Id) -> Option<egui::Pos2> {
    let r = rect(h);
    let frame = &h.app.viewport_cache.as_ref().unwrap().frame;
    for y in 2..(frame.height - 2) {
        for x in 2..(frame.width - 2) {
            let p = egui::vec2(
                (x as f32 + 0.5) * r.width() / frame.width as f32,
                (y as f32 + 0.5) * r.height() / frame.height as f32,
            );
            if p.x > 5. && p.x < r.width() - 5. && frame.pick(p.x, p.y) == Some(id) {
                return Some(r.min + p);
            }
        }
    }
    None
}

fn chord(h: &mut Harness, a: egui::Key, b: egui::Key) {
    for key in [a, b] {
        h.frame(
            [true, false]
                .map(|pressed| egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                })
                .to_vec(),
        );
    }
    h.frame(vec![]);
}

#[test]
fn model_visibility_split_is_independent_of_plan_and_host_cut_picks_and_reset() {
    for (size, dpi) in PROFILES {
        let (mut h, view, walls, _, openings) = model(size, dpi, true);
        let window = openings[1];
        let original = h.app.editor.document.model().clone();
        let scene = h.app.editor.scene.clone();
        let history = h.app.editor.document.history_stats();
        let original_camera = h.app.camera;
        let context = h.app.editor.native_plan_context(view).unwrap();
        let drawing = h.app.plans.drawing.as_ref().unwrap().identity();
        h.app.select(Some(window));
        h.frame(vec![]);
        menu(&mut h, "Hide/Isolate", "Inspect in 3D");
        assert!(contains(&h, window));
        assert!(!contains(&h, walls[0]));
        assert!(pick_point(&h, window).is_some());
        assert!(!contains(&h, openings[2]));
        assert_eq!(h.app.plans.drawing.as_ref().unwrap().identity(), drawing);
        assert!(
            h.app
                .plans
                .drawing
                .as_ref()
                .unwrap()
                .visible_plan_entities(context)
                .unwrap()
                .contains(&window)
        );
        menu(&mut h, "3D visibility", "Show host walls");
        assert!(contains(&h, window) && contains(&h, walls[0]));
        assert!(!contains(&h, openings[2]));
        assert!(
            (h.app.split_phase_scene.as_ref().unwrap().scene[&walls[0]].signed_volume() - 3.28)
                .abs()
                < 1e-8
        );
        menu(&mut h, "3D visibility", "Show inserts only");
        assert!(!contains(&h, walls[0]));
        h.app.select(None);
        h.frame(vec![]);
        let pixel = pick_point(&h, window).unwrap();
        h.click_at(pixel);
        assert_eq!(h.app.selected, Some(window));
        h.click("Reset 3D");
        assert!(contains(&h, walls[0]) && contains(&h, openings[2]));
        assert_eq!(h.app.camera, original_camera);
        assert_eq!(h.app.editor.scene, scene);
        assert_eq!(h.app.editor.document.model(), &original);
        assert_eq!(h.app.editor.document.history_stats(), history);
    }
}

#[test]
fn model_visibility_review_opens_split_for_saved_hidden_window_and_rejects_future_phase() {
    for (size, dpi) in PROFILES {
        let (mut h, view, walls, _, openings) = model(size, dpi, true);
        h.app.plans.split = false;
        let window = openings[1];
        h.app
            .editor
            .command(
                "Hide one",
                Command::SetPlanHiddenOpenings {
                    view,
                    hidden: [window].into(),
                },
            )
            .unwrap();
        h.settle_plan();
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        assert!(h.app.inspect_in_3d(&[openings[3]].into()).is_err());
        assert!(!h.app.plans.split);
        menu(&mut h, "Hide/Isolate", "Why hidden?");
        h.click("Search by mark, name or ID");
        h.frame(vec![egui::Event::Text(window.to_string())]);
        h.frame(vec![]);
        assert!(h.visible_text_rect(&window.to_string()).is_some());
        h.click("Inspect in 3D");
        h.settle_plan();
        assert!(h.app.plans.split);
        assert!(contains(&h, window) && !contains(&h, walls[0]));
        let identity = h.app.plans.drawing.as_ref().unwrap().identity();
        assert!(!h.app.plans.drawing.as_ref().unwrap().is_native_line(window));
        assert!(h.app.inspect_in_3d(&[window, openings[3]].into()).is_err());
        h.frame(vec![]);
        assert!(contains(&h, window) && !contains(&h, walls[0]));
        assert_eq!(h.app.plans.drawing.as_ref().unwrap().identity(), identity);
        assert!(h.app.selected.is_none());
        h.click_at(pick_point(&h, window).unwrap());
        h.frame(vec![]);
        assert_eq!(h.app.selected, Some(window));
        assert!(!h.app.plans.drawing.as_ref().unwrap().is_native_line(window));
        h.click("Reset 3D");
        assert!(contains(&h, walls[0]));
        assert!(!h.app.plans.drawing.as_ref().unwrap().is_native_line(window));
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
    }
}

#[test]
fn model_visibility_inspection_dimensions_edges_and_live_rehost_follow_undo() {
    let (mut h, view, walls, _, o) = model(PROFILES[0].0, 1., true);
    let id = o[1];
    h.app.inspect_in_3d(&[id].into()).unwrap();
    h.settle_plan();
    assert!(
        h.visible_text_rect("Phase window 1 · Window · 800 × 1000 mm")
            .is_some()
    );
    let original = h.app.editor.document.history_stats();
    menu(&mut h, "3D visibility", "Face wall");
    let front = h.app.viewport_cache.as_ref().unwrap().frame.rgba.clone();
    let sample = pick_point(&h, id).unwrap();
    menu(&mut h, "3D visibility", "Show edges");
    assert_ne!(h.app.viewport_cache.as_ref().unwrap().frame.rgba, front);
    assert_eq!(pick_point(&h, id), Some(sample));
    menu(&mut h, "3D visibility", "Opposite face");
    assert!(pick_point(&h, id).is_some());
    menu(&mut h, "3D visibility", "Show host walls");
    assert!(contains(&h, walls[0]) && !contains(&h, walls[1]));
    assert_eq!(h.app.editor.document.history_stats(), original);
    let mut p = h.app.editor.document.model().openings[&id]
        .parameters
        .clone();
    p.host = walls[1];
    p.offset = 1.;
    h.app
        .editor
        .command(
            "Rehost window",
            Command::UpdateOpening { id, parameters: p },
        )
        .unwrap();
    h.settle_plan();
    assert!(contains(&h, walls[1]) && !contains(&h, walls[0]));
    assert_eq!(
        h.app.editor.document.model().views[&view].parameters.name,
        "Phase plan"
    );
    h.app.editor.undo().unwrap();
    h.settle_plan();
    assert!(contains(&h, walls[0]) && !contains(&h, walls[1]));
    h.click("Reset 3D");
    assert!(contains(&h, walls[0]) && contains(&h, walls[1]));
}

#[test]
fn model_visibility_named_views_remember_separate_rules_and_normal_camera() {
    let (mut h, _, walls, _, o) = model(PROFILES[1].0, 1.5, false);
    let first = h.app.standalone_view_id().unwrap();
    let view = os_model::View::new("core.view", os_model::ViewParams::perspective("Second"));
    let second = view.id();
    h.app
        .editor
        .command("New view", Command::AddView(view))
        .unwrap();
    h.app.focus_perspective(first);
    h.app.select(Some(o[1]));
    h.frame(vec![]);
    let before = h.app.camera;
    menu(&mut h, "3D visibility", "Isolate elements");
    assert!(contains(&h, o[1]) && !contains(&h, walls[0]));
    h.click("View · 3D");
    h.click("Open Second");
    assert_eq!(h.app.standalone_view_id(), Some(second));
    assert!(contains(&h, walls[0]));
    menu(&mut h, "3D visibility", "Hide elements");
    assert!(!contains(&h, o[1]) && contains(&h, walls[0]));
    h.click("View · Second");
    h.click("Open 3D");
    assert!(contains(&h, o[1]) && !contains(&h, walls[0]));
    h.click("Reset 3D");
    assert!(contains(&h, walls[0]) && contains(&h, o[1]));
    assert_eq!(h.app.camera, before);
    h.app.focus_perspective(second);
    h.frame(vec![]);
    assert!(contains(&h, walls[0]) && !contains(&h, o[1]));
}

#[test]
fn model_visibility_link_layer_returns_after_local_isolation() {
    let (mut h, _, walls, _, o) = model(PROFILES[0].0, 1., false);
    let dir = tempfile::tempdir().unwrap();
    let host = dir.path().join("model.osb");
    let source_path = dir.path().join("source.osb");
    let (mut source, _, _, _, _) = crate::viewport::split_phase_fixture();
    source.save(&source_path).unwrap();
    h.app.editor.save(&host).unwrap();
    h.app.opened_path = Some(host);
    h.frame(vec![]);
    h.click("Manage");
    h.click("Project links…");
    h.frame(vec![]);
    h.click("Relative .osb path");
    h.frame(vec![egui::Event::Text("source.osb".into())]);
    h.click("Review attachment");
    h.frame(vec![]);
    h.click("Apply link");
    h.frame(vec![]);
    h.click("Close");
    h.frame(vec![]);
    let linked = |h: &Harness| {
        let layer = h.app.links.layer.as_ref().unwrap();
        assert!(!layer.picks.is_empty());
        layer.picks.keys().any(|id| contains(h, *id))
    };
    assert!(linked(&h));
    h.app.select(Some(o[1]));
    h.frame(vec![]);
    menu(&mut h, "3D visibility", "Hide elements");
    assert!(linked(&h) && !contains(&h, o[1]));
    h.click("Reset 3D");
    h.app.select(Some(walls[0]));
    h.frame(vec![]);
    menu(&mut h, "3D visibility", "Isolate elements");
    assert!(!linked(&h) && contains(&h, walls[0]));
    h.click("Reset 3D");
    assert!(linked(&h) && contains(&h, o[1]));
}

#[test]
fn model_visibility_categories_refresh_after_phase_changes_undo_and_reopen() {
    let (mut h, view, walls, phases, openings) = model(PROFILES[0].0, 1., true);
    h.app.select(Some(openings[1]));
    h.frame(vec![]);
    menu(&mut h, "3D visibility", "Isolate categories");
    assert!(contains(&h, openings[1]) && contains(&h, openings[2]));
    assert!(!contains(&h, walls[0]) && !contains(&h, openings[3]));
    set_phase(&mut h.app.editor, view, phases[2], PhaseFilter::ShowAll);
    h.settle_plan();
    assert!(contains(&h, openings[3]) && !contains(&h, openings[2]));
    assert!(!contains(&h, walls[0]));
    h.app.editor.undo().unwrap();
    h.settle_plan();
    assert!(!contains(&h, openings[3]) && contains(&h, openings[2]));
    h.app.focus_plan(None);
    h.frame(vec![]);
    assert!(contains(&h, walls[0]));
    h.app.focus_plan(Some(view));
    h.settle_plan();
    assert!(!contains(&h, walls[0]));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("inspection.osb");
    h.app.editor.save(&path).unwrap();
    h.app.editor.open(&path).unwrap();
    h.frame(vec![]);
    h.app.focus_plan(Some(view));
    h.app.plans.split = true;
    h.settle_plan();
    assert!(contains(&h, walls[0]));
    assert!(h.visible_text_rect("Reset 3D").is_none());
}

#[test]
fn model_visibility_shortcuts_follow_hovered_pane_and_reject_stale_selection() {
    use egui::Key::*;
    for (size, dpi) in PROFILES {
        let (mut h, view, walls, _, openings) = model(size, dpi, true);
        let history = h.app.editor.document.history_stats();
        h.app.select(Some(walls[0]));
        h.frame(vec![]);
        let p = rect(&h).center();
        h.frame(vec![egui::Event::PointerMoved(p)]);
        chord(&mut h, H, H);
        assert!(!contains(&h, walls[0]) && !contains(&h, openings[1]));
        assert!(
            h.app
                .plans
                .drawing
                .as_ref()
                .unwrap()
                .is_native_line(openings[1])
        );
        assert!(h.app.selected.is_none());
        chord(&mut h, H, R);
        assert!(contains(&h, walls[0]) && contains(&h, openings[1]));
        h.app.select(Some(openings[1]));
        h.frame(vec![egui::Event::Key {
            key: H,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        h.app.select(Some(walls[0]));
        h.frame(vec![egui::Event::Key {
            key: I,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        h.frame(
            [H, I]
                .into_iter()
                .map(|key| egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: false,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                })
                .collect(),
        );
        assert!(contains(&h, openings[1]));
        let p = h.plan_point(view, Point2::new(0., 0.));
        h.frame(vec![egui::Event::PointerMoved(p)]);
        chord(&mut h, H, H);
        h.settle_plan();
        assert!(contains(&h, walls[0]));
        assert!(
            !h.app
                .plans
                .drawing
                .as_ref()
                .unwrap()
                .is_native_line(openings[1])
        );
        assert_eq!(h.app.editor.document.history_stats(), history);
    }
}

#[test]
fn model_visibility_ctrl_pick_multi_isolate_and_hide_all_can_always_reset() {
    for (size, dpi) in PROFILES {
        let (mut h, _, walls, _, openings) = model(size, dpi, false);
        let before = h.app.editor.document.history_stats();
        let first = pick_point(&h, openings[1]).unwrap();
        h.click_at(first);
        assert_eq!(h.app.selected, Some(openings[1]));
        let other = pick_point(&h, openings[2]).unwrap();
        let ctrl = egui::Modifiers {
            ctrl: true,
            command: true,
            ..Default::default()
        };
        h.frame(vec![egui::Event::PointerMoved(other)]);
        for pressed in [true, false] {
            h.frame(vec![egui::Event::PointerButton {
                pos: other,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: ctrl,
            }]);
        }
        h.frame(vec![]);
        assert_eq!(
            h.app.selected_ids,
            BTreeSet::from([openings[1], openings[2]])
        );
        menu(&mut h, "3D visibility", "Isolate elements");
        assert!(!contains(&h, walls[0]) && !contains(&h, openings[0]));
        assert!(contains(&h, openings[1]) && contains(&h, openings[2]));
        menu(&mut h, "3D visibility", "Hide categories");
        assert!(pick_point(&h, openings[2]).is_none());
        assert!(h.visible_text_rect("Reset 3D").is_some());
        h.click("Reset 3D");
        assert!(contains(&h, walls[0]));
        assert_eq!(h.app.editor.document.history_stats(), before);
    }
}
