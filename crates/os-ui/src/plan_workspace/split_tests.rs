use super::*;
use crate::plan_workspace::transforms::{Draft, Mode};
use os_geometry::rooms::{FaceKey, derive_faces};
use os_model::{
    Dimension, DimensionEndpoint, DimensionLayout, DimensionParams, DimensionReference, Model,
};

#[test]
fn wall_split_rejects_invisible_sources_and_multiple_selection() {
    for kind in ["hidden", "crop", "partial crop", "multiple"] {
        let mut h = Harness::new(PROFILES[0].0, PROFILES[0].1);
        let mut model = h.app.editor.document.model().clone();
        let mut p = model.walls[&h.wall].parameters.clone();
        *p.path.straight_start_mut().unwrap() = Point2::new(1.0, 0.0);
        *p.path.straight_end_mut().unwrap() = Point2::new(1.0, 2.0);
        let peer = os_model::Wall::new(os_walls::WALL_TYPE, p);
        let peer_id = peer.id();
        model.walls.insert(peer_id, peer);
        let settings = model
            .views
            .get_mut(&h.view)
            .unwrap()
            .parameters
            .plan
            .as_mut()
            .unwrap();
        match kind {
            "hidden" => settings.visibility.walls = false,
            "crop" => {
                settings.crop = Some(os_model::PlanViewCrop {
                    min: Point2::new(10.0, 10.0),
                    max: Point2::new(20.0, 20.0),
                })
            }
            "partial crop" => {
                settings.crop = Some(os_model::PlanViewCrop {
                    min: Point2::new(0.0, -0.5),
                    max: Point2::new(0.8, 0.5),
                })
            }
            _ => (),
        }
        load(&mut h, model.clone());
        if kind == "multiple" {
            h.app.selected_ids.insert(peer_id);
        }
        if kind == "partial crop" {
            let draft = Draft::begin(&h.app, Mode::Split).unwrap();
            assert!(draft.candidate(Point2::new(-0.5, 0.0)).is_err());
            assert!(draft.candidate(Point2::new(0.5, 0.0)).is_ok());
        } else {
            assert!(Draft::begin(&h.app, Mode::Split).is_err(), "{kind}");
        }
        assert_eq!(h.app.editor.document.model(), &model);
        assert!(!h.app.editor.document.can_undo());
    }
}

#[test]
fn wall_split_escape_pointer_loss_and_stale_release_at_both_dpis() {
    for (size, scale) in PROFILES {
        for cause in [
            "escape",
            "pointer",
            "selection",
            "drawing",
            "revision",
            "session",
            "view",
            "provider",
        ] {
            let mut h = Harness::new(size, scale);
            h.app.begin_wall_transform(Mode::Split);
            h.frame(vec![]);
            let target = h.point(Point2::new(0.0, 0.0));
            h.press(target);
            match cause {
                "escape" => h.frame(vec![escape()]),
                "pointer" => h.frame(vec![egui::Event::PointerGone]),
                "selection" => h.app.select(None),
                "drawing" => {
                    h.app.plans.drawing = Some(h.app.editor.native_wall_plan(h.view).unwrap())
                }
                "revision" => {
                    h.app
                        .editor
                        .command("Concurrent", Command::RenameProject("Changed".into()))
                        .unwrap();
                }
                "session" => {
                    h.app.editor.document =
                        Document::from_model(h.app.editor.document.model().clone()).unwrap()
                }
                "view" => h.app.focus_plan(None),
                "provider" => h.app.editor.host.unload(os_walls::PLUGIN_ID).unwrap(),
                _ => unreachable!(),
            }
            let before = h.app.editor.document.model().clone();
            let revision = h.app.editor.document.revision();
            h.release(target);
            h.frame(vec![]);
            assert!(h.app.plans.transform.is_none(), "{cause}");
            assert_eq!(h.app.editor.document.model(), &before, "{cause}");
            assert_eq!(h.app.editor.document.revision(), revision, "{cause}");
        }
    }
}

fn load(h: &mut Harness, model: Model) {
    h.app.editor.document = Document::from_model(model).unwrap();
    h.app.editor.regenerate().unwrap();
    h.app.plans.poll(&h.app.editor);
    h.app.focus_plan(Some(h.view));
    h.app.select(Some(h.wall));
    h.settle();
}

fn dependencies(h: &mut Harness, reversed: bool) -> (Id, Id, Id) {
    let (door, window, _) =
        install_transform_openings(h, os_model::WindowPanePosition::LeftFace, true);
    let mut model = h.app.editor.document.model().clone();
    let source = model.walls.get_mut(&h.wall).unwrap();
    source
        .header
        .properties
        .insert("mark".into(), serde_json::json!("W-01"));
    if reversed {
        source.parameters.path = os_model::WallPath::Straight {
            start: source.parameters.end(),
            end: source.parameters.start(),
        };
    }
    model
        .wall_type_assignments
        .get_mut(&h.wall)
        .unwrap()
        .flipped = true;
    let params = model.walls[&h.wall].parameters.clone();
    let mut peers = Vec::new();
    for (a, b) in [
        ((1.0, 0.0), (1.0, 2.0)),
        ((1.0, 2.0), (-1.0, 2.0)),
        ((-1.0, 2.0), (-1.0, 0.0)),
        ((2.0, 0.0), (3.0, 0.0)),
    ] {
        let mut p = params.clone();
        *p.path.straight_start_mut().unwrap() = Point2::new(a.0, a.1);
        *p.path.straight_end_mut().unwrap() = Point2::new(b.0, b.1);
        let wall = os_model::Wall::new(os_walls::WALL_TYPE, p);
        peers.push(wall.id());
        model.walls.insert(wall.id(), wall);
    }
    let reference = |wall, endpoint| DimensionReference::WallEndpoint { wall, endpoint };
    for layout in [
        DimensionLayout::Aligned,
        DimensionLayout::Chain,
        DimensionLayout::Baseline,
        DimensionLayout::Angular,
    ] {
        let mut p = DimensionParams {
            layout,
            view: h.view,
            baseline_spacing_m: 0.25,
            first: reference(h.wall, DimensionEndpoint::Start),
            second: reference(h.wall, DimensionEndpoint::End),
            additional: vec![],
            offset_m: 0.3,
            orphan_hint: Point2::new(0.0, -0.3),
        };
        if matches!(layout, DimensionLayout::Chain | DimensionLayout::Baseline) {
            // Always order anchors left-to-right, including a reversed source.
            if reversed {
                std::mem::swap(&mut p.first, &mut p.second);
            }
            p.additional
                .push(reference(peers[3], DimensionEndpoint::End));
        }
        if layout == DimensionLayout::Angular {
            p.second = reference(peers[0], DimensionEndpoint::End);
        }
        p.validate_creation(&model).unwrap();
        let d = Dimension::new("core.dimension", p);
        model.dimensions.insert(d.id(), d);
    }
    let tag = os_model::OpeningTag::new(
        "core.opening_tag",
        os_model::OpeningTagParams {
            view: h.view,
            opening: window,
            position: Point2::new(0.2, 0.4),
            label_preset: Default::default(),
        },
    );
    model.opening_tags.insert(tag.id(), tag);
    let seed = Point2::new(0.0, 1.0);
    let faces = derive_faces(&model.room_boundary_segments(params.level).unwrap()).unwrap();
    let signature = faces.assign_seed(seed).unwrap().key.host_signature();
    let room = os_model::Room::new(
        "core.room",
        os_model::RoomParams {
            name: "Split room".into(),
            number: "101".into(),
            level: params.level,
            seed,
            boundary_signature: signature,
            floor_finish: None,
            wall_finish: None,
            ceiling_finish: None,
            floor_material: None,
            wall_material: None,
            ceiling_material: None,
        },
    );
    let room_id = room.id();
    model.rooms.insert(room_id, room);
    load(h, model);
    (door, window, room_id)
}

#[test]
fn wall_split_dependencies_preview_commit_and_history_at_both_dpis() {
    for (size, scale) in PROFILES {
        for reversed in [false, true] {
            let mut h = Harness::new(size, scale);
            let (door, window, room) = dependencies(&mut h, reversed);
            h.app.plans.split = true;
            h.frame(vec![]);
            let before = h.app.editor.document.model().clone();
            let scene = h.app.editor.scene.clone();
            let revision = h.app.editor.document.revision();
            let drawing = h.app.plans.drawing.as_ref().unwrap().identity();
            let camera = h.app.plans.cameras[&h.view];
            h.click_text_in_band("Snaps", 0.0, h.size.y);
            h.frame(vec![]);
            h.click_text_in_band("Wall transforms", 0.0, h.size.y);
            h.frame(vec![]);
            h.click_text_in_band("Split wall", 0.0, h.size.y);
            h.frame(vec![]);
            assert!(h.app.plans.transform.is_some());
            let target = h.point(Point2::new(0.0, 0.03));
            h.frame(vec![egui::Event::PointerMoved(target)]);
            h.press(h.point(before.walls[&h.wall].parameters.start()));
            h.frame(vec![egui::Event::PointerMoved(target)]);
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.revision(), revision);
            assert!(!h.app.editor.document.can_undo());
            assert_eq!(h.app.editor.scene, scene);
            assert_eq!(h.app.plans.cameras[&h.view], camera);
            assert_eq!(h.app.selected, Some(h.wall));
            assert!(h.app.plans.endpoint_drag.is_none());
            assert!(h.app.wall_gesture.is_none());
            assert!(h.output.shapes.iter().any(|s| matches!(&s.shape,
                egui::Shape::LineSegment { stroke,.. } if stroke.width == 2.0 && stroke.color == theme::ACCENT)));
            h.release(target);
            h.settle();
            assert!(!h.app.status_error, "{}", h.app.status);
            let after = h.app.editor.document.model().clone();
            let new_ids: Vec<_> = after
                .walls
                .keys()
                .filter(|id| !before.walls.contains_key(id))
                .copied()
                .collect();
            assert_eq!(new_ids.len(), 1);
            let new = new_ids[0];
            let mut expected = before.clone();
            let mut end = before.walls[&h.wall].clone();
            end.header.id = new;
            *end.parameters.path.straight_start_mut().unwrap() = Point2::new(0.0, 0.0);
            *expected
                .walls
                .get_mut(&h.wall)
                .unwrap()
                .parameters
                .path
                .straight_end_mut()
                .unwrap() = end.parameters.start();
            expected.walls.insert(new, end);
            expected
                .element_lifecycles
                .insert(new, before.element_lifecycle(h.wall).unwrap());
            expected
                .wall_type_assignments
                .insert(new, before.wall_type_assignments[&h.wall]);
            let p = &mut expected.openings.get_mut(&window).unwrap().parameters;
            p.host = new;
            p.offset -= 1.0;
            assert_eq!(after.openings[&door], before.openings[&door]);
            for d in expected.dimensions.values_mut() {
                for r in [&mut d.parameters.first, &mut d.parameters.second]
                    .into_iter()
                    .chain(d.parameters.additional.iter_mut())
                {
                    if let DimensionReference::WallEndpoint {
                        wall,
                        endpoint: DimensionEndpoint::End,
                    } = r
                        && *wall == h.wall
                    {
                        *wall = new;
                    }
                }
                d.parameters.validate_creation(&after).unwrap();
            }
            let rp = &after.rooms[&room].parameters;
            let faces = derive_faces(&after.room_boundary_segments(rp.level).unwrap()).unwrap();
            let face = faces
                .resolve_seed(
                    rp.seed,
                    &FaceKey::from_host_signature(&rp.boundary_signature).unwrap(),
                )
                .unwrap();
            assert_eq!(face.area_m2, 4.0);
            assert_eq!(rp.boundary_signature.len(), 5);
            expected
                .rooms
                .get_mut(&room)
                .unwrap()
                .parameters
                .boundary_signature = rp.boundary_signature.clone();
            // Full model equality checks all UUIDs, metadata, openings, types, tags and room intent.
            assert_eq!(after, expected);
            for tag in after.opening_tags.values() {
                tag.parameters.resolve(&after).unwrap();
                assert_eq!(tag.parameters.label(&after), tag.parameters.label(&before));
            }
            assert_eq!(h.app.editor.document.revision(), revision + 1);
            assert_ne!(h.app.editor.scene, scene);
            assert_ne!(h.app.plans.drawing.as_ref().unwrap().identity(), drawing);
            assert!(h.app.plans.transform.is_none());
            h.app.history(false);
            assert_eq!(h.app.editor.document.model(), &before);
            assert!(!h.app.editor.document.can_undo());
            h.app.history(true);
            assert_eq!(h.app.editor.document.model(), &after);
            {
                use os_storage::{StorageBackend, ZipJsonStorage};
                let temp = tempfile::tempdir().unwrap();
                let path = temp.path().join("split.osproj");
                ZipJsonStorage.save(&h.app.editor.document, &path).unwrap();
                assert_eq!(ZipJsonStorage.open(&path).unwrap().model(), &after);
            }
            h.settle();
            let p = h.point(Point2::new(0.0, -0.7));
            let camera = h.app.plans.cameras[&h.view];
            h.press(p);
            h.frame(vec![egui::Event::PointerMoved(p + egui::vec2(30.0, 20.0))]);
            h.release(p + egui::vec2(30.0, 20.0));
            assert_ne!(h.app.plans.cameras[&h.view], camera);
            assert_eq!(h.app.editor.document.model(), &after);
        }
    }
}

