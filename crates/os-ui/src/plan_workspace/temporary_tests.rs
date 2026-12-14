//! Exercise the same egui and straight/signed arc fixtures as saved hiding.
use super::*;
use crate::plan_workspace::temporary::Action;
use os_render::sheet::{compose_issue_sheet_views, compose_sheet_views};

const PROFILES: [(egui::Vec2, f32); 2] = [
    (egui::vec2(1280., 800.), 1.),
    (egui::vec2(1000., 650.), 1.5),
];

fn loaded(size: egui::Vec2, dpi: f32) -> (Harness, Id, Vec<Id>) {
    let (app, view, ids) = app();
    let mut h = Harness {
        app,
        ctx: egui::Context::default(),
        size,
        dpi,
        time: 0.,
    };
    theme::apply(&h.ctx);
    h.settle();
    (h, view, ids)
}

fn shown(h: &Harness, view: Id) -> BTreeSet<Id> {
    let c = h.app.editor.native_plan_context(view).unwrap();
    h.app
        .plans
        .drawing
        .as_ref()
        .unwrap()
        .visible_plan_entities(c)
        .unwrap()
}

fn use_menu(h: &mut Harness, option: &str) {
    h.label("Hide/Isolate");
    h.label(option);
    h.settle();
}

#[test]
fn temporary_visibility_menu_works_for_elements_categories_mixed_sets_and_multiple_plans() {
    for (size, dpi) in PROFILES {
        let (mut h, view, ids) = loaded(size, dpi);
        let other = h
            .app
            .editor
            .create_floor_plan("Second", h.app.active_level)
            .unwrap();
        h.settle();
        let original = shown(&h, view);
        let context = h.app.editor.native_plan_context(view).unwrap();
        let before = h.app.editor.document.model().clone();
        let rev = h.app.editor.document.revision();
        let history = h.app.editor.document.history_stats();
        let camera = h.app.plans.cameras[&view];
        let host = before.openings[&ids[0]].parameters.host;
        h.app.select(Some(ids[0]));
        h.app.begin_detail_line();
        use_menu(&mut h, "Hide elements");
        assert!(h.app.plans.detail_line_draft.is_none());
        assert_eq!(h.app.selected, None);
        let mut expected = original.clone();
        expected.remove(&ids[0]);
        assert_eq!(shown(&h, view), expected);
        assert!(h.app.plans.drawing.as_ref().unwrap().is_temporary());
        assert!(h.frame(vec![]).shapes.iter().any(
            |s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text=="Temporary hide")
        ));
        assert!(!h.app.focus_visible_opening(view, ids[0]).unwrap());
        h.app.select(Some(ids[1]));
        use_menu(&mut h, "Hide categories");
        expected.retain(|e| !ids.iter().skip(1).step_by(2).any(|id| id == e));
        assert_eq!(shown(&h, view), expected);
        assert_eq!(h.app.editor.native_plan_context(view).unwrap(), context);
        assert_eq!(h.app.plans.cameras[&view], camera);
        h.app.focus_plan(Some(other));
        h.settle();
        assert_eq!(shown(&h, other), original);
        h.app.select(Some(ids[2]));
        use_menu(&mut h, "Isolate categories");
        let doors: BTreeSet<_> = ids.iter().step_by(2).copied().collect();
        assert_eq!(shown(&h, other), doors);
        assert!(h.frame(vec![]).shapes.iter().any(
            |s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text=="Temporary isolate")
        ));
        assert!(h.app.change_temporary(Action::Apply).is_err());
        assert_eq!(shown(&h, other), doors);
        h.app.focus_plan(Some(view));
        h.settle();
        assert_eq!(shown(&h, view), expected);
        use_menu(&mut h, "Reset temporary view");
        assert_eq!(shown(&h, view), original);
        h.app.set_selection_set([host, ids[1], ids[4]].into());
        use_menu(&mut h, "Isolate elements");
        assert_eq!(shown(&h, view), [host, ids[1], ids[4]].into());
        h.app.select(Some(ids[4]));
        use_menu(&mut h, "Hide elements");
        assert_eq!(shown(&h, view), [host, ids[1]].into());
        use_menu(&mut h, "Reset temporary view");
        assert_eq!(shown(&h, view), original);
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
        assert_eq!(h.app.editor.document.revision(), rev);
    }
}

