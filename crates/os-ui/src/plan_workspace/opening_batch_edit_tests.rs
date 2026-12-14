//! Real Properties/dialog/canvas frames at both desktop acceptance profiles.
use super::*;
use opening_batch_edit::{Draft, Field, Mode, Orientation};

fn fixture(profile: usize, kind: OpeningKind, legacy: bool, path: i32) -> (Harness, Vec<Id>) {
    let (size, scale) = PROFILES[profile];
    let (mut h, id) = Harness::movable(kind, path == 2, false, size, scale);
    let mut model = h.app.editor.document.model().clone();
    if path.abs() == 1 {
        model.walls.get_mut(&h.wall).unwrap().parameters.path = os_model::WallPath::CircularArc {
            center: Point2::default(),
            radius: 4.,
            start_angle_rad: 0.3,
            signed_sweep_rad: path as f64 * 4.7,
        };
    }
    let mut ty = model
        .opening_types
        .values()
        .next()
        .unwrap()
        .parameters
        .clone();
    ty.name = "Other assigned type".into();
    ty.width = 1.1;
    let ty = OpeningType::new("core.opening_type", ty);
    let mut p = model.openings[&id].parameters.clone();
    p.offset = 4.5;
    p.width_override = Some(1.1);
    p.definition = OpeningDefinition::Typed { type_id: ty.id() };
    model.opening_types.insert(ty.id(), ty);
    if legacy {
        let r = model.resolve_opening(&p).unwrap();
        p.definition = OpeningDefinition::Legacy {
            kind,
            width: r.width,
            height: r.height,
            sill: r.sill,
        };
        p.width_override = None;
    }
    let other = Opening::new("core.opening", p);
    let ids = vec![id, other.id()];
    model.openings.insert(other.id(), other);
    let tag = os_model::OpeningTag::new(
        "core.opening_tag",
        os_model::OpeningTagParams {
            opening: id,
            view: h.view,
            position: Point2::new(0., 1.),
            label_preset: os_model::OpeningTagLabelPreset::DimensionsOnly,
        },
    );
    model.opening_tags.insert(tag.id(), tag);
    for id in &ids {
        model
            .openings
            .get_mut(id)
            .unwrap()
            .header
            .properties
            .insert("note".into(), serde_json::json!("preserve"));
    }
    h.app.editor.document = Document::from_model(model).unwrap();
    h.app
        .editor
        .pending_geometry
        .extend(ids.iter().copied().chain([h.wall]));
    h.app.editor.regenerate().unwrap();
    h.app.plans.poll(&h.app.editor);
    h.app.focus_plan(Some(h.view));
    h.app.select_area(ids.iter().copied().collect());
    h.settle();
    h.app.plans.split = true;
    h.frame(vec![]);
    (h, ids)
}

fn begin(h: &mut Harness) {
    h.text_click("Edit selected instances…");
    assert!(h.app.plans.opening_batch_edit.is_some(), "{}", h.app.status);
}

fn edit(h: &mut Harness, index: usize, mode: Mode, text: &str) {
    let d = h.app.plans.opening_batch_edit.as_mut().unwrap();
    d.fields[index] = Field {
        mode,
        text: text.into(),
    };
    d.preview = d.candidate(h.app.editor.document.model());
    h.frame(vec![]);
}

fn key(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    }
}

fn choice_click(h: &mut Harness, row: &str, choice: &str) {
    h.frame(vec![]);
    h.frame(vec![]);
    let y = h
        .output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.job.text == row => Some(t.pos.y),
            _ => None,
        })
        .unwrap();
    let point = h
        .output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.job.text == choice && (t.pos.y - y).abs() < 4. => {
                let point = egui::Rect::from_min_size(t.pos, t.galley.size()).center();
                assert!(s.clip_rect.contains(point), "choice is clipped: {row}");
                Some(point)
            }
            _ => None,
        })
        .unwrap();
    h.click(point);
    h.frame(vec![]);
}

#[test]
fn opening_batch_edit_properties_mixed_preview_atomic_history_and_geometry() {
    for profile in 0..2 {
        for kind in KINDS {
            for legacy in [false, true] {
                for path in [0, 2, 1, -1] {
                    let (mut h, ids) = fixture(profile, kind, legacy, path);
                    assert!(h.app.selected.is_none(), "group has no primary");
                    assert!(h.has_text("Width: Mixed m · Mixed"));
                    let before = h.app.editor.document.model().clone();
                    let history = h.app.editor.document.history_stats();
                    let scene = h.app.editor.scene.clone();
                    let drawing = h.app.plans.drawing.as_ref().unwrap().identity();
                    begin(&mut h);
                    assert!(
                        h.app
                            .plans
                            .opening_batch_edit
                            .as_ref()
                            .unwrap()
                            .preview
                            .as_ref()
                            .unwrap()
                            .commands
                            .is_empty()
                    );
                    edit(&mut h, 0, Mode::Set, "1.3");
                    edit(&mut h, 1, Mode::Set, "1.6");
                    if kind == OpeningKind::Window {
                        edit(&mut h, 2, Mode::Set, "0.65");
                    }
                    if kind == OpeningKind::Door {
                        select_override(&mut h, "Door hinge", "Start");
                        select_override(&mut h, "Door swing", "Left");
                        assert_eq!(
                            h.app.plans.opening_batch_edit.as_ref().unwrap().hinge,
                            Orientation::Set(os_model::DoorHinge::Start),
                            "profile={profile} kind={kind:?} legacy={legacy} path={path}"
                        );
                    }
                    let context = h.app.editor.native_plan_context(h.view).unwrap();
                    let preview = h
                        .app
                        .plans
                        .opening_batch_edit
                        .as_ref()
                        .unwrap()
                        .preview
                        .as_ref()
                        .unwrap();
                    let plan = preview.plan.as_ref().unwrap();
                    let items = plan.drawing.items(context).unwrap().to_vec();
                    let lines = plan.drawing.provider_lines(context).unwrap().to_vec();
                    assert_eq!(preview.commands.len(), 2);
                    assert_eq!(h.app.editor.document.model(), &before);
                    assert_eq!(h.app.editor.scene, scene);
                    assert_eq!(h.app.editor.document.history_stats(), history);
                    assert_eq!(h.app.plans.drawing.as_ref().unwrap().identity(), drawing);
                    let camera = h.app.plans.cameras[&h.view];
                    let rect = h.app.plans.canvas_rect.unwrap();
                    let points: Vec<_> = items[0]
                        .footprint
                        .vertices()
                        .iter()
                        .map(|p| {
                            let p = camera
                                .project(*p, [rect.width() as f64, rect.height() as f64])
                                .unwrap();
                            rect.min + egui::vec2(p.x as f32, p.y as f32)
                        })
                        .collect();
                    assert!(
                        h.output.shapes.iter().any(|s| matches!(&s.shape,
                        egui::Shape::Path(path) if path.closed && path.points == points)),
                        "candidate aperture is painted"
                    );
                    h.drag(
                        rect.right_top() + egui::vec2(-10., 10.),
                        rect.right_top() + egui::vec2(-30., 20.),
                    );
                    assert_eq!(h.app.plans.cameras[&h.view], camera);
                    h.text_click("Apply instances");
                    h.settle();
                    let after = h.app.editor.document.model().clone();
                    let mut expected = before.clone();
                    for id in &ids {
                        let p = &mut expected.openings.get_mut(id).unwrap().parameters;
                        match &mut p.definition {
                            OpeningDefinition::Typed { .. } => {
                                p.width_override = Some(1.3);
                                p.height_override = Some(1.6);
                                if kind == OpeningKind::Window {
                                    p.sill_override = Some(0.65);
                                }
                            }
                            OpeningDefinition::Legacy {
                                width,
                                height,
                                sill,
                                ..
                            } => {
                                *width = 1.3;
                                *height = 1.6;
                                if kind == OpeningKind::Window {
                                    *sill = 0.65;
                                }
                            }
                        }
                        if kind == OpeningKind::Door {
                            p.hinge = os_model::DoorHinge::Start;
                            p.swing = os_model::DoorSwing::Left;
                        }
                        assert_eq!(
                            h.app.editor.scene[id],
                            crate::opening_tools::panel_mesh(&after, *id).unwrap()
                        );
                    }
                    assert_eq!(after, expected);
                    assert_eq!(h.app.selected_ids, ids.iter().copied().collect());
                    assert!(h.app.selected.is_none());
                    assert_eq!(
                        h.app.editor.document.history_stats().undo_entries,
                        history.undo_entries + 1
                    );
                    assert_eq!(
                        h.app.editor.scene[&h.wall],
                        crate::opening_tools::host_mesh(&after, h.wall).unwrap()
                    );
                    let plan = h.app.editor.native_wall_plan(h.view).unwrap();
                    let context = h.app.editor.native_plan_context(h.view).unwrap();
                    assert_eq!(plan.items(context).unwrap(), items);
                    assert!(
                        lines
                            .iter()
                            .all(|l| plan.provider_lines(context).unwrap().contains(l))
                    );
                    h.app.history(false);
                    h.settle();
                    assert_eq!(h.app.editor.document.model(), &before);
                    assert_eq!(h.app.editor.scene, scene);
                    h.app.history(true);
                    h.settle();
                    assert_eq!(h.app.editor.document.model(), &after);
                    begin(&mut h);
                    let history = h.app.editor.document.history_stats();
                    h.text_click("Apply instances");
                    h.settle();
                    assert_eq!(h.app.editor.document.history_stats(), history);
                    begin(&mut h);
                    edit(&mut h, 0, Mode::Set, "1.3");
                    h.text_click("Apply instances");
                    h.settle();
                    assert_eq!(h.app.editor.document.history_stats(), history);
                }
            }
        }
    }
}