#[test]
fn wall_split_preserves_mixed_room_intent_even_when_linked_entity_matches_host_uuid() {
    let (size, scale) = PROFILES[0];
    let mut h = Harness::new(size, scale);
    let (_, _, room) = dependencies(&mut h, false);
    let original = h.app.editor.document.model().clone();
    for retain_host_wall in [false, true] {
        let mut model = original.clone();
        let signature = &mut model
            .rooms
            .get_mut(&room)
            .unwrap()
            .parameters
            .boundary_signature;
        let side = signature
            .iter_mut()
            .find(|(source, _)| (source.host_id() == Some(h.wall)) != retain_host_wall)
            .unwrap();
        side.0 = os_model::RoomBoundarySource::Linked {
            link: Id::new(),
            source_project: Id::new(),
            source_entity: h.wall,
        };
        let accepted = model.rooms[&room].clone();
        load(&mut h, model);
        let draft = Draft::begin(&h.app, Mode::Split).unwrap();
        draft.commit(&mut h.app, Point2::new(0., 0.)).unwrap();
        assert_eq!(h.app.editor.document.model().rooms[&room], accepted);
        assert_eq!(
            h.app.editor.document.model().walls.len(),
            original.walls.len() + 1
        );
        h.app.editor.undo().unwrap();
        assert_eq!(h.app.editor.document.model().rooms[&room], accepted);
    }
}

#[test]
fn wall_split_rejects_openings_end_clearance_and_unresolved_dependencies_atomically() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        dependencies(&mut h, false);
        let before = h.app.editor.document.model().clone();
        for x in [-1.0, -0.9995, -0.5, -0.0505, 0.1995, 0.4, 0.9995, 1.0] {
            h.app.begin_wall_transform(Mode::Split);
            h.frame(vec![]);
            h.click(h.point(Point2::new(x, 0.0)));
            assert!(h.app.status_error, "x={x}: {}", h.app.status);
            assert_eq!(h.app.editor.document.model(), &before);
            assert!(!h.app.editor.document.can_undo());
        }
        for bad_room in [false, true] {
            let mut broken = before.clone();
            if bad_room {
                broken.rooms.values_mut().next().unwrap().parameters.seed = Point2::new(0.0, 3.0);
            } else {
                broken
                    .dimensions
                    .values_mut()
                    .next()
                    .unwrap()
                    .parameters
                    .second = DimensionReference::WallEndpoint {
                    wall: Id::new(),
                    endpoint: DimensionEndpoint::End,
                };
            }
            load(&mut h, broken.clone());
            let d = Draft::begin(&h.app, Mode::Split).unwrap();
            assert!(d.commit(&mut h.app, Point2::new(0.0, 0.0)).is_err());
            assert_eq!(h.app.editor.document.model(), &broken);
            assert!(!h.app.editor.document.can_undo());
        }
    }
}

#[test]
fn wall_split_rotated_basis_large_coordinates_and_legacy_wall() {
    for reverse in [false, true] {
        let mut h = Harness::new(PROFILES[0].0, PROFILES[0].1);
        let mut model = h.app.editor.document.model().clone();
        let base = 100_000_000.0;
        let p = &mut model.walls.get_mut(&h.wall).unwrap().parameters;
        *p.path.straight_start_mut().unwrap() = Point2::new(base, base);
        *p.path.straight_end_mut().unwrap() = Point2::new(base + 4.0, base + 3.0);
        if reverse {
            p.path = os_model::WallPath::Straight {
                start: p.end(),
                end: p.start(),
            };
        }
        model
            .views
            .get_mut(&h.view)
            .unwrap()
            .parameters
            .plan
            .as_mut()
            .unwrap()
            .basis = os_model::PlanViewBasis {
            origin: Point2::new(base, base),
            rotation: 0.63,
        };
        load(&mut h, model.clone());
        let context = h.app.editor.native_plan_context(h.view).unwrap();
        let draft = Draft::begin(&h.app, Mode::Split).unwrap();
        let candidate = draft
            .candidate(
                context
                    .basis
                    .world_to_plane(Point2::new(base + 2.0, base + 1.5))
                    .unwrap(),
            )
            .unwrap();
        let p = &candidate.model.walls[&h.wall].parameters;
        assert!(p.end().distance(Point2::new(base + 2.0, base + 1.5)) < 1e-7);
        assert_eq!(p.start(), model.walls[&h.wall].parameters.start());
        assert_eq!(candidate.model.walls.len(), 2);
        assert_eq!(h.app.editor.document.model(), &model);
        for p in [Point2::new(f64::NAN, 0.0), Point2::new(100.0, 100.0)] {
            assert!(draft.candidate(p).is_err());
        }
    }
}

#[test]
fn wall_split_preserves_only_clearance_locks_on_the_openings_fragment_at_both_dpis() {
    use os_model::ClearanceEnd::{End, Equal, Start};
    use os_model::OpeningClearance;

    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let (door, window, _) = dependencies(&mut h, false);
        let fixture = h.app.editor.document.model().clone();
        let original = &fixture.walls[&h.wall].parameters;
        // The midpoint lies between the door on the Start side and window on the End side.
        for (door_end, window_end) in [(End, End), (Start, Start), (Equal, End), (Start, End)] {
            let mut before = fixture.clone();
            for (id, end) in [(door, door_end), (window, window_end)] {
                let opening = &fixture.openings[&id].parameters;
                let distance = match end {
                    os_model::ClearanceEnd::EqualGaps(_)
                    | os_model::ClearanceEnd::AlignedTo(_)
                    | os_model::ClearanceEnd::Align(_) => {
                        unreachable!("fixed and centered locks only")
                    }
                    Equal => 0.,
                    Start => opening.offset,
                    End => {
                        original.length()
                            - fixture.resolve_opening(opening).unwrap().width
                            - opening.offset
                    }
                };
                before
                    .opening_clearances
                    .insert(id, OpeningClearance { end, distance });
            }
            if door_end == Equal {
                // Leave a 50 mm pier between the centered door and the window.
                before
                    .openings
                    .get_mut(&door)
                    .unwrap()
                    .parameters
                    .width_override = Some(0.3);
                before.settle_opening_clearances(&fixture).unwrap();
            }
            load(&mut h, before.clone());
            let revision = h.app.editor.document.revision();
            let history = h.app.editor.document.history_stats();
            h.app.begin_wall_transform(Mode::Split);
            h.frame(vec![]);
            assert!(h.app.plans.transform.is_some());
            let fraction = if door_end == Equal { 0.2 } else { 0.5 };
            h.click(h.point(original.path.point(original.length() * fraction)));
            h.settle();

            if door_end == Equal {
                assert!(
                    h.app.status.contains("Unlock equal end clearances"),
                    "{}",
                    h.app.status
                );
            }
            if door_end != Start || window_end != End {
                assert!(h.app.status_error, "{}", h.app.status);
                assert_eq!(h.app.editor.document.model(), &before);
                assert_eq!(h.app.editor.document.revision(), revision);
                assert_eq!(h.app.editor.document.history_stats(), history);
                continue;
            }

            assert!(!h.app.status_error, "{}", h.app.status);
            let after = h.app.editor.document.model().clone();
            assert_eq!(after.opening_clearances, before.opening_clearances);
            assert_eq!(after.openings[&door].parameters.host, h.wall);
            let new_host = after.openings[&window].parameters.host;
            assert!(!before.walls.contains_key(&new_host));
            assert_eq!(after.walls.len(), before.walls.len() + 1);
            assert_eq!(after.walls[&h.wall].parameters.start(), original.start());
            assert_eq!(after.walls[&new_host].parameters.end(), original.end());
            for id in [door, window] {
                let placed = &after.openings[&id].parameters;
                let host = &after.walls[&placed.host].parameters;
                let old_offset = before.openings[&id].parameters.offset;
                let width = before
                    .resolve_opening(&before.openings[&id].parameters)
                    .unwrap()
                    .width;
                assert_eq!(after.resolve_opening(placed).unwrap().width, width);
                for jamb in [0.0, width] {
                    let old = original.path.point(old_offset + jamb);
                    let new = host.path.point(placed.offset + jamb);
                    assert!(old.distance(new) < 1e-8, "opening {id} jamb moved");
                }
            }
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );
            h.app.history(false);
            assert_eq!(h.app.editor.document.model(), &before);
            h.app.history(true);
            assert_eq!(h.app.editor.document.model(), &after);
        }
    }
}

#[test]
fn circular_wall_split_preserves_signed_arcs_apertures_and_end_lock_at_both_dpis() {
    use os_model::{ClearanceEnd, OpeningClearance, WallPath};

    for (size, scale) in PROFILES {
        for sweep in [1.5 * std::f64::consts::PI, -1.5 * std::f64::consts::PI] {
            let mut h = Harness::new(size, scale);
            let (door, window, _) =
                install_transform_openings(&mut h, os_model::WindowPanePosition::LeftFace, false);
            let mut before = h.app.editor.document.model().clone();
            let center = Point2::new(0.2, -0.1);
            let radius = 1.5;
            let path = WallPath::CircularArc {
                center,
                radius,
                start_angle_rad: 5.9,
                signed_sweep_rad: sweep,
            };
            before.walls.get_mut(&h.wall).unwrap().parameters.path = path;
            before.openings.get_mut(&window).unwrap().parameters.offset = 5.2;
            let p = &before.openings[&window].parameters;
            let distance = path.length() - p.offset - before.resolve_opening(p).unwrap().width;
            before.opening_clearances.insert(
                window,
                OpeningClearance {
                    end: ClearanceEnd::End,
                    distance,
                },
            );
            load(&mut h, before.clone());
            h.app.plans.snaps.enabled = false;
            let cut = path.point(1.5);
            h.app.plans.cameras.get_mut(&h.view).unwrap().center = cut;
            h.frame(vec![]);
            h.app.begin_wall_transform(Mode::Split);
            h.frame(vec![]);
            assert!(h.app.plans.transform.is_some(), "{}", h.app.status);
            let pointer = h.point(cut);
            h.press(pointer);
            assert_eq!(h.app.editor.document.model(), &before);
            h.release(pointer);
            h.settle();
            assert!(!h.app.status_error, "{}", h.app.status);
            let after = h.app.editor.document.model().clone();
            let new_host = after.openings[&window].parameters.host;
            assert!(!before.walls.contains_key(&new_host));
            assert_eq!(after.walls.len(), before.walls.len() + 1);
            assert_eq!(after.openings[&door], before.openings[&door]);
            assert_eq!(after.opening_clearances, before.opening_clearances);

            let first = after.walls[&h.wall].parameters.path;
            let second = after.walls[&new_host].parameters.path;
            for fragment in [first, second] {
                let WallPath::CircularArc {
                    center: origin,
                    radius: r,
                    signed_sweep_rad,
                    ..
                } = fragment
                else {
                    panic!("split fragment lost its analytic arc");
                };
                assert_eq!(origin, center);
                assert_eq!(r, radius);
                assert_eq!(signed_sweep_rad.signum(), sweep.signum());
            }
            assert!(first.start().distance(path.start()) < 1e-8);
            assert!(first.end().distance(cut) < 1e-5);
            assert!(first.end().distance(second.start()) < 1e-8);
            assert!(second.end().distance(path.end()) < 1e-8);
            assert!((first.length() + second.length() - path.length()).abs() < 1e-8);
            for (id, fragment, station_shift) in
                [(door, first, 0.), (window, second, first.length())]
            {
                let old = &before.openings[&id].parameters;
                let new = &after.openings[&id].parameters;
                let width = before.resolve_opening(old).unwrap().width;
                assert_eq!(after.resolve_opening(new).unwrap().width, width);
                assert!((new.offset + station_shift - old.offset).abs() < 1e-8);
                for jamb in [0., width] {
                    assert!(
                        fragment
                            .point(new.offset + jamb)
                            .distance(path.point(old.offset + jamb))
                            < 1e-8
                    );
                }
            }
            assert_eq!(h.app.editor.document.history_stats().undo_entries, 1);
            h.app.history(false);
            assert_eq!(h.app.editor.document.model(), &before);
            h.app.history(true);
            assert_eq!(h.app.editor.document.model(), &after);
        }
    }
}

