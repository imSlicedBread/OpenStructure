//! Keyboard and pointer input through real egui frames at both display profiles.
use super::*;

#[path = "replacement_placement_tests.rs"]
mod replacement_placement_tests;

fn key(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

fn enter_width(h: &mut Harness, text: &str) {
    if !h
        .app
        .plans
        .opening_placement
        .as_ref()
        .unwrap()
        .exact_width
        .is_exact()
    {
        h.text_click("Exact width");
    }
    let response = h
        .ctx
        .read_response(egui::Id::new("opening_placement_width"))
        .unwrap();
    assert!(response.enabled());
    h.click(response.rect.center());
    h.frame(vec![
        egui::Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers {
                ctrl: true,
                command: true,
                ..Default::default()
            },
        },
        egui::Event::Key {
            key: egui::Key::Backspace,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        },
        egui::Event::Text(text.into()),
    ]);
    h.frame(vec![]);
    assert!(
        matches!(&h.app.plans.opening_placement.as_ref().unwrap().exact_width,
        placement_width::Intent::Exact(value) if value == text)
    );
}

fn preview(h: &Harness, at: egui::Pos2) -> Result<Option<OpeningPlacementPreview>> {
    let rect = h.app.plans.canvas_rect.unwrap();
    opening_placement_preview(
        h.app.editor.document.model(),
        h.app.plans.drawing.as_ref().unwrap(),
        h.app.editor.native_plan_context(h.view).unwrap(),
        h.app.plans.cameras[&h.view],
        [f64::from(rect.width()), f64::from(rect.height())],
        Point2::new(f64::from(at.x - rect.left()), f64::from(at.y - rect.top())),
        h.app.plans.opening_placement.as_ref().unwrap(),
    )
}

fn pinned_renovation_plan(
    h: &mut Harness,
    filter: os_model::PhaseFilter,
    demolish_now: bool,
    source: Option<Id>,
) -> os_model::ElementLifecycle {
    use os_model::ElementLifecycle;
    let model = h.app.editor.document.model();
    let target = model.latest_phase().unwrap();
    let existing = model.existing_phase().unwrap();
    let later = os_model::new_phase("Later work", model.phases.len() as u32);
    let end = Some(if demolish_now { target } else { later.id() });
    let mut view = model.views[&h.view].parameters.clone();
    let plan = view.plan.as_mut().unwrap();
    plan.target_phase = Some(target);
    plan.phase_filter = filter;
    let host = ElementLifecycle {
        created_in: existing,
        demolished_in: end,
    };
    let mut commands = vec![
        Command::AddPhase(later),
        Command::SetElementLifecycle {
            element: h.wall,
            lifecycle: host,
        },
        Command::UpdateView {
            id: h.view,
            parameters: view,
        },
    ];
    if let Some(element) = source {
        commands.push(Command::SetElementLifecycle {
            element,
            lifecycle: host,
        });
    }
    h.app
        .editor
        .commands("Pin renovation plan", commands)
        .unwrap();
    h.settle();
    ElementLifecycle {
        created_in: target,
        demolished_in: end,
    }
}

