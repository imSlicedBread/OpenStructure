//! Cross-level UI acceptance reuses the joined, typed assembly fixture.
use super::*;
use crate::plan_workspace::wall_level_copy::Draft as LevelDraft;

fn destination(model: &mut Model, source: Id, name: &str, elevation: f64) -> (Id, Id) {
    let source_level = model.views[&source].parameters.level.unwrap();
    let mut params = model.levels[&source_level].parameters.clone();
    params.name = format!("{name} level");
    params.elevation = elevation;
    let level = os_model::Level::new("core.level", params);
    let level_id = level.id();
    model.levels.insert(level_id, level);
    let view = os_model::View::new(
        "core.view",
        os_model::ViewParams::floor_plan(name, level_id),
    );
    let view_id = view.id();
    model.views.insert(view_id, view);
    (view_id, level_id)
}

fn click(h: &mut Harness, label: &str) {
    h.click_text_in_band(label, 0.0, h.size.y);
    h.frame(vec![]);
    h.frame(vec![]);
}

fn choose_upper(h: &mut Harness) {
    click(h, "Choose floor plan");
    click(h, "Upper plan · Upper plan level");
}

#[test]
fn aligned_level_copy_ui_dependencies_preview_history_and_reopen_both_dpis() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let (mut model, bay) = fixture(&mut h);
        let (upper, level) = destination(&mut model, h.view, "Upper plan", 4.0);
        let source_level = model.views[&h.view].parameters.level.unwrap();
        let alternate = os_model::View::new(
            "core.view",
            os_model::ViewParams::floor_plan("Alternate", source_level),
        );
        let alternate_id = alternate.id();
        model.views.insert(alternate_id, alternate);
        let original_dimension = &mut model.dimensions.get_mut(&bay.dimension).unwrap();
        let params = &mut original_dimension.parameters;
        params.layout = DimensionLayout::Chain;
        params.additional.push(params.second);
        params.second = DimensionReference::OpeningJamb {
            opening: bay.openings[0],
            jamb: os_model::DimensionJamb::Start,
        };
        original_dimension
            .header
            .relationships
            .insert("view".into(), vec![h.view, alternate_id]);
        original_dimension
            .header
            .relationships
            .insert("annotations".into(), vec![bay.tags[0], bay.dimension]);
        let mut partial = params.clone();
        partial.additional[0] = DimensionReference::WallEndpoint {
            wall: bay.snap_wall,
            endpoint: DimensionEndpoint::End,
        };
        let partial = Dimension::new("core.dimension", partial);
        let mut foreign = params.clone();
        foreign.view = alternate_id;
        let foreign = Dimension::new("core.dimension", foreign);
        model.dimensions.insert(partial.id(), partial);
        model.dimensions.insert(foreign.id(), foreign);
        let mut foreign_tag = model.opening_tags[&bay.tags[0]].parameters.clone();
        foreign_tag.view = alternate_id;
        let foreign_tag = OpeningTag::new("core.opening_tag", foreign_tag);
        model.opening_tags.insert(foreign_tag.id(), foreign_tag);
        for id in &bay.walls {
            model
                .walls
                .get_mut(id)
                .unwrap()
                .header
                .relationships
                .insert("level".into(), vec![source_level]);
        }
        let settings = model
            .views
            .get_mut(&upper)
            .unwrap()
            .parameters
            .plan
            .as_mut()
            .unwrap();
        settings.basis.rotation = 0.37;
        if scale > 1. {
            settings.crop = Some(os_model::PlanViewCrop {
                min: Point2::new(-12., -12.),
                max: Point2::new(12., 12.),
            });
            settings.annotation_crop = settings.crop;
        }
        settings.basis.origin = Point2::new(5.0, -2.0);
        load(&mut h, model, &bay.walls);
        h.app.plans.split = true;
        h.frame(vec![]);
        let before = h.app.editor.document.model().clone();
        let scene = h.app.editor.scene.clone();
        let history = h.app.editor.document.history_stats();
        let revision = h.app.editor.document.revision();
        click(&mut h, "Copy to level…");
        assert!(h.app.wall_level_copy_active(), "{}", h.app.status);
        choose_upper(&mut h);
        assert!(
            h.app
                .plans
                .wall_level_copy
                .as_ref()
                .unwrap()
                .preview
                .is_ok()
        );
        let modal_text: String = h
            .output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.galley.job.text.as_str()),
                _ => None,
            })
            .skip_while(|s| *s != "Copy walls to level")
            .take_while(|s| !s.starts_with("Destination preview"))
            .collect();
        let tag_label = before.opening_tags[&bay.tags[0]]
            .parameters
            .label(&before)
            .0;
        assert!(modal_text.contains(tag_label.as_str()), "{modal_text:?}");
        let source_drawing = h.app.editor.native_drawing(h.view).unwrap();
        let dimension_label = source_drawing
            .dimensions(h.app.editor.native_plan_context(h.view).unwrap())
            .unwrap()
            .iter()
            .find(|d| d.entity == bay.dimension)
            .unwrap()
            .label();
        assert!(
            modal_text.contains(dimension_label.as_str()),
            "{modal_text:?}"
        );
        assert!(h.output.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::LineSegment { stroke, .. } if stroke.color == theme::ACCENT)));
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.scene, scene);
        assert_eq!(h.app.editor.document.revision(), revision);
        assert_eq!(h.app.editor.document.history_stats(), history);
        assert_eq!(h.app.plans.active, Some(h.view));
        assert_eq!(h.app.selected_ids, bay.walls);
        // Global undo must not reach the source document through this modal.
        h.frame(vec![egui::Event::Key {
            key: egui::Key::Z,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        }]);
        assert!(h.app.wall_level_copy_active());
        assert_eq!(h.app.editor.document.model(), &before);
        click(&mut h, "Apply copy to level");
        h.settle();
        assert!(!h.app.status_error, "{}", h.app.status);
        assert!(!h.app.wall_level_copy_active());
        let after = h.app.editor.document.model().clone();
        let copies = copied_walls(&before, &after);
        assert_eq!(copies.len(), bay.walls.len());
        assert_eq!(h.app.plans.active, Some(upper));
        assert_eq!(h.app.active_level, level);
        assert_eq!(h.app.selected_ids, copies);
        assert!(copies.contains(&h.app.selected.unwrap()));
        assert_eq!(
            after.opening_tags.len(),
            before.opening_tags.len() + bay.tags.len()
        );
        assert!(
            before
                .opening_tags
                .iter()
                .all(|(id, t)| after.opening_tags[id] == *t)
        );
        assert_eq!(after.rooms, before.rooms);
        assert_eq!(after.room_tags, before.room_tags);
        assert_eq!(after.dimensions.len(), before.dimensions.len() + 1);
        assert!(
            before
                .dimensions
                .iter()
                .all(|(id, d)| after.dimensions[id] == *d)
        );
        assert_eq!(after.wall_types, before.wall_types);
        assert_eq!(after.opening_types, before.opening_types);
        for (id, wall) in &before.walls {
            assert_eq!(&after.walls[id], wall);
        }
        for (id, opening) in &before.openings {
            assert_eq!(&after.openings[id], opening);
        }
        for (id, join) in &before.wall_joins {
            assert_eq!(&after.wall_joins[id], join);
        }
        let context = h.app.editor.native_plan_context(upper).unwrap();
        let drawing = h.app.plans.drawing.as_ref().unwrap();
        let mut wall_map = std::collections::BTreeMap::new();
        for source in &bay.walls {
            let old = &before.walls[source];
            let id = *copies
                .iter()
                .find(|id| after.walls[id].parameters.path == old.parameters.path)
                .unwrap();
            wall_map.insert(*source, id);
            let mut expected = old.parameters.clone();
            expected.level = level;
            assert_eq!(after.walls[&id].parameters, expected);
            assert_eq!(after.walls[&id].header.properties, old.header.properties);
            assert_eq!(after.walls[&id].header.relationships["level"], vec![level]);
            assert_eq!(
                after.wall_type_assignments[&id],
                before.wall_type_assignments[source]
            );
            assert_eq!(
                after.element_lifecycle(id),
                before.element_lifecycle(*source)
            );
            assert!(h.app.editor.scene.contains_key(&id));
            let item = drawing
                .items(context)
                .unwrap()
                .iter()
                .find(|i| i.entity == id && i.footprint.role == os_geometry::plan::PlanRole::Cut)
                .unwrap();
            let vertices = item.footprint.vertices();
            let point = Point2::new(
                vertices.iter().map(|p| p.x).sum::<f64>() / vertices.len() as f64,
                vertices.iter().map(|p| p.y).sum::<f64>() / vertices.len() as f64,
            );
            assert_eq!(drawing.pick(context, point).unwrap(), Some(id));
        }
        let new_openings: Vec<_> = after
            .openings
            .values()
            .filter(|o| !before.openings.contains_key(&o.id()))
            .collect();
        assert_eq!(new_openings.len(), 2);
        for source in bay.openings {
            let old = &before.openings[&source];
            let copy = new_openings
                .iter()
                .find(|o| o.parameters.name == old.parameters.name)
                .unwrap();
            let mut expected = old.parameters.clone();
            expected.host = wall_map[&expected.host];
            near_opening_params(&copy.parameters, &expected);
            assert_eq!(
                after.opening_clearances[&copy.id()],
                before.opening_clearances[&source]
            );
            assert_eq!(
                after.element_lifecycle(copy.id()),
                before.element_lifecycle(source)
            );
            assert!(h.app.editor.scene.contains_key(&copy.id()));
        }
        let mut copied_tags = Vec::new();
        for id in bay.tags {
            let source = &before.opening_tags[&id];
            let old_opening = &before.openings[&source.parameters.opening];
            let target = new_openings
                .iter()
                .find(|o| o.parameters.name == old_opening.parameters.name)
                .unwrap()
                .id();
            let tag = after
                .opening_tags
                .values()
                .find(|t| t.parameters.view == upper && t.parameters.opening == target)
                .unwrap();
            let mut expected = source.clone();
            expected.header.id = tag.id();
            expected.parameters.view = upper;
            expected.parameters.opening = target;
            assert_eq!(tag, &expected);
            copied_tags.push(tag.id());
        }
        let dimension = after
            .dimensions
            .values()
            .find(|d| d.parameters.view == upper)
            .unwrap();
        let mut expected = before.dimensions[&bay.dimension].clone();
        expected.header.id = dimension.id();
        expected
            .header
            .relationships
            .insert("view".into(), vec![upper, alternate_id]);
        expected
            .header
            .relationships
            .insert("annotations".into(), vec![copied_tags[0], dimension.id()]);
        expected.parameters.view = upper;
        expected.parameters.first = DimensionReference::WallEndpoint {
            wall: wall_map[&h.wall],
            endpoint: DimensionEndpoint::Start,
        };
        expected.parameters.second = DimensionReference::OpeningJamb {
            opening: after.opening_tags[&copied_tags[0]].parameters.opening,
            jamb: os_model::DimensionJamb::Start,
        };
        expected.parameters.additional[0] = DimensionReference::WallEndpoint {
            wall: wall_map[&h.wall],
            endpoint: DimensionEndpoint::End,
        };
        assert_eq!(dimension, &expected);
        assert_eq!(drawing.opening_tags(context).unwrap().len(), 2);
        let graphics = drawing.dimensions(context).unwrap();
        assert_eq!(graphics.len(), 1);
        assert_eq!(graphics[0].entity, dimension.id());
        assert!(graphics[0].graphics().all(|span| span.diagnostic.is_none()));
        let joins: Vec<_> = after
            .wall_joins
            .values()
            .filter(|j| !before.wall_joins.contains_key(&j.id()))
            .collect();
        assert_eq!(joins.len(), bay.joins.len());
        for join in joins {
            assert!(
                join.parameters
                    .members()
                    .iter()
                    .all(|id| copies.contains(id))
            );
            if let WallJoinParams::Corner { owner, .. } = join.parameters {
                assert!(copies.contains(&owner));
            }
        }
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        let copied_scene = h.app.editor.scene.clone();
        h.app.history(false);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.scene, scene);
        h.app.history(true);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &after);
        assert_eq!(h.app.editor.scene, copied_scene);
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("wall-level-copy.osb");
        h.app.editor.save(&path).unwrap();
        h.app.editor.open(&path).unwrap();
        assert_eq!(h.app.editor.document.model(), &after);
        assert!(copies.iter().all(|id| h.app.editor.scene.contains_key(id)));
    }
}