#[test]
fn circular_wall_split_rejects_whole_arc_length_dimension_at_both_dpis() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let mut before = h.app.editor.document.model().clone();
        let path = os_model::WallPath::CircularArc {
            center: Point2::default(),
            radius: 1.,
            start_angle_rad: 0.,
            signed_sweep_rad: -1.5 * std::f64::consts::PI,
        };
        before.walls.get_mut(&h.wall).unwrap().parameters.path = path;
        let reference = |endpoint| DimensionReference::WallEndpoint {
            wall: h.wall,
            endpoint,
        };
        let params = DimensionParams {
            layout: DimensionLayout::ArcLength,
            view: h.view,
            first: reference(DimensionEndpoint::Start),
            second: reference(DimensionEndpoint::End),
            additional: vec![],
            baseline_spacing_m: 0.25,
            offset_m: 0.3,
            orphan_hint: path.point(1.5),
        };
        params.validate_creation(&before).unwrap();
        let dimension = Dimension::new("core.dimension", params);
        before.dimensions.insert(dimension.id(), dimension);
        load(&mut h, before.clone());
        let revision = h.app.editor.document.revision();
        h.app.begin_wall_transform(Mode::Split);
        h.frame(vec![]);
        if h.app.plans.transform.is_some() {
            h.click(h.point(path.point(1.5)));
            h.settle();
        }
        assert!(h.app.status_error, "{}", h.app.status);
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.revision(), revision);
        assert!(!h.app.editor.document.can_undo());
    }
}

#[test]
fn joined_wall_split_remaps_existing_join_and_adds_one_seam_at_both_dpis() {
    use os_model::{
        WallAnchor,
        WallEndpoint::{End, Start},
        WallJoin, WallJoinParams,
    };

    for (size, scale) in PROFILES {
        for case in [
            "butt",
            "corner owner",
            "corner peer owns",
            "tee branch",
            "tee host before cut",
            "tee host after cut",
        ] {
            let mut h = Harness::new(size, scale);
            let mut before = h.app.editor.document.model().clone();
            let source = h.wall;
            let anchor = |wall, endpoint| WallAnchor { wall, endpoint };
            let mut peer_params = before.walls[&source].parameters.clone();
            let (peer_start, peer_end) = match case {
                "butt" => ((1., 0.), (3., 0.)),
                "tee branch" => ((1., -1.), (1., 1.)),
                "tee host before cut" => ((-0.5, 0.), (-0.5, 2.)),
                "tee host after cut" => ((0.5, 0.), (0.5, 2.)),
                _ => ((1., 0.), (1., 2.)),
            };
            peer_params.path = os_model::WallPath::Straight {
                start: Point2::new(peer_start.0, peer_start.1),
                end: Point2::new(peer_end.0, peer_end.1),
            };
            let peer = os_model::Wall::new(os_walls::WALL_TYPE, peer_params);
            let peer_id = peer.id();
            before.walls.insert(peer_id, peer);
            // The fixture wall runs from (-1, 0) to (1, 0); split at station 1.
            let expected_join = |end_fragment, split_station| {
                let end = anchor(end_fragment, End);
                let peer_start = anchor(peer_id, Start);
                match case {
                    "butt" => WallJoinParams::Butt {
                        a: end,
                        b: peer_start,
                    },
                    "corner owner" | "corner peer owns" => WallJoinParams::Corner {
                        a: peer_start,
                        b: end,
                        owner: if case == "corner owner" {
                            end_fragment
                        } else {
                            peer_id
                        },
                    },
                    "tee branch" => WallJoinParams::Tee {
                        host: peer_id,
                        station: 1.,
                        branch: end,
                    },
                    "tee host before cut" => WallJoinParams::Tee {
                        host: source,
                        station: 0.5,
                        branch: peer_start,
                    },
                    "tee host after cut" => WallJoinParams::Tee {
                        host: end_fragment,
                        station: 1.5 - split_station,
                        branch: peer_start,
                    },
                    _ => unreachable!(),
                }
            };
            let join = WallJoin::new("core.wall_join", expected_join(source, 0.));
            let join_id = join.id();
            before.wall_joins.insert(join_id, join);
            load(&mut h, before.clone());
            let revision = h.app.editor.document.revision();
            let draft = Draft::begin(&h.app, Mode::Split).unwrap();
            if case == "tee host after cut" {
                let near = Point2::new(0.49, 0.);
                assert!(draft.candidate(near).is_err());
                assert!(draft.commit(&mut h.app, near).is_err());
                assert_eq!(h.app.editor.document.model(), &before);
                assert_eq!(h.app.editor.document.revision(), revision);
                assert!(!h.app.editor.document.can_undo());
            }

            let cut = Point2::new(0., 0.);
            let check = |model: &Model| {
                assert_eq!(model.walls.len(), before.walls.len() + 1);
                let new = *model
                    .walls
                    .keys()
                    .find(|id| !before.walls.contains_key(id))
                    .unwrap();
                assert_eq!(model.walls[&source].parameters.end(), cut);
                assert_eq!(model.walls[&new].parameters.start(), cut);
                assert_eq!(model.wall_joins.len(), before.wall_joins.len() + 1);
                assert_eq!(
                    model.wall_joins[&join_id].parameters,
                    expected_join(new, 1.),
                    "{case}"
                );
                let seam = model
                    .wall_joins
                    .values()
                    .find(|join| join.id() != join_id)
                    .unwrap();
                let WallJoinParams::Butt { a, b } = seam.parameters else {
                    panic!("expected a Butt join at the split");
                };
                assert!(
                    [a, b].contains(&anchor(source, End)) && [a, b].contains(&anchor(new, Start))
                );
                model.validate().unwrap();
            };
            check(&draft.candidate(cut).unwrap().model);
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.revision(), revision);
            assert!(!h.app.editor.document.can_undo());
            draft.commit(&mut h.app, cut).unwrap();
            let after = h.app.editor.document.model().clone();
            check(&after);
            assert_eq!(h.app.editor.document.history_stats().undo_entries, 1);
            h.app.history(false);
            assert_eq!(h.app.editor.document.model(), &before);
            h.app.history(true);
            assert_eq!(h.app.editor.document.model(), &after);
        }
    }
}

fn enter_split_station(h: &mut Harness, text: &str) {
    let field = egui::Id::new("wall_split_station");
    let response = h.ctx.read_response(field).expect("Split station field");
    assert!(response.enabled());
    h.click(response.rect.center());
    assert!(h.ctx.memory(|memory| memory.has_focus(field)));
    h.frame(vec![egui::Event::Text(text.into())]);
    h.frame(vec![]);
}

#[test]
fn exact_split_station_uses_typed_metres_from_stored_start_at_both_dpis() {
    use os_model::WallPath;
    for (size, scale) in PROFILES {
        for path in [
            WallPath::Straight {
                start: Point2::new(1., 0.),
                end: Point2::new(-1., 0.),
            },
            WallPath::CircularArc {
                center: Point2::default(),
                radius: 1.25,
                start_angle_rad: 0.45,
                signed_sweep_rad: -1.5 * std::f64::consts::PI,
            },
        ] {
            let mut h = Harness::new(size, scale);
            let mut before = h.app.editor.document.model().clone();
            before.walls.get_mut(&h.wall).unwrap().parameters.path = path;
            load(&mut h, before.clone());
            let history = h.app.editor.document.history_stats();
            let revision = h.app.editor.document.revision();
            let picked = path.point(1.375);
            let expected = path.point(0.625);
            h.app.plans.cameras.get_mut(&h.view).unwrap().center = picked;
            h.app.plans.snaps.enabled = false;
            h.app.begin_wall_transform(Mode::Split);
            h.frame(vec![]);
            let candidate_end = |h: &Harness| {
                let draft = h.app.plans.transform.as_ref().unwrap();
                let candidate = draft.candidate(picked).unwrap();
                candidate.model.walls[&h.wall].parameters.end()
            };
            assert!(candidate_end(&h).distance(picked) < 1e-8);
            enter_split_station(&mut h, "0.625");
            assert!(candidate_end(&h).distance(expected) < 1e-8);
            assert!(
                h.app
                    .plans
                    .transform
                    .as_ref()
                    .unwrap()
                    .candidate(Point2::new(0., 3.))
                    .is_err()
            );

            let pointer = h.point(picked);
            h.press(pointer);
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.revision(), revision);
            assert_eq!(h.app.editor.document.history_stats(), history);
            h.release(pointer);
            h.settle();
            assert!(!h.app.status_error, "{}", h.app.status);
            let after = h.app.editor.document.model();
            assert_eq!(after.walls.len(), before.walls.len() + 1);
            let start = &after.walls[&h.wall].parameters;
            let end = &after
                .walls
                .values()
                .find(|w| !before.walls.contains_key(&w.id()))
                .unwrap()
                .parameters;
            assert!((start.length() - 0.625).abs() < 1e-8);
            assert!(start.end().distance(expected) < 1e-8);
            assert!(end.start().distance(expected) < 1e-8);
            assert!(end.end().distance(path.end()) < 1e-8);
            assert_eq!(
                h.app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );
            h.app.history(false);
            assert_eq!(h.app.editor.document.model(), &before);
        }
    }
}

#[test]
fn exact_split_station_rejects_invalid_text_and_cut_outside_crop() {
    let (size, scale) = PROFILES[0];
    let mut h = Harness::new(size, scale);
    let mut before = h.app.editor.document.model().clone();
    before
        .views
        .get_mut(&h.view)
        .unwrap()
        .parameters
        .plan
        .as_mut()
        .unwrap()
        .crop = Some(os_model::PlanViewCrop {
        min: Point2::new(0., -0.5),
        max: Point2::new(0.8, 0.5),
    });
    let picked = Point2::new(0.5, 0.);
    for text in ["abc", "0.25"] {
        load(&mut h, before.clone());
        let revision = h.app.editor.document.revision();
        let history = h.app.editor.document.history_stats();
        h.app.begin_wall_transform(Mode::Split);
        h.frame(vec![]);
        assert!(
            h.app
                .plans
                .transform
                .as_ref()
                .unwrap()
                .candidate(picked)
                .is_ok()
        );
        enter_split_station(&mut h, text);
        // The pointer is in crop. Station 0.25 on this wall is at x = -0.75.
        assert!(
            h.app
                .plans
                .transform
                .as_ref()
                .unwrap()
                .candidate(picked)
                .is_err()
        );
        h.click(h.point(picked));
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.revision(), revision);
        assert_eq!(h.app.editor.document.history_stats(), history);
    }
}