#[test]
fn earlier_phase_click_draw_and_exact_copy_share_preview_lifecycle_and_one_undo() {
    for (size, scale) in PROFILES {
        for (kind, draw, copy) in [
            (OpeningKind::Door, false, false),
            (OpeningKind::Window, true, false),
            (OpeningKind::Door, false, true),
        ] {
            let (mut h, source) = if copy {
                let (h, id) = Harness::movable(kind, false, false, size, scale);
                (h, Some(id))
            } else {
                (Harness::new(size, scale), None)
            };
            let lifecycle =
                pinned_renovation_plan(&mut h, os_model::PhaseFilter::ShowAll, false, source);
            let before = h.app.editor.document.model().clone();
            let history = h.app.editor.document.history_stats();
            if let Some(id) = source {
                h.app.begin_opening_copy(id);
                h.frame(vec![]);
                enter_width(&mut h, "1.25");
                h.text_click("Exact position");
                h.text_click("From end");
                enter_clearance(&mut h, "0.625");
                h.text_click("Lock clearance");
            } else if draw {
                h.begin_width(kind);
            } else {
                h.begin(kind);
                h.text_click("Number on placement");
                h.text_click("Tag on placement");
            }
            let at = h.width_point(5.5);
            if draw {
                let start = h.width_point(4.1);
                h.hover(start);
                h.frame(vec![button(start, true)]);
            }
            h.hover(at);
            let candidate = preview(&h, at).unwrap().unwrap();
            assert!(candidate.message.is_none(), "{:?}", candidate.message);
            assert_eq!(candidate.lifecycle, Some(lifecycle));
            assert!(h.preview_lines() > 0);
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.history_stats(), history);
            if draw {
                h.frame(vec![button(at, false)]);
            } else {
                h.click(at);
            }
            h.settle();
            let id = h.app.selected.unwrap();
            let after = h.app.editor.document.model().clone();
            assert_eq!(after.element_lifecycles[&id], lifecycle);
            let context = h.app.editor.native_plan_context(h.view).unwrap();
            let drawing = h.app.editor.native_drawing(h.view).unwrap();
            assert!(
                drawing
                    .provider_lines(context)
                    .unwrap()
                    .iter()
                    .any(|line| line.entity == id)
            );
            if let Some(source) = source {
                assert_ne!(id, source);
                assert_eq!(
                    after.element_lifecycles[&source],
                    before.element_lifecycles[&source]
                );
                assert_ne!(after.element_lifecycles[&source], lifecycle);
                assert_eq!(
                    after.opening_clearances.get(&id).copied(),
                    candidate.clearance
                );
                assert!(candidate.clearance.is_some());
            } else if !draw {
                assert!(after.opening_mark(id).is_some());
                assert!(
                    drawing
                        .opening_tags(context)
                        .unwrap()
                        .iter()
                        .any(|tag| tag.opening == id && tag.diagnostic.is_none())
                );
            }
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );
            h.app.history(false);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &before);
            h.app.history(true);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &after);
        }
    }
}

#[test]
fn earlier_phase_hidden_opening_and_demolished_host_reject_before_commit() {
    use os_model::PhaseFilter;
    for (size, scale) in PROFILES {
        for (filter, demolish_now, message) in [
            (PhaseFilter::ShowExisting, false, "change the filter"),
            (PhaseFilter::ShowDemolished, true, "Choose a wall"),
        ] {
            let mut h = Harness::new(size, scale);
            pinned_renovation_plan(&mut h, filter, demolish_now, None);
            h.begin(OpeningKind::Door);
            let at = h.width_point(5.5);
            h.hover(at);
            let before = h.app.editor.document.model().clone();
            let history = h.app.editor.document.history_stats();
            let diagnostic = preview(&h, at).unwrap().unwrap().message.unwrap();
            assert!(diagnostic.contains(message));
            assert!(h.has_text(&format!("Cannot place: {diagnostic}")));
            h.click(at);
            assert!(h.app.status.contains(message), "{}", h.app.status);
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.history_stats(), history);
        }
    }
}

#[test]
fn first_phase_placement_is_existing_and_latest_or_unpinned_uses_document_default() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let model = h.app.editor.document.model();
        let first = model.existing_phase().unwrap();
        let latest = model.latest_phase().unwrap();
        let host = os_model::ElementLifecycle {
            created_in: first,
            demolished_in: None,
        };
        h.app
            .editor
            .command(
                "Existing wall",
                Command::SetElementLifecycle {
                    element: h.wall,
                    lifecycle: host,
                },
            )
            .unwrap();
        for target in [Some(first), Some(latest), None] {
            let mut parameters = h.app.editor.document.model().views[&h.view]
                .parameters
                .clone();
            let plan = parameters.plan.as_mut().unwrap();
            plan.target_phase = target;
            plan.phase_filter = if target == Some(first) {
                os_model::PhaseFilter::ShowExisting
            } else {
                os_model::PhaseFilter::ShowAll
            };
            h.app
                .editor
                .command(
                    "Plan phase",
                    Command::UpdateView {
                        id: h.view,
                        parameters,
                    },
                )
                .unwrap();
            h.settle();
            h.begin(OpeningKind::Door);
            let at = h.width_point(5.5);
            h.hover(at);
            let candidate = preview(&h, at).unwrap().unwrap();
            assert!(candidate.message.is_none(), "{:?}", candidate.message);
            assert_eq!(candidate.lifecycle, (target == Some(first)).then_some(host));
            h.click(at);
            h.settle();
            let id = h.app.selected.unwrap();
            let placed = h.app.editor.document.model().element_lifecycles[&id];
            assert_eq!(placed.created_in, target.unwrap_or(latest));
            assert_eq!(placed.demolished_in, None);
            h.frame(vec![escape()]);
            h.app.history(false);
            h.settle();
        }
    }
}

