//! Properties menu selection scopes at both desktop display profiles.
use super::*;

fn add_wall(model: &mut os_model::Model, base: Id, level: Id, x: f64, y: f64) -> Id {
    let mut params = model.walls[&base].parameters.clone();
    params.level = level;
    params.path = os_model::WallPath::Straight {
        start: Point2::new(x, y),
        end: Point2::new(x + 8., y),
    };
    let wall = os_model::Wall::new(os_walls::WALL_TYPE, params);
    let id = wall.id();
    model.walls.insert(id, wall);
    id
}

fn add_instance(
    model: &mut os_model::Model,
    base: Id,
    host: Id,
    offset: f64,
    definition: OpeningDefinition,
) -> Id {
    let mut params = model.openings[&base].parameters.clone();
    params.host = host;
    params.offset = offset;
    params.definition = definition;
    let opening = Opening::new("core.opening", params);
    let id = opening.id();
    model.openings.insert(id, opening);
    id
}

fn select_scope(h: &mut Harness, source: Id, scope: &str) {
    h.app.select(Some(source));
    h.frame(vec![]);
    h.text_click("Select all instances");
    h.text_click(scope);
    assert!(
        h.app.status.starts_with("Selected "),
        "{scope} from {source}: {}",
        h.app.status
    );
}

#[test]
fn opening_instance_selection_properties_plan_and_project_both_dpis() {
    for (size, scale) in PROFILES {
        let (mut h, source) = Harness::movable(OpeningKind::Window, false, false, size, scale);
        let previous_drawing = h.app.editor.native_drawing(h.view).unwrap();
        let mut model = h.app.editor.document.model().clone();
        let ty = model.openings[&source].parameters.type_id().unwrap();
        let typed = OpeningDefinition::Typed { type_id: ty };
        let level = h.app.active_level;
        let upper = os_model::Level::new(
            "core.level",
            os_model::LevelParams {
                name: "Upper".into(),
                elevation: 6.,
                building: model.levels[&level].parameters.building,
            },
        );
        let upper_level = upper.id();
        model.levels.insert(upper_level, upper);

        let hidden = add_instance(&mut model, source, h.wall, 4., typed.clone());
        model.plan_hidden_openings.insert(h.view, [hidden].into());
        let distant_wall = add_wall(&mut model, h.wall, level, 100., 0.);
        let offscreen = add_instance(&mut model, source, distant_wall, 1., typed.clone());
        let upper_wall = add_wall(&mut model, h.wall, upper_level, 0., 0.);
        let upstairs = add_instance(&mut model, source, upper_wall, 1., typed.clone());

        let group_wall = add_wall(&mut model, h.wall, level, -4., 3.);
        let grouped = add_instance(&mut model, source, group_wall, 1., typed);
        let (params, members) = os_model::GroupDefinitionParams::capture_wall_assembly(
            &model,
            &[group_wall].into(),
            h.view,
            "Window bay",
        )
        .unwrap();
        let definition = os_model::GroupDefinition::create(params);
        let group = os_model::GroupInstance::from_members(definition.id(), members);
        model.group_definitions.insert(definition.id(), definition);
        model.group_instances.insert(group.id(), group);

        let other = OpeningType::new(
            "core.opening_type",
            model.opening_types[&ty].parameters.clone(),
        );
        let other_type = other.id();
        model.opening_types.insert(other_type, other);
        let lookalike = add_instance(
            &mut model,
            source,
            distant_wall,
            4.,
            OpeningDefinition::Typed {
                type_id: other_type,
            },
        );
        let legacy = add_instance(
            &mut model,
            source,
            h.wall,
            6.,
            OpeningDefinition::Legacy {
                kind: OpeningKind::Window,
                width: 1.2,
                height: 1.2,
                sill: 0.9,
            },
        );

        h.app.editor.document = Document::from_model(model.clone()).unwrap();
        h.app
            .editor
            .pending_geometry
            .extend(model.walls.keys().chain(model.openings.keys()).copied());
        h.app.editor.regenerate().unwrap();
        h.app.plans.poll(&h.app.editor);
        h.app.focus_plan(Some(h.view));
        h.settle();
        let camera = PlanCamera {
            center: Point2::default(),
            pixels_per_metre: 35.,
        };
        h.app.plans.cameras.insert(h.view, camera);
        h.frame(vec![]);
        let rect = h.app.plans.canvas_rect.unwrap();
        let context = h.app.editor.native_plan_context(h.view).unwrap();
        let far_point = context
            .basis
            .world_to_plane(Point2::new(101.6, 0.))
            .unwrap();
        let projected = camera
            .project(far_point, [rect.width() as f64, rect.height() as f64])
            .unwrap();
        assert!(!rect.contains(rect.min + egui::vec2(projected.x as f32, projected.y as f32)));
        let drawing = h.app.editor.native_drawing(h.view).unwrap();
        let symbols = drawing.provider_lines(context).unwrap();
        for id in [source, offscreen, grouped, lookalike, legacy] {
            assert!(symbols.iter().any(|line| line.entity == id));
        }
        for id in [hidden, upstairs] {
            assert!(!symbols.iter().any(|line| line.entity == id));
        }

        let history = h.app.editor.document.history_stats();
        // Simulate a canvas refresh still displaying the source-only fixture.
        h.app.plans.drawing = Some(previous_drawing);
        for selected in [source, ty] {
            select_scope(&mut h, selected, "Active floor plan");
            assert_eq!(h.app.selected_ids, [source, offscreen].into());
            assert_eq!(h.app.editor.document.model(), &model);
            assert_eq!(h.app.editor.document.history_stats(), history);

            select_scope(&mut h, selected, "Entire project");
            assert_eq!(
                h.app.selected_ids,
                [source, offscreen, hidden, upstairs].into()
            );
            assert_eq!(h.app.editor.document.model(), &model);
            assert_eq!(h.app.editor.document.history_stats(), history);
        }
        h.app.select(Some(hidden));
        h.frame(vec![]);
        assert!(h.app.selected_ids.is_empty());
        h.app.select(Some(legacy));
        h.frame(vec![]);
        assert!(!h.has_text("Select all instances"));
    }
}