#[test]
fn corner_menu_picks_preview_history_and_cancellation_both_dpis() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let mut before = h.app.editor.document.model().clone();
        let mut parameters = before.walls[&h.wall].parameters.clone();
        *parameters.path.straight_start_mut().unwrap() = Point2::new(0., 0.25);
        *parameters.path.straight_end_mut().unwrap() = Point2::new(0., 1.);
        let peer = os_model::Wall::new(os_walls::WALL_TYPE, parameters);
        let id = peer.id();
        before.walls.insert(id, peer);
        h.app.editor.pending_geometry.insert(id);
        load(&mut h, before.clone());
        h.app.select(None);
        h.settle();
        h.app.plans.split = true;
        h.frame(vec![]);
        let scene = h.app.editor.scene.clone();
        let camera = h.app.plans.cameras[&h.view];
        let first = h.point(Point2::new(-0.6, 0.));
        let second = h.point(Point2::new(0., 0.7));
        let mut preview_join = None;
        for (escape, stale) in [(true, false), (false, true), (false, false)] {
            h.click_text_in_band("Snaps", 0.0, h.size.y);
            h.frame(vec![]);
            h.click_text_in_band("Wall transforms", 0.0, h.size.y);
            h.frame(vec![]);
            h.click_text_in_band("Trim/Extend to Corner", 0.0, h.size.y);
            h.frame(vec![]);
            h.click(first);
            assert!(h.app.plans.transform.as_ref().unwrap().axis.is_some());
            h.frame(vec![egui::Event::PointerMoved(second)]);
            assert!(h.output.shapes.iter().any(|shape| matches!(&shape.shape,
                egui::Shape::LineSegment { stroke, .. } if stroke.width == 2.0 && stroke.color == theme::ACCENT)),
                "corner preview at {size:?}, scale {scale}, escape {escape}, stale {stale}: {}",
                h.output.shapes.iter().filter_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) => Some(text.galley.text()),
                    _ => None,
                }).filter(|text| text.contains("wall") || text.contains("corner") || text.contains("Pick"))
                    .collect::<Vec<_>>().join(" | "));
            let accent_at = |world: Point2| {
                let p = h.point(world);
                h.output.shapes.iter().any(|shape| {
                    let egui::Shape::LineSegment {
                        points: [a, b],
                        stroke,
                    } = &shape.shape
                    else {
                        return false;
                    };
                    let v = *b - *a;
                    let t = ((p - *a).dot(v) / v.length_sq()).clamp(0., 1.);
                    stroke.width == 2.
                        && stroke.color == theme::ACCENT
                        && p.distance(*a + t * v) < 0.25
                })
            };
            let half = before.walls[&h.wall].parameters.thickness * 0.5;
            assert!(
                accent_at(Point2::new(half, 0.)),
                "owner extends through the junction"
            );
            assert!(!accent_at(Point2::new(0., half)), "contact seam is hidden");
            let draft = h.app.plans.transform.as_ref().unwrap();
            let pick = Point2::new(0., 0.7);
            let first_preview = draft.candidate(pick).unwrap();
            assert_eq!(first_preview.model.wall_joins.len(), 1);
            let join = first_preview.model.wall_joins.values().next().unwrap();
            assert!(
                matches!(join.parameters, os_model::WallJoinParams::Corner { a, b, owner }
                if owner == h.wall && a.wall == owner && a.endpoint == os_model::WallEndpoint::End
                    && b.wall == id && b.endpoint == os_model::WallEndpoint::Start)
            );
            assert_eq!(
                draft.candidate(pick).unwrap().model.wall_joins,
                first_preview.model.wall_joins
            );
            preview_join = Some(join.clone());
            h.press(second);
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.scene, scene);
            assert_eq!(h.app.plans.cameras[&h.view], camera);
            assert!(h.app.plans.endpoint_drag.is_none());
            assert!(!h.app.editor.document.can_undo());
            if escape {
                h.frame(vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }]);
            } else if stale {
                h.app.plans.drawing = Some(h.app.editor.native_wall_plan(h.view).unwrap());
            }
            h.release(second);
            h.settle();
            assert!(h.app.plans.transform.is_none());
            if stale || escape {
                assert_eq!(h.app.editor.document.model(), &before);
                assert_eq!(h.app.editor.scene, scene);
                assert!(!h.app.editor.document.can_undo());
            }
        }
        let mut expected = before.clone();
        let corner = Point2::new(0., 0.);
        *expected
            .walls
            .get_mut(&h.wall)
            .unwrap()
            .parameters
            .path
            .straight_end_mut()
            .unwrap() = corner;
        *expected
            .walls
            .get_mut(&id)
            .unwrap()
            .parameters
            .path
            .straight_start_mut()
            .unwrap() = corner;
        let join = preview_join.unwrap();
        expected.wall_joins.insert(join.id(), join);
        assert_eq!(h.app.editor.document.model(), &expected);
        assert_ne!(h.app.editor.scene, scene);
        assert_eq!(h.app.editor.document.history_stats().undo_entries, 1);
        h.app.history(false);
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.scene, scene);
        h.app.history(true);
        assert_eq!(h.app.editor.document.model(), &expected);
    }
}

#[test]
fn corner_start_extension_preserves_free_jamb_and_settles_lock_atomically() {
    let mut h = Harness::new(PROFILES[0].0, PROFILES[0].1);
    let (door, window, _) =
        install_transform_openings(&mut h, os_model::WindowPanePosition::Center, false);
    for x in [-2., 0.5] {
        let mut before = h.app.editor.document.model().clone();
        let mut parameters = before.walls[&h.wall].parameters.clone();
        *parameters.path.straight_start_mut().unwrap() = Point2::new(x, -1.);
        *parameters.path.straight_end_mut().unwrap() = Point2::new(x, 1.);
        let peer = os_model::Wall::new(os_walls::WALL_TYPE, parameters);
        let id = peer.id();
        before.walls.insert(id, peer);
        before.opening_clearances.insert(
            door,
            os_model::OpeningClearance {
                end: os_model::ClearanceEnd::Start,
                distance: before.openings[&door].parameters.offset,
            },
        );
        load(&mut h, before.clone());
        h.app.select(None);
        let mut draft = Draft::begin(&h.app, Mode::Corner).unwrap();
        draft.axis = Some(Point2::new(0.9, 0.));
        let point = Point2::new(x, 0.8);
        if x < 0. {
            let candidate = draft.candidate(point).unwrap();
            assert_eq!(candidate.model.openings[&door], before.openings[&door]);
            assert_eq!(
                candidate.model.opening_clearances,
                before.opening_clearances
            );
            assert_eq!(
                candidate.model.openings[&window].parameters.offset,
                before.openings[&window].parameters.offset + 1.
            );
        } else {
            assert!(draft.candidate(point).is_err());
            assert!(draft.commit(&mut h.app, point).is_err());
        }
        assert_eq!(h.app.editor.document.model(), &before);
        assert!(!h.app.editor.document.can_undo());
    }
}

#[test]
fn corner_fallback_preserves_centerlines_and_native_failures_are_atomic() {
    use os_model::{Wall, WallAnchor, WallEndpoint, WallJoin, WallJoinParams, WallPath};
    for case in [
        "height",
        "thickness",
        "oblique",
        "opposite",
        "third",
        "short",
        "opening",
    ] {
        let mut h = Harness::new(PROFILES[0].0, PROFILES[0].1);
        let opening = (case == "opening").then(|| {
            install_transform_openings(&mut h, os_model::WindowPanePosition::Center, false)
        });
        let mut before = h.app.editor.document.model().clone();
        let source = &mut before.walls.get_mut(&h.wall).unwrap().parameters;
        *source.path.straight_end_mut().unwrap() = Point2::new(-0.25, 0.);
        let mut peer = source.clone();
        let y = if case == "short" { 0.08 } else { 1. };
        let x = if case == "oblique" { 0.5 } else { 0. };
        peer.path = WallPath::Straight {
            start: Point2::new(0., 0.),
            end: Point2::new(x, y),
        };
        if case == "height" {
            peer.height -= 0.25;
        }
        if case == "thickness" {
            peer.thickness *= 2.;
        }
        let peer = Wall::new(os_walls::WALL_TYPE, peer);
        let id = peer.id();
        before.walls.insert(id, peer);
        if let Some((door, window, _)) = opening {
            before.openings.remove(&door);
            let p = &mut before.openings.get_mut(&window).unwrap().parameters;
            p.host = id;
            p.offset = 0.05;
        }
        if matches!(case, "third" | "opposite") {
            let mut third = before.walls[&h.wall].parameters.clone();
            let x = if case == "third" { 0.05 } else { -1. };
            third.path = WallPath::Straight {
                start: Point2::new(x, -1.),
                end: Point2::new(x, if case == "third" { -0.1 } else { 0. }),
            };
            let third = Wall::new(os_walls::WALL_TYPE, third);
            if case == "opposite" {
                let old = WallJoin::new(
                    "core.wall_join",
                    WallJoinParams::Corner {
                        a: WallAnchor {
                            wall: h.wall,
                            endpoint: WallEndpoint::Start,
                        },
                        b: WallAnchor {
                            wall: third.id(),
                            endpoint: WallEndpoint::End,
                        },
                        owner: h.wall,
                    },
                );
                before.wall_joins.insert(old.id(), old);
            }
            before.walls.insert(third.id(), third);
        }
        load(&mut h, before.clone());
        let mut draft = Draft::begin(&h.app, Mode::Corner).unwrap();
        draft.axis = Some(Point2::new(-0.6, 0.));
        let point = Point2::new(x * 0.8, y * 0.8);
        if matches!(case, "height" | "thickness" | "oblique" | "opposite") {
            let candidate = draft.candidate(point).unwrap();
            assert_eq!(
                candidate.model.walls[&h.wall].parameters.end(),
                Point2::default()
            );
            let extra = usize::from(case == "opposite");
            assert_eq!(
                candidate.model.wall_joins.len(),
                before.wall_joins.len() + extra
            );
            for (id, old) in &before.wall_joins {
                assert_eq!(&candidate.model.wall_joins[id], old);
            }
            if case == "opposite" {
                // Pick the old neighbor and attempt to move its occupied end.
                draft.axis = Some(Point2::new(-1., -0.7));
                assert!(draft.candidate(Point2::new(-0.6, 0.)).is_err());
            }
        } else {
            assert!(draft.candidate(point).is_err(), "{case}");
            assert!(draft.commit(&mut h.app, point).is_err(), "{case}");
        }
        assert_eq!(h.app.editor.document.model(), &before);
        assert!(!h.app.editor.document.can_undo());
    }
}