fn commit_and_history(h: &mut Harness, width: f64, pin: Option<f64>) -> Id {
    h.app.plans.snaps.enabled = false;
    h.frame(vec![]);
    let at = h.width_point(5.5);
    let before = h.app.editor.document.model().clone();
    let scene = h.app.editor.scene.clone();
    let history = h.app.editor.document.history_stats();
    h.hover(at);
    let p = preview(h, at).unwrap().unwrap();
    assert!(p.message.is_none(), "{:?}", p.message);
    assert_eq!(p.resolved.width, width);
    assert!((p.parameters.offset + width * 0.5 - 5.5).abs() < 1e-5);
    assert_eq!(h.app.editor.document.model(), &before);
    assert_eq!(h.app.editor.scene, scene);
    assert_eq!(h.app.editor.document.history_stats(), history);
    h.click(at);
    h.settle();
    assert_eq!(
        h.app.editor.document.model().openings.len(),
        before.openings.len() + 1
    );
    let id = h.app.selected.unwrap();
    let after = h.app.editor.document.model().clone();
    let placed = &after.openings[&id].parameters;
    assert_eq!(after.resolve_opening(placed).unwrap().width, width);
    assert_eq!(placed.width_override, pin);
    assert_eq!(
        h.app.editor.document.history_stats().undo_entries,
        history.undo_entries + 1
    );
    assert_ne!(h.app.editor.scene, scene);
    h.app.history(false);
    h.settle();
    assert_eq!(h.app.editor.document.model(), &before);
    assert_eq!(h.app.editor.scene, scene);
    h.app.history(true);
    h.settle();
    assert_eq!(h.app.editor.document.model(), &after);
    id
}

#[test]
fn exact_width_typed_inherit_custom_and_reset_do_not_edit_type() {
    for (size, scale) in PROFILES {
        for kind in KINDS {
            for action in ["inherit", "exact", "reset"] {
                let (mut h, source) = Harness::movable(kind, false, false, size, scale);
                h.begin(kind);
                let before = h.app.editor.document.model().clone();
                let scene = h.app.editor.scene.clone();
                let history = h.app.editor.document.history_stats();
                let default = before
                    .resolve_opening(&before.openings[&source].parameters)
                    .unwrap()
                    .width;
                if action != "inherit" {
                    enter_width(&mut h, "1.23456789");
                }
                if action == "reset" {
                    h.text_click("Reset width");
                }
                assert_eq!(h.app.editor.document.model(), &before);
                assert_eq!(h.app.editor.scene, scene);
                assert_eq!(h.app.editor.document.history_stats(), history);
                let pin = (action == "exact").then_some(1.23456789);
                commit_and_history(&mut h, pin.unwrap_or(default), pin);
                assert_eq!(
                    h.app.editor.document.model().opening_types,
                    before.opening_types
                );
            }
        }
    }
}

#[test]
fn exact_width_copy_preserves_source_pins_and_legacy_until_edited() {
    for (size, scale) in PROFILES {
        for kind in KINDS {
            for variant in ["inherited", "pinned", "legacy"] {
                for action in ["preserve", "exact", "reset"] {
                    let (mut h, source) =
                        Harness::movable(kind, false, variant == "legacy", size, scale);
                    if variant == "pinned" {
                        let mut model = h.app.editor.document.model().clone();
                        model
                            .openings
                            .get_mut(&source)
                            .unwrap()
                            .parameters
                            .width_override = Some(1.1);
                        h.app.editor.document = Document::from_model(model).unwrap();
                        h.app.editor.pending_geometry.extend([h.wall, source]);
                        h.app.editor.regenerate().unwrap();
                        h.app.plans.poll(&h.app.editor);
                        h.app.focus_plan(Some(h.view));
                        h.app.select(Some(source));
                        h.settle();
                    }
                    let before = h.app.editor.document.model().clone();
                    let source_params = before.openings[&source].parameters.clone();
                    let original = before.resolve_opening(&source_params).unwrap().width;
                    h.app.begin_opening_copy(source);
                    h.frame(vec![]);
                    if action != "preserve" {
                        enter_width(&mut h, "1.3456789");
                    }
                    if action == "reset" {
                        h.text_click("Reset width");
                    }
                    let width = match action {
                        "exact" => 1.3456789,
                        _ => original,
                    };
                    let pin = if variant == "legacy" {
                        None
                    } else {
                        match action {
                            "exact" => Some(width),
                            _ => source_params.width_override,
                        }
                    };
                    let copy = commit_and_history(&mut h, width, pin);
                    let after = h.app.editor.document.model();
                    assert_eq!(after.opening_types, before.opening_types);
                    assert_eq!(after.openings[&source].parameters, source_params);
                    let mut expected = source_params;
                    expected.offset = after.openings[&copy].parameters.offset;
                    match &mut expected.definition {
                        OpeningDefinition::Legacy { width: value, .. } => *value = width,
                        OpeningDefinition::Typed { .. } => expected.width_override = pin,
                    }
                    assert_eq!(after.openings[&copy].parameters, expected);
                }
            }
        }
    }
}