#[test]
fn aligned_level_copy_cancel_stale_and_invalid_targets_both_dpis() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let (mut model, bay) = fixture(&mut h);
        let (upper, _) = destination(&mut model, h.view, "Upper plan", 4.0);
        let (collision, _) = destination(&mut model, h.view, "Overlap", 2.0);
        let (occupied, occupied_level) = destination(&mut model, h.view, "Occupied", 12.0);
        let mut obstacle = model.walls[&h.wall].clone();
        obstacle.header.id = Id::new();
        obstacle.parameters.level = occupied_level;
        model.walls.insert(obstacle.id(), obstacle);
        let (ceiling, _) = destination(&mut model, h.view, "Ceiling", 8.0);
        model.views.get_mut(&ceiling).unwrap().parameters.plan =
            Some(os_model::PlanSettings::reflected_ceiling());
        let (foreign, foreign_level) = destination(&mut model, h.view, "Foreign", 8.0);
        let building = os_model::Building::new(
            "core.building",
            model.buildings.values().next().unwrap().parameters.clone(),
        );
        model
            .levels
            .get_mut(&foreign_level)
            .unwrap()
            .parameters
            .building = building.id();
        model.buildings.insert(building.id(), building);
        load(&mut h, model, &bay.walls);
        let before = h.app.editor.document.model().clone();
        let scene = h.app.editor.scene.clone();
        let history = h.app.editor.document.history_stats();
        for invalid in [h.view, Id::new(), ceiling, foreign, collision, occupied] {
            let mut draft = LevelDraft::begin(&h.app).unwrap();
            draft.choose(&h.app, invalid);
            assert!(draft.preview.is_err(), "invalid destination {invalid}");
            assert!(draft.commit(&mut h.app).is_err());
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.scene, scene);
            assert_eq!(h.app.editor.document.history_stats(), history);
        }
        h.app.selected_ids = [*bay.walls.first().unwrap()].into_iter().collect();
        assert!(LevelDraft::begin(&h.app).is_err());
        h.app.selected_ids = bay.walls.clone();
        for cancel_button in [true, false] {
            click(&mut h, "Copy to level…");
            choose_upper(&mut h);
            if cancel_button {
                click(&mut h, "Cancel copy to level");
            } else {
                h.frame(vec![escape()]);
            }
            h.frame(vec![]);
            assert!(!h.app.wall_level_copy_active());
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.scene, scene);
            assert_eq!(h.app.editor.document.history_stats(), history);
            assert_eq!(h.app.selected_ids, bay.walls);
        }
        // Selection and document revisions independently revoke the prepared copy.
        h.app.begin_wall_level_copy();
        h.app.selected_ids.clear();
        h.frame(vec![]);
        assert!(!h.app.wall_level_copy_active());
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.selected_ids = bay.walls.clone();
        h.app.begin_wall_level_copy();
        h.app.focus_plan(Some(upper));
        assert!(!h.app.wall_level_copy_active());
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.scene, scene);
        assert_eq!(h.app.editor.document.history_stats(), history);
        h.app.focus_plan(Some(h.view));
        h.settle();
        let mut draft = LevelDraft::begin(&h.app).unwrap();
        draft.choose(&h.app, upper);
        h.app.plans.wall_level_copy = Some(draft);
        let mut parameters = before.views[&upper].parameters.clone();
        parameters.name = "Changed target".into();
        h.app
            .editor
            .command(
                "Change target",
                Command::UpdateView {
                    id: upper,
                    parameters,
                },
            )
            .unwrap();
        let edited = h.app.editor.document.model().clone();
        let edited_scene = h.app.editor.scene.clone();
        let edited_history = h.app.editor.document.history_stats();
        h.frame(vec![]);
        assert!(!h.app.wall_level_copy_active());
        assert_eq!(h.app.editor.document.model(), &edited);
        assert_eq!(h.app.editor.scene, edited_scene);
        assert_eq!(h.app.editor.document.history_stats(), edited_history);
    }
}

#[cfg(feature = "external-plugins")]
#[test]
#[ignore = "requires OPENSTRUCTURE_WALL_TEST_PLUGIN installed guest directory"]
fn aligned_level_copy_rejects_installed_wall_provider_and_cancels_provider_change() {
    let mut h = Harness::new(PROFILES[0].0, PROFILES[0].1);
    let (mut model, bay) = fixture(&mut h);
    let (upper, _) = destination(&mut model, h.view, "Upper plan", 4.0);
    load(&mut h, model, &bay.walls);
    let before = h.app.editor.document.model().clone();
    let scene = h.app.editor.scene.clone();
    let history = h.app.editor.document.history_stats();
    let mut draft = LevelDraft::begin(&h.app).unwrap();
    draft.choose(&h.app, upper);
    assert!(draft.preview.is_ok());
    let directory =
        std::env::var_os("OPENSTRUCTURE_WALL_TEST_PLUGIN").expect("installed guest directory");
    h.app.editor.host.unload(os_walls::PLUGIN_ID).unwrap();
    h.app
        .editor
        .host
        .load_wasm_directory(
            std::path::Path::new(&directory),
            [
                os_plugin_api::Permission::ModelRead,
                os_plugin_api::Permission::ModelWrite,
                os_plugin_api::Permission::UiTool,
            ]
            .into(),
        )
        .unwrap();
    assert!(h.app.editor.host.worker_supported(os_walls::PLUGIN_ID));
    assert!(LevelDraft::begin(&h.app).is_err());
    assert!(draft.commit(&mut h.app).is_err());
    assert_eq!(h.app.editor.document.model(), &before);
    assert_eq!(h.app.editor.scene, scene);
    assert_eq!(h.app.editor.document.history_stats(), history);
}

