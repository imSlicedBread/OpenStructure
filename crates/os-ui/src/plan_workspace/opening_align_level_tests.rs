//! Native floor-plan underlay picking in real desktop frames.
use super::*;
use os_model::{AlignmentTarget as Target, OpeningAnchor as Anchor, View, ViewParams, WallPath};

fn other_floor(model: &mut Model, host: Id, elevation: f64) -> Id {
    let mut level = model.levels[&model.walls[&host].parameters.level]
        .parameters
        .clone();
    level.name = "Gallery".into();
    level.elevation = elevation;
    let level = os_model::Level::new("core.level", level);
    model.walls.get_mut(&host).unwrap().parameters.level = level.id();
    let mut plan = ViewParams::floor_plan("Balcony", level.id());
    let settings = plan.plan.as_mut().unwrap();
    settings.basis.origin = Point2::new(6.25, -2.);
    settings.basis.rotation = -0.48;
    settings.scale_denominator = 35.;
    let view = View::new("core.view", plan);
    let id = view.id();
    let rcp = View::new(
        "core.view",
        ViewParams::reflected_ceiling_plan("Ceiling only", level.id()),
    );
    model.levels.insert(level.id(), level);
    model.views.insert(rcp.id(), rcp);
    model.views.insert(id, view);
    id
}

fn select_floor(h: &mut Harness, elevation: f64) {
    h.text_click("From active plan");
    assert!(!h.has_text("Ceiling only ·"));
    h.text_click(&format!("Balcony · Gallery ({elevation:+.2} m)"));
    h.settle();
    assert!(h.has_text("From Balcony"));
    assert!(!h.app.plans.opening_align_claimed);
}

fn teal_strokes(h: &Harness) -> usize {
    h.output
        .shapes
        .iter()
        .filter(|s| {
            matches!(&s.shape,
        egui::Shape::LineSegment{stroke,..} if stroke.color == opening_align::underlay::SYMBOL)
        })
        .count()
}