#[test]
fn exact_width_default_type_is_atomic_and_orientation_survives() {
    for (size, scale) in PROFILES {
        for kind in KINDS {
            for action in ["inherit", "exact", "equal", "reset"] {
                let mut h = Harness::new(size, scale);
                h.begin(kind);
                let default = if kind == OpeningKind::Door { 0.9 } else { 1.2 };
                if action != "inherit" {
                    enter_width(
                        &mut h,
                        &if action == "equal" {
                            default
                        } else {
                            1.23456789
                        }
                        .to_string(),
                    );
                }
                if action == "reset" {
                    h.text_click("Reset width");
                }
                if kind == OpeningKind::Door {
                    h.text_click("Flip hinge");
                }
                let pin = match action {
                    "exact" => Some(1.23456789),
                    "equal" => Some(default),
                    _ => None,
                };
                let id = commit_and_history(&mut h, pin.unwrap_or(default), pin);
                let model = h.app.editor.document.model();
                assert_eq!(model.opening_types.len(), 1);
                let p = &model.openings[&id].parameters;
                assert_eq!(
                    model.opening_types[&p.type_id().unwrap()].parameters.width,
                    default
                );
                if kind == OpeningKind::Door {
                    assert_eq!(p.hinge, os_model::DoorHinge::End);
                }
            }
        }
    }
}

#[test]
fn exact_width_draw_clears_intent_and_invalid_entries_never_commit() {
    for (size, scale) in PROFILES {
        for kind in KINDS {
            let (mut h, source) = Harness::movable(kind, false, false, size, scale);
            h.app.begin_opening_copy(source);
            h.frame(vec![]);
            let before = h.app.editor.document.model().clone();
            let scene = h.app.editor.scene.clone();
            let history = h.app.editor.document.history_stats();
            for text in [
                "", ".", "abc", "NaN", "inf", "-1", "0", "0.0009", "1e999", "1m", "1,2", "1/2",
            ] {
                enter_width(&mut h, text);
                assert!(h.output.shapes.iter().any(|s| matches!(&s.shape,
                    egui::Shape::Text(t) if t.galley.job.text.contains("Width must") || t.galley.job.text.contains("Width: enter"))));
                let at = h.width_point(5.5);
                assert!(preview(&h, at).is_err());
                h.click(at);
                assert_eq!(h.app.editor.document.model(), &before);
                assert_eq!(h.app.editor.scene, scene);
                assert_eq!(h.app.editor.document.history_stats(), history);
            }
            enter_width(&mut h, "0.001");
            assert!(!h.has_text("Cannot place: Width must"));
            enter_width(&mut h, "1.3");
            let overlap = h.width_point(2.0);
            assert!(preview(&h, overlap).unwrap().unwrap().message.is_some());
            h.click(overlap);
            assert_eq!(h.app.editor.document.model(), &before);
            h.text_click("Draw opening width");
            assert!(
                !h.app
                    .plans
                    .opening_placement
                    .as_ref()
                    .unwrap()
                    .exact_width
                    .is_exact()
            );
            assert!(h.has_text("Width from drag"));
            h.app.plans.snaps.enabled = false;
            let from = h.width_point(4.7);
            let to = h.width_point(6.1);
            h.hover(from);
            h.frame(vec![button(from, true)]);
            h.hover(to);
            assert!((preview(&h, to).unwrap().unwrap().resolved.width - 1.4).abs() < 1e-5);
            assert_eq!(h.app.editor.document.model(), &before);
            h.frame(vec![button(to, false)]);
            h.settle();
            let placed = h.app.selected.unwrap();
            assert!(
                (h.app
                    .editor
                    .document
                    .model()
                    .resolve_opening(&h.app.editor.document.model().openings[&placed].parameters)
                    .unwrap()
                    .width
                    - 1.4)
                    .abs()
                    < 1e-5
            );
            h.text_click("Draw opening width");
            assert_eq!(
                preview(&h, h.width_point(5.5))
                    .unwrap()
                    .unwrap()
                    .resolved
                    .width,
                before
                    .resolve_opening(&before.openings[&source].parameters)
                    .unwrap()
                    .width
            );
            let after = h.app.editor.document.model().clone();
            h.frame(vec![escape()]);
            assert!(h.app.plans.opening_placement.is_none());
            h.app.history(false);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &before);
            h.app.history(true);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &after);
        }
    }
}