#[test]
fn aligned_level_copy_mixed_straight_and_major_arc_keeps_window_and_lock_both_dpis() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let (door, window, _) =
            install_transform_openings(&mut h, WindowPanePosition::RightFace, false);
        let mut model = h.app.editor.document.model().clone();
        let path = WallPath::CircularArc {
            center: Point2::new(4.0, 0.5),
            radius: 1.75,
            start_angle_rad: 0.42,
            signed_sweep_rad: -1.5 * std::f64::consts::PI,
        };
        let mut params = model.walls[&h.wall].parameters.clone();
        params.path = path;
        let arc = Wall::new(os_walls::WALL_TYPE, params);
        let arc_id = arc.id();
        model.walls.insert(arc_id, arc);
        let lock = OpeningClearance {
            end: os_model::ClearanceEnd::End,
            distance: 0.625,
        };
        let opening = &mut model.openings.get_mut(&window).unwrap().parameters;
        opening.host = arc_id;
        opening.width_override = Some(0.875);
        opening.offset = lock.offset(path.length(), 0.875).unwrap();
        model.opening_clearances.insert(window, lock);
        let (upper, level) = destination(&mut model, h.view, "Upper plan", 4.0);
        let (overlapping, _) = destination(&mut model, h.view, "Overlap plan", 2.0);
        let dest_plan = model
            .views
            .get_mut(&upper)
            .unwrap()
            .parameters
            .plan
            .as_mut()
            .unwrap();
        dest_plan.basis.rotation = -0.63;
        dest_plan.basis.origin = Point2::new(3.25, -1.5);
        let selection = BTreeSet::from([h.wall, arc_id]);
        load(&mut h, model, &selection);
        h.app.plans.split = true;
        h.frame(vec![]);
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        let revision = h.app.editor.document.revision();
        let scene = h.app.editor.scene.clone();

        // Isolate the arc so the existing straight wall cannot cause this failure.
        h.app.select(Some(arc_id));
        let mut blocked = LevelDraft::begin(&h.app).unwrap();
        blocked.choose(&h.app, overlapping);
        assert!(
            matches!(blocked.preview, Err(error) if error.to_string().contains("overlaps wall"))
        );
        assert_eq!(h.app.editor.document.history_stats(), history);
        h.app.selected_ids = selection.clone();

        click(&mut h, "Copy to level…");
        choose_upper(&mut h);
        h.app
            .plans
            .wall_level_copy
            .as_ref()
            .unwrap()
            .preview
            .as_ref()
            .unwrap_or_else(|error| panic!("Upper plan preview: {error}"));
        assert_eq!(h.app.plans.active, Some(h.view));
        assert_eq!(h.app.selected_ids, selection);
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.revision(), revision);
        assert_eq!(h.app.editor.document.history_stats(), history);
        assert_eq!(h.app.editor.scene, scene);

        click(&mut h, "Apply copy to level");
        h.settle();
        assert!(!h.app.status_error, "{}", h.app.status);
        assert_eq!(h.app.plans.active, Some(upper));
        assert_eq!(h.app.active_level, level);
        let after = h.app.editor.document.model();
        let copies = copied_walls(&before, after);
        assert_eq!(copies.len(), 2);
        assert_eq!(h.app.selected_ids, copies);
        let arc_copy = *copies
            .iter()
            .find(|id| after.walls[id].parameters.path == path)
            .expect("destination retained the literal clockwise major arc");
        for source in selection {
            let mut expected = before.walls[&source].parameters.clone();
            expected.level = level;
            assert!(
                copies
                    .iter()
                    .any(|id| after.walls[id].parameters == expected)
            );
            assert_eq!(after.walls[&source], before.walls[&source]);
        }
        let mut on_arc = after
            .openings
            .values()
            .filter(|o| o.parameters.host == arc_copy);
        let copy = on_arc.next().expect("window copied to the destination arc");
        assert!(on_arc.next().is_none());
        assert_ne!(copy.id(), window);
        let mut expected = before.openings[&window].parameters.clone();
        assert!(expected.type_id().is_some());
        expected.host = arc_copy;
        near_opening_params(&copy.parameters, &expected);
        assert_eq!(after.openings[&window], before.openings[&window]);
        assert_eq!(after.opening_clearances[&window], lock);
        assert_eq!(after.opening_clearances[&copy.id()], lock);
        assert!(h.app.editor.scene.contains_key(&copy.id()));
        assert!(!after.element_lifecycles.contains_key(&copy.id()));
        let straight_copy = copies.iter().copied().find(|id| *id != arc_copy).unwrap();
        let door_copy = after
            .openings
            .values()
            .find(|opening| opening.parameters.host == straight_copy)
            .expect("door copied to the destination straight wall");
        assert_eq!(
            door_copy.parameters.definition,
            before.openings[&door].parameters.definition
        );
        assert!(!after.element_lifecycles.contains_key(&door_copy.id()));
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );

        h.app.history(false);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.scene, scene);
    }
}

#[test]
fn aligned_level_move_modal_preserves_joined_assembly_and_undo_both_dpis() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let (mut model, bay) = fixture(&mut h);
        let (upper, level) = destination(&mut model, h.view, "Upper plan", 4.);
        let (_, blocked) = destination(&mut model, h.view, "Occupied", 8.);
        let source = model.walls[&h.wall].parameters.level;
        model
            .walls
            .get_mut(&h.wall)
            .unwrap()
            .header
            .relationships
            .insert("level".into(), vec![source]);
        let settings = model
            .views
            .get_mut(&upper)
            .unwrap()
            .parameters
            .plan
            .as_mut()
            .unwrap();
        settings.basis.rotation = 0.47;
        settings.basis.origin = Point2::new(3., -2.);
        if scale > 1.0 {
            settings.crop = Some(os_model::PlanViewCrop {
                min: Point2::new(-10., -10.),
                max: Point2::new(10., 10.),
            });
            settings.annotation_crop = Some(os_model::PlanViewCrop {
                min: Point2::new(-12., -12.),
                max: Point2::new(12., 12.),
            });
        }
        let alternate = os_model::View::new(
            "core.view",
            os_model::ViewParams::floor_plan("Alternate", source),
        );
        let mut duplicate = model.opening_tags[&bay.tags[0]].parameters.clone();
        duplicate.view = alternate.id();
        let alternate_id = alternate.id();
        model.views.insert(alternate_id, alternate);
        let other = OpeningTag::new("core.opening_tag", duplicate);
        let other_id = other.id();
        model.opening_tags.insert(other_id, other);
        model
            .opening_tags
            .get_mut(&bay.tags[0])
            .unwrap()
            .header
            .properties
            .insert("note".into(), serde_json::json!("Retain me"));
        let relationships = &mut model
            .opening_tags
            .get_mut(&bay.tags[0])
            .unwrap()
            .header
            .relationships;
        relationships.insert("view".into(), vec![h.view, source]);
        relationships.insert("other".into(), vec![h.view]);
        let mut blocker = model.walls[&h.wall].parameters.clone();
        blocker.level = blocked;
        blocker.path = WallPath::Straight {
            start: Point2::new(-0.3, 0.),
            end: Point2::new(0.3, 0.),
        };
        let blocker = os_model::Wall::new(os_walls::WALL_TYPE, blocker);
        model.walls.insert(blocker.id(), blocker);
        load(&mut h, model.clone(), &bay.walls);
        click(&mut h, "Move to level\u{2026}");
        choose_upper(&mut h);
        let preview = &h.app.plans.wall_level_copy.as_ref().unwrap().preview;
        assert!(
            preview
                .as_ref()
                .err()
                .unwrap()
                .to_string()
                .contains("tag in another view")
        );
        click(&mut h, "Cancel move to level");
        model.opening_tags.remove(&other_id);
        let dimension = model.dimensions.get_mut(&bay.dimension).unwrap();
        dimension
            .header
            .properties
            .insert("note".into(), serde_json::json!("dimension metadata"));
        dimension
            .header
            .relationships
            .insert("view".into(), vec![h.view, alternate_id]);
        dimension
            .header
            .relationships
            .insert("other".into(), vec![h.view]);
        dimension.parameters.first = DimensionReference::OpeningJamb {
            opening: bay.openings[0],
            jamb: os_model::DimensionJamb::Start,
        };

        model.room_tags.remove(&bay.room_tag);
        model.rooms.remove(&bay.room);
        for (foreign, message) in [
            (true, "dimension in another view"),
            (false, "every dimension witness"),
        ] {
            let mut rejected = model.clone();
            let params = &mut rejected
                .dimensions
                .get_mut(&bay.dimension)
                .unwrap()
                .parameters;
            if foreign {
                params.view = alternate_id;
            } else {
                params.layout = DimensionLayout::Chain;
                params.additional.push(DimensionReference::WallEndpoint {
                    wall: bay.snap_wall,
                    endpoint: DimensionEndpoint::End,
                });
            }
            load(&mut h, rejected.clone(), &bay.walls);
            let before_scene = h.app.editor.scene.clone();
            click(&mut h, "Move to level\u{2026}");
            choose_upper(&mut h);
            let error = h
                .app
                .plans
                .wall_level_copy
                .as_ref()
                .unwrap()
                .preview
                .as_ref()
                .err()
                .unwrap()
                .to_string();
            assert!(error.contains(message), "{error}");
            assert_eq!(h.app.editor.document.model(), &rejected);
            assert_eq!(h.app.editor.scene, before_scene);
            assert_eq!(h.app.editor.document.history_stats().undo_entries, 0);
            click(&mut h, "Cancel move to level");
        }
        load(&mut h, model.clone(), &bay.walls);
        let check_annotations = |editor: &Editor, owner: Id, empty: Id| {
            let drawing = editor.native_drawing(owner).unwrap();
            let context = editor.native_plan_context(owner).unwrap();
            let dims = drawing.dimensions(context).unwrap();
            assert_eq!(dims.len(), 1);
            assert_eq!(dims[0].entity, bay.dimension);
            assert!(dims[0].diagnostic.is_none());
            let params = &model.dimensions[&bay.dimension].parameters;
            let p = editor
                .document
                .model()
                .resolve_opening(&model.openings[&bay.openings[0]].parameters)
                .unwrap();
            let host = &model.walls[&p.host].parameters;
            near(
                dims[0].witness_start,
                context
                    .basis
                    .world_to_plane(host.path.point(p.offset))
                    .unwrap(),
            );
            near(
                dims[0].orphan_hint,
                context.basis.world_to_plane(params.orphan_hint).unwrap(),
            );
            let tags = drawing.opening_tags(context).unwrap();
            assert_eq!(tags.len(), bay.tags.len());
            for id in bay.tags {
                let tag = tags.iter().find(|t| t.entity == id).unwrap();
                let params = &model.opening_tags[&id].parameters;
                assert_eq!(tag.view, owner);
                assert_eq!(tag.opening, params.opening);
                assert_eq!(
                    tag.anchor,
                    context.basis.world_to_plane(params.position).unwrap()
                );
                assert!(tag.diagnostic.is_none() && tag.leader_source.is_some());
            }
            let drawing = editor.native_drawing(empty).unwrap();
            assert!(
                drawing
                    .dimensions(editor.native_plan_context(empty).unwrap())
                    .unwrap()
                    .is_empty()
            );
            assert!(
                drawing
                    .opening_tags(editor.native_plan_context(empty).unwrap())
                    .unwrap()
                    .is_empty()
            );
        };
        check_annotations(&h.app.editor, h.view, upper);
        let scene = h.app.editor.scene.clone();
        click(&mut h, "Move to level\u{2026}");
        click(&mut h, "Choose floor plan");
        click(&mut h, "Occupied \u{00b7} Occupied level");
        let error = h
            .app
            .plans
            .wall_level_copy
            .as_ref()
            .unwrap()
            .preview
            .as_ref()
            .err()
            .unwrap()
            .to_string();
        assert!(error.contains("overlap"), "{error}");
        assert_eq!(h.app.editor.document.model(), &model);
        assert_eq!(h.app.editor.scene, scene);
        click(&mut h, "Occupied \u{00b7} Occupied level");
        click(&mut h, "Upper plan \u{00b7} Upper plan level");
        assert!(
            h.app
                .plans
                .wall_level_copy
                .as_ref()
                .unwrap()
                .preview
                .is_ok()
        );
        let label = model.opening_tags[&bay.tags[0]].parameters.label(&model).0;
        // The canvas also paints the source tag. Inspect only the modal's preview pass.
        let modal_text: Vec<_> = h
            .output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(t) => Some(t.galley.job.text.as_str()),
                _ => None,
            })
            .skip_while(|text| *text != "Move walls to level")
            .take_while(|text| !text.starts_with("Destination preview"))
            .collect();
        // The cropped paper pass emits one text shape per glyph.
        let modal_labels = modal_text.concat();
        assert!(modal_labels.contains(&label), "{modal_text:?}");
        let source_drawing = h.app.editor.native_drawing(h.view).unwrap();
        let dimension_label = source_drawing
            .dimensions(h.app.editor.native_plan_context(h.view).unwrap())
            .unwrap()[0]
            .label();
        assert!(modal_labels.contains(&dimension_label), "{modal_text:?}");
        check_annotations(&h.app.editor, h.view, upper);
        click(&mut h, "Apply move to level");
        h.settle();
        let mut expected = model.clone();
        let dimension = expected.dimensions.get_mut(&bay.dimension).unwrap();
        dimension.parameters.view = upper;
        dimension.header.relationships.get_mut("view").unwrap()[0] = upper;
        for tag in bay.tags {
            expected.opening_tags.get_mut(&tag).unwrap().parameters.view = upper;
        }
        expected
            .opening_tags
            .get_mut(&bay.tags[0])
            .unwrap()
            .header
            .relationships
            .get_mut("view")
            .unwrap()[0] = upper;
        check_annotations(&h.app.editor, upper, h.view);
        for id in &bay.walls {
            expected.walls.get_mut(id).unwrap().parameters.level = level;
        }
        expected
            .walls
            .get_mut(&h.wall)
            .unwrap()
            .header
            .relationships
            .insert("level".into(), vec![level]);
        assert_eq!(h.app.editor.document.model(), &expected);
        assert_eq!(h.app.selected_ids, bay.walls);
        assert_eq!(h.app.plans.active, Some(upper));
        for id in bay.walls.iter().chain(&bay.openings) {
            let old = &scene[id].vertices;
            let new = &h.app.editor.scene[id].vertices;
            assert_eq!(old.len(), new.len());
            assert!(
                old.iter()
                    .zip(new)
                    .all(|(a, b)| (b.z - a.z - 4.).abs() < 1e-8)
            );
        }
        assert_eq!(h.app.editor.document.history_stats().undo_entries, 1);
        h.app.history(false);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &model);
        check_annotations(&h.app.editor, h.view, upper);
        assert_eq!(h.app.editor.scene, scene);
        h.app.history(true);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &expected);
        check_annotations(&h.app.editor, upper, h.view);
    }
}