pub(super) fn select_override(h: &mut Harness, row: &str, value: &str) {
    choice_click(h, row, "Keep unchanged");
    // The popup is painted above the dialog. Another closed combo can already
    // display "Use type default", so click the topmost visible matching text.
    let point = h
        .output
        .shapes
        .iter()
        .rev()
        .find_map(|shape| {
            let egui::Shape::Text(text) = &shape.shape else {
                return None;
            };
            let center = egui::Rect::from_min_size(text.pos, text.galley.size()).center();
            (text.galley.job.text == value && shape.clip_rect.contains(center)).then_some(center)
        })
        .unwrap_or_else(|| panic!("missing {row} option {value}"));
    h.click(point);
    h.frame(vec![]);
}

fn add_fixed_lites(h: &mut Harness, openings: &[Id]) {
    let mut model = h.app.editor.document.model().clone();
    for (index, id) in openings.iter().enumerate() {
        let type_id = model.openings[id].parameters.type_id().unwrap();
        let ty = &mut model.opening_types.get_mut(&type_id).unwrap().parameters;
        ty.family.side_lite = Some(os_model::SideLite {
            side: if index == 0 {
                os_model::LiteSide::End
            } else {
                os_model::LiteSide::Start
            },
            width_fraction: 0.25,
            mullion_width: 0.04,
            material: None,
        });
        if ty.kind == OpeningKind::Window {
            ty.pane_position = if index == 0 {
                os_model::WindowPanePosition::RightFace
            } else {
                os_model::WindowPanePosition::LeftFace
            };
            if index == 1 {
                let p = &mut model.openings.get_mut(id).unwrap().parameters;
                p.pane_position_override = Some(os_model::WindowPanePosition::Center);
                p.lite_side_override = Some(os_model::LiteSide::Start);
            }
        }
    }
    reload_openings(h, model, openings);
}

fn reload_openings(h: &mut Harness, model: os_model::Model, openings: &[Id]) {
    let selection = h.app.selected_ids.clone();
    h.app.editor.document = Document::from_model(model).unwrap();
    h.app
        .editor
        .pending_geometry
        .extend(openings.iter().copied().chain([h.wall]));
    h.app.editor.regenerate().unwrap();
    h.app.plans.poll(&h.app.editor);
    h.app.focus_plan(Some(h.view));
    h.app.select_area(selection);
    h.settle();
}

#[test]
fn opening_batch_edit_pane_and_fixed_lite_pins_preview_apply_and_inherit_both_dpis() {
    use os_model::{LiteSide, WindowPanePosition};
    for profile in 0..PROFILES.len() {
        let (mut h, ids) = fixture(profile, OpeningKind::Window, false, 0);
        add_fixed_lites(&mut h, &ids);
        for inherit in [false, true] {
            let before = h.app.editor.document.model().clone();
            let history = h.app.editor.document.history_stats();
            begin(&mut h);
            assert!(
                h.app
                    .plans
                    .opening_batch_edit
                    .as_ref()
                    .unwrap()
                    .preview
                    .as_ref()
                    .unwrap()
                    .commands
                    .is_empty()
            );
            select_override(
                &mut h,
                "Pane position",
                if inherit {
                    "Use type default"
                } else {
                    "Right face"
                },
            );
            select_override(
                &mut h,
                "Fixed lite side",
                if inherit { "Use type default" } else { "End" },
            );

            let mut expected = before.clone();
            for id in &ids {
                let p = &mut expected.openings.get_mut(id).unwrap().parameters;
                p.pane_position_override = (!inherit).then_some(WindowPanePosition::RightFace);
                p.lite_side_override = (!inherit).then_some(LiteSide::End);
            }
            let preview = h
                .app
                .plans
                .opening_batch_edit
                .as_ref()
                .unwrap()
                .preview
                .as_ref()
                .unwrap();
            assert_eq!(preview.commands.len(), ids.len());
            for command in &preview.commands {
                let Command::UpdateOpening { id, parameters } = command else {
                    panic!("expected an opening instance update")
                };
                assert!(ids.contains(id));
                assert_eq!(parameters, &expected.openings[id].parameters);
            }
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.history_stats(), history);
            h.text_click("Apply instances");
            h.settle();
            assert_eq!(h.app.editor.document.model(), &expected);
            assert_eq!(h.app.selected_ids, ids.iter().copied().collect());
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );
            h.app.history(false);
            assert_eq!(h.app.editor.document.model(), &before);
            h.app.history(true);
            assert_eq!(h.app.editor.document.model(), &expected);
            h.settle();
        }
    }
}