#[test]
fn exact_width_signed_arc_hosts_use_centerline_width() {
    for (size, scale) in PROFILES {
        for kind in KINDS {
            for sweep in [1.5 * std::f64::consts::PI, -1.5 * std::f64::consts::PI] {
                let mut h = Harness::new(size, scale);
                let path = os_model::WallPath::CircularArc {
                    center: Point2::default(),
                    radius: 2.0,
                    start_angle_rad: 5.8,
                    signed_sweep_rad: sweep,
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
                        center: path.point(5.5),
                        pixels_per_metre: 35.0,
                    },
                );
                h.settle();
                h.begin(kind);
                enter_width(&mut h, "1.23456789");
                commit_and_history(&mut h, 1.23456789, Some(1.23456789));
            }
        }
    }
}

#[test]
fn exact_width_keyboard_toolbar_and_mode_ownership() {
    for (size, scale) in PROFILES {
        let (mut h, source) = Harness::movable(OpeningKind::Door, false, false, size, scale);
        h.app.begin_opening_copy(source);
        h.frame(vec![]);
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        let camera = h.app.plans.cameras[&h.view];
        let selection = h.app.selected;
        let field = egui::Id::new("opening_placement_width");
        enter_width(&mut h, " 1.25e0 ");
        assert!(h.ctx.memory(|m| m.has_focus(field)));
        h.frame(vec![key(egui::Key::Enter)]);
        assert!(!h.ctx.memory(|m| m.has_focus(field)));
        assert_eq!(
            preview(&h, h.width_point(5.5))
                .unwrap()
                .unwrap()
                .resolved
                .width,
            1.25
        );
        enter_width(&mut h, "1.25");
        h.frame(vec![key(egui::Key::Tab)]);
        h.frame(vec![]);
        assert!(!h.ctx.memory(|m| m.has_focus(field)));
        assert!(
            h.ctx.memory(|m| m.focused().is_some()),
            "Tab navigates to another widget"
        );
        // Selection and canvas shortcuts must not consume editing input.
        enter_width(&mut h, "123");
        h.frame(vec![key(egui::Key::Home), key(egui::Key::Delete)]);
        assert!(h.ctx.memory(|m| m.has_focus(field)));
        assert_eq!(h.app.editor.document.model(), &before);
        let long = "1".repeat(80);
        let response = h.ctx.read_response(field).unwrap();
        h.click(response.rect.center());
        h.frame(vec![egui::Event::Paste(long)]);
        assert!(
            matches!(&h.app.plans.opening_placement.as_ref().unwrap().exact_width,
            placement_width::Intent::Exact(text) if text.chars().count() == 64)
        );

        enter_width(&mut h, "1.5");
        h.text_click("Draw opening width");
        assert!(
            !h.app
                .plans
                .opening_placement
                .as_ref()
                .unwrap()
                .exact_width
                .is_exact()
        );
        h.text_click("Exact width");
        assert!(!h.app.plans.opening_placement.as_ref().unwrap().draw_width);
        assert_eq!(
            preview(&h, h.width_point(5.5))
                .unwrap()
                .unwrap()
                .resolved
                .width,
            0.9
        );
        h.text_click("Reset width");
        h.text_click("Exact width");
        h.text_click("Reset width");
        h.text_click("Exact width");
        h.text_click("Exact width");
        assert_eq!(
            preview(&h, h.width_point(5.5))
                .unwrap()
                .unwrap()
                .parameters
                .width_override,
            None
        );
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
        assert_eq!(h.app.plans.cameras[&h.view], camera);
        assert_eq!(h.app.selected, selection);
        enter_width(&mut h, "1.25");
        h.frame(vec![escape()]);
        assert!(h.app.plans.opening_placement.is_none());
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
    }
}