#[test]
fn opening_alignment_between_storeys_projects_picks_and_updates_both_meshes() {
    for profile in 0..2 {
        for (kind, elevation) in [(OpeningKind::Door, 5.), (OpeningKind::Window, -5.)] {
            let (mut h, id, reference) =
                fixture(kind, kind == OpeningKind::Door, false, false, profile);
            let mut model = h.app.editor.document.model().clone();
            let host = model.openings[&reference].parameters.host;
            let other = other_floor(&mut model, host, elevation);
            let settings = model
                .views
                .get_mut(&h.view)
                .unwrap()
                .parameters
                .plan
                .as_mut()
                .unwrap();
            settings.basis.rotation = 0.36;
            install(&mut h, model.clone(), id);
            let before = h.app.editor.scene.clone();
            let history = h.app.editor.document.history_stats();
            let camera = h.app.plans.cameras[&h.view];
            let identity = h.app.plans.drawing.as_ref().unwrap().identity();
            choose_features(&mut h, Anchor::Start, Target::Opening(Anchor::End), true);
            assert!(candidate(&h, reference_point(&h, reference)).is_err());
            select_floor(&mut h, elevation);
            assert_eq!(h.app.plans.drawing.as_ref().unwrap().identity(), identity);
            assert_eq!(h.app.plans.active, Some(h.view));
            assert_eq!(h.app.plans.cameras[&h.view], camera);
            assert!(teal_strokes(&h) > 0);
            let to = reference_point(&h, reference);
            h.hover(to);
            let preview = candidate(&h, to).unwrap();
            assert!((preview.parameters.offset - 5.6).abs() < 1e-8);
            assert!(
                (preview.guide.markers[0].distance(preview.guide.markers[1]) - 2.).abs() < 1e-8
            );
            assert_eq!(h.app.editor.document.model(), &model);
            assert_eq!(h.app.editor.document.history_stats(), history);
            assert_eq!(h.app.editor.scene, before);
            h.click(to);
            h.settle();
            assert!(h.app.plans.opening_align.is_none(), "{}", h.app.status);
            assert_eq!(teal_strokes(&h), 0);
            let aligned = h.app.editor.document.model().clone();
            assert_eq!(aligned.opening_clearances[&id], preview.lock.unwrap());
            assert_eq!(aligned.openings[&id].parameters, preview.parameters);
            let rule = aligned.opening_clearances[&id].alignment_rule().unwrap();
            assert!(crate::opening_tools::alignment_label(&aligned, rule).contains("Gallery"));
            let ctx = h.app.editor.native_plan_context(h.view).unwrap();
            assert!(
                opening_align::locked_guide(
                    &aligned,
                    h.app.plans.drawing.as_ref().unwrap(),
                    ctx,
                    id
                )
                .is_none()
            );
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );
            assert_ne!(h.app.editor.scene[&id], before[&id]);
            assert_ne!(h.app.editor.scene[&h.wall], before[&h.wall]);
            assert_eq!(h.app.editor.scene[&reference], before[&reference]);
            h.app.history(false);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &model);
            assert_eq!(h.app.editor.scene, before);
            h.app.history(true);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &aligned);

            // Visit the source plan and move its center grip in split view.
            h.app.focus_plan(Some(other));
            h.view = other;
            h.app.plans.split = true;
            h.app.plans.snaps.enabled = false;
            h.app.select(Some(reference));
            h.settle();
            h.app
                .plans
                .cameras
                .get_mut(&other)
                .unwrap()
                .pixels_per_metre = 35.;
            center_camera_on_opening(&mut h, reference);
            let scene = h.app.editor.scene.clone();
            let history = h.app.editor.document.history_stats();
            let to = h.press_move(reference, 4.25);
            let ctx = h.app.editor.native_plan_context(other).unwrap();
            let drawing = h
                .app
                .plans
                .opening_move
                .as_ref()
                .unwrap()
                .preview(&h.app.editor)
                .unwrap();
            assert!(
                drawing
                    .provider_lines(ctx)
                    .unwrap()
                    .iter()
                    .all(|l| l.entity != id)
            );
            assert!(
                drawing
                    .items(ctx)
                    .unwrap()
                    .iter()
                    .all(|i| i.entity != h.wall)
            );
            assert_eq!(h.app.editor.document.model(), &aligned);
            assert_eq!(h.app.editor.scene, scene);
            h.frame(vec![button(to, false)]);
            h.settle();
            let moved = h.app.editor.document.model();
            assert!(
                (moved.openings[&id].parameters.offset - 5.85).abs() < 1e-5,
                "{}",
                h.app.status
            );
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );
            for w in [host, h.wall] {
                assert_ne!(h.app.editor.scene[&w], scene[&w]);
                assert_eq!(
                    h.app.editor.scene[&w],
                    crate::opening_tools::host_mesh(moved, w).unwrap()
                );
            }
            for o in [reference, id] {
                assert_eq!(
                    h.app.editor.scene[&o],
                    crate::opening_tools::panel_mesh(moved, o).unwrap()
                );
            }
            h.app.history(false);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &aligned);
            assert_eq!(h.app.editor.scene, scene);
        }
    }
}

