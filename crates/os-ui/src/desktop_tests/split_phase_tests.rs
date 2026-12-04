//! Real split viewport rendering/picking through egui at both desktop profiles.
use super::*;
use crate::plan::phase_tests::set_phase;
use os_model::PhaseFilter;

fn choose_preview_phase(h: &mut Harness, current: &str, option: &str) {
    h.click(&format!("View phase · {current}"));
    let row = h
        .visible_text_rect(option)
        .unwrap_or_else(|| panic!("inline phase list missing {option}"));
    h.click_at(row.center());
}

#[test]
fn standalone_phase_preview_tracks_latest_pin_split_undo_and_session_at_both_dpis() {
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let mut h = Harness::at_size(size, scale);
        let (editor, view, _, phases, openings) = crate::viewport::split_phase_fixture();
        h.app.editor = editor;
        h.app.active_level = h.app.editor.document.model().views[&view]
            .parameters
            .level
            .unwrap();
        h.app.focus_plan(None);
        h.frame(vec![]);
        let history = h.app.editor.document.history_stats();
        let revision = h.app.editor.document.revision();
        choose_preview_phase(&mut h, "All phases", "All phases");
        assert_eq!(h.app.editor.document.history_stats(), history);
        choose_preview_phase(&mut h, "All phases", "Pin to Existing");
        assert_eq!(h.app.standalone_phase_target(), Some(phases[0]));
        let existing = &h.app.split_phase_scene.as_ref().unwrap().scene;
        assert!(existing.contains_key(&openings[0]));
        assert!(!existing.contains_key(&openings[1]));
        h.app.focus_plan(Some(view));
        h.app.plans.split = true;
        h.settle_plan();
        assert!(h.visible_text_rect("View phase · Existing").is_none());
        assert!(
            h.app
                .split_phase_scene
                .as_ref()
                .unwrap()
                .scene
                .contains_key(&openings[1])
        );
        h.app.focus_plan(None);
        h.frame(vec![]);
        assert!(
            h.app
                .split_phase_scene
                .as_ref()
                .unwrap()
                .scene
                .contains_key(&openings[0])
        );
        choose_preview_phase(&mut h, "Existing", "Latest phase");
        assert_eq!(h.app.standalone_phase_target(), Some(phases[2]));
        assert!(
            h.app
                .split_phase_scene
                .as_ref()
                .unwrap()
                .scene
                .contains_key(&openings[3])
        );
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 2
        );
        assert_eq!(h.app.editor.document.revision(), revision + 2);

        let phase = os_model::new_phase("Handover", 3);
        let id = phase.id();
        h.app
            .editor
            .command("Add phase", Command::AddPhase(phase))
            .unwrap();
        h.frame(vec![]);
        assert_eq!(h.app.standalone_phase_target(), Some(id));
        choose_preview_phase(&mut h, "Latest phase", "Pin to Handover");
        assert!(h.visible_text_rect("View phase · Handover").is_some());
        h.app.history(false);
        h.frame(vec![]);
        assert!(h.visible_text_rect("View phase · Latest phase").is_some());
        h.app.history(false);
        h.frame(vec![]);
        assert_eq!(h.app.standalone_phase_target(), Some(phases[2]));
        h.app.history(true);
        h.app.history(true);
        h.frame(vec![]);
        assert!(h.visible_text_rect("View phase · Handover").is_some());
        let model = h.app.editor.document.model().clone();
        h.app.editor.document = os_document::Document::from_model(model).unwrap();
        h.frame(vec![]);
        assert!(h.visible_text_rect("View phase · Handover").is_some());
        assert_eq!(h.app.standalone_phase_target(), Some(id));
    }
}

#[test]
fn named_3d_views_create_switch_reopen_and_reject_stale_phase_edits() {
    let mut h = Harness::new();
    let mut model = h.app.editor.document.model().clone();
    model
        .views
        .retain(|_, v| v.parameters.kind != os_model::ViewKind::Perspective);
    h.app.editor.document = os_document::Document::from_model(model).unwrap();
    h.app.focus_plan(None);
    h.frame(vec![]);
    h.click("Create 3D view");
    let first = h.app.standalone_view_id().unwrap();
    choose_preview_phase(&mut h, "All phases", "Pin to Existing");
    let second_view =
        os_model::View::new("core.view", os_model::ViewParams::perspective("Renovation"));
    let second = second_view.id();
    h.app
        .editor
        .command("Create another 3D view", Command::AddView(second_view))
        .unwrap();
    h.frame(vec![]);
    h.click("View · 3D");
    h.click("Open Renovation");
    assert_eq!(h.app.standalone_view_id(), Some(second));
    choose_preview_phase(&mut h, "All phases", "Latest phase");
    assert_eq!(
        h.app.editor.document.model().views[&first]
            .parameters
            .perspective
            .as_ref()
            .unwrap()
            .phase,
        os_model::SectionPhase::Pinned {
            phase: h.app.editor.document.model().existing_phase().unwrap()
        }
    );
    h.click("View phase · Latest phase");
    h.app
        .editor
        .command("Change project", Command::RenameProject("Revised".into()))
        .unwrap();
    h.frame(vec![]);
    assert!(h.app.standalone_phase_roster.is_none());
    assert!(h.visible_text_rect("Pin to Existing").is_none());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("perspectives.osb");
    h.app.editor.save(&path).unwrap();
    h.app.editor.open(&path).unwrap();
    h.frame(vec![]);
    assert_eq!(h.app.standalone_view_id(), None);
    h.click("Choose 3D view");
    h.click("Open Renovation");
    assert_eq!(h.app.standalone_view_id(), Some(second));
    assert!(h.visible_text_rect("View phase · Latest phase").is_some());
    h.click("View · Renovation");
    h.click("Open 3D");
    assert_eq!(h.app.standalone_view_id(), Some(first));
    assert!(h.visible_text_rect("View phase · Existing").is_some());
}