fn paper(d: &PlanDrawing, c: PlanContext, strict: bool) -> Result<Vec<u8>> {
    let p = PaperSheetInfo {
        width_mm: 420.,
        height_mm: 297.,
        number: "A103",
        name: "Original",
    };
    let v = PaperViewport {
        center_mm: Point2::new(210., 125.),
        width_mm: 390.,
        height_mm: 205.,
        model_center_m: Point2::new(16., 0.),
        scale_denominator: 100.,
    };
    let views = [("Plan", v, c, d)];
    if strict {
        compose_issue_sheet_views(p, &views)
    } else {
        compose_sheet_views(p, &views)
    }?
    .to_pdf()
}

fn shortcut(h: &mut Harness, a: egui::Key, b: egui::Key) {
    h.frame(vec![key(a), key_up(a)]);
    h.frame(vec![key(b), key_up(b)]);
    h.settle();
}
fn key_up(k: egui::Key) -> egui::Event {
    let mut e = key(k);
    if let egui::Event::Key { pressed, .. } = &mut e {
        *pressed = false;
    }
    e
}

#[test]
fn temporary_visibility_shortcuts_idle_canvas_focus_selection_and_timeout() {
    use egui::Key::{C, H, I, R};
    for (size, dpi) in PROFILES {
        let (mut h, view, ids) = loaded(size, dpi);
        let all = shown(&h, view);
        let canvas = h.app.plans.canvas_rect.unwrap();
        h.frame(vec![egui::Event::PointerMoved(canvas.center())]);
        h.app.select(Some(ids[0]));
        shortcut(&mut h, H, H);
        assert!(!shown(&h, view).contains(&ids[0]));
        shortcut(&mut h, H, R);
        assert_eq!(shown(&h, view), all);
        h.app.select(Some(ids[1]));
        shortcut(&mut h, I, C);
        let windows: BTreeSet<_> = ids.iter().skip(1).step_by(2).copied().collect();
        assert_eq!(shown(&h, view), windows);
        shortcut(&mut h, H, R);
        h.app.select(Some(ids[0]));
        shortcut(&mut h, H, C);
        assert!(windows.iter().all(|id| shown(&h, view).contains(id)));
        assert!(
            ids.iter()
                .step_by(2)
                .all(|id| !shown(&h, view).contains(id))
        );
        shortcut(&mut h, H, R);
        h.app.select(Some(ids[0]));
        h.frame(vec![key(H), key_up(H)]);
        h.time += 2.1;
        h.frame(vec![key(I), key_up(I)]);
        assert_eq!(shown(&h, view), all);
        h.frame(vec![key(egui::Key::Escape)]);
        h.app.select(Some(ids[0]));
        h.frame(vec![key(H), key_up(H)]);
        h.app.select(Some(ids[2]));
        h.frame(vec![key(I), key_up(I)]);
        assert_eq!(shown(&h, view), all);
        h.frame(vec![egui::Event::PointerMoved(egui::pos2(2., 2.))]);
        shortcut(&mut h, H, H);
        assert_eq!(shown(&h, view), all);
        h.frame(vec![egui::Event::PointerMoved(canvas.center())]);
        shortcut(&mut h, H, I);
        assert_eq!(shown(&h, view), [ids[2]].into());
        shortcut(&mut h, H, R);
        assert_eq!(shown(&h, view), all);
        h.app.begin_detail_line();
        shortcut(&mut h, H, H);
        assert_eq!(shown(&h, view), all);
    }
}