#[test]
fn opening_alignment_copy_rebinds_wall_face_and_preserves_grid_on_level_transfer() {
    use crate::plan_workspace::wall_set_copy::Identities;
    use os_model::{AlignmentTarget, Grid, GridParams, OpeningAlignment, OpeningAnchor};
    let mut h = Harness::new(PROFILES[0].0, PROFILES[0].1);
    let (id, _) = add_endpoint_opening(&mut h, OpeningKind::Window, true);
    let mut model = h.app.editor.document.model().clone();
    let host = &model.walls[&h.wall].parameters;
    let building = model.levels[&host.level].parameters.building;
    let path = host.path;
    let axis = model.openings[&id].parameters.offset + host.thickness * 0.5;
    let reference = add_wall(
        &mut model,
        h.wall,
        path.offset_point(axis, 2.),
        path.offset_point(axis, 4.),
    );
    let lock = OpeningAlignment {
        anchor: OpeningAnchor::Start,
        reference,
        target: AlignmentTarget::LeftFace,
    };
    model.opening_clearances.insert(id, lock.clearance());
    model.validate().unwrap();
    let delta = Point2::new(10., 10.);
    let partial = Identities::new(&model, &[h.wall].into(), h.view).unwrap();
    assert!(partial.candidate(&model, delta).is_err());
    let full = Identities::new(&model, &[h.wall, reference].into(), h.view).unwrap();
    let after = full.candidate(&model, delta).unwrap().model;
    let copied = after
        .openings
        .values()
        .find(|o| o.parameters.host == full.walls[&h.wall])
        .unwrap();
    assert_eq!(after.opening_clearances[&id], lock.clearance());
    assert_eq!(
        after.opening_clearances[&copied.id()].alignment(),
        Some(full.walls[&reference])
    );
    let station = model.openings[&id].parameters.offset;
    let grid = Grid::new(
        "core.grid",
        GridParams {
            name: "Datum".into(),
            building,
            start: path.offset_point(station, -1.),
            end: path.offset_point(station, 1.),
        },
    );
    let lock = OpeningAlignment {
        reference: grid.id(),
        target: AlignmentTarget::Grid,
        ..lock
    };
    model.grids.insert(grid.id(), grid);
    model.opening_clearances.insert(id, lock.clearance());
    let (upper, level) = destination(&mut model, h.view, "Upper", 4.);
    model.validate().unwrap();
    let source = [h.wall].into();
    assert!(
        Identities::new(&model, &source, h.view)
            .unwrap()
            .candidate(&model, delta)
            .is_err()
    );
    let ids = Identities::for_level_copy(&model, &source, h.view).unwrap();
    let mut after = ids
        .candidate_on_level(&model, level, upper, false, false)
        .unwrap()
        .model;
    let copy = after
        .openings
        .values()
        .find(|o| o.parameters.host == ids.walls[&h.wall])
        .unwrap()
        .id();
    assert_eq!(after.opening_clearances[&copy], lock.clearance());
    let before = after.clone();
    let grid = &mut after.grids.get_mut(&lock.reference).unwrap().parameters;
    grid.start = path.offset_point(station + 0.25, -1.);
    grid.end = path.offset_point(station + 0.25, 1.);
    assert_eq!(
        after.settle_opening_clearances(&before).unwrap(),
        [id, copy].into()
    );
    after.validate().unwrap();
    for opening in [id, copy] {
        assert!((after.openings[&opening].parameters.offset - station - 0.25).abs() < 1e-8);
    }
}

#[test]
fn aligned_copy_annotation_budget_counts_entities_and_preserves_clearance_semantics() {
    use crate::plan_workspace::wall_set_copy::Identities;
    let mut h = Harness::new(PROFILES[0].0, PROFILES[0].1);
    let (mut model, bay) = fixture(&mut h);
    let params = model.dimensions[&bay.dimension].parameters.clone();
    let add = |model: &mut Model| {
        let d = Dimension::new("core.dimension", params.clone());
        model.dimensions.insert(d.id(), d);
    };
    let other = bay.openings.len() + bay.joins.len() + bay.tags.len();
    while model.dimensions.len() + other < 4096 {
        add(&mut model);
    }
    assert_eq!(model.opening_clearances.len(), 2);
    assert!(Identities::for_level_copy(&model, &bay.walls, h.view).is_ok());
    add(&mut model);
    assert!(Identities::for_level_copy(&model, &bay.walls, h.view).is_err());
}

fn linked_ceiling_fixture(model: &mut Model, h: &Harness, bay: &Bay, level: Id) -> (Id, Id, Id) {
    model.element_lifecycles.remove(&h.wall);
    let source_level = model.walls[&h.wall].parameters.level;
    let hole = vec![
        Point2::new(-0.5, 0.5),
        Point2::new(0., 0.5),
        Point2::new(0., 1.),
        Point2::new(-0.5, 1.),
    ];
    let mut ceiling = os_model::Ceiling::new(
        "core.ceiling",
        os_model::CeilingParams {
            name: "Source ceiling".into(),
            level: source_level,
            material: model.walls[&h.wall].parameters.material,
            boundary_room: Some(bay.room),
            // The cached shell is wider than the actual linked room.
            boundary: vec![
                Point2::new(-2., 0.),
                Point2::new(2., 0.),
                Point2::new(2., 2.),
                Point2::new(-2., 2.),
            ],
            holes: vec![hole],
            thickness: 0.1,
            elevation_offset: 2.4,
        },
    );
    let ceiling_id = ceiling.id();
    ceiling
        .header
        .relationships
        .insert("room".into(), vec![bay.room]);
    ceiling
        .header
        .relationships
        .insert("level".into(), vec![source_level]);
    model.ceilings.insert(ceiling_id, ceiling);
    let latest = model.latest_phase().unwrap();
    model.element_lifecycles.insert(
        ceiling_id,
        os_model::ElementLifecycle {
            created_in: latest,
            demolished_in: None,
        },
    );
    let mut rcp = os_model::ViewParams::floor_plan("Upper ceiling plan", level);
    let mut settings = os_model::PlanSettings::reflected_ceiling();
    settings.target_phase = Some(latest);
    rcp.plan = Some(settings);
    let view = os_model::View::new("core.view", rcp);
    let rcp = view.id();
    model.views.insert(rcp, view);
    let material = model.walls[&h.wall].parameters.material;
    model
        .rooms
        .get_mut(&bay.room)
        .unwrap()
        .parameters
        .floor_material = material;
    model
        .room_tags
        .get_mut(&bay.room_tag)
        .unwrap()
        .header
        .relationships
        .insert("view".into(), vec![h.view]);
    model
        .room_tags
        .get_mut(&bay.room_tag)
        .unwrap()
        .header
        .relationships
        .insert("room".into(), vec![bay.room]);
    model
        .rooms
        .get_mut(&bay.room)
        .unwrap()
        .header
        .relationships
        .insert("tag".into(), vec![bay.room_tag]);
    (ceiling_id, rcp, source_level)
}