#[test]
fn relative_orientation_flips_preserve_each_instance_and_history_both_dpis() {
    use os_model::{DoorHinge, DoorSwing, LiteSide, WindowPanePosition};
    for profile in 0..PROFILES.len() {
        for kind in [OpeningKind::Door, OpeningKind::Window] {
            let (mut h, ids) = fixture(profile, kind, kind == OpeningKind::Door, 0);
            if kind == OpeningKind::Door {
                let mut model = h.app.editor.document.model().clone();
                for (id, hinge, swing) in [
                    (ids[0], DoorHinge::Start, DoorSwing::Left),
                    (ids[1], DoorHinge::End, DoorSwing::Right),
                ] {
                    let p = &mut model.openings.get_mut(&id).unwrap().parameters;
                    p.hinge = hinge;
                    p.swing = swing;
                }
                reload_openings(&mut h, model, &ids);
            } else {
                add_fixed_lites(&mut h, &ids);
                let mut model = h.app.editor.document.model().clone();
                let second_type = model.openings[&ids[1]].parameters.type_id().unwrap();
                model
                    .opening_types
                    .get_mut(&second_type)
                    .unwrap()
                    .parameters
                    .pane_position = WindowPanePosition::Center;
                model
                    .openings
                    .get_mut(&ids[1])
                    .unwrap()
                    .parameters
                    .pane_position_override = None;
                reload_openings(&mut h, model, &ids);
            }
            let before = h.app.editor.document.model().clone();
            let history = h.app.editor.document.history_stats();
            let mut expected = before.clone();
            begin(&mut h);
            if kind == OpeningKind::Door {
                select_override(&mut h, "Door hinge", "Flip hinge");
                select_override(&mut h, "Door swing", "Flip swing");
                for (id, hinge, swing) in [
                    (ids[0], DoorHinge::End, DoorSwing::Right),
                    (ids[1], DoorHinge::Start, DoorSwing::Left),
                ] {
                    let p = &mut expected.openings.get_mut(&id).unwrap().parameters;
                    p.hinge = hinge;
                    p.swing = swing;
                }
            } else {
                select_override(&mut h, "Pane position", "Flip pane side");
                select_override(&mut h, "Fixed lite side", "Flip lite side");
                let first = &mut expected.openings.get_mut(&ids[0]).unwrap().parameters;
                first.pane_position_override = Some(WindowPanePosition::LeftFace);
                first.lite_side_override = Some(LiteSide::Start);
                expected
                    .openings
                    .get_mut(&ids[1])
                    .unwrap()
                    .parameters
                    .lite_side_override = Some(LiteSide::End);
            }
            let preview = h
                .app
                .plans
                .opening_batch_edit
                .as_ref()
                .unwrap()
                .preview
                .as_ref()
                .unwrap();
            assert_eq!(preview.commands.len(), ids.len());
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.history_stats(), history);
            h.text_click("Apply instances");
            h.settle();
            assert_eq!(h.app.editor.document.model(), &expected);
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );
            h.app.history(false);
            assert_eq!(h.app.editor.document.model(), &before);
            h.app.history(true);
            assert_eq!(h.app.editor.document.model(), &expected);
        }
    }
}

#[test]
fn opening_batch_edit_override_eligibility_checks_every_target_both_dpis() {
    use opening_batch_edit::Override;
    use os_model::{LiteSide, WindowPanePosition};
    for profile in 0..PROFILES.len() {
        for (kind, legacy, all_lites) in [
            (OpeningKind::Window, false, false),
            (OpeningKind::Window, true, false),
            (OpeningKind::Door, false, true),
        ] {
            let (mut h, ids) = fixture(profile, kind, legacy, 0);
            add_fixed_lites(&mut h, if all_lites { &ids } else { &ids[..1] });
            let mut draft = Draft::begin(&h.app).unwrap();
            let model = h.app.editor.document.model();
            draft.pane_position = Override::Set(WindowPanePosition::LeftFace);
            assert_eq!(
                draft.candidate(model).is_ok(),
                kind == OpeningKind::Window && !legacy
            );
            draft.pane_position = Override::Keep;
            draft.lite_side = Override::Set(LiteSide::Start);
            assert_eq!(draft.candidate(model).is_ok(), all_lites);
            assert_eq!(h.app.editor.document.history_stats().undo_entries, 0);
        }
    }
}

#[test]
fn opening_batch_edit_pose_close_and_default_are_distinct_atomic_edits_both_dpis() {
    use os_model::{DoorLeaves, OpeningState, WindowOperation};
    for profile in 0..PROFILES.len() {
        for (kind, paired_window) in [
            (OpeningKind::Door, false),
            (OpeningKind::Window, false),
            (OpeningKind::Window, true),
        ] {
            let (mut h, ids) = fixture(profile, kind, false, 0);
            let mut model = h.app.editor.document.model().clone();
            let first = model.openings[&ids[0]].parameters.type_id().unwrap();
            let second = model.openings[&ids[1]].parameters.type_id().unwrap();
            let closed = if kind == OpeningKind::Door {
                model
                    .opening_types
                    .get_mut(&second)
                    .unwrap()
                    .parameters
                    .family
                    .door_leaves = DoorLeaves::Paired {
                    active_fraction: 0.6,
                };
                [
                    OpeningState::DoorAngle(0.),
                    OpeningState::DoorPairAngles {
                        active_degrees: 0.,
                        inactive_degrees: 0.,
                    },
                ]
            } else {
                model
                    .opening_types
                    .get_mut(&first)
                    .unwrap()
                    .parameters
                    .window_operation = WindowOperation::Sliding;
                let ty = &mut model.opening_types.get_mut(&second).unwrap().parameters;
                let casement = if paired_window {
                    ty.window_operation = WindowOperation::PairedCasement {
                        start_fraction: 0.5,
                        mullion_width: 0.04,
                    };
                    OpeningState::CasementPairAngles {
                        start_degrees: 0.,
                        end_degrees: 0.,
                    }
                } else {
                    ty.window_operation = WindowOperation::Casement;
                    OpeningState::CasementAngle(0.)
                };
                [OpeningState::SlidingFraction(0.), casement]
            };
            reload_openings(&mut h, model, &ids);
            for (choice, poses) in [
                ("Close openings", closed),
                ("Use default pose", [OpeningState::Default; 2]),
            ] {
                let before = h.app.editor.document.model().clone();
                let scene = h.app.editor.scene.clone();
                let history = h.app.editor.document.history_stats();
                begin(&mut h);
                assert!(
                    h.app
                        .plans
                        .opening_batch_edit
                        .as_ref()
                        .unwrap()
                        .preview
                        .as_ref()
                        .unwrap()
                        .commands
                        .is_empty()
                );
                select_override(&mut h, "Opening pose", choice);
                let preview = h
                    .app
                    .plans
                    .opening_batch_edit
                    .as_ref()
                    .unwrap()
                    .preview
                    .as_ref()
                    .unwrap();
                let mut expected = before.clone();
                for (&id, pose) in ids.iter().zip(poses) {
                    let params = &mut expected.openings.get_mut(&id).unwrap().parameters;
                    params.open_state = pose;
                    assert!(preview.commands.iter().any(|cmd| matches!(cmd,
                        Command::UpdateOpening { id: target, parameters } if *target == id && parameters == &*params)));
                }
                assert_eq!(preview.commands.len(), 2);
                assert_eq!(h.app.editor.document.model(), &before);
                assert_eq!(h.app.editor.document.history_stats(), history);
                assert_eq!(h.app.editor.scene, scene);
                h.text_click("Apply instances");
                h.settle();
                assert_eq!(h.app.editor.document.model(), &expected);
                assert_eq!(h.app.selected_ids, ids.iter().copied().collect());
                assert_eq!(
                    h.app.editor.document.history_stats().undo_entries,
                    history.undo_entries + 1
                );
                h.app.history(false);
                assert_eq!(h.app.editor.document.model(), &before);
                h.app.history(true);
                assert_eq!(h.app.editor.document.model(), &expected);
                h.settle();
            }
        }
    }
}