#[test]
fn exact_width_type_change_repeat_and_snapped_center() {
    for (size, scale) in PROFILES {
        for kind in KINDS {
            let (mut h, source) = Harness::movable(kind, true, false, size, scale);
            let mut model = h.app.editor.document.model().clone();
            let original_type = model.openings[&source].parameters.type_id().unwrap();
            let mut ty = OpeningType::new(
                "core.opening_type",
                model.opening_types[&original_type].parameters.clone(),
            );
            ty.parameters.name = "Wider type".into();
            ty.parameters.width = 1.6;
            let wider = ty.id();
            model.opening_types.insert(wider, ty);
            h.app.editor.document = Document::from_model(model).unwrap();
            h.app.editor.pending_geometry.insert(h.wall);
            h.app.editor.regenerate().unwrap();
            h.app.plans.poll(&h.app.editor);
            h.app.focus_plan(Some(h.view));
            h.settle();
            h.begin(kind);
            h.app.change_placement_type(kind, original_type);
            h.frame(vec![]);
            enter_width(&mut h, "1.25");
            h.app.change_placement_type(kind, wider);
            h.frame(vec![]);
            assert_eq!(
                preview(&h, h.width_point(5.5))
                    .unwrap()
                    .unwrap()
                    .resolved
                    .width,
                1.25
            );
            h.text_click("Reset width");
            assert_eq!(
                preview(&h, h.width_point(5.5))
                    .unwrap()
                    .unwrap()
                    .resolved
                    .width,
                1.6
            );
            h.text_click("Exact width");
            assert!(
                matches!(&h.app.plans.opening_placement.as_ref().unwrap().exact_width,
                placement_width::Intent::Exact(text) if text == "1.6")
            );
            enter_width(&mut h, "1.25");
            // Near the host midpoint: exact width must center on its snap station.
            let at = h.width_point(4.04);
            h.hover(at);
            let candidate = preview(&h, at).unwrap().unwrap();
            assert!((candidate.parameters.offset + 0.625 - 4.0).abs() < 1e-5);
            h.click(at);
            h.settle();
            assert!(
                h.app
                    .plans
                    .opening_placement
                    .as_ref()
                    .unwrap()
                    .exact_width
                    .is_exact()
            );
            let first = h.app.editor.document.model().clone();
            let history = h.app.editor.document.history_stats();
            let second = h.width_point(6.2);
            h.click(second);
            h.settle();
            let after = h.app.editor.document.model().clone();
            assert_eq!(after.openings.len(), first.openings.len() + 1);
            assert_eq!(
                after.openings[&h.app.selected.unwrap()]
                    .parameters
                    .width_override,
                Some(1.25)
            );
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );
            h.app.history(false);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &first);
            h.app.history(true);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &after);
        }
    }
}

fn enter_clearance(h: &mut Harness, text: &str) {
    let field = egui::Id::new("opening_placement_clearance");
    let response = h.ctx.read_response(field).unwrap();
    assert!(response.enabled());
    h.click(response.rect.center());
    let mut select_all = key(egui::Key::A);
    if let egui::Event::Key { modifiers, .. } = &mut select_all {
        modifiers.ctrl = true;
        modifiers.command = true;
    }
    h.frame(vec![
        select_all,
        key(egui::Key::Backspace),
        egui::Event::Text(text.into()),
    ]);
    h.frame(vec![]);
}

#[test]
fn exact_position_copy_uses_host_ends_and_undo_restores_source() {
    for (size, scale) in PROFILES {
        let (mut h, source) = Harness::movable(OpeningKind::Door, true, false, size, scale);
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        let original = before.openings[&source].parameters.clone();
        h.app.begin_opening_copy(source);
        h.frame(vec![]);
        enter_width(&mut h, "1.25");
        h.text_click("Exact position");
        enter_clearance(&mut h, "4.125");
        let at = h.width_point(5.5);
        h.hover(at);
        let from_start = preview(&h, at).unwrap().unwrap();
        assert!(from_start.message.is_none(), "{:?}", from_start.message);
        assert_eq!(from_start.parameters.offset, 4.125);
        h.text_click("From end");
        for text in ["abc", "-1", "12"] {
            enter_clearance(&mut h, text);
            h.hover(at);
            if let Ok(Some(candidate)) = preview(&h, at) {
                assert!(candidate.message.is_some(), "accepted clearance {text}");
            }
            h.click(at);
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.history_stats(), history);
        }
        enter_clearance(&mut h, "0.625");
        h.hover(at);
        let candidate = preview(&h, at).unwrap().unwrap();
        let mut expected = original.clone();
        expected.offset = before.walls[&h.wall].parameters.length() - 1.25 - 0.625;
        expected.width_override = Some(1.25);
        assert!(candidate.message.is_none(), "{:?}", candidate.message);
        assert_eq!(candidate.parameters, expected);
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
        h.click(at);
        h.settle();
        let copy = h.app.selected.unwrap();
        assert_ne!(copy, source);
        let after = h.app.editor.document.model();
        assert_eq!(after.openings.len(), before.openings.len() + 1);
        assert_eq!(after.openings[&copy].parameters, expected);
        assert_eq!(after.openings[&source].parameters, original);
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        h.app.history(false);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &before);
    }
}