#[test]
fn aligned_level_copy_enclosed_rooms_phase_preview_and_history_both_dpis() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let (mut model, bay) = fixture(&mut h);
        let (upper, level) = destination(&mut model, h.view, "Upper plan", 4.);
        let settings = model
            .views
            .get_mut(&upper)
            .unwrap()
            .parameters
            .plan
            .as_mut()
            .unwrap();
        settings.basis.rotation = 0.41;
        settings.basis.origin = Point2::new(3., -2.);
        if scale > 1. {
            settings.crop = Some(os_model::PlanViewCrop {
                min: Point2::new(-12., -12.),
                max: Point2::new(12., 12.),
            });
            settings.annotation_crop = settings.crop;
        }
        load(&mut h, model.clone(), &bay.walls);
        click(&mut h, "Copy to level\u{2026}");
        choose_upper(&mut h);
        assert!(
            h.app
                .plans
                .wall_level_copy
                .as_ref()
                .unwrap()
                .preview
                .is_ok()
        );
        click(&mut h, "Include enclosed rooms");
        let error = h
            .app
            .plans
            .wall_level_copy
            .as_ref()
            .unwrap()
            .preview
            .as_ref()
            .err()
            .unwrap()
            .to_string();
        assert!(error.contains("Source room"), "{error}");
        assert_eq!(h.app.editor.document.model(), &model);
        click(&mut h, "Cancel copy to level");
        let (ceiling_id, rcp, _) = linked_ceiling_fixture(&mut model, &h, &bay, level);
        let mut invalid = model.clone();
        for p in &mut invalid
            .ceilings
            .get_mut(&ceiling_id)
            .unwrap()
            .parameters
            .holes[0]
        {
            p.x += 1.75;
        }
        h.app.editor.pending_geometry.insert(ceiling_id);
        load(&mut h, invalid.clone(), &bay.walls);
        click(&mut h, "Copy to level\u{2026}");
        choose_upper(&mut h);
        click(&mut h, "Include enclosed rooms");
        assert!(
            h.app
                .plans
                .wall_level_copy
                .as_ref()
                .unwrap()
                .preview
                .is_ok()
        );
        let invalid_scene = h.app.editor.scene.clone();
        click(&mut h, "Include room-linked ceilings");
        let error = h
            .app
            .plans
            .wall_level_copy
            .as_ref()
            .unwrap()
            .preview
            .as_ref()
            .err()
            .unwrap()
            .to_string();
        assert!(error.contains("holes cannot resolve"), "{error}");
        assert_eq!(h.app.editor.document.model(), &invalid);
        assert_eq!(h.app.editor.scene, invalid_scene);
        assert_eq!(h.app.editor.document.history_stats().undo_entries, 0);
        click(&mut h, "Cancel copy to level");
        h.app.editor.pending_geometry.insert(ceiling_id);
        load(&mut h, model.clone(), &bay.walls);
        let scene = h.app.editor.scene.clone();
        click(&mut h, "Copy to level\u{2026}");
        choose_upper(&mut h);
        click(&mut h, "Include enclosed rooms");
        if let Err(e) = &h.app.plans.wall_level_copy.as_ref().unwrap().preview {
            panic!("{e}");
        }
        let modal_text: Vec<_> = h
            .output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.galley.job.text.as_str()),
                _ => None,
            })
            .skip_while(|t| *t != "Copy walls to level")
            .take_while(|t| !t.starts_with("Destination preview"))
            .collect();
        let source_drawing = h.app.editor.native_drawing(h.view).unwrap();
        let room_tag_label = &source_drawing
            .room_tags(h.app.editor.native_plan_context(h.view).unwrap())
            .unwrap()[0]
            .label;
        assert!(
            modal_text.contains(&room_tag_label.as_str()),
            "{modal_text:?}"
        );
        assert!(h.output.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text=="1 enclosed room(s), 1 room tag(s)")));
        click(&mut h, "Include room-linked ceilings");
        if let Err(e) = &h.app.plans.wall_level_copy.as_ref().unwrap().preview {
            panic!("{e}");
        }
        assert!(h.output.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text=="1 room-linked ceiling(s)")));
        assert_eq!(h.app.editor.document.model(), &model);
        assert_eq!(h.app.editor.scene, scene);
        click(&mut h, "Apply copy to level");
        h.settle();
        let after = h.app.editor.document.model().clone();
        let room = after
            .rooms
            .values()
            .find(|r| r.parameters.level == level)
            .unwrap();
        let tag = after
            .room_tags
            .values()
            .find(|r| r.parameters.view == upper)
            .unwrap();
        assert_ne!(room.id(), bay.room);
        assert_ne!(tag.id(), bay.room_tag);
        let mut expected_room = model.rooms[&bay.room].clone();
        expected_room.header.id = room.id();
        expected_room
            .header
            .relationships
            .insert("tag".into(), vec![tag.id()]);
        expected_room.parameters.level = level;
        let mapped: Vec<_> = expected_room
            .parameters
            .boundary_signature
            .iter()
            .map(|(id, forward)| {
                let wall = after
                    .walls
                    .values()
                    .find(|w| {
                        w.parameters.level == level
                            && w.parameters.path
                                == model.walls[&id.host_id().unwrap()].parameters.path
                    })
                    .unwrap();
                (wall.id(), *forward)
            })
            .collect();
        expected_room.parameters.boundary_signature =
            os_geometry::rooms::FaceKey::from_signature(&mapped)
                .unwrap()
                .host_signature();
        assert_eq!(room, &expected_room);
        let mut expected_tag = model.room_tags[&bay.room_tag].clone();
        expected_tag.header.id = tag.id();
        expected_tag.parameters.room = room.id();
        expected_tag.parameters.view = upper;
        expected_tag
            .header
            .relationships
            .insert("room".into(), vec![room.id()]);
        expected_tag
            .header
            .relationships
            .insert("view".into(), vec![upper]);
        assert_eq!(tag, &expected_tag);
        assert_eq!(model.rooms[&bay.room], after.rooms[&bay.room]);
        assert_eq!(
            model.room_tags[&bay.room_tag],
            after.room_tags[&bay.room_tag]
        );
        assert_eq!(
            after.element_lifecycle(room.id()),
            model.element_lifecycle(bay.room)
        );
        assert_eq!(after.ceilings.len(), model.ceilings.len() + 1);
        assert_eq!(after.ceilings[&ceiling_id], model.ceilings[&ceiling_id]);
        let copied = after
            .ceilings
            .values()
            .find(|c| c.parameters.boundary_room == Some(room.id()))
            .unwrap();
        let mut expected = model.ceilings[&ceiling_id].clone();
        expected.header.id = copied.id();
        expected
            .header
            .relationships
            .insert("level".into(), vec![level]);
        expected
            .header
            .relationships
            .insert("room".into(), vec![room.id()]);
        expected.parameters.level = level;
        expected.parameters.boundary_room = Some(room.id());
        assert_eq!(&expected, copied);
        assert_eq!(
            after.element_lifecycle(copied.id()),
            model.element_lifecycle(ceiling_id)
        );
        let vertices = &h.app.editor.scene[&copied.id()].vertices;
        assert!((vertices.iter().map(|p| p.z).fold(f64::INFINITY, f64::min) - 6.4).abs() < 1e-9);
        assert!(
            (vertices
                .iter()
                .map(|p| p.z)
                .fold(f64::NEG_INFINITY, f64::max)
                - 6.5)
                .abs()
                < 1e-9
        );
        let reflected = h.app.editor.native_drawing(rcp).unwrap();
        let items = reflected
            .ceilings(h.app.editor.native_plan_context(rcp).unwrap())
            .unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].entity, copied.id());
        assert_eq!(items[0].holes.len(), 1);
        assert!((items[0].area_m2 - 3.75).abs() < 1e-9);
        assert_eq!(h.app.editor.scene[&ceiling_id], scene[&ceiling_id]);
        let ctx = h.app.editor.native_plan_context(upper).unwrap();
        let d = h.app.editor.native_drawing(upper).unwrap();
        let r = &d.rooms(ctx).unwrap()[0];
        assert_eq!(r.entity, room.id());
        assert!(r.diagnostic.is_none());
        assert!((r.area_m2 - 4.).abs() < 1e-9);
        let t = &d.room_tags(ctx).unwrap()[0];
        assert_eq!(t.entity, tag.id());
        assert!(t.diagnostic.is_none());
        assert_eq!(
            t.anchor,
            ctx.basis.world_to_plane(tag.parameters.position).unwrap()
        );
        assert_eq!(h.app.editor.document.history_stats().undo_entries, 1);
        h.app.history(false);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &model);
        assert_eq!(h.app.editor.scene, scene);
        h.app.history(true);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &after);
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("enclosed-room-copy.osb");
        h.app.editor.save(&path).unwrap();
        h.app.editor.open(&path).unwrap();
        assert_eq!(h.app.editor.document.model(), &after);
    }
}

