//! Real egui picks for native rectangular perimeters.
use super::*;
use os_geometry::rooms::derive_faces;
use os_storage::{StorageBackend, ZipJsonStorage};

#[test]
fn wall_rectangle_corner_preview_history_room_and_reopen() {
    for (size, scale) in PROFILES {
        for rotated in [false, true] {
            let mut h = Harness::new(size, scale);
            let mut model = h.app.editor.document.model().clone();
            model.non_room_bounding_walls.insert(h.wall);
            if rotated {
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
            }
            h.app.editor.document = Document::from_model(model).unwrap();
            h.app.plans.poll(&h.app.editor);
            h.app.focus_plan(Some(h.view));
            h.app.plans.split = true;
            h.settle();
            let before = h.app.editor.document.model().clone();
            let history = h.app.editor.document.history_stats();
            let scene = h.app.editor.scene.clone();
            let context = h.app.editor.native_plan_context(h.view).unwrap();
            h.app.begin_plan_wall(h.view);
            xy_control(&mut h, "Rectangle");
            xy_control(&mut h, "X,Y");
            xy_text(&mut h, "-2, 1.5");
            xy_enter(&mut h);
            xy_control(&mut h, "ΔXY");
            xy_text(&mut h, "4, 3");
            assert!(h.output.shapes.iter().any(
                |s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text=="4.000 × 3.000 m")
            ));
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.history_stats(), history);
            assert_eq!(h.app.editor.scene, scene);
            xy_enter(&mut h);
            h.settle();
            let after = h.app.editor.document.model().clone();
            assert_eq!(after.walls.len(), 5, "{}", h.app.status);
            assert_eq!(after.wall_joins.len(), 4);
            assert_eq!(h.app.selected_ids.len(), 4);
            for &id in &h.app.selected_ids {
                let wall = &after.walls[&id].parameters;
                assert!(after.wall_is_room_bounding(id));
                assert_eq!(wall.height, before.walls[&h.wall].parameters.height);
                assert_eq!(wall.thickness, before.walls[&h.wall].parameters.thickness);
                assert_eq!(wall.material, before.walls[&h.wall].parameters.material);
                assert!(h.app.editor.scene.contains_key(&id));
                assert_eq!(
                    after
                        .wall_joins
                        .values()
                        .filter(|j| j.parameters.members().contains(&id))
                        .count(),
                    2
                );
            }
            let segments = after.room_boundary_segments(h.app.active_level).unwrap();
            let faces = derive_faces(&segments).unwrap();
            let seed = context.basis.plane_to_world(Point2::new(0., 3.)).unwrap();
            // Room vertices round to the micrometre lattice. Bound the area
            // error by the perimeter times one grid unit.
            let area = faces.assign_seed(seed).unwrap().area_m2;
            assert!(
                (area - 12.).abs() <= 14. * os_geometry::rooms::ROOM_TOLERANCE,
                "{area}"
            );
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("perimeter.osb");
            ZipJsonStorage.save(&h.app.editor.document, &path).unwrap();
            assert_eq!(ZipJsonStorage.open(&path).unwrap().model(), &after);
            h.app.history(false);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.scene, scene);
            h.app.history(true);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &after);
            let sides = after
                .walls
                .keys()
                .copied()
                .filter(|&id| id != h.wall)
                .collect::<Vec<_>>();
            for (host, kind) in sides
                .into_iter()
                .zip([os_model::OpeningKind::Door, os_model::OpeningKind::Window])
            {
                h.wall = host;
                let (opening, _) = add_endpoint_opening(&mut h, kind, true);
                assert!(h.app.editor.scene.contains_key(&opening));
                assert!(h.app.editor.scene.contains_key(&host));
            }
            assert_eq!(h.app.editor.document.model().wall_joins, after.wall_joins);
        }
    }
}

#[test]
fn wall_rectangle_mouse_reverse_nonbounding_and_invalid_width_retry() {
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
        xy_control(&mut h, "Rectangle");
        let before = h.app.editor.document.model().clone();
        h.click(h.point(Point2::new(2., 2.)));
        h.click(h.point(Point2::new(1.95, 1.)));
        assert_eq!(h.app.editor.document.model(), &before);
        assert!(h.app.wall_gesture.as_ref().unwrap().start.is_some());
        h.click(h.point(Point2::new(-2., 0.7)));
        h.settle();
        let model = h.app.editor.document.model();
        assert_eq!(model.walls.len(), 5, "{}", h.app.status);
        assert_eq!(model.non_room_bounding_walls.len(), 4);
        assert_eq!(model.wall_joins.len(), 4);
    }
}

#[test]
fn wall_rectangle_conflicting_corner_and_escape_do_not_publish_partial_geometry() {
    let mut h = Harness::new(PROFILES[0].0, PROFILES[0].1);
    let before = h.app.editor.document.model().clone();
    let scene = h.app.editor.scene.clone();
    let history = h.app.editor.document.history_stats();
    h.app.begin_plan_wall(h.view);
    xy_control(&mut h, "Rectangle");
    xy_control(&mut h, "X,Y");
    xy_text(&mut h, "1,0");
    xy_enter(&mut h);
    xy_text(&mut h, "4,2");
    xy_enter(&mut h);
    assert!(h.app.status_error, "{}", h.app.status);
    assert!(h.app.wall_gesture.is_some());
    h.frame(vec![escape()]);
    assert!(h.app.wall_gesture.is_none());
    assert_eq!(h.app.editor.document.model(), &before);
    assert_eq!(h.app.editor.scene, scene);
    assert_eq!(h.app.editor.document.history_stats(), history);
}
