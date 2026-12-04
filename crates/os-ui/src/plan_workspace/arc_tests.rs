use super::*;

#[test]
fn room_enclosed_by_a_wall_arc_and_separators_places_at_both_dpis() {
    use os_model::{RoomSeparationLine, RoomSeparationLineParams, WallPath};
    use os_storage::{StorageBackend, ZipJsonStorage};
    for (size, scale) in PROFILES {
        for sweep in [std::f64::consts::PI, -std::f64::consts::PI] {
            let mut h = Harness::new(size, scale);
            let (door, window, _) =
                install_transform_openings(&mut h, os_model::WindowPanePosition::Center, false);
            let mut model = h.app.editor.document.model().clone();
            let wall = &mut model.walls.get_mut(&h.wall).unwrap().parameters;
            let radius = 1.2;
            let arc = WallPath::CircularArc {
                center: Point2::default(),
                radius,
                start_angle_rad: -sweep / 2.,
                signed_sweep_rad: sweep,
            };
            wall.path = arc;
            let level = wall.level;
            for [start, end] in [
                [arc.start(), Point2::default()],
                [Point2::default(), arc.end()],
            ] {
                let line = RoomSeparationLine::new(
                    "core.room_separation_line",
                    RoomSeparationLineParams { level, start, end },
                );
                model.room_separation_lines.insert(line.id(), line);
            }
            h.app.editor.document = Document::from_model(model).unwrap();
            h.app.editor.pending_geometry.insert(h.wall);
            h.app.editor.regenerate().unwrap();
            h.app.plans.poll(&h.app.editor);
            h.app.focus_plan(Some(h.view));
            h.settle();
            let before = h.app.editor.document.model().clone();
            let earlier = before
                .room_boundary_paths_at_phase(level, before.existing_phase().unwrap())
                .unwrap();
            assert!(earlier.iter().all(|(id, _)| *id != h.wall));
            assert!(
                os_geometry::rooms::derive_path_faces(&earlier)
                    .unwrap()
                    .faces
                    .is_empty()
            );
            let history = h.app.editor.document.history_stats();
            let context = h.app.editor.native_plan_context(h.view).unwrap();
            let faces = h
                .app
                .plans
                .drawing
                .as_ref()
                .unwrap()
                .room_faces(context)
                .unwrap();
            assert_eq!(faces.len(), 1);
            let face = &faces[0];
            assert!(face.boundary.len() > face.boundary_signature.len());
            assert_eq!(face.boundary_signature.len(), 3);
            assert_eq!(
                face.boundary_signature
                    .iter()
                    .filter(|(id, _)| id.host_id() == Some(h.wall))
                    .count(),
                1
            );
            let signature = face.boundary_signature.clone();
            let ceiling_boundary = face.boundary.clone();
            let area = std::f64::consts::PI * radius * radius * 0.5;
            assert!((face.area_m2 - area).abs() < 1e-10);
            assert!(face.polygon_area_m2.unwrap() < face.area_m2);
            h.app.begin_room_placement();
            h.frame(vec![]);
            h.click(h.point(Point2::new(0.45, 0.)));
            h.settle();
            assert!(!h.app.status_error, "{}", h.app.status);
            let room_id = h.app.selected.unwrap();
            let committed = h.app.editor.document.model().clone();
            assert_eq!(
                committed.rooms[&room_id].parameters.boundary_signature,
                signature
            );
            assert_eq!(committed.openings, before.openings);
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("arc-room.osproj");
            ZipJsonStorage.save(&h.app.editor.document, &path).unwrap();
            let reopened = ZipJsonStorage.open(&path).unwrap();
            assert_eq!(reopened.model(), &committed);
            let ceiling = os_model::Ceiling::new(
                "core.ceiling",
                os_model::CeilingParams {
                    name: "Room ceiling".into(),
                    level,
                    material: None,
                    boundary_room: Some(room_id),
                    boundary: ceiling_boundary,
                    holes: vec![],
                    thickness: 0.12,
                    elevation_offset: 2.55,
                },
            );
            let ceiling_id = ceiling.id();
            h.app
                .editor
                .command("Link room ceiling", Command::AddCeiling(ceiling))
                .unwrap();
            h.settle();
            assert!(h.app.editor.scene.contains_key(&ceiling_id));
            let before_split = h.app.editor.document.model().clone();
            h.app.select(Some(h.wall));
            h.app.plans.snaps.enabled = false;
            h.app
                .begin_wall_transform(crate::plan_workspace::transforms::Mode::Split);
            h.frame(vec![]);
            let field = egui::Id::new("wall_split_station");
            let response = h.ctx.read_response(field).expect("Split station field");
            h.click(response.rect.center());
            assert!(h.ctx.memory(|memory| memory.has_focus(field)));
            let station = 1.0625;
            h.frame(vec![egui::Event::Text(station.to_string())]);
            h.frame(vec![]);
            // Pick a solid part of the wall; the entered station is between the two apertures.
            let pointer = h.point(arc.point(2.65));
            h.press(pointer);
            assert_eq!(h.app.editor.document.model(), &before_split);
            h.release(pointer);
            h.settle();
            assert!(!h.app.status_error, "{}", h.app.status);
            let split = h.app.editor.document.model();
            assert_eq!(split.walls.len(), committed.walls.len() + 1);
            let new_id = *split
                .walls
                .keys()
                .find(|id| !committed.walls.contains_key(id))
                .unwrap();
            let first = split.walls[&h.wall].parameters.path;
            let second = split.walls[&new_id].parameters.path;
            assert!(matches!(first, WallPath::CircularArc { .. }));
            assert!(matches!(second, WallPath::CircularArc { .. }));
            assert!((first.length() - station).abs() < 1e-8);
            assert!(first.end().distance(arc.point(station)) < 1e-8);
            assert!(first.end().distance(second.start()) < 1e-8);
            assert!(second.end().distance(arc.end()) < 1e-8);
            assert_eq!(split.openings[&door], committed.openings[&door]);
            let mut expected_window = committed.openings[&window].clone();
            expected_window.parameters.host = new_id;
            expected_window.parameters.offset -= station;
            assert_eq!(split.openings[&window], expected_window);

            let repaired = &split.rooms[&room_id].parameters.boundary_signature;
            assert_eq!(repaired.len(), 4);
            // The first fragment travels toward larger x, the second toward smaller x.
            // The room's counterclockwise walk follows the stored arc only for positive sweep.
            assert!(repaired.contains(&(h.wall.into(), sweep > 0.)));
            assert!(repaired.contains(&(new_id.into(), sweep < 0.)));
            for side in signature
                .iter()
                .filter(|(id, _)| id.host_id() != Some(h.wall))
            {
                assert!(repaired.contains(side));
            }
            let mut expected_rooms = committed.rooms.clone();
            expected_rooms
                .get_mut(&room_id)
                .unwrap()
                .parameters
                .boundary_signature = repaired.clone();
            assert_eq!(split.rooms, expected_rooms);
            let context = h.app.editor.native_plan_context(h.view).unwrap();
            let drawing = h.app.plans.drawing.as_ref().unwrap();
            let drawn = drawing
                .rooms(context)
                .unwrap()
                .iter()
                .find(|room| room.entity == room_id)
                .unwrap();
            assert!(drawn.diagnostic.is_none(), "{:?}", drawn.diagnostic);
            assert!((drawn.area_m2 - area).abs() < 1e-10);
            assert_eq!(split.ceilings, before_split.ceilings);
            assert!(h.app.editor.scene.contains_key(&ceiling_id));
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 3
            );
            h.app.history(false);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &before_split);
            h.app.history(false);
            assert_eq!(h.app.editor.document.model(), &committed);
            h.app.history(false);
            assert_eq!(h.app.editor.document.model(), &before);
        }
    }
}