#[test]
fn opening_alignment_between_storeys_honors_both_crops_visibility_and_no_fallback() {
    for profile in 0..2 {
        for reason in [
            "hidden",
            "category",
            "phase",
            "source crop",
            "active crop",
            "jamb crop",
        ] {
            let (mut h, id, reference) = fixture(OpeningKind::Window, false, false, false, profile);
            let mut m = h.app.editor.document.model().clone();
            let host = m.openings[&reference].parameters.host;
            let source = other_floor(&mut m, host, 5.);
            // A coincident active-level symbol must never take over for a hidden reference.
            let mut wall = m.walls[&host].parameters.clone();
            wall.level = m.walls[&h.wall].parameters.level;
            let wall = os_model::Wall::new(os_walls::WALL_TYPE, wall);
            let mut p = m.openings[&reference].parameters.clone();
            p.host = wall.id();
            let o = Opening::new("core.opening", p);
            m.openings.insert(o.id(), o);
            m.walls.insert(wall.id(), wall);
            let previous_phase = m.latest_phase();
            let s = m
                .views
                .get_mut(&source)
                .unwrap()
                .parameters
                .plan
                .as_mut()
                .unwrap();
            s.basis = Default::default();
            match reason {
                "hidden" => {
                    m.plan_hidden_openings.insert(source, [reference].into());
                }
                "category" => s.visibility.windows = false,
                "phase" => {
                    // Pin this view before introducing the future work. A plan
                    // without a target phase deliberately follows the latest.
                    s.target_phase = previous_phase;
                    let order = m.phases.values().map(|p| p.parameters.order).max().unwrap() + 1;
                    let phase = os_model::new_phase("Future", order);
                    m.element_lifecycles.insert(
                        reference,
                        os_model::ElementLifecycle {
                            created_in: phase.id(),
                            demolished_in: None,
                        },
                    );
                    m.phases.insert(phase.id(), phase);
                }
                "source crop" | "jamb crop" => {
                    let top = if reason == "jamb crop" { 1.8 } else { 0. };
                    s.crop = Some(os_model::PlanViewCrop {
                        min: Point2::new(-6., -4.),
                        max: Point2::new(6., top),
                    });
                }
                "active crop" => {
                    m.views
                        .get_mut(&h.view)
                        .unwrap()
                        .parameters
                        .plan
                        .as_mut()
                        .unwrap()
                        .crop = Some(os_model::PlanViewCrop {
                        min: Point2::new(-6., -4.),
                        max: Point2::new(6., 0.),
                    });
                }
                _ => unreachable!(),
            }
            install(&mut h, m.clone(), id);
            h.app.begin_opening_align();
            h.settle();
            if reason != "active crop" {
                assert!(
                    candidate(&h, reference_point(&h, reference)).is_ok(),
                    "{reason}"
                );
            }
            select_floor(&mut h, 5.);
            let to = reference_point(&h, reference);
            h.hover(to);
            assert!(candidate(&h, to).is_err(), "{reason}");
            assert_eq!(teal_strokes(&h) > 0, reason == "jamb crop", "{reason}");
            h.click(to);
            assert!(h.app.plans.opening_align.is_some(), "{reason}");
            assert_eq!(h.app.editor.document.model(), &m);
            assert_eq!(h.app.editor.document.history_stats().undo_entries, 0);
            h.text_click("From Balcony");
            h.text_click("Active plan");
            h.settle();
            assert_eq!(teal_strokes(&h), 0);
            assert!(h.has_text("From active plan"));
            h.frame(vec![escape()]);
            assert!(h.app.plans.opening_align.is_none());
        }
    }
}

#[test]
fn opening_alignment_between_storeys_curved_face_is_clipped_in_source_and_one_shot() {
    let yaw = 0.6_f64.atan2(0.8);
    for (size, scale) in PROFILES {
        let (mut h, id) = Harness::movable(OpeningKind::Door, false, true, size, scale);
        let mut model = h.app.editor.document.model().clone();
        let mut wall = model.walls[&h.wall].parameters.clone();
        let center = wall.path.point(3.);
        wall.thickness = 0.4;
        wall.path = WallPath::CircularArc {
            center,
            radius: 2.,
            start_angle_rad: yaw + 1.35,
            signed_sweep_rad: -2.7,
        };
        let pick = wall.path.point(3.35);
        let wall = os_model::Wall::new(os_walls::WALL_TYPE, wall);
        let reference = wall.id();
        model.walls.insert(reference, wall);
        let source = other_floor(&mut model, reference, -5.);
        let s = model
            .views
            .get_mut(&source)
            .unwrap()
            .parameters
            .plan
            .as_mut()
            .unwrap();
        s.basis.rotation = yaw;
        s.basis.origin = center;
        s.crop = Some(os_model::PlanViewCrop {
            min: Point2::new(0., -1.),
            max: Point2::new(3., 1.),
        });
        install(&mut h, model.clone(), id);
        choose_features(&mut h, Anchor::Start, Target::RightFace, false);
        select_floor(&mut h, -5.);
        let pointer = h.point(pick);
        h.hover(pointer);
        let preview = candidate(&h, pointer).unwrap();
        assert!((preview.parameters.offset - 4.8).abs() < 1e-8);
        assert!(preview.guide.strokes.len() > 3);
        let src = h.app.editor.native_plan_context(source).unwrap();
        for &p in preview.guide.strokes.iter().flatten() {
            assert!(src.basis.world_to_plane(p).unwrap().y.abs() <= 1. + 1e-8);
        }
        assert_eq!(h.app.editor.document.model(), &model);
        h.click(pointer);
        h.settle();
        assert!(h.app.plans.opening_align.is_none(), "{}", h.app.status);
        let after = h.app.editor.document.model();
        assert!(after.opening_clearances.is_empty());
        assert_eq!(after.openings[&id].parameters, preview.parameters);
        assert_eq!(h.app.editor.document.history_stats().undo_entries, 1);
        h.app.history(false);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &model);
    }
}