#[test]
fn opening_batch_edit_pose_rejects_partial_close_and_resets_dormant_pose_both_dpis() {
    use opening_batch_edit::PoseEdit;
    use os_model::{OpeningState, WindowOperation};
    for profile in 0..PROFILES.len() {
        for path in [0, 1] {
            // On the straight host only the sliding window supports Close. On
            // the arc its nonzero sliding pose is valid but dormant.
            let (mut h, ids) = fixture(profile, OpeningKind::Window, false, path);
            let mut before = h.app.editor.document.model().clone();
            let ty = before.openings[&ids[0]].parameters.type_id().unwrap();
            before
                .opening_types
                .get_mut(&ty)
                .unwrap()
                .parameters
                .window_operation = WindowOperation::Sliding;
            before
                .openings
                .get_mut(&ids[0])
                .unwrap()
                .parameters
                .open_state = OpeningState::SlidingFraction(0.65);
            reload_openings(&mut h, before.clone(), &ids);
            let history = h.app.editor.document.history_stats();
            let mut draft = Draft::begin(&h.app).unwrap();
            draft.pose = PoseEdit::Keep;
            assert!(draft.candidate(&before).unwrap().commands.is_empty());
            draft.pose = PoseEdit::Close;
            assert!(draft.candidate(&before).is_err());
            draft.pose = PoseEdit::Default;
            let preview = draft.candidate(&before).unwrap();
            let mut restored = before.openings[&ids[0]].parameters.clone();
            restored.open_state = OpeningState::Default;
            assert!(
                matches!(preview.commands.as_slice(), [Command::UpdateOpening { id, parameters }] if *id == ids[0] && parameters == &restored)
            );
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.history_stats(), history);
        }
    }
}

#[test]
fn opening_batch_edit_keep_inherit_equal_default_and_single_properties() {
    for profile in 0..2 {
        for kind in KINDS {
            let (mut h, ids) = fixture(profile, kind, false, 0);
            let before = h.app.editor.document.model().clone();
            begin(&mut h);
            let value = before
                .resolve_opening(&before.openings[&ids[0]].parameters)
                .unwrap()
                .width
                .to_string();
            edit(&mut h, 0, Mode::Set, &value);
            edit(&mut h, 1, Mode::Set, "1.6");
            if kind == OpeningKind::Window {
                edit(&mut h, 2, Mode::Set, "0.65");
            }
            h.text_click("Apply instances");
            h.settle();
            for id in &ids {
                assert_eq!(
                    h.app.editor.document.model().openings[id]
                        .parameters
                        .width_override,
                    Some(value.parse().unwrap())
                );
            }
            begin(&mut h);
            edit(&mut h, 0, Mode::Set, "garbage");
            edit(&mut h, 0, Mode::Keep, "garbage");
            let history = h.app.editor.document.history_stats();
            h.text_click("Apply instances");
            h.settle();
            assert_eq!(h.app.editor.document.history_stats(), history);
            begin(&mut h);
            edit(&mut h, 0, Mode::Inherit, "");
            edit(&mut h, 1, Mode::Inherit, "");
            if kind == OpeningKind::Window {
                edit(&mut h, 2, Mode::Inherit, "");
            }
            h.text_click("Apply instances");
            h.settle();
            let after = h.app.editor.document.model();
            let mut expected = before.clone();
            for id in &ids {
                expected
                    .openings
                    .get_mut(id)
                    .unwrap()
                    .parameters
                    .width_override = None;
            }
            assert_eq!(after, &expected);
            h.app.select(Some(ids[0]));
            h.frame(vec![]);
            h.ribbon_click("Architecture", 30.0..58.0);
            h.text_click("Edit selected openings…");
            assert!(h.app.plans.opening_batch_edit.is_some());
            h.text_click("Cancel instance edit");
            assert!(h.app.plans.opening_batch_edit.is_none());
            let (mut h, _) = fixture(profile, kind, true, 0);
            begin(&mut h);
            assert!(h.has_text("Legacy selection: Inherit unavailable."));
            for field in 0..if kind == OpeningKind::Window { 3 } else { 2 } {
                edit(&mut h, field, Mode::Inherit, "");
                assert!(h.app.apply_opening_batch_edit().is_err());
                edit(&mut h, field, Mode::Keep, "");
            }
            assert_eq!(h.app.editor.document.history_stats().undo_entries, 0);
        }
    }
}

#[test]
fn opening_batch_edit_rejection_escape_and_stale_context() {
    for profile in 0..2 {
        for reason in [
            "overlap",
            "fit",
            "parse",
            "escape",
            "selection",
            "revision",
            "session",
            "view",
            "drawing",
            "provider",
        ] {
            let (mut h, ids) = fixture(profile, OpeningKind::Window, false, 0);
            begin(&mut h);
            let before = h.app.editor.document.model().clone();
            let history = h.app.editor.document.history_stats();
            if matches!(reason, "overlap" | "fit" | "parse") {
                edit(
                    &mut h,
                    if reason == "fit" { 1 } else { 0 },
                    Mode::Set,
                    match reason {
                        "overlap" => "3.1",
                        "fit" => "2.9",
                        _ => "NaN",
                    },
                );
                let error = h.app.apply_opening_batch_edit().unwrap_err().to_string();
                assert!(
                    ids.iter().any(|id| error.contains(&id.to_string())),
                    "{error}"
                );
                assert_eq!(h.app.editor.document.model(), &before);
                assert_eq!(h.app.editor.document.history_stats(), history);
                continue;
            }
            match reason {
                "escape" => h.frame(vec![key(egui::Key::Escape)]),
                "selection" => h.app.select(Some(ids[0])),
                "revision" => {
                    let mut p = before.openings[&ids[0]].parameters.clone();
                    p.name = "Intervening".into();
                    h.app
                        .editor
                        .document
                        .execute(
                            "Intervening",
                            vec![Command::UpdateOpening {
                                id: ids[0],
                                parameters: p,
                            }],
                        )
                        .unwrap();
                }
                "session" => h.app.editor.document = Document::from_model(before.clone()).unwrap(),
                "view" => h.app.plans.active = None,
                "drawing" => {
                    h.app.plans.drawing = Some(h.app.editor.native_wall_plan(h.view).unwrap())
                }
                "provider" => {
                    h.app.editor.host.unload(os_walls::PLUGIN_ID).unwrap();
                }
                _ => unreachable!(),
            }
            h.frame(vec![]);
            assert!(h.app.plans.opening_batch_edit.is_none(), "{reason}");
            assert!(h.app.apply_opening_batch_edit().is_err());
        }
    }
}