#[test]
fn arc_offset_exact_preview_commit_and_split_history_at_both_dpis() {
    use crate::plan_gesture::WallEdit;
    use os_model::WallPath;
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let mut original = h.app.editor.document.model().walls[&h.wall]
            .parameters
            .clone();
        original.path = WallPath::CircularArc {
            center: Point2::default(),
            radius: 1.25,
            start_angle_rad: 0.2,
            signed_sweep_rad: 1.5 * std::f64::consts::PI,
        };
        h.app
            .editor
            .command(
                "Fixture arc",
                Command::UpdateWall {
                    id: h.wall,
                    parameters: original.clone(),
                },
            )
            .unwrap();
        h.app.plans.snaps.enabled = false;
        h.app.plans.split = true;
        h.settle();
        h.app
            .plans
            .cameras
            .get_mut(&h.view)
            .unwrap()
            .pixels_per_metre = 45.;
        let before = h.app.editor.document.model().clone();
        let scene = h.app.editor.scene.clone();
        let history = h.app.editor.document.history_stats();
        h.app
            .begin_plan_wall_edit(h.view, h.wall, WallEdit::OffsetCopy);
        h.frame(vec![]);
        let field = egui::Id::new("wall_offset_distance");
        h.click(h.ctx.read_response(field).unwrap().rect.center());
        assert!(h.ctx.memory(|m| m.has_focus(field)));
        h.frame(vec![egui::Event::Text("0.25".into())]);
        // Pointer is radially outside. Exact positive left offsets inward for this sweep.
        let pointer = h.point(Point2::new(0., 1.6));
        h.frame(vec![egui::Event::PointerMoved(pointer)]);
        assert!(h.output.shapes.iter().any(|s| {
            matches!(&s.shape, egui::Shape::Text(text) if text.galley.job.text == "Offset +0.250 m")
        }));
        h.press(pointer);
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
        assert_eq!(h.app.editor.scene, scene);
        h.release(pointer);
        h.settle();
        assert!(!h.app.status_error, "{}", h.app.status);
        let committed = h.app.editor.document.model().clone();
        assert_eq!(committed.walls.len(), before.walls.len() + 1);
        assert_eq!(committed.walls[&h.wall], before.walls[&h.wall]);
        let copy = committed.walls.values().find(|w| w.id() != h.wall).unwrap();
        let mut expected = original;
        if let WallPath::CircularArc { radius, .. } = &mut expected.path {
            *radius = 1.;
        }
        assert_eq!(copy.parameters, expected);
        let context = h.app.editor.native_plan_context(h.view).unwrap();
        assert!(
            h.app
                .plans
                .drawing
                .as_ref()
                .unwrap()
                .items(context)
                .unwrap()
                .iter()
                .any(|item| item.entity == copy.id())
        );
        assert!(h.app.editor.scene.contains_key(&copy.id()));
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        h.app.history(false);
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.history(true);
        assert_eq!(h.app.editor.document.model(), &committed);
    }
}

