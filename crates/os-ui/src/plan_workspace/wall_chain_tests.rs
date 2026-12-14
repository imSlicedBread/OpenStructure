use super::*;
use os_storage::{StorageBackend, ZipJsonStorage};

fn pick(h: &mut Harness, pair: &str) {
    xy_text(h, pair);
    xy_enter(h);
}

fn count(h: &Harness) -> usize {
    h.app.wall_gesture.as_ref().unwrap().chain_sides().len()
}

#[test]
fn wall_chain_l_room_rotated_preview_close_history_and_hosts() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let mut model = h.app.editor.document.model().clone();
        model.non_room_bounding_walls.insert(h.wall);
        model
            .views
            .get_mut(&h.view)
            .unwrap()
            .parameters
            .plan
            .as_mut()
            .unwrap()
            .basis
            .rotation = 0.37;
        h.app.editor.document = Document::from_model(model).unwrap();
        h.app.plans.poll(&h.app.editor);
        h.app.focus_plan(Some(h.view));
        h.app.plans.split = true;
        h.settle();
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        let scene = h.app.editor.scene.clone();
        let basis = h.app.editor.native_plan_context(h.view).unwrap().basis;
        h.app.begin_plan_wall(h.view);
        xy_control(&mut h, "Chain");
        xy_control(&mut h, "X,Y");
        pick(&mut h, "0,2");
        xy_control(&mut h, "ΔXY");
        for (i, pair) in ["6,0", "0,2", "-2,0", "0,3", "-4,0"]
            .into_iter()
            .enumerate()
        {
            pick(&mut h, pair);
            assert_eq!(count(&h), i + 1, "{pair} {}", h.app.status);
        }
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
        assert_eq!(h.app.editor.scene, scene);
        xy_control(&mut h, "Close chain");
        h.settle();
        let after = h.app.editor.document.model().clone();
        assert_eq!(after.walls.len(), 7, "{}", h.app.status);
        assert_eq!(after.wall_joins.len(), 6);
        assert_eq!(h.app.selected_ids.len(), 6);
        let segments = after.room_boundary_segments(h.app.active_level).unwrap();
        let faces = os_geometry::rooms::derive_faces(&segments).unwrap();
        let seed = basis.plane_to_world(Point2::new(1., 3.)).unwrap();
        assert!(
            (faces.assign_seed(seed).unwrap().area_m2 - 24.).abs()
                < 22. * os_geometry::rooms::ROOM_TOLERANCE
        );
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("chain.osb");
        ZipJsonStorage.save(&h.app.editor.document, &path).unwrap();
        assert_eq!(ZipJsonStorage.open(&path).unwrap().model(), &after);
        h.app.history(false);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.scene, scene);
        h.app.history(true);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &after);
        let ids = after
            .walls
            .keys()
            .copied()
            .filter(|&id| id != h.wall)
            .collect::<Vec<_>>();
        for (host, kind) in ids
            .into_iter()
            .zip([os_model::OpeningKind::Door, os_model::OpeningKind::Window])
        {
            h.wall = host;
            let (opening, _) = add_endpoint_opening(&mut h, kind, true);
            assert!(h.app.editor.scene.contains_key(&opening));
        }
    }
}

#[test]
fn wall_chain_draft_alignment_respects_snap_preferences() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        h.app.plans.snaps.enabled = false;
        h.app
            .plans
            .cameras
            .get_mut(&h.view)
            .unwrap()
            .pixels_per_metre = 24.;
        h.app.begin_plan_wall(h.view);
        xy_control(&mut h, "Chain");
        for (x, y) in [(-2., 1.), (2., 1.), (2., 2.5)] {
            h.frame(vec![]);
            h.click(h.point(Point2::new(x, y)));
        }
        assert_eq!(count(&h), 2);
        h.app.plans.snaps.enabled = true;
        h.app.plans.snaps.axis_extensions = false;
        let turn = h.point(Point2::new(-1.75, 2.5));
        for enabled in [false, true] {
            h.app.plans.snaps.endpoints = enabled;
            h.frame(vec![egui::Event::PointerMoved(turn)]);
            assert_eq!(h.output.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text=="Align to start")),enabled);
        }
        h.click(turn);
        h.frame(vec![]);
        h.click(h.point(Point2::new(-2., 1.1)));
        assert!(h.app.wall_gesture.as_ref().unwrap().chain_closed());
        xy_control(&mut h, "Finish chain");
        h.settle();
        assert_eq!(
            h.app.editor.document.model().wall_joins.len(),
            4,
            "{}",
            h.app.status
        );
    }
}

#[test]
fn wall_chain_pointer_undo_and_finish_open() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        h.app.new_wall_room_bounding = false;
        h.app.plans.snaps.enabled = false;
        h.app
            .plans
            .cameras
            .get_mut(&h.view)
            .unwrap()
            .pixels_per_metre = 24.;
        h.app.begin_plan_wall(h.view);
        xy_control(&mut h, "Chain");
        let before = h.app.editor.document.model().clone();
        for (x, y) in [(-2., 1.), (2., 1.2), (1.9, 2.)] {
            h.frame(vec![]);
            h.click(h.point(Point2::new(x, y)));
        }
        assert_eq!(count(&h), 2);
        xy_control(&mut h, "Undo side");
        assert_eq!(count(&h), 1);
        assert_eq!(h.app.editor.document.model(), &before);
        h.click(h.point(Point2::new(2.2, 2.5)));
        xy_control(&mut h, "Finish chain");
        h.settle();
        let model = h.app.editor.document.model();
        assert_eq!(model.walls.len(), 3, "{}", h.app.status);
        assert_eq!(model.wall_joins.len(), 1);
        assert_eq!(model.non_room_bounding_walls.len(), 2);
        h.app.history(false);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &before);
    }
}

#[test]
fn wall_chain_rejects_crossing_bad_closure_and_escape() {
    let mut h = Harness::new(PROFILES[0].0, PROFILES[0].1);
    let before = h.app.editor.document.model().clone();
    let history = h.app.editor.document.history_stats();
    h.app.begin_plan_wall(h.view);
    xy_control(&mut h, "Chain");
    xy_control(&mut h, "X,Y");
    for pair in ["0,2", "6,2", "6,5", "2,5"] {
        pick(&mut h, pair);
    }
    assert_eq!(count(&h), 3);
    xy_control(&mut h, "Close chain");
    assert!(h.app.status_error);
    pick(&mut h, "2,1");
    assert_eq!(count(&h), 3);
    h.frame(vec![escape()]);
    assert!(h.app.wall_gesture.is_none());
    assert_eq!(h.app.editor.document.model(), &before);
    assert_eq!(h.app.editor.document.history_stats(), history);
}