#[test]
fn fillet_menu_radius_preview_and_atomic_history_both_dpis() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let mut before = h.app.editor.document.model().clone();
        let mut peer = before.walls[&h.wall].parameters.clone();
        peer.path = os_model::WallPath::Straight {
            start: Point2::new(0., 0.6),
            end: Point2::new(0., 1.5),
        };
        let peer = os_model::Wall::new(os_walls::WALL_TYPE, peer);
        let second = peer.id();
        before
            .element_lifecycles
            .insert(second, before.element_lifecycle(h.wall).unwrap());
        before.walls.insert(second, peer);
        h.app.editor.pending_geometry.insert(second);
        load(&mut h, before.clone());
        h.app.select(None);
        h.settle();
        h.click_text_in_band("Snaps", 0., h.size.y);
        h.frame(vec![]);
        h.click_text_in_band("Wall transforms", 0., h.size.y);
        h.frame(vec![]);
        h.click_text_in_band("Fillet", 0., h.size.y);
        h.frame(vec![]);
        let field = egui::Id::new("wall_fillet_radius");
        let input = h.ctx.read_response(field).expect("Radius (m) field");
        h.click(input.rect.center());
        assert!(h.ctx.memory(|m| m.has_focus(field)));
        h.frame(vec![
            egui::Event::Key {
                key: egui::Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            },
            egui::Event::Text("0.3".into()),
        ]);
        h.click(h.point(Point2::new(-0.75, 0.)));
        let target = h.point(Point2::new(0., 1.));
        h.frame(vec![egui::Event::PointerMoved(target)]);
        let draft = h.app.plans.transform.as_ref().unwrap();
        let preview = draft.candidate(Point2::new(0., 1.)).unwrap();
        let (id, arc) = preview
            .model
            .walls
            .iter()
            .find(|(id, _)| !before.walls.contains_key(id))
            .unwrap();
        let path = arc.parameters.path;
        assert!(matches!(path, os_model::WallPath::CircularArc { radius, .. } if radius == 0.3));
        assert!(path.start().distance(Point2::new(-0.3, 0.)) < 1e-10);
        assert!(path.end().distance(Point2::new(0., 0.3)) < 1e-10);
        assert_eq!(preview.model.walls[&h.wall].parameters.end(), path.start());
        assert_eq!(preview.model.walls[&second].parameters.start(), path.end());
        assert_eq!(
            preview.model.element_lifecycle(*id),
            before.element_lifecycle(h.wall)
        );
        assert_eq!(preview.model.wall_joins, before.wall_joins);
        h.press(target);
        assert_eq!(h.app.editor.document.model(), &before);
        h.release(target);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &preview.model);
        assert!(h.app.editor.scene.contains_key(id));
        assert_eq!(h.app.editor.document.history_stats().undo_entries, 1);
        h.app.history(false);
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.history(true);
        assert_eq!(h.app.editor.document.model(), &preview.model);
    }
}

#[test]
fn fillet_setback_into_hosted_door_rejects_entire_typed_edit() {
    let mut h = Harness::new(PROFILES[0].0, PROFILES[0].1);
    let (door, _, _) =
        install_transform_openings(&mut h, os_model::WindowPanePosition::Center, true);
    let mut before = h.app.editor.document.model().clone();
    before.openings.get_mut(&door).unwrap().parameters.offset = 0.4;
    let resolved = before.resolve_wall(h.wall).unwrap().parameters.thickness;
    before.walls.get_mut(&h.wall).unwrap().parameters.thickness = 1.2;
    let mut peer = before.walls[&h.wall].parameters.clone();
    peer.thickness = resolved;
    peer.path = os_model::WallPath::Straight {
        start: Point2::new(-1., 0.7),
        end: Point2::new(-1., 1.5),
    };
    let peer = os_model::Wall::new(os_walls::WALL_TYPE, peer);
    before
        .element_lifecycles
        .insert(peer.id(), before.element_lifecycle(h.wall).unwrap());
    before.walls.insert(peer.id(), peer);
    load(&mut h, before.clone());
    let mut draft = Draft::begin(&h.app, Mode::Fillet).unwrap();
    draft.axis = Some(Point2::new(0.9, 0.));
    let pick = Point2::new(-1., 1.);
    draft.exact_length = "0.25".into();
    let good = draft.candidate(pick).unwrap().model;
    let (id, arc) = good
        .walls
        .iter()
        .find(|(id, _)| !before.walls.contains_key(id))
        .unwrap();
    assert_eq!(arc.parameters.thickness, resolved);
    assert_eq!(good.walls[&h.wall].parameters.thickness, 1.2);
    let mut assignment = before.wall_type_assignments[&h.wall];
    assignment.flipped = !assignment.flipped;
    assert_eq!(good.wall_type_assignments[id], assignment);
    assert!((good.openings[&door].parameters.offset - 0.15).abs() < 1e-10);
    // Increasing the setback past 0.4 m would cut off the door's start jamb.
    draft.exact_length = "0.5".into();
    let history = h.app.editor.document.history_stats();
    let scene = h.app.editor.scene.clone();
    assert!(draft.candidate(pick).is_err());
    assert!(draft.commit(&mut h.app, pick).is_err());
    assert_eq!(h.app.editor.document.model(), &before);
    assert_eq!(h.app.editor.document.history_stats(), history);
    assert_eq!(h.app.editor.scene, scene);
}

#[test]
fn fillet_room_preserves_identity_area_and_linked_ceiling_or_rejects_atomically() {
    use os_geometry::rooms::derive_path_faces;
    for case in ["round corner", "consumed seed", "consumed ceiling hole"] {
        let mut h = Harness::new(PROFILES[0].0, PROFILES[0].1);
        let (_, _, room) = dependencies(&mut h, false);
        let mut before = h.app.editor.document.model().clone();
        let level = before.rooms[&room].parameters.level;
        let lifecycle = before.element_lifecycle(h.wall).unwrap();
        for id in before.walls.keys() {
            before.element_lifecycles.insert(*id, lifecycle);
        }
        before.element_lifecycles.insert(room, lifecycle);
        if case == "consumed seed" {
            before.rooms.get_mut(&room).unwrap().parameters.seed = Point2::new(0.98, 0.02);
        }
        let seed = before.rooms[&room].parameters.seed;
        let faces = derive_path_faces(&before.room_boundary_paths(level).unwrap()).unwrap();
        let original_face = faces.assign_seed(seed).unwrap();
        let tag = os_model::RoomTag::new(
            "core.room_tag",
            os_model::RoomTagParams {
                view: h.view,
                room,
                position: seed,
            },
        );
        before.room_tags.insert(tag.id(), tag);
        let holes = if case == "consumed ceiling hole" {
            vec![vec![
                Point2::new(0.96, 0.01),
                Point2::new(0.96, 0.03),
                Point2::new(0.98, 0.03),
                Point2::new(0.98, 0.01),
            ]]
        } else {
            Vec::new()
        };
        let ceiling = os_model::Ceiling::new(
            "core.ceiling",
            os_model::CeilingParams {
                name: "Preserved finish".into(),
                level,
                material: None,
                boundary_room: Some(room),
                boundary: original_face.boundary.clone(),
                holes,
                thickness: 0.12,
                elevation_offset: 2.5,
            },
        );
        let ceiling_id = ceiling.id();
        before.element_lifecycles.insert(ceiling_id, lifecycle);
        before.ceilings.insert(ceiling_id, ceiling);
        load(&mut h, before.clone());
        let mut draft = Draft::begin(&h.app, Mode::Fillet).unwrap();
        draft.axis = Some(Point2::new(0.85, 0.));
        draft.exact_length = "0.25".into();
        let pick = Point2::new(1., 1.);
        if case != "round corner" {
            let err = draft.commit(&mut h.app, pick).unwrap_err().to_string();
            assert!(
                err.to_lowercase().contains(if case == "consumed seed" {
                    "seed"
                } else {
                    "ceiling"
                }),
                "{err}"
            );
            assert_eq!(h.app.editor.document.model(), &before);
            assert!(!h.app.editor.document.can_undo());
            continue;
        }
        let preview = draft.candidate(pick).unwrap();
        let mut walls_only = Document::from_model(before.clone()).unwrap();
        let edits = preview
            .commands
            .iter()
            .filter(|cmd| !matches!(cmd, Command::UpdateRoom { .. }))
            .cloned()
            .collect();
        walls_only
            .execute("Check wall invalidation", edits)
            .unwrap();
        assert!(
            walls_only
                .drain_events()
                .iter()
                .any(|event| event.invalidated.contains(&ceiling_id))
        );
        let after = preview.model;
        let mut expected_room = before.rooms[&room].clone();
        let signature = &after.rooms[&room].parameters.boundary_signature;
        assert_eq!(
            signature.len(),
            expected_room.parameters.boundary_signature.len() + 1
        );
        expected_room.parameters.boundary_signature = signature.clone();
        assert_eq!(after.rooms[&room], expected_room);
        assert_eq!(after.room_tags, before.room_tags);
        assert_eq!(after.ceilings, before.ceilings);
        let key = FaceKey::from_host_signature(signature).unwrap();
        let faces = derive_path_faces(
            &after
                .room_boundary_paths_at_phase(level, lifecycle.created_in)
                .unwrap(),
        )
        .unwrap();
        let face = faces.resolve_seed(seed, &key).unwrap();
        let lost_area = 0.25_f64.powi(2) * (1. - std::f64::consts::FRAC_PI_4);
        assert!((original_face.area_m2 - face.area_m2 - lost_area).abs() < 1e-6);
        let effective = os_geometry::ceilings::CeilingResolver::default()
            .effective_parameters_at_phase(
                &after,
                &after.ceilings[&ceiling_id].parameters,
                lifecycle.created_in,
            )
            .unwrap()
            .unwrap();
        assert_eq!(effective.boundary, face.boundary);
        draft.commit(&mut h.app, pick).unwrap();
        assert_eq!(h.app.editor.document.model(), &after);
        assert_eq!(
            h.app.editor.scene[&ceiling_id],
            os_geometry::ceilings::ceiling_mesh(
                &effective,
                after.levels[&level].parameters.elevation
            )
            .unwrap()
        );
        assert_eq!(h.app.editor.document.history_stats().undo_entries, 1);
        h.app.history(false);
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.history(true);
        assert_eq!(h.app.editor.document.model(), &after);
    }
}

#[test]
fn fillet_room_shared_partition_keeps_two_rooms_on_opposite_arc_sides() {
    use os_geometry::rooms::derive_path_faces;
    let mut h = Harness::new(PROFILES[0].0, PROFILES[0].1);
    let mut before = h.app.editor.document.model().clone();
    let lifecycle = before.element_lifecycle(h.wall).unwrap();
    let source = &mut before.walls.get_mut(&h.wall).unwrap().parameters;
    let level = source.level;
    source.path = os_model::WallPath::Straight {
        start: Point2::new(-2., 0.),
        end: Point2::default(),
    };
    let template = source.clone();
    // The L connects the west and north sides of a 4 m square.
    for ((x, y), (u, v)) in [
        ((0., 0.), (0., 2.)),
        ((-2., -2.), (2., -2.)),
        ((2., -2.), (2., 2.)),
        ((2., 2.), (-2., 2.)),
        ((-2., 2.), (-2., -2.)),
    ] {
        let mut parameters = template.clone();
        parameters.path = os_model::WallPath::Straight {
            start: Point2::new(x, y),
            end: Point2::new(u, v),
        };
        let wall = os_model::Wall::new(os_walls::WALL_TYPE, parameters);
        before.element_lifecycles.insert(wall.id(), lifecycle);
        before.walls.insert(wall.id(), wall);
    }
    let faces = derive_path_faces(&before.room_boundary_paths(level).unwrap()).unwrap();
    assert_eq!(faces.faces.len(), 2);
    load(&mut h, before);
    let rooms = [Point2::new(-1., 1.), Point2::new(1., -1.)].map(|seed| {
        crate::room_tools::create_at_in_phase(
            &mut h.app.editor,
            level,
            seed,
            faces.assign_seed(seed).unwrap().key.host_signature(),
            Some(lifecycle.created_in),
        )
        .unwrap()
    });
    let before = h.app.editor.document.model().clone();
    load(&mut h, before.clone());
    let mut draft = Draft::begin(&h.app, Mode::Fillet).unwrap();
    draft.axis = Some(Point2::new(-1., 0.));
    draft.exact_length = "0.4".into();
    draft.commit(&mut h.app, Point2::new(0., 1.)).unwrap();
    let after = h.app.editor.document.model();
    let arc = *after
        .walls
        .keys()
        .find(|id| !before.walls.contains_key(id))
        .unwrap();
    let faces = derive_path_faces(
        &after
            .room_boundary_paths_at_phase(level, lifecycle.created_in)
            .unwrap(),
    )
    .unwrap();
    assert_eq!(faces.faces.len(), 2);
    let sides = rooms.map(|room| {
        let p = &after.rooms[&room].parameters;
        let signature = &p.boundary_signature;
        assert_eq!(
            signature.len(),
            before.rooms[&room].parameters.boundary_signature.len() + 1
        );
        assert_eq!(
            &faces.assign_seed(p.seed).unwrap().key.host_signature(),
            signature
        );
        signature
            .iter()
            .find(|side| side.0.host_id() == Some(arc))
            .unwrap()
            .1
    });
    assert_ne!(sides[0], sides[1]);
    h.app.history(false);
    assert_eq!(h.app.editor.document.model(), &before);
}