#[test]
fn temporary_visibility_occluded_tags_dimensions_hits_and_snaps_follow_their_sources() {
    let (mut h, view, ids) = loaded(PROFILES[0].0, 1.);
    let opening = ids[0];
    let tag = OpeningTag::new(
        "core.opening_tag",
        OpeningTagParams {
            view,
            opening,
            position: Point2::new(1., -1.),
            label_preset: Default::default(),
        },
    );
    let dim = Dimension::new(
        "core.dimension",
        DimensionParams {
            view,
            first: DimensionReference::OpeningJamb {
                opening,
                jamb: DimensionJamb::Start,
            },
            second: DimensionReference::OpeningJamb {
                opening,
                jamb: DimensionJamb::End,
            },
            additional: vec![],
            layout: DimensionLayout::Aligned,
            baseline_spacing_m: 0.25,
            offset_m: 0.4,
            orphan_hint: Point2::new(2., -0.4),
        },
    );
    h.app
        .editor
        .commands(
            "Annotate",
            vec![Command::AddOpeningTag(tag), Command::AddDimension(dim)],
        )
        .unwrap();
    h.settle();
    let c = h.app.editor.native_plan_context(view).unwrap();
    let full = h.app.editor.native_drawing(view).unwrap();
    assert_eq!(full.opening_tags(c).unwrap().len(), 1);
    assert_eq!(full.dimensions(c).unwrap().len(), 1);
    let camera = PlanCamera {
        center: Point2::new(16., 0.),
        pixels_per_metre: 30.,
    };
    let viewport = [1280., 800.];
    let mut hidden: BTreeSet<_> = ids.iter().step_by(2).copied().collect();
    h.app.set_selection_set(hidden.clone());
    h.app.change_temporary(Action::Hide).unwrap();
    h.settle();
    let filtered = h.app.plans.drawing.as_ref().unwrap();
    assert_eq!(filtered.items(c).unwrap(), full.items(c).unwrap());
    assert!(
        filtered.opening_tags(c).unwrap().is_empty() && filtered.dimensions(c).unwrap().is_empty()
    );
    let arc = h.app.editor.document.model().openings[&ids[3]]
        .parameters
        .host;
    h.app.select(Some(arc));
    h.app.change_temporary(Action::Hide).unwrap();
    h.settle();
    hidden.extend([arc, ids[3]]);
    let filtered = h.app.plans.drawing.as_ref().unwrap();
    assert!(shown(&h, view).is_disjoint(&hidden));
    let raw = full
        .provider_lines(c)
        .unwrap()
        .iter()
        .filter(|l| hidden.contains(&l.entity))
        .map(|l| l.start)
        .chain(
            full.items(c)
                .unwrap()
                .iter()
                .filter(|i| i.entity == arc)
                .flat_map(|i| i.footprint.vertices().iter().copied()),
        );
    let mut checked = 0;
    for p in raw {
        let pointer = camera.project(p, viewport).unwrap();
        assert!(
            filtered
                .hits_screen(c, camera, viewport, pointer, 1.)
                .unwrap()
                .iter()
                .all(|id| !hidden.contains(id))
        );
        let q = os_render::snapping::SnapQuery {
            camera,
            viewport,
            pointer,
            radius_pixels: 2.,
            endpoints: true,
            midpoints: true,
            intersections: true,
            perpendicular_from: None,
            nearest: true,
            axis_extensions: false,
            exclude_entity: None,
        };
        let candidate = filtered.snap(c, q).unwrap().candidate(c, q).unwrap();
        assert!(
            candidate.is_none_or(|s| !hidden.contains(&s.entity)
                && s.other.is_none_or(|(id, _)| !hidden.contains(&id)))
        );
        checked += 1;
    }
    assert!(checked > 10);
    let history = h.app.editor.document.history_stats();
    assert!(h.app.change_temporary(Action::Apply).is_err());
    assert_eq!(h.app.editor.document.history_stats(), history);
    assert!(shown(&h, view).is_disjoint(&hidden));
}

fn sees(h: &mut Harness, text: &str) -> bool {
    h.frame(vec![])
        .shapes
        .iter()
        .any(|s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text.contains(text)))
}