fn choose_project_assignment_type(h: &mut Harness, target: Id) {
    let types = &h.app.editor.document.model().opening_types;
    let target_label = opening_type_assignment::type_label(&types[&target]);
    let draft = h
        .app
        .plans
        .opening_type_assignment
        .as_ref()
        .unwrap_or_else(|| panic!("No type assignment for {target_label}: {}", h.app.status));
    let current_label = opening_type_assignment::type_label(&types[&draft.destination]);
    if current_label != target_label {
        h.text_click(&current_label);
        h.text_click(&target_label);
    }
    assert!(h.has_text(&target_label));
}

#[test]
fn entire_project_change_opening_type_checks_invisible_hosts_and_undoes_in_one_step() {
    for (size, scale) in PROFILES {
        let (mut h, source) = Harness::movable(OpeningKind::Window, false, false, size, scale);
        let mut before = h.app.editor.document.model().clone();
        let original = before.openings[&source].parameters.type_id().unwrap();
        let source_params = before.opening_types[&original].parameters.clone();
        let lookalike = OpeningType::new("core.opening_type", source_params.clone());
        let lookalike_type = lookalike.id();
        before.opening_types.insert(lookalike_type, lookalike);
        let mut add_destination = |name: &str, width| {
            let mut params = source_params.clone();
            params.name = name.into();
            params.width = width;
            let ty = OpeningType::new("core.opening_type", params);
            let id = ty.id();
            before.opening_types.insert(id, ty);
            id
        };
        let wide = add_destination("Wide", 2.3);
        let fitting = add_destination("Fitting", 1.45);
        let typed = OpeningDefinition::Typed { type_id: original };
        let hidden = add_instance(&mut before, source, h.wall, 4.5, typed.clone());
        before.plan_hidden_openings.insert(h.view, [hidden].into());

        let upper = os_model::Level::new(
            "core.level",
            os_model::LevelParams {
                name: "Upper".into(),
                elevation: 6.,
                building: before.levels[&h.app.active_level].parameters.building,
            },
        );
        let upper_level = upper.id();
        before.levels.insert(upper_level, upper);
        let upper_wall = add_wall(&mut before, h.wall, upper_level, 0., 0.);
        let upstairs = add_instance(&mut before, source, upper_wall, 1., typed);
        // Only the upstairs occurrence overlaps its neighbour at the wider setting.
        let neighbour = add_instance(
            &mut before,
            source,
            upper_wall,
            3.,
            OpeningDefinition::Typed {
                type_id: lookalike_type,
            },
        );

        h.app.editor.document = Document::from_model(before.clone()).unwrap();
        h.app
            .editor
            .pending_geometry
            .extend(before.walls.keys().chain(before.openings.keys()).copied());
        h.app.editor.regenerate().unwrap();
        h.app.plans.poll(&h.app.editor);
        h.app.focus_plan(Some(h.view));
        h.settle();
        let scene = h.app.editor.scene.clone();
        let history = h.app.editor.document.history_stats();
        select_scope(&mut h, source, "Entire project");
        let targets = [source, hidden, upstairs];
        assert_eq!(h.app.selected_ids, targets.into());
        h.text_click("Change type across project…");
        choose_project_assignment_type(&mut h, wide);
        h.text_click("Apply type");
        assert!(
            h.has_text("Apply type"),
            "invalid choice must leave the dialog available for correction"
        );
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
        assert_eq!(h.app.editor.scene, scene);
        assert_eq!(h.app.selected_ids, targets.into());

        choose_project_assignment_type(&mut h, fitting);
        assert_eq!(h.app.editor.document.model(), &before);
        let draft = h.app.plans.opening_type_assignment.as_ref().unwrap();
        let preview = draft.preview.as_ref().unwrap();
        assert_eq!(preview.commands.len(), targets.len());
        let plan = preview.plan.as_ref().unwrap();
        assert_eq!(plan.hosts, [h.wall].into());
        assert_eq!(plan.symbols, [source].into());
        h.text_click("Apply type");
        h.settle();
        let mut expected = before.clone();
        for id in targets {
            expected
                .openings
                .get_mut(&id)
                .unwrap()
                .parameters
                .definition = OpeningDefinition::Typed { type_id: fitting };
        }
        let after = h.app.editor.document.model();
        assert_eq!(after, &expected);
        assert_eq!(
            after.openings[&neighbour].parameters.type_id(),
            Some(lookalike_type)
        );
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        h.app.history(false);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries
        );

        h.app.focus_plan(None);
        h.frame(vec![]);
        assert_eq!(h.app.selected_ids, targets.into());
        h.text_click("Change type across project…");
        choose_project_assignment_type(&mut h, fitting);
        let preview = h
            .app
            .plans
            .opening_type_assignment
            .as_ref()
            .unwrap()
            .preview
            .as_ref()
            .unwrap();
        assert!(preview.plan.is_none());
        assert_eq!(preview.commands.len(), targets.len());
        h.text_click("Apply type");
        assert!(h.app.plans.opening_type_assignment.is_none());
        assert_eq!(h.app.editor.document.model(), &expected);
    }
}