#[test]
fn unphased_view_hides_panels_without_host_and_pinned_view_restores_scope() {
    let mut h = Harness::new();
    let (editor, view, walls, phases, openings) = crate::viewport::split_phase_fixture();
    h.app.editor = editor;
    h.app.active_level = h.app.editor.document.model().views[&view]
        .parameters
        .level
        .unwrap();
    h.app.focus_plan(None);
    h.frame(vec![]);
    assert!(h.app.editor.scene.contains_key(&walls[0]));
    h.app.editor.scene.remove(&walls[0]);
    h.app.fit_requested = true;
    h.frame(vec![]);
    assert!(
        h.visible_text_rect(
            "All phases has incomplete wall geometry. Select a phase to view the affected walls and openings."
        )
        .is_some()
    );
    let viewport = h.app.viewport_cache.as_ref().unwrap();
    assert!(
        openings
            .iter()
            .all(|id| !viewport.contains_rendered_entity(*id))
    );
    assert!(
        openings
            .iter()
            .all(|id| h.app.editor.scene.contains_key(id))
    );

    choose_preview_phase(&mut h, "All phases", "Pin to Future work");
    assert_eq!(h.app.standalone_phase_target(), Some(phases[2]));
    let scene = &h.app.split_phase_scene.as_ref().unwrap().scene;
    assert!(scene.contains_key(&walls[0]));
    assert!(scene.contains_key(&openings[3]));
    assert!(!scene.contains_key(&openings[0]));
}

#[test]
fn split_phase_3d_apertures_pick_cache_and_undo_at_both_dpis() {
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let mut h = Harness::at_size(size, scale);
        let (editor, view, walls, phases, openings) = crate::viewport::split_phase_fixture();
        h.app.editor = editor;
        h.app.active_level = h.app.editor.document.model().views[&view]
            .parameters
            .level
            .unwrap();
        // The first frame of a replacement document clears the previous session's active view.
        h.frame(vec![]);
        h.app.focus_plan(Some(view));
        h.app.plans.split = true;
        h.app.camera.yaw = std::f64::consts::PI;
        h.app.camera.pitch = 0.2;
        h.app.fit_requested = true;
        h.frame(vec![]);
        assert_eq!(
            h.app.plans.active,
            Some(view),
            "split fixture lost its plan at scale {scale}"
        );
        h.settle_plan();
        let committed = h.app.editor.scene.clone();
        // Graphic filter hides new/temporary 2D geometry, but cannot change physical 3D.
        set_phase(
            &mut h.app.editor,
            view,
            phases[1],
            PhaseFilter::ShowDemolished,
        );
        h.settle_plan();
        let cache = h.app.split_phase_scene.as_ref().unwrap();
        assert!(cache.diagnostics.is_empty(), "{:?}", cache.diagnostics);
        assert!(cache.scene.contains_key(&walls[1]));
        assert!(!cache.scene.contains_key(&walls[2]));
        assert!(cache.scene.contains_key(&openings[1]));
        assert!(cache.scene.contains_key(&openings[2]));
        assert!(!cache.scene.contains_key(&openings[0]));
        assert!((cache.scene[&walls[0]].signed_volume() - 3.28).abs() < 1e-8);
        let identity = cache.identity;
        h.frame(vec![]);
        assert_eq!(h.app.split_phase_scene.as_ref().unwrap().identity, identity);
        let viewport = h.app.viewport_cache.as_ref().unwrap();
        let texture = viewport.texture.id();
        let rect = h
            .output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Mesh(mesh) if mesh.texture_id == texture => Some(mesh.calc_bounds()),
                _ => None,
            })
            .unwrap();
        let mut point = None;
        for y in (0..viewport.frame.height).step_by(2) {
            for x in (0..viewport.frame.width).step_by(2) {
                let lx = (x as f32 + 0.5) / viewport.frame.width as f32 * rect.width();
                let ly = (y as f32 + 0.5) / viewport.frame.height as f32 * rect.height();
                if viewport.frame.pick(lx, ly) == Some(openings[1]) {
                    point = Some(egui::pos2(rect.left() + lx, rect.top() + ly));
                    break;
                }
            }
            if point.is_some() {
                break;
            }
        }
        h.click_at(point.expect("present opening must have a selectable viewport sample"));
        assert_eq!(h.app.selected, Some(openings[1]));
        assert_eq!(h.app.split_phase_scene.as_ref().unwrap().identity, identity);
        set_phase(&mut h.app.editor, view, phases[0], PhaseFilter::ShowNew);
        h.settle_plan();
        let cache = h.app.split_phase_scene.as_ref().unwrap();
        assert_ne!(cache.identity, identity);
        assert!(cache.scene.contains_key(&openings[0]));
        assert!(!cache.scene.contains_key(&openings[1]));
        assert!((cache.scene[&walls[0]].signed_volume() - 3.44).abs() < 1e-8);
        h.app.history(false);
        h.settle_plan();
        assert!(
            h.app
                .split_phase_scene
                .as_ref()
                .unwrap()
                .scene
                .contains_key(&openings[1])
        );
        assert_eq!(h.app.editor.scene, committed);
        let mut parameters = h.app.editor.document.model().views[&view]
            .parameters
            .clone();
        parameters.plan.as_mut().unwrap().target_phase = None;
        h.app
            .editor
            .command(
                "Unpin split phase",
                Command::UpdateView {
                    id: view,
                    parameters,
                },
            )
            .unwrap();
        h.settle_plan();
        assert!(h.app.split_phase_scene.is_none());
        assert_eq!(h.app.editor.scene, committed);
    }
}