#[test]
fn opening_alignment_between_storeys_discards_abandoned_worker_results() {
    let (mut h, id, reference) = fixture(OpeningKind::Door, true, false, false, 0);
    let mut m = h.app.editor.document.model().clone();
    let host = m.openings[&reference].parameters.host;
    let source = other_floor(&mut m, host, 5.);
    install(&mut h, m.clone(), id);
    let identity = h.app.plans.drawing.as_ref().unwrap().identity();
    choose_lock(&mut h);
    // Delay a previous request in the shared lane until after a new choice.
    let (tx, rx) = std::sync::mpsc::channel();
    h.app.plans.pending = Some((std::thread::spawn(move || rx.recv().unwrap()), true));
    h.app.plans.reference_ticket = Some(Id::new());
    h.text_click("From active plan");
    h.text_click("Balcony · Gallery (+5.00 m)");
    let point = reference_point(&h, reference);
    assert!(
        candidate(&h, point)
            .err()
            .unwrap()
            .to_string()
            .contains("Wait for")
    );
    assert_eq!(teal_strokes(&h), 0);
    tx.send(Err(Error::Invalid("Obsolete underlay".into())))
        .unwrap();
    h.settle();
    assert!(candidate(&h, reference_point(&h, reference)).is_ok());
    assert!(h.app.plans.error.is_none());
    assert_eq!(h.app.plans.drawing.as_ref().unwrap().identity(), identity);

    // A successful source drawing that arrives after cancellation must
    // never occupy the active view's cache.
    let drawing = h.app.editor.native_wall_plan(source).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    h.app.plans.pending = Some((std::thread::spawn(move || rx.recv().unwrap()), true));
    h.app.plans.reference_ticket = Some(Id::new());
    h.frame(vec![escape()]);
    tx.send(Ok(drawing)).unwrap();
    h.settle();
    assert!(h.app.plans.opening_align.is_none());
    assert!(h.app.plans.reference_ticket.is_none());
    assert_eq!(h.app.plans.drawing.as_ref().unwrap().identity(), identity);
    assert_eq!(h.app.editor.document.model(), &m);
}

#[test]
fn opening_alignment_between_storeys_cancels_stale_source_and_claimed_pointer() {
    for profile in 0..2 {
        for reason in ["settings", "escape", "lost", "provider"] {
            let (mut h, id, reference) = fixture(OpeningKind::Door, true, false, false, profile);
            let mut m = h.app.editor.document.model().clone();
            let host = m.openings[&reference].parameters.host;
            let source = other_floor(&mut m, host, 5.);
            install(&mut h, m.clone(), id);
            choose_lock(&mut h);
            select_floor(&mut h, 5.);
            let to = reference_point(&h, reference);
            h.hover(to);
            assert!(candidate(&h, to).is_ok());
            h.frame(vec![button(to, true)]);
            assert!(h.app.plans.opening_align_claimed);
            match reason {
                "settings" => {
                    let p = &m.views[&source].parameters;
                    let mut s = p.plan.unwrap();
                    s.visibility.doors = false;
                    h.app
                        .editor
                        .update_floor_plan(source, "Other", p.level.unwrap(), s)
                        .unwrap();
                }
                "escape" => h.frame(vec![escape()]),
                "lost" => h.frame(vec![egui::Event::PointerGone]),
                "provider" => {
                    h.app.editor.host.unload(os_walls::PLUGIN_ID).unwrap();
                }
                _ => unreachable!(),
            }
            let before = h.app.editor.document.model().clone();
            let history = h.app.editor.document.history_stats();
            h.frame(vec![button(to, false)]);
            h.settle();
            assert!(h.app.plans.opening_align.is_none(), "{reason}");
            assert!(!h.app.plans.opening_align_claimed);
            assert_eq!(teal_strokes(&h), 0);
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.history_stats(), history);
            assert_eq!(h.app.selected, Some(id));
        }
    }
}