fn enter_project_batch_width(h: &mut Harness, value: &str) {
    h.frame(vec![]);
    let field = egui::Id::new(("opening_batch_value", 0_usize));
    h.click(
        h.ctx
            .read_response(field)
            .expect("batch width field")
            .rect
            .center(),
    );
    assert!(h.ctx.wants_keyboard_input());
    h.frame(vec![
        egui::Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::CTRL | egui::Modifiers::COMMAND,
        },
        egui::Event::Text(value.into()),
    ]);
    assert_eq!(
        h.app.plans.opening_batch_edit.as_ref().unwrap().fields[0].text,
        value
    );
}

#[test]
fn project_head_alignment_uses_each_hosts_level_and_preserves_window_heights() {
    let (size, scale) = PROFILES[0];
    let (mut h, lower) = Harness::movable(OpeningKind::Window, false, false, size, scale);
    let mut before = h.app.editor.document.model().clone();
    let level = &before.levels[&h.app.active_level].parameters;
    let target = level.elevation + 2.6;
    let upper_level = os_model::Level::new(
        "core.level",
        os_model::LevelParams {
            name: "Mezzanine".into(),
            elevation: level.elevation + 0.5,
            building: level.building,
        },
    );
    let upper_level_id = upper_level.id();
    before.levels.insert(upper_level_id, upper_level);
    let upper_wall = add_wall(&mut before, h.wall, upper_level_id, 0., 0.);
    let definition = before.openings[&lower].parameters.definition.clone();
    let upper = add_instance(&mut before, lower, upper_wall, 1., definition);
    for (id, height) in [(lower, 1.3), (upper, 1.1)] {
        before
            .openings
            .get_mut(&id)
            .unwrap()
            .parameters
            .height_override = Some(height);
    }
    h.app.editor.document = Document::from_model(before.clone()).unwrap();
    h.app
        .editor
        .pending_geometry
        .extend(before.walls.keys().chain(before.openings.keys()).copied());
    h.app.editor.regenerate().unwrap();
    h.app.plans.poll(&h.app.editor);
    h.app.focus_plan(Some(h.view));
    h.settle();
    select_scope(&mut h, lower, "Entire project");
    h.text_click("Edit instances across project…");
    let draft = h.app.plans.opening_batch_edit.as_mut().unwrap();
    draft.fields[2] = opening_batch_edit::Field {
        mode: opening_batch_edit::Mode::HeadElevation,
        text: target.to_string(),
    };
    let preview = draft.candidate(&before).unwrap();
    let candidate = h
        .app
        .editor
        .document
        .preview_commands(preview.commands)
        .unwrap();
    for id in [lower, upper] {
        let opening = candidate
            .resolve_opening(&candidate.openings[&id].parameters)
            .unwrap();
        let wall = &candidate.walls[&opening.host].parameters;
        assert!(
            (candidate.levels[&wall.level].parameters.elevation + opening.sill + opening.height
                - target)
                .abs()
                < 1e-9
        );
        assert_eq!(
            candidate.openings[&id].parameters.height_override,
            before.openings[&id].parameters.height_override
        );
    }
    assert_eq!(h.app.editor.document.model(), &before);
    h.app.apply_opening_batch_edit().unwrap();
    assert_eq!(h.app.editor.document.model(), &candidate);
    h.app.history(false);
    assert_eq!(h.app.editor.document.model(), &before);
}

