//! Real input through the native drawing and camera at both supported scales.
use super::*;
use egui::Key;
use os_model::WallPath;

fn shortcut(h: &mut Harness, second: Key) {
    for key in [Key::S, second] {
        let event = |pressed| egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        h.frame(vec![event(true), event(false)]);
    }
}

fn center(h: &Harness, id: Id) -> f64 {
    let model = h.app.editor.document.model();
    let p = model
        .resolve_opening(&model.openings[&id].parameters)
        .unwrap();
    p.offset + p.width * 0.5
}

#[test]
fn equal_clearance_placement_commits_once_resets_and_resizes_symmetrically() {
    for (size, scale) in PROFILES {
        for kind in KINDS {
            let mut h = Harness::new(size, scale);
            let before = h.app.editor.document.model().clone();
            let scene = h.app.editor.scene.clone();
            let history = h.app.editor.document.history_stats();
            h.begin(kind);
            h.text_click("Placement snap");
            h.text_click("Keep centered");
            let point = h.width_point(1.5);
            h.hover(point);
            assert!(h.has_text("EQ · wall midpoint"));
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.scene, scene);
            assert_eq!(h.app.editor.document.history_stats(), history);
            h.click(point);
            h.settle();
            let id = h.app.selected.unwrap();
            let placed = h.app.editor.document.model().clone();
            assert_eq!(
                placed.opening_clearances[&id],
                os_model::OpeningClearance::EQUAL
            );
            assert!((center(&h, id) - 4.).abs() < 1e-10);
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );
            assert!(
                !h.app
                    .plans
                    .opening_placement
                    .as_ref()
                    .unwrap()
                    .snap
                    .keep_centered()
            );
            assert_ne!(h.app.editor.scene[&h.wall], scene[&h.wall]);
            h.frame(vec![escape()]);
            h.app.history(false);
            assert_eq!(h.app.editor.document.model(), &before);
            h.app.history(true);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &placed);
            h.app.select(Some(id));
            h.frame(vec![]);
            let p = &placed.openings[&id].parameters;
            let width = placed.resolve_opening(p).unwrap().width;
            for anchor in [0., 1.] {
                h.use_move_anchor(anchor);
                let history = h.app.editor.document.history_stats();
                let scene = h.app.editor.scene.clone();
                let to = h.press_move(id, p.offset + if anchor == 0. { -0.25 } else { 0.25 });
                h.app
                    .plans
                    .opening_move
                    .as_ref()
                    .unwrap()
                    .preview(&h.app.editor)
                    .unwrap();
                assert_eq!(h.app.editor.document.model(), &placed);
                assert_eq!(h.app.editor.scene, scene);
                h.frame(vec![button(to, false)]);
                h.settle();
                let model = h.app.editor.document.model();
                let resized = model
                    .resolve_opening(&model.openings[&id].parameters)
                    .unwrap();
                assert!((resized.width - width - 0.5).abs() < 1e-5, "{resized:?}");
                assert!((center(&h, id) - 4.).abs() < 1e-10);
                assert_eq!(model.opening_clearances, placed.opening_clearances);
                assert_eq!(
                    h.app.editor.document.history_stats().undo_entries,
                    history.undo_entries + 1
                );
                assert_ne!(h.app.editor.scene[&h.wall], scene[&h.wall]);
                assert_ne!(h.app.editor.scene[&id], scene[&id]);
                h.app.history(false);
                h.settle();
                assert_eq!(h.app.editor.document.model(), &placed);
                h.app.select(Some(id));
                h.frame(vec![]);
            }
            // Crossing the midpoint after a valid preview must discard both samples.
            let history = h.app.editor.document.history_stats();
            let _ = h.press_move(id, p.offset + 0.25);
            let invalid = h.width_point(3.8);
            h.hover(invalid);
            h.frame(vec![button(invalid, false)]);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &placed);
            assert_eq!(h.app.editor.document.history_stats(), history);
        }
    }
}