#[test]
fn exact_position_arc_placement_uses_centerline_and_draw_uses_pointer_stations() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let path = os_model::WallPath::CircularArc {
            center: Point2::default(),
            radius: 2.0,
            start_angle_rad: 5.8,
            signed_sweep_rad: -1.5 * std::f64::consts::PI,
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
                center: path.point(5.5),
                pixels_per_metre: 35.0,
            },
        );
        h.settle();
        h.begin(OpeningKind::Window);
        h.app.plans.snaps.enabled = false;
        h.text_click("Exact position");
        h.text_click("From end");
        enter_clearance(&mut h, "0.75");
        let at = h.width_point(5.5);
        h.hover(at);
        let candidate = preview(&h, at).unwrap().unwrap();
        assert!(candidate.message.is_none(), "{:?}", candidate.message);
        let expected = path.length() - candidate.resolved.width - 0.75;
        assert!((candidate.parameters.offset - expected).abs() < 1e-8);
        h.click(at);
        h.settle();
        let model = h.app.editor.document.model().clone();
        assert!(
            (model.openings[&h.app.selected.unwrap()].parameters.offset - expected).abs() < 1e-8
        );

        h.text_click("Draw opening width");
        let from = h.width_point(4.8);
        let to = h.width_point(6.2);
        h.hover(from);
        h.frame(vec![button(from, true)]);
        h.hover(to);
        let drawn = preview(&h, to).unwrap().unwrap();
        assert!(drawn.message.is_none(), "{:?}", drawn.message);
        assert!((drawn.parameters.offset - 4.8).abs() < 1e-5);
        assert!((drawn.resolved.width - 1.4).abs() < 1e-5);
        assert_eq!(h.app.editor.document.model(), &model);
    }
}

#[test]
fn exact_position_rejects_opening_outside_crop_even_when_host_is_visible() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let mut settings = h.app.editor.document.model().views[&h.view]
            .parameters
            .plan
            .unwrap();
        settings.crop = Some(os_model::PlanViewCrop {
            min: Point2::new(-1., -1.),
            max: Point2::new(3., 1.),
        });
        h.app
            .editor
            .update_floor_plan(h.view, "Cropped plan", h.app.active_level, settings)
            .unwrap();
        h.settle();
        h.begin(OpeningKind::Window);
        h.text_click("Exact position");
        enter_clearance(&mut h, "0.25");
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        let pointer = h.width_point(5.5);
        h.hover(pointer);
        let candidate = preview(&h, pointer).unwrap().unwrap();
        assert!(
            candidate
                .message
                .as_deref()
                .is_some_and(|message| message.contains("outside the plan crop"))
        );
        h.click(pointer);
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
    }
}

#[test]
fn display_units_placement_shows_width_and_preserves_plain_metric_input() {
    for (size, scale) in PROFILES {
        for kind in KINDS {
            let mut h = Harness::new(size, scale);
            let before = h.app.editor.document.model().clone();
            h.text_click("Units");
            h.frame(vec![]);
            h.text_click("Feet and inches (1/16)");
            h.frame(vec![]);
            h.begin(kind);
            enter_width(&mut h, "0.8255");
            let at = h.width_point(5.5);
            h.hover(at);
            assert!(h.has_text(&format!("{kind:?} · 2'-8 1/2\" wide")));
            assert_eq!(preview(&h, at).unwrap().unwrap().resolved.width, 0.8255);
            assert_eq!(h.app.editor.document.model(), &before);
        }
    }
}