#[test]
fn entire_project_edit_instance_width_rejects_upstairs_collision_and_undoes_one_batch() {
    for (size, scale) in PROFILES {
        let (mut h, source) = Harness::movable(OpeningKind::Window, false, false, size, scale);
        let mut before = h.app.editor.document.model().clone();
        let ty = before.openings[&source].parameters.type_id().unwrap();
        let typed = OpeningDefinition::Typed { type_id: ty };
        let hidden = add_instance(&mut before, source, h.wall, 4.5, typed.clone());
        before.plan_hidden_openings.insert(h.view, [hidden].into());
        before
            .openings
            .get_mut(&hidden)
            .unwrap()
            .parameters
            .height_override = Some(1.4);

        let upper = os_model::Level::new(
            "core.level",
            os_model::LevelParams {
                name: "Upper".into(),
                elevation: 6.,
                building: before.levels[&h.app.active_level].parameters.building,
            },
        );
        let upper_level = upper.id();
        before.levels.insert(upper_level, upper);
        let upper_wall = add_wall(&mut before, h.wall, upper_level, 0., 0.);
        let upstairs = add_instance(&mut before, source, upper_wall, 1., typed);
        let other = OpeningType::new(
            "core.opening_type",
            before.opening_types[&ty].parameters.clone(),
        );
        let other_type = other.id();
        before.opening_types.insert(other_type, other);
        add_instance(
            &mut before,
            source,
            upper_wall,
            3.,
            OpeningDefinition::Typed {
                type_id: other_type,
            },
        );

        h.app.editor.document = Document::from_model(before.clone()).unwrap();
        h.app
            .editor
            .pending_geometry
            .extend(before.walls.keys().chain(before.openings.keys()).copied());
        h.app.editor.regenerate().unwrap();
        h.app.plans.poll(&h.app.editor);
        h.app.focus_plan(Some(h.view));
        h.settle();
        let history = h.app.editor.document.history_stats();
        let targets = [source, hidden, upstairs];
        let mut expected = before.clone();
        for id in targets {
            expected
                .openings
                .get_mut(&id)
                .unwrap()
                .parameters
                .width_override = Some(1.45);
        }
        select_scope(&mut h, source, "Entire project");
        for with_plan in [true, false] {
            if !with_plan {
                h.app.focus_plan(None);
                h.frame(vec![]);
            }
            assert_eq!(h.app.selected_ids, targets.into());
            h.text_click("Edit instances across project…");
            assert!(h.has_text("Edit selected instances"));
            super::opening_batch_edit_tests::select_override(&mut h, "Width (m)", "Set value");
            if with_plan {
                // Both lower-storey instances fit. Only the upstairs neighbour blocks this width.
                enter_project_batch_width(&mut h, "2.3");
                assert!(
                    h.app
                        .plans
                        .opening_batch_edit
                        .as_ref()
                        .unwrap()
                        .preview
                        .is_err()
                );
                let scene = h.app.editor.scene.clone();
                h.text_click("Apply instances");
                assert!(h.app.plans.opening_batch_edit.is_some());
                assert_eq!(h.app.editor.document.model(), &before);
                assert_eq!(h.app.editor.document.history_stats(), history);
                assert_eq!(h.app.editor.scene, scene);
            }

            enter_project_batch_width(&mut h, "1.45");
            let preview = h
                .app
                .plans
                .opening_batch_edit
                .as_ref()
                .unwrap()
                .preview
                .as_ref()
                .unwrap();
            assert_eq!(preview.commands.len(), targets.len());
            if with_plan {
                let plan = preview.plan.as_ref().unwrap();
                assert_eq!(plan.hosts, [h.wall].into());
                assert_eq!(plan.symbols, [source].into());
            } else {
                assert!(preview.plan.is_none());
            }
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries
            );
            h.text_click("Apply instances");
            assert!(h.app.plans.opening_batch_edit.is_none());
            assert_eq!(h.app.editor.document.model(), &expected);
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );
            h.app.history(false);
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries
            );
            if with_plan {
                h.settle();
            }
        }
    }
}