#[test]
fn placement_snap_midpoint_is_one_shot_with_live_clearances_and_history() {
    for (size, scale) in PROFILES {
        for kind in KINDS {
            let mut h = Harness::new(size, scale);
            let before = h.app.editor.document.model().clone();
            let scene = h.app.editor.scene.clone();
            let history = h.app.editor.document.history_stats();
            h.app.plans.snaps.enabled = false;
            h.begin(kind);
            let point = h.width_point(1.5);
            h.hover(point);
            shortcut(&mut h, Key::M);
            assert!(h.has_text("Wall midpoint"), "{size:?} {kind:?}");
            let label = if kind == OpeningKind::Door {
                "3.550 m"
            } else {
                "3.400 m"
            };
            let labels = h
                .output
                .shapes
                .iter()
                .filter(|s| {
                    matches!(&s.shape,
                egui::Shape::Text(t) if t.galley.job.text == label)
                })
                .count();
            assert_eq!(labels, 2, "{size:?} {kind:?}");
            assert!(h.app.plans.opening_spacing.is_none());
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.history_stats(), history);
            assert_eq!(h.app.editor.scene, scene);
            h.click(point);
            h.settle();
            let id = h.app.selected.unwrap();
            assert!((center(&h, id) - 4.).abs() < 1e-10);
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );
            assert_ne!(h.app.editor.scene[&h.wall], scene[&h.wall]);
            let first = h.app.editor.document.model().clone();
            assert!(!h.app.plans.snaps.enabled);
            h.click(h.width_point(6.));
            h.settle();
            assert!((center(&h, h.app.selected.unwrap()) - 6.).abs() < 1e-8);
            h.app.history(false);
            assert_eq!(h.app.editor.document.model(), &first);
            h.app.history(false);
            assert_eq!(h.app.editor.document.model(), &before);
            h.app.history(true);
            assert_eq!(h.app.editor.document.model(), &first);
        }
    }
}

#[test]
fn placement_snap_between_visible_jamb_and_end_preserves_rotated_copy_source() {
    for (size, scale) in PROFILES {
        for kind in KINDS {
            let (mut h, id) = Harness::movable(kind, true, false, size, scale);
            let original = h.app.editor.document.model().clone();
            let history = h.app.editor.document.history_stats();
            let source = &original.openings[&id].parameters;
            let width = original.resolve_opening(source).unwrap().width;
            let start = source.offset + width;
            h.app.begin_opening_copy(id);
            h.frame(vec![]);
            h.text_click("Placement snap");
            h.text_click("Between two points");
            h.click(h.width_point(start + 0.12));
            assert!(
                h.app
                    .plans
                    .opening_placement
                    .as_ref()
                    .unwrap()
                    .snap
                    .anchored()
            );
            assert_eq!(h.app.editor.document.model(), &original);
            let other = h.width_point(7.91);
            h.hover(other);
            assert!(h.has_text("Midpoint"));
            let gap = (8. - start - width) * 0.5;
            assert!(
                h.has_text(&format!("{gap:.3} m")),
                "missing neighbor spacing {size:?} {kind:?}"
            );
            assert_eq!(h.app.editor.document.history_stats(), history);
            h.click(other);
            h.settle();
            let new = h.app.selected.unwrap();
            assert_ne!(id, new, "{}", h.app.status);
            assert!(
                (center(&h, new) - (8. + start) * 0.5).abs() < 1e-8,
                "actual {}",
                center(&h, new)
            );
            let result = h.app.editor.document.model();
            assert_eq!(result.openings[&id], original.openings[&id]);
            assert_eq!(
                result.openings[&new].parameters.definition,
                source.definition
            );
            assert_eq!(result.opening_types, original.opening_types);
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );
            h.app.history(false);
            assert_eq!(h.app.editor.document.model(), &original);
        }
    }
}