#[test]
fn opening_batch_edit_real_text_focus_enter_escape_and_no_canvas_leak() {
    for profile in 0..2 {
        let (mut h, _) = fixture(profile, OpeningKind::Window, false, 0);
        let before = h.app.editor.document.model().clone();
        begin(&mut h);
        select_override(&mut h, "Width (m)", "Set value");
        // Locate the field by its actual widget rectangle after rendering.
        let id = h.ctx.memory(|m| m.focused());
        assert!(id.is_none());
        let field = egui::Id::new(("opening_batch_value", 0_usize));
        h.click(h.ctx.read_response(field).unwrap().rect.center());
        assert!(h.ctx.wants_keyboard_input());
        h.frame(vec![egui::Event::Text("1.25".into())]);
        assert_eq!(
            h.app.plans.opening_batch_edit.as_ref().unwrap().fields[0].text,
            "1.25"
        );
        h.frame(vec![key(egui::Key::Enter)]);
        assert_eq!(h.app.editor.document.model(), &before);
        h.click(h.ctx.read_response(field).unwrap().rect.center());
        h.frame(vec![key(egui::Key::Tab)]);
        assert_eq!(h.app.editor.document.model(), &before);
        h.click(h.ctx.read_response(field).unwrap().rect.center());
        assert!(h.ctx.wants_keyboard_input());
        h.frame(vec![key(egui::Key::Escape)]);
        assert!(h.app.plans.opening_batch_edit.is_none());
        assert_eq!(h.app.editor.document.model(), &before);
    }
}

#[test]
fn opening_batch_edit_bound_visibility_and_changed_only_256() {
    for profile in 0..2 {
        let (mut h, ids) = fixture(profile, OpeningKind::Window, false, 0);
        let mut model = h.app.editor.document.model().clone();
        let original = model.openings[&ids[0]].parameters.clone();
        model.openings.clear();
        model.walls.get_mut(&h.wall).unwrap().parameters.path = os_model::WallPath::Straight {
            start: Point2::default(),
            end: Point2::new(20., 0.),
        };
        let mut hosts = vec![h.wall];
        for i in 1..32 {
            let mut p = model.walls[&h.wall].parameters.clone();
            p.path = os_model::WallPath::Straight {
                start: Point2::new(0., i as f64 * 3.),
                end: Point2::new(20., i as f64 * 3.),
            };
            let wall = os_model::Wall::new(os_walls::WALL_TYPE, p);
            hosts.push(wall.id());
            model.walls.insert(wall.id(), wall);
        }
        for host in &hosts {
            for i in 0..8 {
                let mut p = original.clone();
                p.host = *host;
                p.offset = 1. + i as f64 * 2.;
                if i == 0 {
                    p.width_override = Some(1.3);
                }
                let opening = Opening::new("core.opening", p);
                model.openings.insert(opening.id(), opening);
            }
        }
        h.app.editor.document = Document::from_model(model.clone()).unwrap();
        h.app
            .editor
            .pending_geometry
            .extend(model.openings.keys().copied().chain(hosts));
        h.app.editor.regenerate().unwrap();
        h.app.plans.poll(&h.app.editor);
        h.app.focus_plan(Some(h.view));
        h.app.select_area(model.openings.keys().copied().collect());
        h.settle();
        begin(&mut h);
        edit(&mut h, 0, Mode::Set, "1.3");
        assert_eq!(
            h.app
                .plans
                .opening_batch_edit
                .as_ref()
                .unwrap()
                .preview
                .as_ref()
                .unwrap()
                .commands
                .len(),
            224
        );
        h.text_click("Apply instances");
        h.settle();
        assert_eq!(h.app.editor.document.history_stats().undo_entries, 1);
        assert_eq!(h.app.selected_ids.len(), 256);
        h.app.history(false);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &model);
        h.app.selected_ids.insert(Id::new());
        assert!(Draft::begin(&h.app).is_err());
        h.app.select(None);
        assert!(Draft::begin(&h.app).is_err());
        h.app.select_area(model.openings.keys().copied().collect());
        h.app.selected_ids.insert(h.wall);
        assert!(Draft::begin(&h.app).is_err());
        h.app.select_area(model.openings.keys().copied().collect());
        model
            .views
            .get_mut(&h.view)
            .unwrap()
            .parameters
            .plan
            .as_mut()
            .unwrap()
            .visibility
            .windows = false;
        h.app.editor.document = Document::from_model(model).unwrap();
        h.app.plans.poll(&h.app.editor);
        h.app.focus_plan(Some(h.view));
        h.settle();
        assert!(Draft::begin(&h.app).is_err());
    }
}

#[test]
fn batch_width_edit_keeps_disjoint_historical_aperture_and_rejects_live_conflict() {
    let (mut h, ids) = fixture(0, OpeningKind::Window, false, 0);
    let mut model = h.app.editor.document.model().clone();
    let existing = model.existing_phase().unwrap();
    let current = model.latest_phase().unwrap();
    model.element_lifecycles.remove(&h.wall);
    let old = Opening::new("core.opening", model.openings[&ids[0]].parameters.clone());
    let old_id = old.id();
    model.openings.insert(old_id, old);
    model.element_lifecycles.insert(
        old_id,
        os_model::ElementLifecycle {
            created_in: existing,
            demolished_in: Some(current),
        },
    );
    model.element_lifecycles.insert(
        ids[0],
        os_model::ElementLifecycle {
            created_in: current,
            demolished_in: None,
        },
    );
    reload_openings(&mut h, model.clone(), &[ids[0], ids[1], old_id]);
    begin(&mut h);
    edit(&mut h, 0, Mode::Set, "3.1");
    let error = h.app.apply_opening_batch_edit().unwrap_err().to_string();
    assert!(error.contains("separation"), "{error}");
    assert_eq!(h.app.editor.document.model(), &model);
    edit(&mut h, 0, Mode::Set, "1.25");
    h.app.apply_opening_batch_edit().unwrap();
    let after = h.app.editor.document.model();
    assert_eq!(after.openings[&old_id], model.openings[&old_id]);
    assert_eq!(after.element_lifecycles, model.element_lifecycles);
    for id in ids {
        assert_eq!(
            after
                .resolve_opening(&after.openings[&id].parameters)
                .unwrap()
                .width,
            1.25
        );
    }
    h.app.editor.undo().unwrap();
    assert_eq!(h.app.editor.document.model(), &model);
}