#[test]
fn aligned_level_copy_enclosed_rooms_refuses_destination_conflicts() {
    use crate::plan_workspace::wall_set_copy::Identities;

    let mut h = Harness::new(PROFILES[0].0, PROFILES[0].1);
    let (mut model, bay) = fixture(&mut h);
    model.element_lifecycles.remove(&h.wall);
    let (upper, level) = destination(&mut model, h.view, "Upper plan", 4.);
    let draft = Identities::for_level_copy(&model, &bay.walls, h.view).unwrap();
    let partition = os_model::RoomSeparationLine::new(
        "core.room_separation_line",
        os_model::RoomSeparationLineParams {
            level,
            start: Point2::new(0.25, 0.),
            end: Point2::new(0.25, 2.),
        },
    );
    let partition_id = partition.id();
    model.room_separation_lines.insert(partition_id, partition);
    let error = draft
        .candidate_on_level(&model, level, upper, true, false)
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("Destination enclosure"), "{error}");
    assert!(
        draft
            .candidate_on_level(&model, level, upper, false, false)
            .is_ok()
    );
    model.room_separation_lines.remove(&partition_id);

    let boundary = [
        Point2::new(20., 0.),
        Point2::new(22., 0.),
        Point2::new(22., 2.),
        Point2::new(20., 2.),
    ];
    for (&start, &end) in boundary.iter().zip(boundary.iter().cycle().skip(1)) {
        let mut wall = model.walls[&h.wall].parameters.clone();
        wall.level = level;
        wall.path = WallPath::Straight { start, end };
        let wall = os_model::Wall::new(os_walls::WALL_TYPE, wall);
        model.walls.insert(wall.id(), wall);
    }
    let mut room = model.rooms[&bay.room].parameters.clone();
    room.level = level;
    room.seed = Point2::new(21., 1.);
    room.boundary_signature = derive_faces(&model.room_boundary_segments(level).unwrap())
        .unwrap()
        .assign_seed(room.seed)
        .unwrap()
        .key
        .host_signature();
    let duplicate = Room::new("core.room", room);
    model.rooms.insert(duplicate.id(), duplicate);
    let error = draft
        .candidate_on_level(&model, level, upper, true, false)
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("room number must be unique"), "{error}");
    assert!(
        draft
            .candidate_on_level(&model, level, upper, false, false)
            .is_ok()
    );
}

#[test]
fn aligned_level_move_enclosed_rooms_and_linked_ceilings_both_dpis() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let (mut model, bay) = fixture(&mut h);
        let (upper, level) = destination(&mut model, h.view, "Upper plan", 4.);
        model
            .views
            .get_mut(&upper)
            .unwrap()
            .parameters
            .plan
            .as_mut()
            .unwrap()
            .basis
            .rotation = 0.47;
        let (ceiling, rcp, source_level) = linked_ceiling_fixture(&mut model, &h, &bay, level);
        let mut line = os_model::RoomSeparationLine::new(
            "core.room_separation_line",
            os_model::RoomSeparationLineParams {
                level: source_level,
                start: Point2::new(0.25, 0.),
                end: Point2::new(0.25, 2.),
            },
        );
        let divider = line.id();
        line.header
            .relationships
            .insert("level".into(), vec![source_level]);
        line.header
            .properties
            .insert("note".into(), serde_json::json!("shared divider"));
        model.room_separation_lines.insert(divider, line);
        let lifecycle = model.element_lifecycle(h.wall);
        model.element_lifecycles.insert(divider, lifecycle.unwrap());
        let faces = derive_faces(&model.room_boundary_segments(source_level).unwrap()).unwrap();
        let left = &mut model.rooms.get_mut(&bay.room).unwrap().parameters;
        left.boundary_signature = faces.assign_seed(left.seed).unwrap().key.host_signature();
        let mut right = left.clone();
        right.seed = Point2::new(0.75, 1.);
        right.number = "102".into();
        right.boundary_signature = faces.assign_seed(right.seed).unwrap().key.host_signature();
        let right = Room::new("core.room", right);
        let adjacent = right.id();
        model.rooms.insert(adjacent, right);
        let draft = crate::plan_workspace::wall_set_copy::Identities::for_level_copy(
            &model, &bay.walls, h.view,
        )
        .unwrap();
        let copy = || {
            draft
                .candidate_on_level(&model, level, upper, true, true)
                .unwrap()
                .model
        };
        let copied = copy();
        assert_eq!(copied, copy());
        assert_eq!(copied.room_separation_lines.len(), 2);
        assert_eq!(
            copied.room_separation_lines[&divider],
            model.room_separation_lines[&divider]
        );
        let copied_line = copied
            .room_separation_lines
            .values()
            .find(|s| s.parameters.level == level)
            .unwrap();
        assert_eq!(
            copied_line.header.properties,
            model.room_separation_lines[&divider].header.properties
        );
        assert_eq!(copied_line.header.relationships["level"], [level]);
        assert_eq!(copied.element_lifecycle(copied_line.id()), lifecycle);
        let directions: Vec<_> = copied
            .rooms
            .values()
            .filter(|r| r.parameters.level == level)
            .map(|r| {
                r.parameters
                    .boundary_signature
                    .iter()
                    .find(|s| s.0.host_id() == Some(copied_line.id()))
                    .unwrap()
                    .1
            })
            .collect();
        assert_eq!(directions.len(), 2);
        assert_ne!(directions[0], directions[1]);
        model
            .rooms
            .get_mut(&bay.room)
            .unwrap()
            .header
            .relationships
            .insert("level".into(), vec![source_level]);
        let mut old_rcp = model.views[&rcp].parameters.clone();
        old_rcp.level = Some(source_level);
        let old_rcp = os_model::View::new("core.view", old_rcp);
        let source_rcp = old_rcp.id();
        model.views.insert(source_rcp, old_rcp);
        if scale == 1. {
            let mut partial = model.clone();
            let mut selection = bay.walls.clone();
            let left = &partial.rooms[&bay.room].parameters.boundary_signature;
            let right_only = partial.rooms[&adjacent]
                .parameters
                .boundary_signature
                .iter()
                .find(|side| !left.iter().any(|shared| shared.0 == side.0))
                .unwrap()
                .0
                .host_id()
                .unwrap();
            assert!(selection.remove(&right_only));
            partial
                .wall_joins
                .retain(|_, join| !join.parameters.members().contains(&right_only));
            let partial_copy = crate::plan_workspace::wall_set_copy::Identities::for_level_copy(
                &partial, &selection, h.view,
            )
            .unwrap()
            .candidate_on_level(&partial, level, upper, true, true)
            .unwrap()
            .model;
            assert_eq!(partial_copy.rooms.len(), partial.rooms.len() + 1);
            assert_eq!(partial_copy.rooms[&adjacent], partial.rooms[&adjacent]);
            h.app.editor.pending_geometry.insert(ceiling);
            load(&mut h, partial.clone(), &selection);
            click(&mut h, "Move to level\u{2026}");
            choose_upper(&mut h);
            click(&mut h, "Include enclosed rooms");
            assert!(
                matches!(&h.app.plans.wall_level_copy.as_ref().unwrap().preview, Err(e) if e.to_string().contains("entire authored room boundary"))
            );
            assert_eq!(h.app.editor.document.model(), &partial);
            click(&mut h, "Cancel move to level");
        }
        let mut foreign = model.clone();
        let other = os_model::View::new("core.view", model.views[&h.view].parameters.clone());
        let mut params = model.room_tags[&bay.room_tag].parameters.clone();
        params.view = other.id();
        foreign.views.insert(other.id(), other);
        let tag = os_model::RoomTag::new("core.room_tag", params);
        foreign.room_tags.insert(tag.id(), tag);
        h.app.editor.pending_geometry.insert(ceiling);
        load(&mut h, foreign.clone(), &bay.walls);
        click(&mut h, "Move to level\u{2026}");
        choose_upper(&mut h);
        click(&mut h, "Include enclosed rooms");
        assert!(
            matches!(&h.app.plans.wall_level_copy.as_ref().unwrap().preview, Err(e) if e.to_string().contains("room has a tag in another view"))
        );
        assert_eq!(h.app.editor.document.model(), &foreign);
        click(&mut h, "Cancel move to level");
        h.app.editor.pending_geometry.insert(ceiling);
        load(&mut h, model.clone(), &bay.walls);
        let scene = h.app.editor.scene.clone();
        click(&mut h, "Move to level\u{2026}");
        choose_upper(&mut h);
        assert!(
            matches!(&h.app.plans.wall_level_copy.as_ref().unwrap().preview, Err(e) if e.to_string().contains("authored room boundary"))
        );
        click(&mut h, "Include enclosed rooms");
        h.app
            .plans
            .wall_level_copy
            .as_ref()
            .unwrap()
            .preview
            .as_ref()
            .unwrap();
        assert!(h.output.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text=="1 room-linked ceiling(s)")));
        assert_eq!(h.app.editor.document.model(), &model);
        click(&mut h, "Apply move to level");
        h.settle();
        let after = h.app.editor.document.model().clone();
        assert_eq!(after.room_separation_lines.len(), 1);
        let mut moved_line = model.room_separation_lines[&divider].clone();
        moved_line.parameters.level = level;
        moved_line
            .header
            .relationships
            .insert("level".into(), vec![level]);
        assert_eq!(after.room_separation_lines[&divider], moved_line);
        assert_eq!(after.rooms[&adjacent].parameters.level, level);
        let mut room = model.rooms[&bay.room].clone();
        room.parameters.level = level;
        room.header
            .relationships
            .insert("level".into(), vec![level]);
        assert_eq!(after.rooms[&bay.room], room);
        let mut tag = model.room_tags[&bay.room_tag].clone();
        tag.parameters.view = upper;
        tag.header.relationships.insert("view".into(), vec![upper]);
        assert_eq!(after.room_tags[&bay.room_tag], tag);
        let mut expected = model.ceilings[&ceiling].clone();
        expected.parameters.level = level;
        expected
            .header
            .relationships
            .insert("level".into(), vec![level]);
        assert_eq!(after.ceilings[&ceiling], expected);
        assert_eq!(after.element_lifecycles, model.element_lifecycles);
        for (view, count) in [(rcp, 1), (source_rcp, 0)] {
            let drawing = h.app.editor.native_drawing(view).unwrap();
            let ceilings = drawing
                .ceilings(h.app.editor.native_plan_context(view).unwrap())
                .unwrap();
            assert_eq!(ceilings.len(), count);
            if let Some(item) = ceilings.first() {
                assert_eq!(item.entity, ceiling);
                assert!((item.area_m2 - 2.25).abs() < 1e-9);
            }
        }
        assert_ne!(h.app.editor.scene[&ceiling], scene[&ceiling]);
        assert_eq!(h.app.editor.document.history_stats().undo_entries, 1);
        h.app.history(false);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &model);
        assert_eq!(h.app.editor.scene, scene);
        h.app.history(true);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &after);
    }
}