#[test]
fn placement_snap_signed_major_arcs_use_stations_with_exact_width_and_repeat() {
    for (size, scale) in PROFILES {
        for (kind, sign) in [(OpeningKind::Door, -1.), (OpeningKind::Window, 1.)] {
            let mut h = Harness::new(size, scale);
            let path = WallPath::CircularArc {
                center: Point2::default(),
                radius: 2.,
                start_angle_rad: 5.8,
                signed_sweep_rad: sign * 1.5 * std::f64::consts::PI,
            };
            let mut model = h.app.editor.document.model().clone();
            model.walls.get_mut(&h.wall).unwrap().parameters.path = path;
            h.app.editor.document = Document::from_model(model).unwrap();
            h.app.editor.pending_geometry.insert(h.wall);
            h.app.editor.regenerate().unwrap();
            h.app.plans.poll(&h.app.editor);
            h.app.focus_plan(Some(h.view));
            h.app.plans.cameras.insert(
                h.view,
                PlanCamera {
                    center: Point2::default(),
                    pixels_per_metre: 35.,
                },
            );
            h.settle();
            let before = h.app.editor.document.model().clone();
            h.begin(kind);
            h.app.plans.opening_placement.as_mut().unwrap().exact_width =
                placement_width::Intent::Exact("1.125".into());
            // Resolve the toolbar wrap before projecting a station into the canvas.
            h.settle();
            let first = h.width_point(path.length() * 0.5 + 0.08);
            h.hover(first);
            shortcut(&mut h, Key::Num2);
            h.click(first);
            assert!(
                h.app
                    .plans
                    .opening_placement
                    .as_ref()
                    .unwrap()
                    .snap
                    .anchored(),
                "first pick {kind:?} {size:?} {first:?} at {:?} {}",
                h.width_point(path.length() * 0.5 + 0.08),
                h.app.status
            );
            let other = h.width_point(0.09);
            h.hover(other);
            assert!(h.has_text("Midpoint"), "{}", h.app.status);
            h.click(other);
            h.settle();
            let id = h.app.selected.unwrap();
            assert!((center(&h, id) - path.length() / 4.).abs() < 1e-8);
            assert_eq!(
                h.app.editor.document.model().openings[&id]
                    .parameters
                    .width_override,
                Some(1.125)
            );
            let placed = h.app.editor.document.model().clone();
            let point = h.width_point(path.length() - 1.);
            h.hover(point);
            shortcut(&mut h, Key::M);
            h.click(point);
            h.settle();
            assert!((center(&h, h.app.selected.unwrap()) - path.length() * 0.5).abs() < 1e-9);
            h.app.history(false);
            assert_eq!(h.app.editor.document.model(), &placed);
            h.app.history(false);
            assert_eq!(h.app.editor.document.model(), &before);
        }
    }
}

#[test]
fn placement_snap_raw_override_yields_to_exact_position_width_drag_and_field_focus() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        h.begin(OpeningKind::Door);
        h.text_click("Exact width");
        let field = egui::Id::new("opening_placement_width");
        h.click(h.ctx.read_response(field).unwrap().rect.center());
        let p = h.width_point(3.9);
        h.hover(p);
        shortcut(&mut h, Key::M);
        assert!(h.ctx.memory(|m| m.has_focus(field)));
        assert!(
            !h.app
                .plans
                .opening_placement
                .as_ref()
                .unwrap()
                .snap
                .centered()
        );
        h.ctx.memory_mut(|m| m.surrender_focus(field));
        h.frame(vec![]);
        shortcut(&mut h, Key::Num2);
        h.click(h.width_point(1.));
        assert!(
            h.app
                .plans
                .opening_placement
                .as_ref()
                .unwrap()
                .snap
                .anchored()
        );
        h.text_click("Exact position");
        h.hover(h.width_point(2.));
        shortcut(&mut h, Key::M);
        let draft = h.app.plans.opening_placement.as_ref().unwrap();
        assert!(draft.exact_position.is_some());
        assert!(!draft.snap.centered());
        h.text_click("Exact position");
        let near = h.width_point(4.) + egui::vec2(6., 0.);
        h.hover(near);
        shortcut(&mut h, Key::O);
        assert!(h.has_text("Use pointer"));
        h.click(near);
        h.settle();
        assert!((center(&h, h.app.selected.unwrap()) - (4. + 6. / 35.)).abs() < 1e-7);
        let pointer = h.width_point(2.);
        h.hover(pointer);
        shortcut(&mut h, Key::M);
        assert!(
            h.app
                .plans
                .opening_placement
                .as_ref()
                .unwrap()
                .snap
                .centered()
        );
        h.text_click("Draw opening width");
        h.hover(h.width_point(1.));
        shortcut(&mut h, Key::Num2);
        let draft = h.app.plans.opening_placement.as_ref().unwrap();
        assert!(draft.draw_width);
        assert!(!draft.snap.centered() && !draft.snap.awaiting_first());
    }
}