#[test]
fn project_renumber_marks_uses_level_and_world_order_and_skips_reserved_marks_both_dpis() {
    for (size, scale) in PROFILES {
        let (mut h, visible) = Harness::movable(OpeningKind::Window, false, false, size, scale);
        let mut before = h.app.editor.document.model().clone();
        let level = h.app.active_level;
        let ty = before.openings[&visible].parameters.type_id().unwrap();
        let typed = OpeningDefinition::Typed { type_id: ty };
        // Screen left/right is the opposite of project X on this plan.
        before
            .views
            .get_mut(&h.view)
            .unwrap()
            .parameters
            .plan
            .as_mut()
            .unwrap()
            .basis
            .rotation = std::f64::consts::PI;
        let west_wall = add_wall(&mut before, h.wall, level, -12., 3.);
        let hidden = add_instance(&mut before, visible, west_wall, 1., typed.clone());
        before.plan_hidden_openings.insert(h.view, [hidden].into());

        let upper = os_model::Level::new(
            "core.level",
            os_model::LevelParams {
                name: "Upper".into(),
                elevation: 6.,
                building: before.levels[&level].parameters.building,
            },
        );
        let upper_level = upper.id();
        before.levels.insert(upper_level, upper);
        // Both upstairs windows lie west of both ground-floor windows. Their
        // equal X makes the normal top-to-bottom Y tie-break observable.
        let north_wall = add_wall(&mut before, h.wall, upper_level, -30., 5.);
        let south_wall = add_wall(&mut before, h.wall, upper_level, -30., -5.);
        let north = add_instance(&mut before, visible, north_wall, 1., typed.clone());
        let south = add_instance(&mut before, visible, south_wall, 1., typed);
        let other = OpeningType::new(
            "core.opening_type",
            before.opening_types[&ty].parameters.clone(),
        );
        let other_type = other.id();
        before.opening_types.insert(other_type, other);
        let reserved = add_instance(
            &mut before,
            visible,
            south_wall,
            4.5,
            OpeningDefinition::Typed {
                type_id: other_type,
            },
        );
        before.opening_marks.insert(reserved, "w-002".into());
        before.opening_marks.insert(south, "W-001".into());

        let rows = [
            (hidden, "Ground west", "W-001"),
            (visible, "Ground east", "W-003"),
            (north, "Upper north", "W-004"),
            (south, "Upper south", "W-005"),
        ];
        for (id, name, _) in rows {
            before.openings.get_mut(&id).unwrap().parameters.name = name.into();
        }
        h.app.editor.document = Document::from_model(before.clone()).unwrap();
        h.app
            .editor
            .pending_geometry
            .extend(before.walls.keys().chain(before.openings.keys()).copied());
        h.app.editor.regenerate().unwrap();
        h.app.plans.poll(&h.app.editor);
        h.app.focus_plan(Some(h.view));
        h.settle();
        let mut expected = before.clone();
        for (id, _, mark) in rows {
            expected.opening_marks.insert(id, mark.into());
        }

        select_scope(&mut h, visible, "Entire project");
        for with_plan in [true, false] {
            if !with_plan {
                h.app.focus_plan(None);
                h.frame(vec![]);
            }
            assert_eq!(h.app.selected_ids, [hidden, visible, north, south].into());
            let history = h.app.editor.document.history_stats();
            let revision = h.app.editor.document.revision();
            h.text_click("Renumber marks across project…");
            h.frame(vec![]);
            assert!(h.has_text("Apply opening marks"));
            let text: Vec<_> = h
                .output
                .shapes
                .iter()
                .filter_map(|shape| {
                    let egui::Shape::Text(t) = &shape.shape else {
                        return None;
                    };
                    let pos = egui::Rect::from_min_size(t.pos, t.galley.size()).center();
                    shape
                        .clip_rect
                        .contains(pos)
                        .then_some((t.galley.job.text.as_str(), pos))
                })
                .collect();
            let new_mark_x = text
                .iter()
                .find(|(s, _)| *s == "New mark")
                .expect("mark preview header")
                .1
                .x;
            let mut last_y = f32::NEG_INFINITY;
            for (_, name, mark) in rows {
                let pos = text
                    .iter()
                    .find(|(s, _)| *s == name)
                    .unwrap_or_else(|| panic!("missing preview row {name}"))
                    .1;
                assert!(pos.y > last_y, "unexpected preview order at {name}");
                last_y = pos.y;
                assert!(
                    text.iter().any(|&(s, p)| s == mark
                        && (p.y - pos.y).abs() < 5.
                        && (p.x - new_mark_x).abs() < 35.),
                    "{name} should preview {mark} in the New mark column"
                );
            }
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.revision(), revision);
            assert_eq!(h.app.editor.document.history_stats(), history);
            h.text_click("Apply opening marks");
            assert_eq!(h.app.editor.document.model(), &expected);
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );
            h.app.history(false);
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries
            );
            if with_plan {
                h.settle();
            }
        }
    }
}