#[test]
fn temporary_visibility_review_search_reset_restore_and_cancel() {
    for (size, dpi) in PROFILES {
        let (mut h, view, ids) = loaded(size, dpi);
        h.app
            .editor
            .command(
                "Mark",
                Command::SetOpeningMark {
                    id: ids[3],
                    mark: Some("West-42".into()),
                },
            )
            .unwrap();
        h.settle();
        h.app.select(Some(ids[0]));
        use_menu(&mut h, "Isolate elements");
        let history = h.app.editor.document.history_stats();
        use_menu(&mut h, "Why hidden?");
        assert!(sees(&mut h, "5 missing from Plan"));
        assert!(sees(&mut h, "outside the temporary isolation"));
        h.label("Search by mark, name or ID");
        h.frame(vec![egui::Event::Text("west-42".into())]);
        assert!(sees(&mut h, &ids[3].to_string()));
        assert!(!sees(&mut h, &ids[4].to_string()));
        h.label("Reset temporary view");
        h.settle();
        assert!(h.app.plans.hidden_openings.is_none());
        assert!(ids.iter().all(|id| shown(&h, view).contains(id)));
        assert_eq!(h.app.editor.document.history_stats(), history);

        h.app.select(Some(ids[1]));
        h.label("Hide openings");
        h.settle();
        let before = h.app.editor.document.model().clone();
        use_menu(&mut h, "Why hidden?");
        assert!(sees(&mut h, "individually hidden"));
        h.label("Review saved hides");
        h.label("Restore selected");
        assert_eq!(h.app.editor.document.model(), &before);
        h.label("Apply restore");
        h.settle();
        assert!(shown(&h, view).contains(&ids[1]));
        h.app.history(false);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &before);
        use_menu(&mut h, "Why hidden?");
        h.frame(vec![key(egui::Key::Escape)]);
        assert!(h.app.plans.hidden_openings.is_none());
        assert_eq!(h.app.editor.document.model(), &before);
    }
}

#[test]
fn temporary_visibility_review_distinguishes_rotated_crop_phase_range_and_multiple_causes() {
    let (mut h, view, ids) = loaded(PROFILES[0].0, 1.);
    let mut m = h.app.editor.document.model().clone();
    let order = m.phases.values().map(|p| p.parameters.order).max().unwrap() + 1;
    let current = m.latest_phase();
    let later = os_model::new_phase("Later", order);
    m.element_lifecycles.insert(
        ids[1],
        ElementLifecycle {
            created_in: later.id(),
            demolished_in: None,
        },
    );
    m.phases.insert(later.id(), later);
    m.plan_hidden_openings.insert(view, [ids[1]].into());
    let plan = m
        .views
        .get_mut(&view)
        .unwrap()
        .parameters
        .plan
        .as_mut()
        .unwrap();
    plan.target_phase = current;
    plan.visibility.windows = false;
    plan.basis.rotation = 0.3;
    plan.crop = Some(PlanViewCrop {
        min: Point2::new(-1., -2.),
        max: Point2::new(3., 2.),
    });
    let settings = *plan;
    h.app.editor.document = Document::from_model(m).unwrap();
    h.app.plans.poll(&h.app.editor);
    h.app.focus_plan(Some(view));
    h.settle();
    let messages = |h: &Harness, id| {
        review::explain(&h.app, view, id)
            .unwrap()
            .into_iter()
            .map(|r| r.1)
            .collect::<Vec<_>>()
            .join(" ")
    };
    assert!(messages(&h, ids[0]).is_empty());
    let text = messages(&h, ids[1]);
    for expected in [
        "individually hidden",
        "Windows category",
        "later phase",
        "model crop",
    ] {
        assert!(text.contains(expected), "missing {expected} in {text}");
    }
    for i in [2, 4] {
        assert!(messages(&h, ids[i]).contains("model crop"));
    }
    use_menu(&mut h, "Why hidden?");
    assert!(sees(&mut h, "model crop"));
    h.label("Reveal on plan");
    h.settle();
    assert!(sees(&mut h, "No hidden symbols in the current crop"));
    h.label("Review list");
    h.settle();
    h.label("Edit plan settings");
    h.frame(vec![]);
    assert!(h.app.plan_draft.is_some());
    h.label("Cancel plan settings");
    let mut above = settings;
    above.range = PlanViewRange {
        depth: 3.2,
        bottom: 3.3,
        cut: 4.5,
        top: 5.8,
    };
    let level = h.app.editor.document.model().views[&view]
        .parameters
        .level
        .unwrap();
    h.app
        .editor
        .update_floor_plan(view, "High", level, above)
        .unwrap();
    h.settle();
    let text = messages(&h, ids[0]);
    assert!(text.contains("view range") && !text.contains("model crop"));
    use_menu(&mut h, "Why hidden?");
    h.app.editor.undo().unwrap();
    h.frame(vec![]);
    assert!(h.app.plans.hidden_openings.is_none());
}