#[test]
fn aligned_multi_level_copy_checks_cross_copy_overlap_and_history_both_dpis() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let (mut model, bay) = fixture(&mut h);
        let (upper, upper_level) = destination(&mut model, h.view, "Upper plan", 4.);
        let (high, high_level) = destination(&mut model, h.view, "High plan", 8.);
        destination(&mut model, h.view, "Near plan", 5.);
        load(&mut h, model.clone(), &bay.walls);
        let scene = h.app.editor.scene.clone();
        let history = h.app.editor.document.history_stats();
        click(&mut h, "Copy to level\u{2026}");
        choose_upper(&mut h);
        click(&mut h, "Additional destinations (0)");
        click(&mut h, "Near plan \u{b7} Near plan level");
        assert!(
            matches!(&h.app.plans.wall_level_copy.as_ref().unwrap().preview,Err(e) if e.to_string().contains("overlaps wall"))
        );
        assert_eq!(h.app.editor.document.model(), &model);
        assert_eq!(h.app.editor.scene, scene);
        assert_eq!(h.app.editor.document.history_stats(), history);
        click(&mut h, "Additional destinations (1)");
        click(&mut h, "Near plan \u{b7} Near plan level");
        click(&mut h, "Additional destinations (0)");
        click(&mut h, "High plan \u{b7} High plan level");
        h.app
            .plans
            .wall_level_copy
            .as_ref()
            .unwrap()
            .preview
            .as_ref()
            .unwrap();
        assert_eq!(h.app.editor.document.model(), &model);
        assert_eq!(h.app.editor.scene, scene);
        click(&mut h, "Preview Upper plan");
        click(&mut h, "Show High plan");
        assert!(h.output.shapes.iter().any(
            |s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.job.text=="Preview High plan")
        ));
        assert_eq!(h.app.editor.document.model(), &model);
        click(&mut h, "Apply copy to level");
        h.settle();
        let after = h.app.editor.document.model().clone();
        assert_eq!(after.walls.len(), model.walls.len() + 2 * bay.walls.len());
        assert_eq!(after.dimensions.len(), model.dimensions.len() + 2);
        assert_eq!(h.app.plans.active, Some(upper));
        assert_eq!(h.app.selected_ids.len(), bay.walls.len());
        assert!(
            h.app
                .selected_ids
                .iter()
                .all(|id| after.walls[id].parameters.level == upper_level)
        );
        for (view, level) in [(upper, upper_level), (high, high_level)] {
            let tags: Vec<_> = after
                .opening_tags
                .values()
                .filter(|t| t.parameters.view == view)
                .collect();
            assert_eq!(tags.len(), bay.tags.len());
            for tag in tags {
                assert!(!model.opening_tags.contains_key(&tag.id()));
                let host = after.openings[&tag.parameters.opening].parameters.host;
                assert_eq!(after.walls[&host].parameters.level, level);
            }
            let dim = after
                .dimensions
                .values()
                .find(|d| d.parameters.view == view)
                .unwrap();
            assert!(
                dim.parameters
                    .references()
                    .all(|r| after.walls[&r.entity()].parameters.level == level)
            );
        }
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        h.app.history(false);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &model);
        assert_eq!(h.app.editor.scene, scene);
        h.app.history(true);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &after);
    }
}

#[test]
fn assembly_clipboard_pastes_after_view_switch_and_rejects_stale_source_both_dpis() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let (mut model, bay) = fixture(&mut h);
        let (upper, upper_level) = destination(&mut model, h.view, "Upper plan", 4.);
        let (high, high_level) = destination(&mut model, h.view, "High plan", 8.);
        load(&mut h, model.clone(), &bay.walls);
        click(&mut h, "Copy assembly");
        assert_eq!(h.app.editor.document.model(), &model);
        let mut renamed = model.views[&high].parameters.clone();
        renamed.name = "Renamed destination".into();
        h.app
            .editor
            .command(
                "Rename unrelated plan",
                Command::UpdateView {
                    id: high,
                    parameters: renamed,
                },
            )
            .unwrap();
        h.settle();
        let mut first = None;
        for (view, level) in [(upper, upper_level), (high, high_level)] {
            h.app.focus_plan(Some(view));
            h.app.select(None);
            h.settle();
            let before = h.app.editor.document.model().clone();
            click(&mut h, "Paste aligned");
            h.app
                .plans
                .wall_level_copy
                .as_ref()
                .unwrap()
                .preview
                .as_ref()
                .unwrap();
            assert_eq!(h.app.editor.document.model(), &before);
            click(&mut h, "Apply paste");
            h.settle();
            let after = h.app.editor.document.model().clone();
            assert_eq!(h.app.selected_ids.len(), bay.walls.len());
            assert!(
                h.app
                    .selected_ids
                    .iter()
                    .all(|id| after.walls[id].parameters.level == level)
            );
            let dims: Vec<_> = after
                .dimensions
                .values()
                .filter(|d| d.parameters.view == view)
                .collect();
            assert_eq!(dims.len(), 1);
            assert!(
                dims[0]
                    .parameters
                    .references()
                    .all(|r| h.app.selected_ids.contains(&r.entity()))
            );
            let tags: Vec<_> = after
                .opening_tags
                .values()
                .filter(|t| t.parameters.view == view)
                .collect();
            assert_eq!(tags.len(), bay.tags.len());
            assert!(tags.iter().all(|t| {
                h.app
                    .selected_ids
                    .contains(&after.openings[&t.parameters.opening].parameters.host)
            }));
            if let Some(ids) = &first {
                assert!(h.app.selected_ids.is_disjoint(ids));
            }
            first = Some(h.app.selected_ids.clone());
            h.app.history(false);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &before);
            h.app.history(true);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &after);
        }
        let mut tag = model.opening_tags[&bay.tags[0]].parameters.clone();
        tag.position.x += 0.25;
        h.app
            .editor
            .command(
                "Edit source tag",
                Command::UpdateOpeningTag {
                    id: bay.tags[0],
                    parameters: tag,
                },
            )
            .unwrap();
        h.settle();
        let changed = h.app.editor.document.model().clone();
        click(&mut h, "Paste aligned");
        assert!(!h.app.wall_level_copy_active());
        assert!(
            h.app.status.contains("copy the assembly again"),
            "{}",
            h.app.status
        );
        assert_eq!(h.app.editor.document.model(), &changed);
        load(&mut h, changed, &bay.walls);
        assert!(h.app.plans.assembly_clipboard.is_none());
    }
}

#[test]
fn assembly_clipboard_canvas_shortcuts_respect_text_and_gestures_both_dpis() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let (mut model, bay) = fixture(&mut h);
        let (upper, _) = destination(&mut model, h.view, "Upper plan", 4.);
        load(&mut h, model.clone(), &bay.walls);
        let command = egui::Modifiers {
            command: true,
            ctrl: scale == 1.,
            mac_cmd: scale != 1.,
            ..Default::default()
        };
        let release = |key| egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: false,
            repeat: false,
            modifiers: command,
        };
        h.app.plans.group_name = "Clipboard field".into();
        h.frame(vec![]);
        click(&mut h, "Clipboard field");
        let canvas = h.app.plans.canvas_rect.unwrap().center();
        h.frame(vec![egui::Event::PointerMoved(canvas)]);
        h.frame_with_modifiers(vec![egui::Event::Copy], command);
        assert!(h.app.plans.assembly_clipboard.is_none());
        h.frame_with_modifiers(vec![egui::Event::Paste("typed".into())], command);
        assert!(h.app.plans.group_name.contains("typed"));
        h.frame_with_modifiers(vec![release(egui::Key::V)], command);
        h.ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
        h.app.begin_wall_set_copy();
        h.frame_with_modifiers(vec![egui::Event::Copy], command);
        assert!(h.app.plans.assembly_clipboard.is_none());
        h.frame(vec![escape()]);
        h.settle();
        h.frame_with_modifiers(vec![egui::Event::Copy], command);
        assert!(h.app.plans.assembly_clipboard.is_some(), "{}", h.app.status);
        h.frame_with_modifiers(vec![release(egui::Key::C)], command);
        h.frame_with_modifiers(vec![release(egui::Key::V)], command);
        assert!(h.app.plans.wall_set_move.is_some()); // positioned paste on source level
        h.frame(vec![escape()]);
        h.app.focus_plan(Some(upper));
        h.app.select(None);
        h.settle();
        let canvas = h.app.plans.canvas_rect.unwrap().center();
        h.frame(vec![egui::Event::PointerMoved(canvas)]);
        // No semantic event is emitted by egui-winit for empty OS text.
        h.frame_with_modifiers(vec![release(egui::Key::V)], command);
        assert!(h.app.wall_level_copy_active(), "{}", h.app.status);
        h.frame(vec![escape()]);
        h.settle();
        h.frame_with_modifiers(vec![egui::Event::PointerMoved(egui::pos2(2., 2.))], command);
        h.frame_with_modifiers(vec![egui::Event::PointerMoved(canvas)], command);
        h.frame_with_modifiers(
            vec![egui::Event::Paste("unrelated OS text".into())],
            command,
        );
        assert!(h.app.wall_level_copy_active());
        h.frame_with_modifiers(vec![egui::Event::Paste("repeat".into())], command);
        assert!(h.app.wall_level_copy_active());
        // Cancel before V comes up. Its release still belongs to the first paste.
        h.frame_with_modifiers(vec![escape()], command);
        h.frame_with_modifiers(vec![], command);
        h.frame_with_modifiers(vec![release(egui::Key::V)], command);
        assert!(!h.app.wall_level_copy_active());
        assert_eq!(h.app.editor.document.model(), &model);
        h.frame(vec![]);
        let mut params = model.walls[&h.wall].parameters.clone();
        params.name.push_str(" edited");
        h.app
            .editor
            .command(
                "Edit source",
                Command::UpdateWall {
                    id: h.wall,
                    parameters: params,
                },
            )
            .unwrap();
        h.settle();
        h.frame_with_modifiers(vec![release(egui::Key::V)], command);
        assert!(!h.app.wall_level_copy_active());
        assert!(
            h.app.status.contains("copy the assembly again"),
            "{}",
            h.app.status
        );
    }
}