#[test]
fn wall_instance_properties_scopes_and_joined_batch_history_both_dpis() {
    use os_model::{
        LayerFunction, WallAnchor, WallEndpoint, WallJoin, WallJoinParams, WallLayer, WallPath,
        WallType, WallTypeAssignment, WallTypeParams,
    };
    for (size, scale) in PROFILES {
        let (mut h, _) = Harness::movable(OpeningKind::Window, false, false, size, scale);
        let host = h.wall;
        let mut model = h.app.editor.document.model().clone();
        let level = model.walls[&host].parameters.level;
        model.walls.get_mut(&host).unwrap().parameters.path = WallPath::Straight {
            start: Point2::new(-4., 0.),
            end: Point2::new(4., 0.),
        };
        let upper = os_model::Level::new(
            "core.level",
            os_model::LevelParams {
                name: "Upper".into(),
                elevation: 6.,
                building: model.levels[&level].parameters.building,
            },
        );
        let upper_id = upper.id();
        model.levels.insert(upper_id, upper);
        let upstairs = add_wall(&mut model, host, upper_id, 0., 0.);
        let peer = add_wall(&mut model, host, level, 0., 0.);
        model.walls.get_mut(&peer).unwrap().parameters.path = WallPath::Straight {
            start: Point2::new(4., 0.),
            end: Point2::new(4., 3.),
        };
        let join = WallJoin::new(
            "core.wall_join",
            WallJoinParams::Corner {
                a: WallAnchor {
                    wall: host,
                    endpoint: WallEndpoint::End,
                },
                b: WallAnchor {
                    wall: peer,
                    endpoint: WallEndpoint::Start,
                },
                owner: host,
            },
        );
        model.wall_joins.insert(join.id(), join);
        let [old, new] = [("Original", 0.2), ("Wider", 0.35)].map(|(name, thickness)| {
            let ty = WallType::new(
                "core.wall_type",
                WallTypeParams {
                    name: name.into(),
                    layers: vec![WallLayer {
                        id: Id::new(),
                        name: "Core".into(),
                        thickness,
                        function: LayerFunction::Structure,
                        material: None,
                    }],
                },
            );
            let id = ty.id();
            model.wall_types.insert(id, ty);
            id
        });
        for wall in [host, peer, upstairs] {
            model.wall_type_assignments.insert(
                wall,
                WallTypeAssignment {
                    type_id: old,
                    flipped: wall == host,
                },
            );
        }
        h.app.editor.document = Document::from_model(model.clone()).unwrap();
        h.app
            .editor
            .pending_geometry
            .extend(model.walls.keys().chain(model.openings.keys()).copied());
        h.app.editor.regenerate().unwrap();
        h.app.plans.poll(&h.app.editor);
        h.app.focus_plan(Some(h.view));
        h.settle();
        let scene = h.app.editor.scene.clone();
        select_scope(&mut h, host, "Active floor plan");
        assert_eq!(h.app.selected_ids, [host, peer].into());
        h.app.select_area([host, upstairs].into());
        h.frame(vec![]);
        let choose = |h: &mut Harness, name: &str, id: Id| {
            h.text_click("Choose wall type");
            h.text_click(&format!("{} \u{00b7} {}", name, id));
        };
        choose(&mut h, "Wider", new);
        h.text_click("Apply wall type");
        assert_eq!(h.app.editor.document.model(), &model);
        assert_eq!(h.app.editor.scene, scene);
        assert_eq!(h.app.editor.document.history_stats().undo_entries, 0);
        select_scope(&mut h, host, "Entire project");
        let ids = [host, peer, upstairs].into();
        assert_eq!(h.app.selected_ids, ids);
        choose(&mut h, "Original", old);
        assert!(h.has_text("All selected walls already"));
        h.text_click("Original");
        h.text_click(&format!("Wider \u{00b7} {new}"));
        assert!(h.has_text("Ready to assign 3"));
        h.text_click("Apply wall type");
        let mut expected = model.clone();
        for a in expected.wall_type_assignments.values_mut() {
            a.type_id = new;
        }
        assert_eq!(h.app.editor.document.model(), &expected);
        assert_eq!(h.app.editor.document.history_stats().undo_entries, 1);
        assert_eq!(h.app.selected_ids, ids);
        h.app.history(false);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &model);
        assert_eq!(h.app.editor.scene, scene);
        assert_eq!(h.app.selected_ids, ids);
        h.app.history(true);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &expected);
        assert_eq!(h.app.selected_ids, ids);

        let mut mixed = model.clone();
        mixed.walls.get_mut(&upstairs).unwrap().parameters.height = 3.75;
        mixed
            .wall_type_assignments
            .get_mut(&upstairs)
            .unwrap()
            .type_id = new;
        let layers = &mut mixed.wall_types.get_mut(&new).unwrap().parameters.layers;
        let mut finish = layers[0].clone();
        finish.id = Id::new();
        finish.name = "Finish".into();
        finish.thickness = 0.03;
        layers.push(finish);
        h.app.editor.document = Document::from_model(mixed.clone()).unwrap();
        h.app
            .editor
            .pending_geometry
            .extend(mixed.walls.keys().chain(mixed.openings.keys()).copied());
        h.app.editor.regenerate().unwrap();
        let original_scene = h.app.editor.scene.clone();
        h.app.plans.poll(&h.app.editor);
        h.app.focus_plan(Some(h.view));
        h.app.select_area([host, upstairs].into());
        h.settle();
        let mut expected = mixed.clone();
        for (label, host_flip, upstairs_flip, entries) in [
            ("Flip each", false, true, 1),
            ("Set flipped", true, true, 2),
            ("Set flipped", true, true, 2),
            ("Set as assigned", false, false, 3),
        ] {
            h.text_click("Layer order");
            h.text_click(label);
            expected
                .wall_type_assignments
                .get_mut(&host)
                .unwrap()
                .flipped = host_flip;
            expected
                .wall_type_assignments
                .get_mut(&upstairs)
                .unwrap()
                .flipped = upstairs_flip;
            assert_eq!(h.app.editor.document.model(), &expected);
            let resolved = h
                .app
                .editor
                .document
                .model()
                .resolve_wall(upstairs)
                .unwrap();
            let finish = &resolved.layers[1];
            let (min, max) = if upstairs_flip {
                (-0.19, -0.16)
            } else {
                (0.16, 0.19)
            };
            assert!((finish.min - min).abs() < 1e-12 && (finish.max - max).abs() < 1e-12);
            let mesh = crate::opening_tools::host_mesh(&expected, upstairs).unwrap();
            assert_eq!(h.app.editor.scene[&upstairs], mesh);
            assert_eq!(mesh != original_scene[&upstairs], upstairs_flip);
            assert_eq!(h.app.editor.document.history_stats().undo_entries, entries);
            assert_eq!(h.app.selected_ids, [host, upstairs].into());
        }
        for _ in 0..3 {
            h.app.history(false);
        }
        assert_eq!(h.app.editor.document.model(), &mixed);
        assert_eq!(h.app.editor.scene, original_scene);
        assert_eq!(h.app.selected_ids, [host, upstairs].into());

        let enter_height = |h: &mut Harness, mode: &str, value: &str| {
            if mode != "Set height" {
                h.text_click("Set height");
                h.text_click(mode);
            }
            h.text_click("Metres");
            h.frame(vec![egui::Event::Text(value.into())]);
            h.frame(vec![]);
            h.text_click("Apply height");
        };
        h.frame(vec![]);
        enter_height(&mut h, "Adjust height", "-0.25");
        assert_eq!(h.app.editor.document.model(), &mixed); // Missing the joined peer.
        assert_eq!(h.app.editor.scene, original_scene);
        assert_eq!(h.app.editor.document.history_stats().undo_entries, 0);
        let all: std::collections::BTreeSet<_> = [host, peer, upstairs].into();
        h.app.select_area(all.clone());
        h.frame(vec![]);
        enter_height(&mut h, "Set height", "0.5");
        assert_eq!(h.app.editor.document.model(), &mixed); // The hosted window no longer fits.
        assert_eq!(h.app.editor.scene, original_scene);
        assert_eq!(h.app.editor.document.history_stats().undo_entries, 0);
        h.text_click("Set height");
        h.text_click("Adjust height");
        // Keep the exact entered 0.5 but interpret it as a delta on each wall.
        h.text_click("Apply height");
        let mut adjusted = mixed.clone();
        for id in [host, peer, upstairs] {
            adjusted.walls.get_mut(&id).unwrap().parameters.height += 0.5;
        }
        assert_eq!(h.app.editor.document.model(), &adjusted);
        assert_eq!(h.app.editor.document.history_stats().undo_entries, 1);
        enter_height(&mut h, "Set top elevation", "9.25");
        let mut aligned = adjusted.clone();
        for (id, height) in [(host, 9.25), (peer, 9.25), (upstairs, 3.25)] {
            aligned.walls.get_mut(&id).unwrap().parameters.height = height;
            let max_z = h.app.editor.scene[&id]
                .vertices
                .iter()
                .map(|v| v.z)
                .fold(f64::NEG_INFINITY, f64::max);
            assert!((max_z - 9.25).abs() < 1e-8);
        }
        assert_eq!(h.app.editor.document.model(), &aligned);
        enter_height(&mut h, "Set top elevation", "9.2500000004");
        assert_eq!(h.app.editor.document.model(), &aligned);
        assert!(h.has_text("Wall heights already match."));
        assert_eq!(h.app.editor.document.history_stats().undo_entries, 2);
        h.app.history(false);
        assert_eq!(h.app.editor.document.model(), &adjusted);
        h.app.history(false);
        assert_eq!(h.app.editor.document.model(), &mixed);
        assert_eq!(h.app.editor.scene, original_scene);
        assert_eq!(h.app.selected_ids, all);
    }
}