#[test]
fn trim_multiple_menu_stages_mixed_ends_rejects_last_source_and_commits_once_both_dpis() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let mut before = h.app.editor.document.model().clone();
        let mut add_wall = |a, b| {
            let mut p = before.walls[&h.wall].parameters.clone();
            p.path = os_model::WallPath::Straight { start: a, end: b };
            let wall = os_model::Wall::new(os_walls::WALL_TYPE, p);
            let id = wall.id();
            before.walls.insert(id, wall);
            id
        };
        let boundary = add_wall(Point2::new(0., -1.), Point2::new(0., 0.85));
        let extend = add_wall(Point2::new(0.35, 0.55), Point2::new(1.3, 0.55));
        let misses = add_wall(Point2::new(-1., 1.25), Point2::new(1., 1.25));
        h.app
            .editor
            .pending_geometry
            .extend([boundary, extend, misses]);
        load(&mut h, before.clone());
        h.app.select(None);
        h.settle();
        let scene = h.app.editor.scene.clone();
        for cancel in [true, false] {
            h.click_text_in_band("Snaps", 0., h.size.y);
            h.frame(vec![]);
            h.click_text_in_band("Wall transforms", 0., h.size.y);
            h.frame(vec![]);
            h.click_text_in_band("Trim/Extend Multiple", 0., h.size.y);
            h.frame(vec![]);
            h.click(h.point(Point2::new(0., -0.6)));
            h.click(h.point(Point2::new(-0.7, 0.)));
            assert_eq!(h.app.plans.transform.as_ref().unwrap().multiple_count(), 1);
            h.click(h.point(Point2::new(0.9, 0.55)));
            assert_eq!(h.app.plans.transform.as_ref().unwrap().multiple_count(), 2);
            h.click(h.point(Point2::new(0.9, 0.55)));
            assert_eq!(h.app.plans.transform.as_ref().unwrap().multiple_count(), 1);
            h.click(h.point(Point2::new(0.9, 0.55)));
            h.click(h.point(Point2::new(-0.7, 1.25)));
            assert_eq!(h.app.plans.transform.as_ref().unwrap().multiple_count(), 2);
            assert!(h.output.shapes.iter().any(|s| matches!(&s.shape,
                egui::Shape::Text(t) if t.galley.text().contains("misses the finite boundary"))));
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.scene, scene);
            assert!(!h.app.editor.document.can_undo());
            if cancel {
                h.frame(vec![escape()]);
                assert!(h.app.plans.transform.is_none());
                assert_eq!(h.app.editor.document.model(), &before);
            } else {
                h.click_text_in_band("Apply (2)", 0., h.size.y);
                h.settle();
            }
        }
        let mut expected = before.clone();
        *expected
            .walls
            .get_mut(&h.wall)
            .unwrap()
            .parameters
            .path
            .straight_end_mut()
            .unwrap() = Point2::default();
        *expected
            .walls
            .get_mut(&extend)
            .unwrap()
            .parameters
            .path
            .straight_start_mut()
            .unwrap() = Point2::new(0., 0.55);
        assert_eq!(h.app.editor.document.model(), &expected);
        for id in [h.wall, extend] {
            assert_eq!(
                h.app.editor.scene[&id],
                crate::opening_tools::host_mesh(&expected, id).unwrap()
            );
        }
        assert_eq!(h.app.editor.document.history_stats().undo_entries, 1);
        h.app.history(false);
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.history(true);
        assert_eq!(h.app.editor.document.model(), &expected);
    }
}

#[test]
fn trim_multiple_hidden_door_blocks_last_source_and_preserves_pending_edit() {
    let mut h = Harness::new(PROFILES[0].0, PROFILES[0].1);
    let (door, _, _) =
        install_transform_openings(&mut h, os_model::WindowPanePosition::Center, false);
    let boundary = add_trim_boundary(&mut h, -0.5);
    let mut before = h.app.editor.document.model().clone();
    before
        .plan_hidden_openings
        .entry(h.view)
        .or_default()
        .insert(door);
    let mut p = before.walls[&h.wall].parameters.clone();
    p.path = os_model::WallPath::Straight {
        start: Point2::new(-1., 0.6),
        end: Point2::new(1., 0.6),
    };
    let peer = os_model::Wall::new(os_walls::WALL_TYPE, p);
    let valid = peer.id();
    before.walls.insert(valid, peer);
    h.app.editor.pending_geometry.insert(valid);
    load(&mut h, before.clone());
    h.app.select(None);
    h.app.begin_wall_transform(Mode::TrimMultiple);
    h.frame(vec![]);
    h.click(h.point(Point2::new(-0.5, -0.7)));
    h.click(h.point(Point2::new(0.8, 0.6)));
    assert_eq!(h.app.plans.transform.as_ref().unwrap().multiple_count(), 1);
    let scene = h.app.editor.scene.clone();
    let history = h.app.editor.document.history_stats();
    // Moving the start to x=-0.5 would leave the hidden door's start jamb at x=-0.8.
    h.click(h.point(Point2::new(0.85, 0.)));
    assert_eq!(h.app.plans.transform.as_ref().unwrap().multiple_count(), 1);
    assert_eq!(h.app.editor.document.model(), &before);
    assert_eq!(h.app.editor.scene, scene);
    assert_eq!(h.app.editor.document.history_stats(), history);
    h.click_text_in_band("Apply (1)", 0., h.size.y);
    h.settle();
    let mut expected = before.clone();
    *expected
        .walls
        .get_mut(&valid)
        .unwrap()
        .parameters
        .path
        .straight_start_mut()
        .unwrap() = Point2::new(-0.5, 0.6);
    assert_eq!(h.app.editor.document.model(), &expected);
    assert_eq!(expected.walls[&boundary], before.walls[&boundary]);
    h.app.history(false);
    assert_eq!(h.app.editor.document.model(), &before);
}

#[test]
fn trim_multiple_room_tail_preserves_ceiling_and_rejects_direct_and_indirect_breaks() {
    use os_geometry::rooms::derive_path_faces;
    let mut h = Harness::new(PROFILES[0].0, PROFILES[0].1);
    let (_, _, room) = dependencies(&mut h, false);
    let mut before = h.app.editor.document.model().clone();
    let level = before.rooms[&room].parameters.level;
    let lifecycle = before.element_lifecycle(h.wall).unwrap();
    for wall in before.walls.values_mut() {
        wall.parameters.path.straight_start_mut().unwrap().y *= 0.5;
        wall.parameters.path.straight_end_mut().unwrap().y *= 0.5;
        // Both horizontal room sides extend beyond the finite east wall.
        if wall.parameters.start() == Point2::new(1., 1.) {
            wall.parameters.path.straight_start_mut().unwrap().x = 1.7;
        }
        before.element_lifecycles.insert(wall.id(), lifecycle);
    }
    let bottom = &mut before.walls.get_mut(&h.wall).unwrap().parameters;
    bottom.path.straight_end_mut().unwrap().x = 1.7;
    let mut spur = bottom.clone();
    spur.path = os_model::WallPath::Straight {
        start: Point2::new(-1., 0.6),
        end: Point2::new(-0.45, 0.6),
    };
    let spur = os_model::Wall::new(os_walls::WALL_TYPE, spur);
    let spur_id = spur.id();
    before.element_lifecycles.insert(spur_id, lifecycle);
    before.walls.insert(spur_id, spur);
    let seed = Point2::new(0., 0.3);
    before.rooms.get_mut(&room).unwrap().parameters.seed = seed;
    before.element_lifecycles.insert(room, lifecycle);
    let faces = derive_path_faces(&before.room_boundary_paths(level).unwrap()).unwrap();
    let face = faces.assign_seed(seed).unwrap();
    assert_eq!(
        face.key.host_signature(),
        before.rooms[&room].parameters.boundary_signature
    );
    assert!(!face.key.as_signature().iter().any(|s| s.0 == spur_id));
    let tag = os_model::RoomTag::new(
        "core.room_tag",
        os_model::RoomTagParams {
            view: h.view,
            room,
            position: seed,
        },
    );
    before.room_tags.insert(tag.id(), tag);
    let ceiling = os_model::Ceiling::new(
        "core.ceiling",
        os_model::CeilingParams {
            name: "Tail trim ceiling".into(),
            level,
            boundary_room: Some(room),
            boundary: face.boundary.clone(),
            material: None,
            holes: Vec::new(),
            elevation_offset: 2.5,
            thickness: 0.1,
        },
    );
    let ceiling_id = ceiling.id();
    before.element_lifecycles.insert(ceiling_id, lifecycle);
    before.ceilings.insert(ceiling_id, ceiling);
    h.app
        .editor
        .pending_geometry
        .extend(before.walls.keys().copied().chain([ceiling_id]));
    load(&mut h, before.clone());
    let scene = h.app.editor.scene.clone();
    h.app.begin_wall_transform(Mode::TrimMultiple);
    h.frame(vec![]);
    h.click(h.point(Point2::new(1., 0.4)));
    h.click(h.point(Point2::new(0.75, 0.)));
    assert_eq!(h.app.plans.transform.as_ref().unwrap().multiple_count(), 1);
    // Keep only the north wall's outer tail, then try extending the non-boundary spur.
    for pick in [Point2::new(1.45, 1.), Point2::new(-0.7, 0.6)] {
        h.click(h.point(pick));
        assert_eq!(h.app.plans.transform.as_ref().unwrap().multiple_count(), 1);
        assert!(h.output.shapes.iter().any(|s| matches!(&s.shape,
            egui::Shape::Text(t) if t.galley.text().contains("Wall edit would change an authored room boundary"))));
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.scene, scene);
    }
    h.click_text_in_band("Apply (1)", 0., h.size.y);
    h.settle();
    let mut expected = before.clone();
    expected
        .walls
        .get_mut(&h.wall)
        .unwrap()
        .parameters
        .path
        .straight_end_mut()
        .unwrap()
        .x = 1.;
    assert_eq!(h.app.editor.document.model(), &expected);
    assert_eq!(h.app.editor.scene[&ceiling_id], scene[&ceiling_id]);
    assert_eq!(h.app.editor.document.history_stats().undo_entries, 1);
    h.app.history(false);
    assert_eq!(h.app.editor.document.model(), &before);
    assert_eq!(h.app.editor.scene, scene);
}

#[test]
fn trim_multiple_can_close_an_empty_enclosure_before_placing_rooms() {
    close_unassigned_enclosure(false);
}

#[test]
fn trim_multiple_closes_unassigned_enclosure_beside_unchanged_authored_room() {
    close_unassigned_enclosure(true);
}