#[test]
fn opening_batch_edit_one_invalid_member_blocks_all_and_names_id() {
    for profile in 0..2 {
        let (mut h, ids) = fixture(profile, OpeningKind::Window, true, 0);
        let mut model = h.app.editor.document.model().clone();
        model.openings.get_mut(&ids[1]).unwrap().parameters.offset = 6.5;
        h.app.editor.document = Document::from_model(model.clone()).unwrap();
        h.app.plans.poll(&h.app.editor);
        h.app.focus_plan(Some(h.view));
        h.settle();
        begin(&mut h);
        edit(&mut h, 0, Mode::Set, "1.6");
        let error = h.app.apply_opening_batch_edit().unwrap_err().to_string();
        assert!(error.contains(&ids[1].to_string()), "{error}");
        assert_eq!(h.app.editor.document.model(), &model);
        assert_eq!(h.app.editor.document.history_stats().undo_entries, 0);
    }
}

#[test]
fn batch_station_delta_moves_each_opening_and_respects_locks_both_dpis() {
    for profile in 0..PROFILES.len() {
        for (path, delta) in [(0, 0.25_f64), (-1, -0.25)] {
            let (mut h, ids) = fixture(profile, OpeningKind::Window, true, path);
            let before = h.app.editor.document.model().clone();
            let history = h.app.editor.document.history_stats();
            begin(&mut h);
            h.frame(vec![]);
            assert!(h.has_text("Move along host (m)"));
            let field = egui::Id::new("opening_batch_station_delta");
            h.click(h.ctx.read_response(field).unwrap().rect.center());
            h.frame(vec![egui::Event::Text(delta.to_string())]);
            let draft = h.app.plans.opening_batch_edit.as_ref().unwrap();
            assert_eq!(draft.station_delta, delta.to_string());
            assert_eq!(draft.preview.as_ref().unwrap().commands.len(), ids.len());
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.history_stats(), history);

            let mut expected = before.clone();
            for id in &ids {
                expected.openings.get_mut(id).unwrap().parameters.offset += delta;
            }
            h.text_click("Apply instances");
            h.settle();
            assert_eq!(h.app.editor.document.model(), &expected);
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );
            h.app.history(false);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &before);

            let mut locked = before;
            let id = ids[1];
            locked.opening_clearances.insert(
                id,
                os_model::OpeningClearance {
                    end: os_model::ClearanceEnd::Start,
                    distance: locked.openings[&id].parameters.offset,
                },
            );
            reload_openings(&mut h, locked.clone(), &ids);
            let history = h.app.editor.document.history_stats();
            begin(&mut h);
            let draft = h.app.plans.opening_batch_edit.as_mut().unwrap();
            draft.station_delta = delta.to_string();
            assert!(draft.candidate(&locked).is_err());
            assert!(h.app.apply_opening_batch_edit().is_err());
            assert_eq!(h.app.editor.document.model(), &locked);
            assert_eq!(h.app.editor.document.history_stats(), history);
        }
    }
}

#[test]
fn batch_adjust_dimensions_preserves_mixed_widths_and_zero_pins_both_dpis() {
    for profile in 0..PROFILES.len() {
        let (mut h, ids) = fixture(profile, OpeningKind::Window, true, 0);
        for (delta, pinned) in [(0., false), (0.125, false), (0., true), (-0.125, true)] {
            let before = h.app.editor.document.model().clone();
            let history = h.app.editor.document.history_stats();
            let typed = &before.openings[&ids[0]].parameters;
            let legacy = &before.openings[&ids[1]].parameters;
            let typed_effective = before.resolve_opening(typed).unwrap();
            let legacy_effective = before.resolve_opening(legacy).unwrap();
            assert_ne!(typed_effective.width, legacy_effective.width);
            assert_eq!(typed.width_override.is_some(), pinned);

            begin(&mut h);
            select_override(&mut h, "Width (m)", "Adjust by");
            assert_eq!(
                h.app.plans.opening_batch_edit.as_ref().unwrap().fields[0].mode,
                Mode::Adjust
            );
            edit(&mut h, 0, Mode::Adjust, &delta.to_string());
            edit(&mut h, 1, Mode::Adjust, &(-delta).to_string());
            edit(&mut h, 2, Mode::Adjust, &delta.to_string());
            let draft = h.app.plans.opening_batch_edit.as_ref().unwrap();
            let commands = &draft.preview.as_ref().unwrap().commands;
            let mut expected = before.clone();
            if delta == 0. {
                assert!(commands.is_empty());
            } else {
                assert_eq!(commands.len(), ids.len());
                let typed = &mut expected.openings.get_mut(&ids[0]).unwrap().parameters;
                typed.width_override = Some(typed_effective.width + delta);
                typed.height_override = Some(typed_effective.height - delta);
                typed.sill_override = Some(typed_effective.sill + delta);
                let parameters = &mut expected.openings.get_mut(&ids[1]).unwrap().parameters;
                let OpeningDefinition::Legacy {
                    width,
                    height,
                    sill,
                    ..
                } = &mut parameters.definition
                else {
                    panic!("expected a legacy opening")
                };
                *width = legacy_effective.width + delta;
                *height = legacy_effective.height - delta;
                *sill = legacy_effective.sill + delta;
            }
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.history_stats(), history);
            h.text_click("Apply instances");
            h.settle();
            assert_eq!(h.app.editor.document.model(), &expected);
            if delta == 0. {
                assert_eq!(h.app.editor.document.history_stats(), history);
            } else {
                assert_eq!(
                    h.app.editor.document.history_stats().undo_entries,
                    history.undo_entries + 1
                );
                h.app.history(false);
                assert_eq!(h.app.editor.document.model(), &before);
                h.app.history(true);
                h.settle();
                assert_eq!(h.app.editor.document.model(), &expected);
            }
        }

        // Subtract the smaller width: one member reaches zero, the other stays positive.
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        let invalid_delta = -ids
            .iter()
            .map(|id| {
                before
                    .resolve_opening(&before.openings[id].parameters)
                    .unwrap()
                    .width
            })
            .reduce(f64::min)
            .unwrap();
        begin(&mut h);
        edit(&mut h, 0, Mode::Adjust, &invalid_delta.to_string());
        assert!(
            h.app
                .plans
                .opening_batch_edit
                .as_ref()
                .unwrap()
                .preview
                .is_err()
        );
        assert!(h.app.apply_opening_batch_edit().is_err());
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
    }
}