#[test]
fn temporary_visibility_reveal_pick_saved_hidden_straight_and_curved_symbols_both_dpis() {
    for (size, dpi) in PROFILES {
        let (mut h, view, ids) = loaded(size, dpi);
        let c = h.app.editor.native_plan_context(view).unwrap();
        let drawing = h.app.editor.native_drawing(view).unwrap();
        let lines = drawing.provider_lines(c).unwrap();
        h.app
            .editor
            .command(
                "Hide set",
                Command::SetPlanHiddenOpenings {
                    view,
                    hidden: ids.iter().copied().collect(),
                },
            )
            .unwrap();
        h.settle();
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        for (index, id) in ids.iter().enumerate() {
            let line = lines.iter().find(|l| l.entity == *id).unwrap();
            let mid = Point2::new(
                (line.start.x + line.end.x) * 0.5,
                (line.start.y + line.end.y) * 0.5,
            );
            h.app.plans.cameras.get_mut(&view).unwrap().center = mid;
            h.settle();
            let camera = h.app.plans.cameras[&view];
            use_menu(&mut h, "Reveal hidden openings");
            assert!(sees(&mut h, "6 of 6 missing openings highlighted"));
            let pos = h.app.plans.test_screen_point(view, mid).unwrap();
            let output = h.frame(vec![egui::Event::PointerMoved(pos)]);
            assert!(
                output.shapes.iter().any(|s| matches!(&s.shape,
                    egui::Shape::LineSegment {points,stroke}
                    if stroke.color == egui::Color32::from_rgb(255,209,90)
                       && points[0].lerp(points[1],0.5).distance(pos) < 0.5
                )),
                "hovering symbol {index} should highlight the actual projected edge"
            );
            h.click(pos);
            h.settle();
            assert!(sees(&mut h, &id.to_string()));
            assert!(sees(&mut h, "individually hidden"));
            assert_eq!(h.app.selected, None);
            assert_eq!(h.app.plans.cameras[&view], camera);
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.history_stats(), history);
            assert!(!shown(&h, view).contains(id));
            if index + 1 == ids.len() {
                h.label("Review saved hides");
                h.label("Restore selected");
                h.label("Apply restore");
                h.settle();
                let now = shown(&h, view);
                for other in &ids {
                    assert_eq!(now.contains(other), other == id);
                }
                h.app.history(false);
                h.settle();
                assert_eq!(h.app.editor.document.model(), &before);
            } else {
                h.label("Close review");
                h.settle();
            }
        }
    }
}

#[test]
fn temporary_visibility_reveal_respects_filters_navigation_and_discard_on_context_change() {
    let (mut h, view, ids) = loaded(PROFILES[0].0, 1.);
    h.app.select(Some(ids[0]));
    use_menu(&mut h, "Hide categories");
    let before = h.app.editor.document.model().clone();
    let camera = h.app.plans.cameras[&view];
    let visible = shown(&h, view);
    use_menu(&mut h, "Why hidden?");
    h.label("Reveal on plan");
    h.settle();
    assert!(sees(&mut h, "3 of 3 missing openings highlighted"));
    let center = h.app.plans.canvas_rect.unwrap().center();
    let to = center + egui::vec2(24., 20.);
    h.frame(vec![egui::Event::PointerMoved(center)]);
    h.frame(vec![button(center, true, false)]);
    h.frame(vec![egui::Event::PointerMoved(to)]);
    h.frame(vec![button(to, false, false)]);
    h.settle();
    assert_ne!(h.app.plans.cameras[&view], camera);
    assert!(sees(&mut h, "Exit reveal"));
    h.label("Review list");
    h.settle();
    assert!(sees(&mut h, "Temporary hide affects this opening"));
    h.label("Reveal on plan");
    h.settle();
    h.frame(vec![key(egui::Key::Escape)]);
    assert!(h.app.plans.hidden_openings.is_none());
    assert_eq!(h.app.editor.document.model(), &before);
    assert_eq!(shown(&h, view), visible);
    use_menu(&mut h, "Reveal hidden openings");
    h.app.change_temporary(Action::Reset).unwrap();
    h.settle();
    assert!(h.app.plans.hidden_openings.is_none());
    assert!(ids.iter().all(|id| shown(&h, view).contains(id)));
}