fn close_unassigned_enclosure(with_room: bool) {
    use os_geometry::rooms::derive_path_faces;
    let (size, scale) = PROFILES[0];
    let mut h = Harness::new(size, scale);
    let mut before = h.app.editor.document.model().clone();
    let source = &mut before.walls.get_mut(&h.wall).unwrap().parameters;
    *source.path.straight_end_mut().unwrap() = Point2::new(0.6, 0.);
    let level = source.level;
    let template = source.clone();
    let mut sides = vec![
        ((1., 0.), (1., 1.)),
        ((1., 1.), (-1., 1.)),
        ((-1., 1.), (-1., 0.)),
    ];
    let lifecycle = before.element_lifecycle(h.wall).unwrap();
    if with_room {
        sides.extend([
            ((2., 0.), (4., 0.)),
            ((4., 0.), (4., 1.)),
            ((4., 1.), (2., 1.)),
            ((2., 1.), (2., 0.)),
        ]);
    }
    for (start, end) in sides {
        let mut parameters = template.clone();
        parameters.path = os_model::WallPath::Straight {
            start: Point2::new(start.0, start.1),
            end: Point2::new(end.0, end.1),
        };
        let wall = os_model::Wall::new(os_walls::WALL_TYPE, parameters);
        before.element_lifecycles.insert(wall.id(), lifecycle);
        before.walls.insert(wall.id(), wall);
    }
    let faces = |model: &Model| {
        derive_path_faces(
            &model
                .room_boundary_paths_at_phase(level, lifecycle.created_in)
                .unwrap(),
        )
        .unwrap()
    };
    let original = faces(&before);
    let new_seed = Point2::new(0., 0.5);
    assert!(original.assign_seed(new_seed).is_err());
    assert_eq!(original.faces.len(), usize::from(with_room));
    h.app
        .editor
        .pending_geometry
        .extend(before.walls.keys().copied());
    load(&mut h, before);
    let authored_seed = Point2::new(3., 0.5);
    if with_room {
        let face = original.assign_seed(authored_seed).unwrap();
        crate::room_tools::create_at_in_phase(
            &mut h.app.editor,
            level,
            authored_seed,
            face.key.host_signature(),
            Some(lifecycle.created_in),
        )
        .unwrap();
    }
    let before = h.app.editor.document.model().clone();
    load(&mut h, before.clone());
    h.app.begin_wall_transform(Mode::TrimMultiple);
    h.frame(vec![]);
    h.click(h.point(Point2::new(1., 0.5)));
    h.click(h.point(Point2::new(0., 0.)));
    assert_eq!(h.app.plans.transform.as_ref().unwrap().multiple_count(), 1);
    h.frame(vec![]);
    h.click_text_in_band("Apply (1)", 0., h.size.y);
    let model = h.app.editor.document.model();
    let after = faces(model);
    assert_eq!(after.faces.len(), original.faces.len() + 1);
    let new_face = after.assign_seed(new_seed).unwrap();
    assert!(
        model
            .rooms
            .values()
            .all(|r| r.parameters.boundary_signature != new_face.key.host_signature())
    );
    if with_room {
        assert_eq!(
            after.assign_seed(authored_seed).unwrap(),
            original.assign_seed(authored_seed).unwrap()
        );
    }
    let mut expected = before.clone();
    expected
        .walls
        .get_mut(&h.wall)
        .unwrap()
        .parameters
        .path
        .straight_end_mut()
        .unwrap()
        .x = 1.;
    assert_eq!(model, &expected);
    h.app.history(false);
    assert_eq!(h.app.editor.document.model(), &before);
}

#[test]
fn trim_multiple_arc_menu_selects_crossing_by_boundary_pick_both_dpis() {
    use std::f64::consts::{FRAC_PI_4, PI};
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let mut before = h.app.editor.document.model().clone();
        let mut p = before.walls[&h.wall].parameters.clone();
        p.path = os_model::WallPath::CircularArc {
            center: Point2::default(),
            radius: 0.75,
            start_angle_rad: FRAC_PI_4,
            signed_sweep_rad: -1.5 * PI,
        };
        let path = p.path;
        let arc = os_model::Wall::new(os_walls::WALL_TYPE, p);
        h.app.editor.pending_geometry.insert(arc.id());
        before.walls.insert(arc.id(), arc);
        load(&mut h, before.clone());
        h.app.select(None);
        h.settle();
        for (angle, x) in [(-FRAC_PI_4, 0.75), (-3. * FRAC_PI_4, -0.75)] {
            h.click_text_in_band("Snaps", 0., h.size.y);
            h.frame(vec![]);
            h.click_text_in_band("Wall transforms", 0., h.size.y);
            h.frame(vec![]);
            h.click_text_in_band("Trim/Extend Multiple", 0., h.size.y);
            h.frame(vec![]);
            let station = (FRAC_PI_4 - angle) * 0.75;
            h.click(h.point(path.point(station)));
            // The source pick stays fixed while the boundary pick changes.
            h.click(h.point(Point2::default()));
            assert_eq!(h.app.plans.transform.as_ref().unwrap().multiple_count(), 1);
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.history_stats().undo_entries, 0);
            h.frame(vec![]);
            h.click_text_in_band("Apply (1)", 0., h.size.y);
            h.settle();
            let mut expected = before.clone();
            let source = &mut expected.walls.get_mut(&h.wall).unwrap().parameters.path;
            let endpoint = if x > 0. {
                source.straight_end_mut()
            } else {
                source.straight_start_mut()
            }
            .unwrap();
            *endpoint = Point2::new(x, 0.);
            assert_eq!(h.app.editor.document.model(), &expected);
            assert_eq!(h.app.editor.document.history_stats().undo_entries, 1);
            h.app.history(false);
            h.settle();
            assert_eq!(h.app.editor.document.model(), &before);
        }
    }
}

#[test]
fn trim_multiple_curved_start_menu_preserves_hosted_jambs_and_undo_both_dpis() {
    use std::f64::consts::FRAC_PI_2;
    for (size, scale) in PROFILES {
        for lock_door in [false, true] {
            let mut h = Harness::new(size, scale);
            let (door, window, _) =
                install_transform_openings(&mut h, os_model::WindowPanePosition::Center, true);
            let mut before = h.app.editor.document.model().clone();
            let source = os_model::WallPath::CircularArc {
                center: Point2::default(),
                radius: 1.2,
                start_angle_rad: 0.,
                signed_sweep_rad: 2.,
            };
            before.walls.get_mut(&h.wall).unwrap().parameters.path = source;
            if lock_door {
                before.opening_clearances.insert(
                    door,
                    os_model::OpeningClearance {
                        end: os_model::ClearanceEnd::Start,
                        distance: before.openings[&door].parameters.offset,
                    },
                );
            }
            let mut p = before.walls[&h.wall].parameters.clone();
            p.path = os_model::WallPath::Straight {
                start: Point2::new(0., -1.6),
                end: Point2::new(0., 1.6),
            };
            let boundary = os_model::Wall::new(os_walls::WALL_TYPE, p);
            let id = boundary.id();
            before.walls.insert(id, boundary);
            h.app
                .editor
                .pending_geometry
                .extend([h.wall, id, door, window]);
            load(&mut h, before.clone());
            h.app.select(None);
            h.settle();
            let scene = h.app.editor.scene.clone();
            for boundary_y in [0.9, -0.9] {
                h.click_text_in_band("Snaps", 0., h.size.y);
                h.frame(vec![]);
                h.click_text_in_band("Wall transforms", 0., h.size.y);
                h.frame(vec![]);
                h.click_text_in_band("Trim/Extend Multiple", 0., h.size.y);
                h.frame(vec![]);
                h.click(h.point(Point2::new(0., boundary_y)));
                h.click(h.point(source.point(2.1)));
                if boundary_y > 0. {
                    // The upper crossing cuts off a hosted opening. The lower
                    // crossing is valid but must require a new boundary pick.
                    assert_eq!(h.app.plans.transform.as_ref().unwrap().multiple_count(), 0);
                    assert_eq!(h.app.editor.document.model(), &before);
                    h.frame(vec![escape()]);
                }
            }
            assert_eq!(h.app.plans.transform.as_ref().unwrap().multiple_count(), 1);
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.scene, scene);
            h.frame(vec![]);
            h.click_text_in_band("Apply (1)", 0., h.size.y);
            h.settle();
            let after = h.app.editor.document.model();
            let path = after.walls[&h.wall].parameters.path;
            assert!(path.start().distance(Point2::new(0., -1.2)) < 1e-12);
            assert!(path.end().distance(source.end()) < 1e-12);
            let mut expected = before.clone();
            expected.walls.get_mut(&h.wall).unwrap().parameters.path =
                os_model::WallPath::CircularArc {
                    center: Point2::default(),
                    radius: 1.2,
                    start_angle_rad: -FRAC_PI_2,
                    signed_sweep_rad: 2. + FRAC_PI_2,
                };
            for opening in [door, window] {
                if lock_door && opening == door {
                    continue;
                }
                let p = &mut expected.openings.get_mut(&opening).unwrap().parameters;
                let old_offset = p.offset;
                p.offset += 1.2 * FRAC_PI_2;
                let width = before
                    .resolve_opening(&before.openings[&opening].parameters)
                    .unwrap()
                    .width;
                for jamb in [0., width] {
                    assert!(
                        path.point(after.openings[&opening].parameters.offset + jamb)
                            .distance(source.point(old_offset + jamb))
                            < 1e-12
                    );
                }
            }
            assert_eq!(after, &expected);
            assert_eq!(h.app.editor.document.history_stats().undo_entries, 1);
            h.app.history(false);
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.scene, scene);
        }
    }
}