#[test]
fn arc_authoring_preview_commit_properties_history_both_dpis() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        h.app.plans.snaps.enabled = false;
        h.app.plans.split = true;
        h.settle();
        let before = h.app.editor.document.model().clone();
        let revision = h.app.editor.document.revision();
        let scene = h.app.editor.scene.clone();
        h.app.begin_plan_arc(h.view);
        h.frame(vec![]);
        h.click(h.point(Point2::new(-0.8, 0.5)));
        h.frame(vec![]);
        h.click(h.point(Point2::new(0.0, 1.1)));
        h.frame(vec![egui::Event::PointerMoved(
            h.point(Point2::new(0.8, 0.5)),
        )]);
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.scene, scene);
        assert_eq!(h.app.editor.document.revision(), revision);
        h.click(h.point(Point2::new(0.8, 0.5)));
        h.settle();
        assert!(!h.app.status_error, "{}", h.app.status);
        assert!(h.app.wall_gesture.is_none());
        let id = h.app.selected.unwrap();
        let committed = h.app.editor.document.model().clone();
        let p = &committed.walls[&id].parameters;
        assert!(!p.path.is_straight());
        assert_eq!(
            (p.height, p.thickness, p.material, p.level),
            (
                3.7,
                0.27,
                before.walls[&h.wall].parameters.material,
                h.app.active_level
            )
        );
        assert_eq!(h.app.editor.document.revision(), revision + 1);
        assert!(h.app.editor.scene[&id].vertices.len() > 16);
        let context = h.app.editor.native_plan_context(h.view).unwrap();
        assert!(
            h.app
                .plans
                .drawing
                .as_ref()
                .unwrap()
                .items(context)
                .unwrap()
                .iter()
                .any(|i| i.entity == id)
        );
        h.app.history(false);
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.history(true);
        assert_eq!(h.app.editor.document.model(), &committed);
        h.app.select(Some(id));
        if let os_model::WallPath::CircularArc { radius, .. } = &mut h.app.draft.path {
            *radius += 0.2;
        }
        h.app.apply_wall();
        assert!(!h.app.status_error, "{}", h.app.status);
        assert_eq!(h.app.selected, Some(id));
        assert_ne!(
            h.app.editor.document.model().walls[&id].parameters.path,
            p.path
        );
    }
}