#[test]
fn imperial_opening_width_and_locked_position_preview_commit_undo() {
    for (size, scale) in PROFILES {
        for kind in KINDS {
            let mut h = Harness::new(size, scale);
            let before = h.app.editor.document.model().clone();
            let history = h.app.editor.document.history_stats();
            h.begin(kind);
            enter_width(&mut h, "2'-8 1/2\"");
            h.text_click("Exact position");
            h.text_click("From end");
            enter_clearance(&mut h, "2.5 ft");
            h.text_click("Lock clearance");
            let at = h.width_point(5.5);
            h.hover(at);
            let p = preview(&h, at).unwrap().unwrap();
            assert!(p.message.is_none(), "{:?}", p.message);
            assert_eq!(p.resolved.width, 0.8255);
            assert!(
                (p.parameters.offset
                    - (before.walls[&h.wall].parameters.length() - 0.8255 - 0.762))
                    .abs()
                    < 1e-12
            );
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.history_stats(), history);
            h.click(at);
            h.settle();
            let id = h.app.selected.unwrap();
            let after = h.app.editor.document.model().clone();
            assert_eq!(after.openings[&id].parameters.width_override, Some(0.8255));
            assert_eq!(after.opening_clearances[&id].distance, 0.762);
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );
            h.app.history(false);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &before);
            h.app.history(true);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &after);
        }
    }
}

#[test]
fn exact_position_end_lock_is_opt_in_atomic_and_follows_width_edits() {
    use os_model::{ClearanceEnd, OpeningClearance};

    for (size, scale) in PROFILES {
        for (copy, lock) in [(false, false), (false, true), (true, true)] {
            let (mut h, source) = if copy {
                let (h, id) = Harness::movable(OpeningKind::Door, true, false, size, scale);
                (h, Some(id))
            } else {
                (Harness::new(size, scale), None)
            };
            let before = h.app.editor.document.model().clone();
            let history = h.app.editor.document.history_stats();
            if let Some(id) = source {
                h.app.begin_opening_copy(id);
                h.frame(vec![]);
            } else {
                h.begin(OpeningKind::Door);
            }
            enter_width(&mut h, "1.25");
            h.text_click("Exact position");
            h.text_click("From end");
            enter_clearance(&mut h, "0.625");
            assert!(h.has_text("Lock clearance"));
            if lock {
                h.text_click("Lock clearance");
            }
            let at = h.width_point(5.5);
            h.hover(at);
            let preview = preview(&h, at).unwrap().unwrap();
            let length = before.walls[&h.wall].parameters.length();
            assert!(preview.message.is_none(), "{:?}", preview.message);
            assert_eq!(preview.resolved.width, 1.25);
            assert_eq!(
                preview.clearance,
                lock.then_some(OpeningClearance {
                    end: ClearanceEnd::End,
                    distance: 0.625,
                })
            );
            assert_eq!(preview.parameters.offset, length - 1.25 - 0.625);
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.history_stats(), history);

            h.click(at);
            h.settle();
            let id = h.app.selected.unwrap();
            let after = h.app.editor.document.model().clone();
            assert_eq!(after.openings.len(), before.openings.len() + 1);
            assert_eq!(
                after.openings[&id].parameters.offset,
                preview.parameters.offset
            );
            assert_eq!(after.openings[&id].parameters.width_override, Some(1.25));
            assert_eq!(
                after.opening_types.len(),
                before.opening_types.len() + usize::from(!copy)
            );
            let mut expected_locks = before.opening_clearances.clone();
            if lock {
                expected_locks.insert(
                    id,
                    OpeningClearance {
                        end: ClearanceEnd::End,
                        distance: 0.625,
                    },
                );
            }
            assert_eq!(after.opening_clearances, expected_locks);
            if let Some(source) = source {
                assert_ne!(id, source);
                assert_eq!(after.openings[&source], before.openings[&source]);
            }
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );
            h.app.history(false);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &before);
            h.app.history(true);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &after);

            let mut parameters = after.openings[&id].parameters.clone();
            parameters.width_override = Some(1.5);
            h.app
                .editor
                .command(
                    "Widen placed door",
                    os_document::Command::UpdateOpening { id, parameters },
                )
                .unwrap();
            let resized = h.app.editor.document.model();
            let expected_offset = if lock {
                length - 1.5 - 0.625
            } else {
                preview.parameters.offset
            };
            assert_eq!(resized.openings[&id].parameters.offset, expected_offset);
            assert_eq!(resized.opening_clearances, expected_locks);
            if let Some(source) = source {
                assert_eq!(resized.openings[&source], before.openings[&source]);
            }
        }
    }
}