#[test]
fn trim_multiple_tee_menu_stages_exact_contacts_and_host_seams_both_dpis() {
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let (door, window, _) =
            install_transform_openings(&mut h, os_model::WindowPanePosition::Center, false);
        let mut before = h.app.editor.document.model().clone();
        let host = h.wall;
        before.openings.remove(&window);
        let opening = &mut before.openings.get_mut(&door).unwrap().parameters;
        opening.offset = 1.425;
        opening.width_override = Some(0.35);
        before
            .plan_hidden_openings
            .entry(h.view)
            .or_default()
            .insert(door);
        let angle: f64 = if scale == 1. { 0. } else { 0.31 };
        let (s, c) = angle.sin_cos();
        let point = |x: f64, y: f64| Point2::new(c * x - s * y, s * x + c * y);
        before.walls.get_mut(&host).unwrap().parameters.path = os_model::WallPath::Straight {
            start: point(-1.6, 0.),
            end: point(1.6, 0.),
        };
        let mut branches = vec![];
        for (x, side) in [(-0.65, 1.), (0.65, 1.), (-0.65, -1.), (0., 1.)] {
            let mut p = before.walls[&host].parameters.clone();
            p.path = os_model::WallPath::Straight {
                start: point(x, 0.5 * side),
                end: point(x, 1.3 * side),
            };
            let wall = os_model::Wall::new(os_walls::WALL_TYPE, p);
            branches.push(wall.id());
            before.walls.insert(wall.id(), wall);
        }
        h.app
            .editor
            .pending_geometry
            .extend(before.walls.keys().copied().chain([door, window]));
        load(&mut h, before.clone());
        h.app.select(None);
        h.settle();
        let ctx = h.app.editor.native_plan_context(h.view).unwrap();
        let original = h.app.editor.native_drawing(h.view).unwrap();
        let host_items = |drawing: &os_render::plan::PlanDrawing, ctx| {
            drawing
                .items(ctx)
                .unwrap()
                .iter()
                .filter(|i| i.entity == host)
                .cloned()
                .collect::<Vec<_>>()
        };
        for label in ["Snaps", "Wall transforms", "Trim/Extend and Join"] {
            h.click_text_in_band(label, 0., h.size.y);
            h.frame(vec![]);
        }
        h.click(h.point(point(0.4, 0.)));
        let ids = |draft: &Draft| {
            draft
                .staged_commands()
                .filter_map(|cmd| match cmd {
                    Command::AddWallJoin(join) => Some(join.id()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        h.click(h.point(point(-0.65, 0.9)));
        let first = ids(h.app.plans.transform.as_ref().unwrap());
        assert_eq!(first.len(), 1, "{}", h.app.status);
        h.click(h.point(point(0.65, 0.9)));
        let draft = h.app.plans.transform.as_ref().unwrap();
        let staged = ids(draft);
        assert_eq!(staged.len(), 2, "{}", h.app.status);
        assert!(staged.contains(&first[0]));
        let preview = draft.batch_preview().unwrap();
        let seams = host_items(&preview, ctx);
        assert_ne!(seams, host_items(&original, ctx));
        h.click(h.point(point(-0.65, -0.9)));
        let draft = h.app.plans.transform.as_ref().unwrap();
        assert_eq!(ids(draft), staged);
        assert!(std::sync::Arc::ptr_eq(
            &preview,
            &draft.batch_preview().unwrap()
        ));
        h.click(h.point(point(0., 0.9)));
        let draft = h.app.plans.transform.as_ref().unwrap();
        assert_eq!(ids(draft), staged);
        assert!(std::sync::Arc::ptr_eq(
            &preview,
            &draft.batch_preview().unwrap()
        ));
        assert!(h.output.shapes.iter().any(|shape| matches!(&shape.shape,
            egui::Shape::Text(text) if text.galley.text().contains("opening clearance"))));
        assert_eq!(h.app.editor.document.model(), &before);
        h.frame(vec![]);
        h.click_text_in_band("Apply (2)", 0., h.size.y);
        h.settle();
        let after = h.app.editor.document.model().clone();
        assert_eq!(after.walls[&host], before.walls[&host]);
        assert_eq!(after.walls[&branches[2]], before.walls[&branches[2]]);
        assert_eq!(after.walls[&branches[3]], before.walls[&branches[3]]);
        assert_eq!(after.openings[&door], before.openings[&door]);
        for id in staged {
            let os_model::WallJoinParams::Tee {
                host: owner,
                station,
                branch,
            } = after.wall_joins[&id].parameters
            else {
                panic!()
            };
            assert_eq!(owner, host);
            let expected = if branch.wall == branches[0] {
                0.95
            } else {
                assert_eq!(branch.wall, branches[1]);
                2.25
            };
            assert!((station - expected).abs() < 1e-12);
            assert_eq!(
                after.walls[&branch.wall].parameters.path.start(),
                os_model::wall_point(&before.walls[&host].parameters, station, 0.)
            );
        }
        let committed = h.app.editor.native_drawing(h.view).unwrap();
        assert_eq!(
            host_items(
                &committed,
                h.app.editor.native_plan_context(h.view).unwrap()
            ),
            seams
        );
        assert_eq!(h.app.editor.document.history_stats().undo_entries, 1);
        h.app.history(false);
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.history(true);
        assert_eq!(h.app.editor.document.model(), &after);
    }
}

#[test]
fn match_wall_type_menu_stages_actual_outlines_and_preserves_instances_both_dpis() {
    use os_model::{WallPath, WallType, WallTypeAssignment};
    for (size, scale) in PROFILES {
        let mut h = Harness::new(size, scale);
        let (_, _, old_type) =
            install_transform_openings(&mut h, os_model::WindowPanePosition::LeftFace, true);
        let mut before = h.app.editor.document.model().clone();
        let target = h.wall;
        before
            .wall_type_assignments
            .get_mut(&target)
            .unwrap()
            .flipped = true;
        let mut params = before.wall_types[&old_type.unwrap()].parameters.clone();
        params.name = "Match donor".into();
        params.layers[0].id = Id::new();
        params.layers[0].thickness = 0.48;
        let ty = WallType::new("core.wall_type", params);
        let type_id = ty.id();
        before.wall_types.insert(type_id, ty);
        let arc = |x, radius| WallPath::CircularArc {
            center: Point2::new(x, -1.),
            radius,
            start_angle_rad: 0.,
            signed_sweep_rad: std::f64::consts::PI,
        };
        let donor_path = WallPath::Straight {
            start: Point2::new(-1., 1.),
            end: Point2::new(1., 1.),
        };
        let paths = [donor_path, arc(-0.75, 0.5), arc(0.85, 0.17)];
        let [donor, good, bad] = paths.map(|path| {
            let mut p = before.walls[&target].parameters.clone();
            p.path = path;
            p.thickness = 0.12;
            let w = os_model::Wall::new(os_walls::WALL_TYPE, p);
            let id = w.id();
            before.walls.insert(id, w);
            id
        });
        before.wall_type_assignments.insert(
            donor,
            WallTypeAssignment {
                type_id,
                flipped: true,
            },
        );
        h.app
            .editor
            .pending_geometry
            .extend([target, donor, good, bad]);
        load(&mut h, before.clone());
        h.app.select(None);
        h.settle();
        let scene = h.app.editor.scene.clone();
        let ctx = h.app.editor.native_plan_context(h.view).unwrap();
        let original = h.app.editor.native_drawing(h.view).unwrap();
        let outlines = |drawing: &os_render::plan::PlanDrawing, context| {
            drawing
                .items(context)
                .unwrap()
                .iter()
                .filter(|i| i.entity == good)
                .cloned()
                .collect::<Vec<_>>()
        };
        for label in ["Snaps", "Wall transforms", "Match Wall Type"] {
            h.click_text_in_band(label, 0., h.size.y);
            h.frame(vec![]);
        }
        let arc_pick = paths[1].point(paths[1].length() / 2.);
        h.click(h.point(arc_pick)); // Independent wall cannot supply a type.
        h.click(h.point(Point2::new(0., 1.)));
        h.click(h.point(arc_pick));
        assert_eq!(h.app.plans.transform.as_ref().unwrap().multiple_count(), 1);
        h.click(h.point(arc_pick));
        assert_eq!(h.app.plans.transform.as_ref().unwrap().multiple_count(), 0);
        h.click(h.point(arc_pick));
        h.click(h.point(Point2::new(0.9, 0.)));
        let draft = h.app.plans.transform.as_ref().unwrap();
        assert_eq!(draft.multiple_count(), 2);
        let preview = draft.batch_preview().unwrap();
        let staged = outlines(&preview, ctx);
        assert!(!staged.is_empty());
        assert_ne!(staged, outlines(&original, ctx));
        h.click(h.point(paths[2].point(paths[2].length() / 2.)));
        let draft = h.app.plans.transform.as_ref().unwrap();
        assert_eq!(draft.multiple_count(), 2);
        assert!(std::sync::Arc::ptr_eq(
            &preview,
            &draft.batch_preview().unwrap()
        ));
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.scene, scene);
        h.frame(vec![]);
        h.click_text_in_band("Apply (2)", 0., h.size.y);
        h.settle();
        let mut expected = before.clone();
        for (id, flipped) in [(target, true), (good, false)] {
            expected
                .wall_type_assignments
                .insert(id, WallTypeAssignment { type_id, flipped });
        }
        assert_eq!(h.app.editor.document.model(), &expected);
        assert_eq!(
            outlines(
                &h.app.editor.native_drawing(h.view).unwrap(),
                h.app.editor.native_plan_context(h.view).unwrap()
            ),
            staged
        );
        assert_eq!(h.app.editor.document.history_stats().undo_entries, 1);
        h.app.history(false);
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.scene, scene);
    }
}

#[test]
fn match_opening_type_menu_previews_host_and_symbols_both_dpis() {
    for (size, scale) in PROFILES {
        for kind in [OpeningKind::Door, OpeningKind::Window] {
            let mut h = Harness::new(size, scale);
            let (door, window, _) =
                install_transform_openings(&mut h, os_model::WindowPanePosition::Center, false);
            let (target, wrong) = if kind == OpeningKind::Door {
                (door, window)
            } else {
                (window, door)
            };
            let mut model = h.app.editor.document.model().clone();
            let source = model.openings[&target].parameters.clone();
            let mut ty = model.opening_types[&source.type_id().unwrap()]
                .parameters
                .clone();
            ty.width += 0.12;
            ty.name = "Donor type".into();
            let ty = OpeningType::new("core.opening_type", ty);
            let definition = OpeningDefinition::Typed { type_id: ty.id() };
            model.opening_types.insert(ty.id(), ty);
            let mut host = model.walls[&h.wall].parameters.clone();
            host.path = os_model::WallPath::Straight {
                start: Point2::new(-1., -1.),
                end: Point2::new(1., -1.),
            };
            let host = os_model::Wall::new(os_walls::WALL_TYPE, host);
            let mut p = source.clone();
            p.host = host.id();
            p.offset = 0.1;
            p.definition = definition.clone();
            model.walls.insert(host.id(), host);
            let donor = os_model::Opening::new("core.opening", p.clone());
            let donor_id = donor.id();
            model.openings.insert(donor_id, donor);
            let sill = if kind == OpeningKind::Door { 0. } else { 0.5 };
            p.offset = 1.3;
            p.definition = OpeningDefinition::Legacy {
                kind,
                width: 0.4,
                height: 1.3,
                sill,
            };
            let legacy = os_model::Opening::new("core.opening", p);
            let legacy_id = legacy.id();
            model.openings.insert(legacy_id, legacy);
            h.app
                .editor
                .pending_geometry
                .extend(model.walls.keys().chain(model.openings.keys()).copied());
            load(&mut h, model.clone());
            h.app.select(None);
            h.settle();
            let scene = h.app.editor.scene.clone();
            let ctx = h.app.editor.native_plan_context(h.view).unwrap();
            let original = h.app.editor.native_drawing(h.view).unwrap();
            let midpoint = |id| {
                let l = original
                    .provider_lines(ctx)
                    .unwrap()
                    .iter()
                    .filter(|l| l.entity == id)
                    .max_by(|a, b| a.start.distance(a.end).total_cmp(&b.start.distance(b.end)))
                    .unwrap();
                Point2::new((l.start.x + l.end.x) / 2., (l.start.y + l.end.y) / 2.)
            };
            for label in ["Snaps", "Match Opening Type"] {
                h.click_text_in_band(label, 0., h.size.y);
                h.frame(vec![]);
            }
            for id in [legacy_id, donor_id, target, target, target, legacy_id] {
                h.click(h.point(midpoint(id)));
            }
            let draft = h.app.plans.transform.as_ref().unwrap();
            assert_eq!(draft.multiple_count(), 2);
            let staged_symbol = draft
                .batch_preview()
                .unwrap()
                .provider_lines(ctx)
                .unwrap()
                .iter()
                .filter(|line| line.entity == target)
                .flat_map(|line| [line.start, line.end])
                .max_by(|a, b| a.x.total_cmp(&b.x))
                .unwrap();
            h.click(h.point(staged_symbol));
            assert_eq!(h.app.plans.transform.as_ref().unwrap().multiple_count(), 1);
            h.click(h.point(midpoint(target)));
            let draft = h.app.plans.transform.as_ref().unwrap();
            assert_eq!(draft.multiple_count(), 2);
            let preview = draft.batch_preview().unwrap();
            h.click(h.point(midpoint(wrong)));
            assert!(std::sync::Arc::ptr_eq(
                &preview,
                &h.app
                    .plans
                    .transform
                    .as_ref()
                    .unwrap()
                    .batch_preview()
                    .unwrap()
            ));
            assert_eq!(h.app.editor.document.model(), &model);
            assert_eq!(h.app.editor.scene, scene);
            let geometry = |d: &os_render::plan::PlanDrawing, c| {
                (
                    d.items(c)
                        .unwrap()
                        .iter()
                        .filter(|i| i.entity == source.host)
                        .cloned()
                        .collect::<Vec<_>>(),
                    d.provider_lines(c)
                        .unwrap()
                        .iter()
                        .filter(|l| l.entity == target)
                        .cloned()
                        .collect::<Vec<_>>(),
                )
            };
            let staged = geometry(&preview, ctx);
            let live = geometry(&original, ctx);
            assert_ne!(live.0, staged.0);
            assert_ne!(live.1, staged.1);
            h.frame(vec![]);
            h.click_text_in_band("Apply (2)", 0., h.size.y);
            h.settle();
            let mut expected = model.clone();
            expected
                .openings
                .get_mut(&target)
                .unwrap()
                .parameters
                .definition = definition.clone();
            let l = &mut expected.openings.get_mut(&legacy_id).unwrap().parameters;
            l.definition = definition;
            l.width_override = Some(0.4);
            l.height_override = Some(1.3);
            if kind == OpeningKind::Window {
                l.sill_override = Some(sill);
            }
            assert_eq!(h.app.editor.document.model(), &expected);
            assert_eq!(
                geometry(
                    &h.app.editor.native_drawing(h.view).unwrap(),
                    h.app.editor.native_plan_context(h.view).unwrap()
                ),
                staged
            );
            assert_eq!(h.app.editor.document.history_stats().undo_entries, 1);
            h.app.history(false);
            assert_eq!(h.app.editor.document.model(), &model);
            assert_eq!(h.app.editor.scene, scene);
        }
    }
}