#[test]
fn equal_gaps_properties_preview_apply_release_and_stale_selection_at_both_dpis() {
    for profile in 0..2 {
        for kind in KINDS {
            for path in [0, 2, 1, -1] {
                let (mut h, ids) = fixture(profile, kind, true, path);
                let before = h.app.editor.document.model().clone();
                let history = h.app.editor.document.history_stats();
                let scene = h.app.editor.scene.clone();
                let drawing = h.app.plans.drawing.as_ref().unwrap().identity();
                h.text_click("Equal spacing…");
                let preview = h
                    .app
                    .plans
                    .opening_batch_edit
                    .as_ref()
                    .unwrap()
                    .preview
                    .as_ref()
                    .unwrap();
                let plan = preview.plan.as_ref().unwrap();
                assert_eq!(plan.symbols, ids.iter().copied().collect());
                let width = |id| {
                    before
                        .resolve_opening(&before.openings[&id].parameters)
                        .unwrap()
                        .width
                };
                let gap =
                    (before.walls[&h.wall].parameters.length() - width(ids[0]) - width(ids[1]))
                        / 3.;
                assert!((preview.equal_gap.unwrap() - gap).abs() < 1e-9);
                assert!(h.has_text("EQ · 3 gaps"));
                assert_eq!(h.app.editor.document.model(), &before);
                assert_eq!(h.app.editor.document.history_stats(), history);
                assert_eq!(h.app.editor.scene, scene);
                assert_eq!(h.app.plans.drawing.as_ref().unwrap().identity(), drawing);
                h.frame(vec![escape()]);
                assert!(h.app.plans.opening_batch_edit.is_none());
                assert_eq!(h.app.editor.document.model(), &before);
                h.settle();
                h.text_click("Equal spacing…");
                h.text_click("Apply spacing");
                h.settle();
                let linked = h.app.editor.document.model().clone();
                assert_eq!(linked.opening_clearances.len(), 2);
                assert_eq!(
                    h.app.editor.document.history_stats().undo_entries,
                    history.undo_entries + 1
                );
                let mut station = gap;
                for &id in &ids {
                    let mut expected = before.openings[&id].clone();
                    let p = &linked.openings[&id].parameters;
                    assert!((p.offset - station).abs() < 1e-9);
                    expected.parameters.offset = p.offset;
                    assert_eq!(linked.openings[&id], expected);
                    assert_ne!(h.app.editor.scene[&id], scene[&id]);
                    station += width(id) + gap;
                }
                assert_eq!(linked.opening_tags, before.opening_tags);
                assert_ne!(h.app.editor.scene[&h.wall], scene[&h.wall]);
                h.app.history(false);
                h.settle();
                assert_eq!(h.app.editor.document.model(), &before);
                assert_eq!(h.app.editor.scene, scene);
                h.app.history(true);
                h.settle();
                assert_eq!(h.app.editor.document.model(), &linked);
                h.app.select_area(ids.iter().copied().collect());
                h.settle();
                h.text_click("Equal spacing…");
                assert!(h.has_text("Release 2 opening locks"));
                h.app.select(Some(ids[0]));
                assert!(h.app.apply_opening_batch_edit().is_err());
                assert_eq!(h.app.editor.document.model(), &linked);
                h.app.select_area(ids.iter().copied().collect());
                h.settle();
                h.text_click("Equal spacing…");
                h.text_click("Apply spacing");
                h.settle();
                let released = h.app.editor.document.model();
                assert!(released.opening_clearances.is_empty());
                assert_eq!(released.openings, linked.openings);
                h.app.history(false);
                assert_eq!(h.app.editor.document.model(), &linked);
            }
        }
    }
}

#[test]
fn equal_gaps_mix_doors_and_windows_between_movable_anchors() {
    for profile in 0..2 {
        let (mut h, mut ids) = fixture(profile, OpeningKind::Window, false, 0);
        let mut model = h.app.editor.document.model().clone();
        let [first, last] = [ids[0], ids[1]];
        model.openings.get_mut(&first).unwrap().parameters.offset = 0.8;
        model.openings.get_mut(&last).unwrap().parameters.offset = 5.5;
        let mut p = model.openings[&first].parameters.clone();
        p.offset = 3.;
        p.definition = OpeningDefinition::Legacy {
            kind: OpeningKind::Door,
            width: 0.7,
            height: 2.1,
            sill: 0.,
        };
        p.width_override = None;
        let middle = Opening::new("core.opening", p);
        let id = middle.id();
        ids.push(id);
        model.openings.insert(id, middle);
        reload_openings(&mut h, model.clone(), &ids);
        h.app.select_area(ids.iter().copied().collect());
        h.settle();
        h.text_click("Equal spacing…");
        h.text_click("Between outer openings");
        assert!(h.has_text("EQ · 2 gaps of 1.400 m"));
        assert_eq!(h.app.editor.document.model(), &model);
        h.text_click("Apply spacing");
        h.settle();
        let linked = h.app.editor.document.model().clone();
        assert_eq!(linked.opening_clearances.len(), 1);
        assert_eq!(
            linked.opening_clearances[&id].gap_member().unwrap().anchors,
            Some([first, last])
        );
        assert_eq!(linked.openings[&first], model.openings[&first]);
        assert_eq!(linked.openings[&last], model.openings[&last]);
        assert!((linked.openings[&id].parameters.offset - 3.4).abs() < 1e-9);
        h.app.plans.split = false;
        h.app.select(Some(first));
        h.app.plans.snaps.enabled = false;
        h.settle();
        let scene = h.app.editor.scene.clone();
        let history = h.app.editor.document.history_stats();
        let target = h.press_move(first, 1.2);
        let draft = h.app.plans.opening_move.as_ref().unwrap();
        let preview = draft.preview(&h.app.editor).unwrap();
        assert!(preview.is_native_line(id));
        assert!(preview.is_native_line(first));
        assert!(!preview.is_native_line(last));
        assert_eq!(h.app.editor.document.model(), &linked);
        assert_eq!(h.app.editor.scene, scene);
        h.frame(vec![button(target, false)]);
        h.settle();
        let placed = h.app.editor.document.model();
        assert!((placed.openings[&id].parameters.offset - 3.6).abs() < 1e-5);
        assert_ne!(h.app.editor.scene[&id], scene[&id]);
        assert_eq!(placed.openings[&last], model.openings[&last]);
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        h.app.history(false);
        assert_eq!(h.app.editor.document.model(), &linked);
    }
}

#[test]
fn equal_gaps_plan_jamb_tracks_pointer_and_moves_neighbor_without_live_mutation() {
    for profile in 0..2 {
        for anchor in [0., 1.] {
            let (mut h, ids) = fixture(profile, OpeningKind::Window, false, 0);
            h.text_click("Equal spacing…");
            h.text_click("Apply spacing");
            h.settle();
            h.app.plans.split = false;
            let id = ids[0];
            h.app.select(Some(id));
            h.settle();
            h.use_move_anchor(anchor);
            let before = h.app.editor.document.model().clone();
            let scene = h.app.editor.scene.clone();
            let p = before
                .resolve_opening(&before.openings[&id].parameters)
                .unwrap();
            let delta = if anchor == 0. { -0.2 } else { 0.4 };
            let to = h.press_move(id, p.offset + delta);
            let preview = h
                .app
                .plans
                .opening_move
                .as_ref()
                .unwrap()
                .preview(&h.app.editor)
                .unwrap();
            assert!(preview.is_native_line(ids[1]));
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.scene, scene);
            h.frame(vec![button(to, false)]);
            h.settle();
            let m = h.app.editor.document.model();
            let q = m.resolve_opening(&m.openings[&id].parameters).unwrap();
            assert!((q.width - p.width - 0.6).abs() < 1e-5, "{q:?}");
            assert!((q.offset - p.offset + 0.2).abs() < 1e-5);
            assert!(
                (q.offset + anchor * q.width - (p.offset + anchor * p.width + delta)).abs() < 1e-5
            );
            assert_ne!(h.app.editor.scene[&ids[1]], scene[&ids[1]]);
            h.app.history(false);
            assert_eq!(h.app.editor.document.model(), &before);
        }
    }
}