#[test]
fn temporary_visibility_reset_retires_obsolete_worker_even_for_identical_plan_context() {
    let (mut h, view, ids) = loaded(PROFILES[0].0, 1.);
    let c = h.app.editor.native_plan_context(view).unwrap();
    let full = shown(&h, view);
    h.app.select(Some(ids[0]));
    h.app.change_temporary(Action::Isolate).unwrap();
    h.settle();
    let stale = h.app.plans.drawing.take().unwrap();
    assert!(stale.is_temporary());
    let (tx, rx) = std::sync::mpsc::channel();
    h.app.plans.pending = Some((
        std::thread::spawn(move || {
            rx.recv().unwrap();
            Ok(stale)
        }),
        true,
    ));
    h.app.change_temporary(Action::Reset).unwrap();
    assert!(!h.app.plans.pending.as_ref().unwrap().1);
    tx.send(()).unwrap();
    h.settle();
    assert_eq!(h.app.editor.native_plan_context(view).unwrap(), c);
    assert_eq!(shown(&h, view), full);
    assert!(!h.app.plans.drawing.as_ref().unwrap().is_temporary());
    let before = h.app.editor.document.history_stats();
    h.app.set_selection_set([ids[1], Id::new()].into());
    assert!(h.app.change_temporary(Action::HideCategory).is_err());
    assert_eq!(shown(&h, view), full);
    assert_eq!(h.app.editor.document.history_stats(), before);
}

#[test]
fn temporary_visibility_categories_follow_insertions_and_do_not_mask_the_saved_underlay() {
    let (mut h, view, ids) = loaded(PROFILES[0].0, 1.);
    let model = h.app.editor.document.model();
    let level = model.views[&view].parameters.level.unwrap();
    let mut plan = model.views[&view].parameters.plan.unwrap();
    plan.underlay = Some(PlanUnderlay::at_level(model, level).unwrap());
    h.app
        .editor
        .update_floor_plan(view, "Reference", level, plan)
        .unwrap();
    h.settle();
    let c = h.app.editor.native_plan_context(view).unwrap();
    assert!(
        !h.app
            .plans
            .drawing
            .as_ref()
            .unwrap()
            .underlay(c)
            .unwrap()
            .is_empty()
    );
    h.app.select(Some(ids[0]));
    h.app.change_temporary(Action::IsolateCategory).unwrap();
    h.settle();
    assert!(
        h.app
            .plans
            .drawing
            .as_ref()
            .unwrap()
            .underlay(c)
            .unwrap()
            .is_empty()
    );
    let model = h.app.editor.document.model();
    let mut door = model.openings[&ids[0]].parameters.clone();
    door.offset = 6.;
    let mut window = model.openings[&ids[1]].parameters.clone();
    window.offset = 2.6;
    let a = Opening::new("core.opening", door);
    let b = Opening::new("core.opening", window);
    let (new_door, new_window) = (a.id(), b.id());
    h.app
        .editor
        .commands(
            "Place two openings",
            vec![Command::AddOpening(a), Command::AddOpening(b)],
        )
        .unwrap();
    h.settle();
    assert_eq!(shown(&h, view), [ids[0], ids[2], ids[4], new_door].into());
    let c = h.app.editor.native_plan_context(view).unwrap();
    let saved = h.app.editor.native_drawing(view).unwrap();
    assert!(saved.is_native_line(new_window));
    assert!(!saved.underlay(c).unwrap().is_empty());
    h.app.history(false);
    h.settle();
    assert_eq!(shown(&h, view), [ids[0], ids[2], ids[4]].into());
    h.app.history(true);
    h.settle();
    assert!(!shown(&h, view).contains(&new_window));
    h.app.change_temporary(Action::Reset).unwrap();
    h.settle();
    assert!(shown(&h, view).contains(&new_window));
}