#[test]
fn joined_wall_properties_expand_distinct_components_across_phases_both_dpis() {
    use os_model::{
        WallAnchor,
        WallEndpoint::{End, Start},
        WallJoin, WallJoinParams, WallPath,
    };
    for (size, scale) in PROFILES {
        let (mut h, _) = Harness::movable(OpeningKind::Window, false, false, size, scale);
        let host = h.wall;
        let mut model = h.app.editor.document.model().clone();
        let path = |x, y, ex, ey| WallPath::Straight {
            start: Point2::new(x, y),
            end: Point2::new(ex, ey),
        };
        model.walls.get_mut(&host).unwrap().parameters.path = path(-4., 0., 4., 0.);
        let [branch, tip, other, other_peer] = [
            path(2., 0., 2., 3.),
            path(2., 3., 4., 3.),
            path(-4., -4., 0., -4.),
            path(0., -4., 3., -4.),
        ]
        .map(|path| {
            let mut p = model.walls[&host].parameters.clone();
            p.path = path;
            let wall = os_model::Wall::new(os_walls::WALL_TYPE, p);
            let id = wall.id();
            model.walls.insert(id, wall);
            id
        });
        let anchor = |wall, endpoint| WallAnchor { wall, endpoint };
        for params in [
            WallJoinParams::Tee {
                host,
                station: 6.,
                branch: anchor(branch, Start),
            },
            WallJoinParams::Corner {
                a: anchor(branch, End),
                b: anchor(tip, Start),
                owner: branch,
            },
            WallJoinParams::Butt {
                a: anchor(other, End),
                b: anchor(other_peer, Start),
            },
        ] {
            let join = WallJoin::new("core.wall_join", params);
            model.wall_joins.insert(join.id(), join);
        }
        let current = model.latest_phase().unwrap();
        let future = os_model::new_phase("Future", model.phases.len() as u32);
        model.element_lifecycles.insert(
            branch,
            os_model::ElementLifecycle {
                created_in: future.id(),
                demolished_in: None,
            },
        );
        model.phases.insert(future.id(), future);
        model
            .views
            .get_mut(&h.view)
            .unwrap()
            .parameters
            .plan
            .as_mut()
            .unwrap()
            .target_phase = Some(current);
        h.app.editor.document = Document::from_model(model.clone()).unwrap();
        h.app
            .editor
            .pending_geometry
            .extend(model.walls.keys().copied());
        h.app.editor.regenerate().unwrap();
        h.app.plans.poll(&h.app.editor);
        h.app.focus_plan(Some(h.view));
        h.settle();
        let scene = h.app.editor.scene.clone();
        let history = h.app.editor.document.history_stats();
        let context = h.app.editor.native_plan_context(h.view).unwrap();
        let drawing = h.app.editor.native_drawing(h.view).unwrap();
        assert!(
            !drawing
                .items(context)
                .unwrap()
                .iter()
                .any(|i| i.entity == branch)
        );
        h.app.select(Some(tip));
        h.frame(vec![]);
        h.text_click("Select joined walls");
        assert_eq!(h.app.selected_ids, [host, branch, tip].into());
        assert!(!h.has_text("Include joined walls"));
        h.app.select_area([host, other_peer].into());
        h.frame(vec![]);
        h.text_click("Include joined walls");
        assert_eq!(
            h.app.selected_ids,
            [host, branch, tip, other, other_peer].into()
        );
        assert!(!h.has_text("Include joined walls"));
        assert_eq!(h.app.editor.document.model(), &model);
        assert_eq!(h.app.editor.scene, scene);
        assert_eq!(h.app.editor.document.history_stats(), history);
    }
}