#[test]
fn placement_snap_between_stale_document_and_lost_pointer_drop_the_reference() {
    for (size, scale) in PROFILES {
        for stale in [false, true] {
            let mut h = Harness::new(size, scale);
            h.begin(OpeningKind::Window);
            let first = h.width_point(2.);
            h.hover(first);
            shortcut(&mut h, Key::Num2);
            h.click(first);
            assert!(
                h.app
                    .plans
                    .opening_placement
                    .as_ref()
                    .unwrap()
                    .snap
                    .anchored()
            );
            let end = h.width_point(6.);
            h.hover(end);
            h.frame(vec![button(end, true)]);
            if stale {
                h.app
                    .editor
                    .command("Intervening edit", Command::RenameProject("Changed".into()))
                    .unwrap();
            } else {
                h.frame(vec![egui::Event::PointerGone]);
            }
            let model = h.app.editor.document.model().clone();
            let history = h.app.editor.document.history_stats();
            h.frame(vec![button(end, false)]);
            h.settle();
            assert!(h.app.plans.opening_placement.is_none());
            assert_eq!(h.app.editor.document.model(), &model);
            assert_eq!(h.app.editor.document.history_stats(), history);
        }
    }
}

#[test]
fn placement_snap_misses_wrong_host_crop_and_cancel_never_write() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let mut other = h.app.editor.document.model().walls[&h.wall]
            .parameters
            .clone();
        other.path = WallPath::Straight {
            start: Point2::new(-4., 1.),
            end: Point2::new(4., 1.),
        };
        h.app
            .editor
            .command(
                "Second host",
                Command::AddWall(os_model::Wall::new(os_walls::WALL_TYPE, other)),
            )
            .unwrap();
        h.settle();
        let original = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        h.begin(OpeningKind::Window);
        let first = h.width_point(1.);
        h.hover(first);
        shortcut(&mut h, Key::Num2);
        h.click(first);
        for p in [
            first,
            h.point(Point2::new(1., 1.)),
            h.point(Point2::new(1., -1.)),
        ] {
            h.click(p);
            assert!(
                h.app
                    .plans
                    .opening_placement
                    .as_ref()
                    .unwrap()
                    .snap
                    .anchored()
            );
            assert_eq!(h.app.editor.document.model(), &original);
            assert_eq!(h.app.editor.document.history_stats(), history);
        }
        h.frame(vec![escape()]);
        assert!(h.app.plans.opening_placement.is_none());
        let mut settings = original.views[&h.view].parameters.plan.unwrap();
        settings.crop = Some(os_model::PlanViewCrop {
            min: Point2::new(0.5, -1.),
            max: Point2::new(4., 1.5),
        });
        h.app
            .editor
            .update_floor_plan(h.view, "Cropped", h.app.active_level, settings)
            .unwrap();
        h.settle();
        h.begin(OpeningKind::Door);
        let at = h.width_point(6.);
        let cropped = h.app.editor.document.model().clone();
        h.hover(at);
        shortcut(&mut h, Key::M);
        assert!(
            h.output
                .shapes
                .iter()
                .any(|s| matches!(&s.shape, egui::Shape::Text(t)
            if t.galley.job.text.contains("Opening midpoint is outside the visible plan"))),
            "expected a cropped midpoint warning at {size:?}, {}",
            h.app.status
        );
        h.click(at);
        assert_eq!(h.app.editor.document.model(), &cropped);
        shortcut(&mut h, Key::S);
        h.click(at);
        h.settle();
        assert!((center(&h, h.app.selected.unwrap()) - 6.).abs() < 1e-8);
    }
}