#[test]
fn temporary_visibility_first_sheet_viewport_print_and_reopen_are_clean() {
    let (mut h, view, ids) = loaded(PROFILES[0].0, 1.);
    h.app.create_sheet_from_active_view();
    h.settle();
    let sheet = h.app.plans.active_sheet.unwrap();
    let saved_page = h.app.sheet_page().unwrap().to_pdf().unwrap();
    h.app.plans.active_sheet = None;
    h.settle();
    let c = h.app.editor.native_plan_context(view).unwrap();
    let original = paper(h.app.plans.drawing.as_ref().unwrap(), c, true).unwrap();
    let history = h.app.editor.document.history_stats();
    h.app.select(Some(ids[1]));
    use_menu(&mut h, "Isolate elements");
    let d = h.app.plans.drawing.as_ref().unwrap();
    assert_eq!(shown(&h, view), [ids[1]].into());
    for strict in [true, false] {
        assert!(
            paper(d, c, strict)
                .unwrap_err()
                .to_string()
                .contains("Temporary")
        );
        assert_eq!(
            paper(&h.app.editor.native_drawing(view).unwrap(), c, strict).unwrap(),
            original
        );
    }
    h.app.open_sheet(sheet);
    // Even before polling, the first viewport cannot publish the isolated drawing.
    assert!(h.app.sheet_page().is_err());
    h.settle();
    assert_eq!(h.app.sheet_page().unwrap().to_pdf().unwrap(), saved_page);
    assert!(!h.app.plans.drawing.as_ref().unwrap().is_temporary());
    h.app.plans.active_sheet = None;
    h.settle();
    assert_eq!(shown(&h, view), [ids[1]].into());
    assert_eq!(h.app.editor.document.history_stats(), history);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("temporary.osb");
    h.app.editor.save(&path).unwrap();
    h.app.editor.open(&path).unwrap();
    h.app.plans.poll(&h.app.editor);
    h.app.focus_plan(Some(view));
    h.settle();
    let d = h.app.plans.drawing.as_ref().unwrap();
    assert!(!d.is_temporary());
    assert!(ids.iter().all(|id| d.is_native_line(*id)));
    assert_eq!(
        paper(d, h.app.editor.native_plan_context(view).unwrap(), true).unwrap(),
        original
    );
}

#[test]
fn temporary_visibility_apply_is_atomic_and_reset_preserves_persistent_hides() {
    for (size, dpi) in PROFILES {
        let (mut h, view, ids) = loaded(size, dpi);
        let original = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        h.app.select(Some(ids[0]));
        use_menu(&mut h, "Hide elements");
        h.app.select(Some(ids[3]));
        use_menu(&mut h, "Hide categories");
        let expected = shown(&h, view);
        use_menu(&mut h, "Apply hides to view");
        let m = h.app.editor.document.model();
        assert_eq!(m.plan_hidden_openings[&view], [ids[0]].into());
        assert!(!m.views[&view].parameters.plan.unwrap().visibility.windows);
        assert_eq!(shown(&h, view), expected);
        assert!(!h.app.plans.drawing.as_ref().unwrap().is_temporary());
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        h.app.select(Some(ids[2]));
        use_menu(&mut h, "Isolate categories");
        assert_eq!(shown(&h, view), [ids[2], ids[4]].into());
        use_menu(&mut h, "Reset temporary view");
        assert_eq!(shown(&h, view), expected);
        h.app.history(false);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &original);
        h.app.history(true);
        h.settle();
        assert_eq!(shown(&h, view), expected);
    }
}