#[test]
fn batch_space_evenly_preserves_outer_windows_and_rejects_locked_middle_both_dpis() {
    for profile in 0..PROFILES.len() {
        for path in [0, -1] {
            let (mut h, mut ids) = fixture(profile, OpeningKind::Window, false, path);
            let mut before = h.app.editor.document.model().clone();
            let first = &mut before.openings.get_mut(&ids[0]).unwrap().parameters;
            first.offset = 1.;
            first.width_override = Some(1.5);
            let mut middle = first.clone();
            middle.offset = 3.;
            middle.width_override = Some(0.5);
            let middle = Opening::new("core.opening", middle);
            let middle_id = middle.id();
            before.openings.insert(middle_id, middle);
            before.openings.get_mut(&ids[1]).unwrap().parameters.offset = 5.5;
            ids.push(middle_id);
            reload_openings(&mut h, before.clone(), &ids);
            h.app.select_area(ids.iter().copied().collect());
            h.settle();

            let history = h.app.editor.document.history_stats();
            begin(&mut h);
            assert!(
                !h.app
                    .plans
                    .opening_batch_edit
                    .as_ref()
                    .unwrap()
                    .space_evenly
            );
            h.text_click("Space evenly along host");
            let draft = h.app.plans.opening_batch_edit.as_ref().unwrap();
            assert!(draft.space_evenly);
            // Between stations 2.5 and 5.5 the middle window occupies 0.5 m,
            // leaving two clear gaps of 1.25 m apiece.
            let mut expected = before.clone();
            let parameters = &mut expected.openings.get_mut(&middle_id).unwrap().parameters;
            parameters.offset = 3.75;
            assert!(matches!(
                draft.preview.as_ref().unwrap().commands.as_slice(),
                [Command::UpdateOpening { id, parameters: candidate }]
                    if *id == middle_id && candidate == &*parameters
            ));
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.history_stats(), history);
            h.text_click("Apply instances");
            h.settle();
            assert_eq!(h.app.editor.document.model(), &expected);
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );
            h.app.history(false);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &before);

            if path == 0 {
                let mut end_locked = before.clone();
                let last_id = ids[1];
                let last = end_locked
                    .resolve_opening(&end_locked.openings[&last_id].parameters)
                    .unwrap();
                let length = end_locked.walls[&last.host].parameters.path.length();
                end_locked.opening_clearances.insert(
                    last_id,
                    os_model::OpeningClearance {
                        end: os_model::ClearanceEnd::End,
                        distance: length - last.offset - last.width,
                    },
                );
                reload_openings(&mut h, end_locked.clone(), &ids);
                let mut draft = Draft::begin(&h.app).unwrap();
                draft.space_evenly = true;
                draft.fields[0] = Field {
                    mode: Mode::Adjust,
                    text: "0.25".into(),
                };
                let preview = draft.candidate(&end_locked).unwrap();
                let placed = h
                    .app
                    .editor
                    .document
                    .preview_commands(preview.commands)
                    .unwrap();
                let station = |id| placed.openings[&id].parameters.offset;
                assert!((station(last_id) - 5.25).abs() < 1e-9);
                assert!((station(middle_id) - 3.625).abs() < 1e-9);
                assert_eq!(placed.opening_clearances, end_locked.opening_clearances);
            }

            before.opening_clearances.insert(
                middle_id,
                os_model::OpeningClearance {
                    end: os_model::ClearanceEnd::Start,
                    distance: 3.,
                },
            );
            reload_openings(&mut h, before.clone(), &ids);
            let history = h.app.editor.document.history_stats();
            begin(&mut h);
            h.text_click("Space evenly along host");
            assert!(
                h.app
                    .plans
                    .opening_batch_edit
                    .as_ref()
                    .unwrap()
                    .preview
                    .is_err()
            );
            assert!(h.app.apply_opening_batch_edit().is_err());
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.history_stats(), history);
        }
    }
}

#[test]
fn batch_window_elevations_use_host_level_and_staged_heights_both_dpis() {
    for profile in 0..PROFILES.len() {
        for (mode, choice, invalid, target) in [
            (Mode::SillElevation, "Set sill elevation", "3.75", "4.5"),
            (Mode::HeadElevation, "Set head elevation", "5.5", "6.25"),
        ] {
            let (mut h, ids) = fixture(profile, OpeningKind::Window, true, 0);
            let mut before = h.app.editor.document.model().clone();
            let level = before.walls[&h.wall].parameters.level;
            before.levels.get_mut(&level).unwrap().parameters.elevation = 4.;
            let ty = before.openings[&ids[0]].parameters.type_id().unwrap();
            before.opening_types.get_mut(&ty).unwrap().parameters.height = 1.;
            let legacy = &mut before.openings.get_mut(&ids[1]).unwrap().parameters;
            let OpeningDefinition::Legacy { height, .. } = &mut legacy.definition else {
                panic!("expected a legacy window")
            };
            *height = 1.5;
            reload_openings(&mut h, before.clone(), &ids);
            let history = h.app.editor.document.history_stats();
            begin(&mut h);
            if mode == Mode::HeadElevation {
                // At a 5.5 m head only the taller staged window crosses the base.
                edit(&mut h, 1, Mode::Adjust, "0.25");
            }
            select_override(&mut h, "Window sill (m)", choice);
            let draft = h.app.plans.opening_batch_edit.as_ref().unwrap();
            assert_eq!(draft.fields[2].mode, mode);
            edit(&mut h, 2, mode, invalid);
            let draft = h.app.plans.opening_batch_edit.as_ref().unwrap();
            assert!(draft.preview.is_err());
            assert!(h.app.apply_opening_batch_edit().is_err());
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.history_stats(), history);

            edit(&mut h, 2, mode, target);
            let mut expected = before.clone();
            let typed = &mut expected.openings.get_mut(&ids[0]).unwrap().parameters;
            typed.sill_override = Some(0.5);
            if mode == Mode::HeadElevation {
                typed.height_override = Some(1.25);
                typed.sill_override = Some(1.);
            }
            let legacy = &mut expected.openings.get_mut(&ids[1]).unwrap().parameters;
            let OpeningDefinition::Legacy { height, sill, .. } = &mut legacy.definition else {
                panic!("expected a legacy window")
            };
            *sill = 0.5;
            if mode == Mode::HeadElevation {
                *height = 1.75;
            }
            let draft = h.app.plans.opening_batch_edit.as_ref().unwrap();
            assert_eq!(draft.preview.as_ref().unwrap().commands.len(), ids.len());
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.history_stats(), history);
            h.text_click("Apply instances");
            h.settle();
            assert_eq!(h.app.editor.document.model(), &expected);
        }
    }
}