#[test]
fn clipboard_positioned_paste_in_cropped_alternate_plan_both_dpis() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let (mut model, bay) = fixture(&mut h);
        let source = h.view;
        let mut params = model.views[&source].parameters.clone();
        params.name = "Positioned paste".into();
        let settings = params.plan.as_mut().unwrap();
        settings.basis.rotation = 0.18;
        settings.target_phase = model.existing_phase();
        settings.crop = Some(os_model::PlanViewCrop {
            min: Point2::new(3., -4.),
            max: Point2::new(14., 6.),
        });
        if scale > 1. {
            settings.annotation_crop = settings.crop;
        }
        let view = os_model::View::new("core.view", params);
        let dest = view.id();
        model.views.insert(dest, view);
        let dim = model.dimensions.get_mut(&bay.dimension).unwrap();
        dim.header.relationships.insert("view".into(), vec![source]);
        dim.parameters.layout = DimensionLayout::Chain;
        dim.parameters.additional.push(dim.parameters.second);
        dim.parameters.second = DimensionReference::OpeningJamb {
            opening: bay.openings[0],
            jamb: os_model::DimensionJamb::Start,
        };
        let mut foreign = dim.parameters.clone();
        foreign.view = dest;
        let foreign = Dimension::new("core.dimension", foreign);
        let mut partial = dim.parameters.clone();
        partial.additional[0] = DimensionReference::WallEndpoint {
            wall: bay.snap_wall,
            endpoint: DimensionEndpoint::End,
        };
        let partial = Dimension::new("core.dimension", partial);
        model.dimensions.insert(foreign.id(), foreign);
        model.dimensions.insert(partial.id(), partial);
        for tag in &bay.tags {
            model
                .opening_tags
                .get_mut(tag)
                .unwrap()
                .header
                .relationships
                .insert("view".into(), vec![source]);
        }
        load(&mut h, model.clone(), &bay.walls);
        click(&mut h, "Copy assembly");
        h.app.focus_plan(Some(dest));
        h.view = dest;
        h.app.select(None);
        h.settle();
        let ctx = h.app.editor.native_plan_context(dest).unwrap();
        let drawing = h.app.editor.native_drawing(dest).unwrap();
        assert!(
            drawing
                .items(ctx)
                .unwrap()
                .iter()
                .all(|i| !bay.walls.contains(&i.entity))
        );
        let camera = h.app.plans.cameras.get_mut(&dest).unwrap();
        camera.center = Point2::new(8., 1.);
        camera.pixels_per_metre = 22.;
        h.frame(vec![]);
        let base = h.point(ctx.basis.plane_to_world(Point2::new(5., 1.)).unwrap());
        let place = h.point(ctx.basis.plane_to_world(Point2::new(11., 1.)).unwrap());
        let scene = h.app.editor.scene.clone();
        let history = h.app.editor.document.history_stats();
        for (length, cancel) in [("6", true), ("0.05", false), ("6", false)] {
            click(&mut h, "Paste at point");
            assert!(h.app.plans.wall_set_move.is_some(), "{}", h.app.status);
            h.click(base);
            let draft = h.app.plans.wall_set_move.as_mut().unwrap();
            assert!(draft.gesture.start.is_some());
            draft.gesture.length = length.into();
            draft.gesture.angle_degrees = "0".into();
            h.frame(vec![egui::Event::PointerMoved(place)]);
            assert_eq!(h.app.editor.document.model(), &model);
            assert_eq!(h.app.editor.scene, scene);
            assert_eq!(h.app.editor.document.history_stats(), history);
            if cancel {
                h.frame(vec![escape()]);
            } else {
                h.click(place);
            }
            h.settle();
            if length == "0.05" {
                assert!(
                    h.app.status.contains("overlap")
                        || h.app.status.contains("ambiguous third wall"),
                    "{}",
                    h.app.status
                );
                assert_eq!(h.app.editor.document.model(), &model);
            }
        }
        let after = h.app.editor.document.model().clone();
        assert_eq!(after.walls.len(), model.walls.len() + bay.walls.len());
        assert_eq!(after.dimensions.len(), model.dimensions.len() + 1);
        for (id, dim) in &model.dimensions {
            assert_eq!(after.dimensions[id], *dim);
        }
        let copied = after
            .dimensions
            .values()
            .find(|d| !model.dimensions.contains_key(&d.id()))
            .unwrap();
        let original = &model.dimensions[&bay.dimension].parameters;
        assert_eq!(copied.parameters.view, dest);
        assert_eq!(copied.header.relationships["view"], [dest]);
        assert_eq!(copied.parameters.layout, original.layout);
        assert_eq!(copied.parameters.offset_m, original.offset_m);
        assert_eq!(
            copied.parameters.baseline_spacing_m,
            original.baseline_spacing_m
        );
        assert_eq!(copied.parameters.references().count(), 3);
        let level = after.walls[&h.wall].parameters.level;

        assert_eq!(after.rooms, model.rooms);
        let delta = Point2::new(6. * ctx.basis.rotation.cos(), 6. * ctx.basis.rotation.sin());
        let shifted = |p: Point2| Point2::new(p.x + delta.x, p.y + delta.y);
        near(copied.parameters.orphan_hint, shifted(original.orphan_hint));
        for (old, new) in original.references().zip(copied.parameters.references()) {
            assert_ne!(old.entity(), new.entity());
            near(
                new.resolve(&after, level).unwrap(),
                shifted(old.resolve(&model, level).unwrap()),
            );
        }
        let context = h.app.editor.native_plan_context(dest).unwrap();
        let full = h.app.editor.native_drawing(dest).unwrap();
        let sources = full
            .items(context)
            .unwrap()
            .iter()
            .map(|i| i.entity)
            .chain(
                full.provider_lines(context)
                    .unwrap()
                    .iter()
                    .map(|line| line.entity),
            )
            .collect();
        let selective = crate::plan::positioned_dimension_drawing(
            &after,
            context,
            std::iter::once(copied.id()),
            &sources,
        )
        .unwrap();
        let expected = full
            .dimensions(context)
            .unwrap()
            .iter()
            .find(|d| d.entity == copied.id())
            .unwrap();
        assert_eq!(
            selective.dimensions(context).unwrap(),
            std::slice::from_ref(expected)
        );
        for id in &bay.tags {
            let source_tag = &model.opening_tags[id];
            let pasted = after
                .opening_tags
                .values()
                .find(|tag| {
                    tag.parameters.view == dest
                        && tag.parameters.label_preset == source_tag.parameters.label_preset
                })
                .unwrap();
            assert_eq!(pasted.header.relationships["view"], [dest]);
            near(
                pasted.parameters.position,
                Point2::new(
                    source_tag.parameters.position.x + delta.x,
                    source_tag.parameters.position.y + delta.y,
                ),
            );
            assert_eq!(after.opening_tags[id], *source_tag);
            assert!(
                h.app
                    .selected_ids
                    .contains(&after.openings[&pasted.parameters.opening].parameters.host)
            );
        }
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        click(&mut h, "Paste at point");
        assert!(h.app.plans.wall_set_move.is_some(), "{}", h.app.status);
        let repeated = h.app.plans.wall_set_move.as_ref().unwrap().copied_ids();
        assert_eq!(repeated.len(), bay.walls.len());
        assert!(repeated.is_disjoint(&h.app.selected_ids));
        h.frame(vec![escape()]);
        h.app.history(false);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &model);
        assert_eq!(h.app.editor.scene, scene);
        h.app.history(true);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &after);
        h.app.focus_plan(Some(source));
        h.view = source;
        h.app.select(None);
        h.settle();
        click(&mut h, "Paste at point");
        let base = h.app.plans.canvas_rect.unwrap().center();
        h.click(base);
        let d = h.app.plans.wall_set_move.as_mut().unwrap();
        d.gesture.length = "7".into();
        d.gesture.angle_degrees = "90".into();
        h.click(base + egui::vec2(0., -20.));
        h.settle();
        let same = h.app.editor.document.model();
        assert_eq!(
            same.dimensions.len(),
            after.dimensions.len() + 1,
            "{}",
            h.app.status
        );
        assert_eq!(
            same.dimensions
                .values()
                .find(|d| !after.dimensions.contains_key(&d.id()))
                .unwrap()
                .parameters
                .view,
            source
        );
        click(&mut h, "Paste at point");
        assert!(h.app.plans.wall_set_move.is_some(), "{}", h.app.status);
        h.frame(vec![escape()]);
        let mut changed = original.clone();
        changed.offset_m += 0.15;
        h.app
            .editor
            .command(
                "Edit original dimension",
                Command::UpdateDimension {
                    id: bay.dimension,
                    parameters: changed,
                },
            )
            .unwrap();
        h.settle();
        click(&mut h, "Paste at point");
        assert!(h.app.plans.wall_set_move.is_none());
        assert!(
            h.app.status.contains("copy the assembly again"),
            "{}",
            h.app.status
        );
    }
}