#[test]
fn arc_escape_invalid_and_stale_do_not_mutate_both_dpis() {
    for (size, scale) in PROFILES {
        for cancel in ["escape", "view", "revision", "invalid"] {
            let mut h = Harness::new(size, scale);
            h.app.plans.snaps.enabled = false;
            let before = h.app.editor.document.model().clone();
            h.app.begin_plan_arc(h.view);
            h.frame(vec![]);
            h.click(h.point(Point2::new(-0.8, 0.5)));
            h.frame(vec![]);
            h.click(h.point(Point2::new(0.0, 0.5)));
            h.frame(vec![]);
            match cancel {
                "escape" => h.frame(vec![escape()]),
                "view" => {
                    h.app.focus_plan(None);
                    h.frame(vec![]);
                }
                "revision" => {
                    h.app.editor.document = Document::from_model(before.clone()).unwrap();
                    h.frame(vec![]);
                }
                _ => {
                    h.click(h.point(Point2::new(0.8, 0.5)));
                    h.frame(vec![escape()]);
                }
            }
            assert_eq!(h.app.editor.document.model(), &before);
            assert!(h.app.wall_gesture.is_none(), "{cancel}");
        }
    }
}

#[test]
fn repair_room_boundary_picks_new_arc_face_and_preserves_room_intent_both_dpis() {
    use os_model::{
        ElementLifecycle, Room, RoomParams, RoomSeparationLine, RoomSeparationLineParams, RoomTag,
        RoomTagParams, WallPath,
    };

    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let mut before = h.app.editor.document.model().clone();
        let level = before.walls[&h.wall].parameters.level;
        let material = before.walls[&h.wall].parameters.material;
        let arc = WallPath::CircularArc {
            center: Point2::default(),
            radius: 1.2,
            start_angle_rad: 0.,
            signed_sweep_rad: std::f64::consts::PI,
        };
        before.walls.get_mut(&h.wall).unwrap().parameters.path = arc;
        let mut divider = None;
        for (start, end) in [
            (arc.start(), Point2::default()),
            (Point2::default(), arc.end()),
        ] {
            let line = RoomSeparationLine::new(
                "core.room_separation_line",
                RoomSeparationLineParams { level, start, end },
            );
            divider = Some(line.id());
            before.room_separation_lines.insert(line.id(), line);
        }
        let phase = before.latest_phase().unwrap();
        let seed = Point2::new(-0.5, 0.25);
        let paths = before.room_boundary_paths_at_phase(level, phase).unwrap();
        let faces = os_geometry::rooms::derive_path_faces(&paths).unwrap();
        let signature = faces.assign_seed(seed).unwrap().key.host_signature();
        let room = Room::new(
            "core.room",
            RoomParams {
                level,
                seed,
                boundary_signature: signature,
                name: "Reading room".into(),
                number: "204".into(),
                floor_finish: Some("Cork".into()),
                wall_finish: Some("Paint".into()),
                ceiling_finish: Some("Plaster".into()),
                floor_material: material,
                wall_material: None,
                ceiling_material: None,
            },
        );
        let id = room.id();
        before.rooms.insert(id, room);
        before.element_lifecycles.insert(
            id,
            ElementLifecycle {
                created_in: phase,
                demolished_in: None,
            },
        );
        let tag = RoomTag::new(
            "core.room_tag",
            RoomTagParams {
                view: h.view,
                room: id,
                position: Point2::new(-0.7, 0.45),
            },
        );
        before.room_tags.insert(tag.id(), tag);
        let ceiling = os_model::Ceiling::new(
            "core.ceiling",
            os_model::CeilingParams {
                name: "Reading room ceiling".into(),
                level,
                material,
                boundary_room: Some(id),
                boundary: faces.assign_seed(seed).unwrap().boundary.clone(),
                holes: vec![],
                thickness: 0.12,
                elevation_offset: 2.55,
            },
        );
        let ceiling_id = ceiling.id();
        before.ceilings.insert(ceiling_id, ceiling);

        // Replacing one separator preserves the outline but invalidates the room's saved key.
        let old_line = before
            .room_separation_lines
            .remove(&divider.unwrap())
            .unwrap();
        let replacement = RoomSeparationLine::new("core.room_separation_line", old_line.parameters);
        before
            .room_separation_lines
            .insert(replacement.id(), replacement);
        h.app.editor.document = Document::from_model(before.clone()).unwrap();
        h.app.editor.pending_geometry.extend([h.wall, ceiling_id]);
        h.app.editor.regenerate().unwrap();
        h.app.plans.poll(&h.app.editor);
        h.app.focus_plan(Some(h.view));
        h.app.select(Some(id));
        h.settle();
        let context = h.app.editor.native_plan_context(h.view).unwrap();
        let drawing = h.app.plans.drawing.as_ref().unwrap();
        assert!(
            drawing
                .rooms(context)
                .unwrap()
                .iter()
                .any(|room| room.entity == id && room.diagnostic.is_some())
        );
        let available = drawing.room_faces(context).unwrap();
        assert_eq!(available.len(), 1);
        let signature = available[0].boundary_signature.clone();
        assert_ne!(signature, before.rooms[&id].parameters.boundary_signature);
        let revision = h.app.editor.document.revision();
        let history = h.app.editor.document.history_stats();
        let scene = h.app.editor.scene.clone();
        assert!(!scene.contains_key(&ceiling_id));
        h.click_text_in_band("Repair room boundary", 0., h.size.y);
        h.frame(vec![]);
        let picked = Point2::new(0.375, 0.5);
        let pointer = h.point(picked);
        h.frame(vec![egui::Event::PointerMoved(pointer)]);
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.revision(), revision);
        assert_eq!(h.app.editor.document.history_stats(), history);
        assert_eq!(h.app.editor.scene, scene);

        h.click(pointer);
        h.settle();
        assert!(!h.app.status_error, "{}", h.app.status);
        let after = h.app.editor.document.model();
        let actual_seed = after.rooms[&id].parameters.seed;
        assert!(actual_seed.distance(picked) < 1e-5);
        let mut expected = before.clone();
        let repaired = &mut expected.rooms.get_mut(&id).unwrap().parameters;
        repaired.seed = actual_seed;
        repaired.boundary_signature = signature;
        assert_eq!(after, &expected);
        assert!(h.app.editor.scene.contains_key(&ceiling_id));
        let context = h.app.editor.native_plan_context(h.view).unwrap();
        assert!(
            h.app
                .plans
                .drawing
                .as_ref()
                .unwrap()
                .rooms(context)
                .unwrap()
                .iter()
                .any(|room| room.entity == id && room.diagnostic.is_none() && room.area_m2 > 0.)
        );
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        h.app.history(false);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &before);
        assert!(!h.app.editor.scene.contains_key(&ceiling_id));

        h.app.select(Some(id));
        h.frame(vec![]);
        let history = h.app.editor.document.history_stats();
        let revision = h.app.editor.document.revision();
        h.click_text_in_band("Repair room boundary", 0., h.size.y);
        h.frame(vec![]);
        h.click(h.point(Point2::new(0., -0.5)));
        h.frame(vec![]);
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.revision(), revision);
        assert_eq!(h.app.editor.document.history_stats(), history);
        h.press(h.point(picked));
        h.app
            .editor
            .command("Unrelated edit", Command::RenameProject("Changed".into()))
            .unwrap();
        let fresh = h.app.editor.document.model().clone();
        h.frame(vec![]);
        h.release(h.point(picked));
        assert!(h.app.plans.room_repair.is_none());
        assert_eq!(h.app.selected, Some(id));
        assert_eq!(h.app.editor.document.model(), &fresh);

        let signature = expected.rooms[&id].parameters.boundary_signature.clone();
        crate::room_tools::create_at_in_phase(
            &mut h.app.editor,
            level,
            picked,
            signature,
            Some(phase),
        )
        .unwrap();
        h.settle();
        h.app.select(Some(id));
        h.frame(vec![]);
        h.click_text_in_band("Repair room boundary", 0., h.size.y);
        let occupied = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        h.click(h.point(picked));
        assert!(h.app.status_error && h.app.status.contains("already has a room"));
        assert_eq!(h.app.selected, Some(id));
        assert_eq!(h.app.editor.document.model(), &occupied);
        assert_eq!(h.app.editor.document.history_stats(), history);
    }
}
