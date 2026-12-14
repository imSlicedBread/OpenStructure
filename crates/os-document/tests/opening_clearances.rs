use os_core::{Id, Point2};
use os_document::{Command, Document};
use os_model::*;

fn fixture(sweep: f64) -> (Document, Id, Id, [Id; 2]) {
    let mut doc = Document::new("Clearances").unwrap();
    let level = *doc.model().levels.keys().next().unwrap();
    let wall = Wall::new(
        "org.openstructure.walls.wall",
        WallParams {
            name: "Host".into(),
            level,
            height: 3.,
            thickness: 0.2,
            material: None,
            path: if sweep == 0. {
                WallPath::Straight {
                    start: Point2::default(),
                    end: Point2::new(10., 0.),
                }
            } else {
                WallPath::CircularArc {
                    center: Point2::default(),
                    radius: 5.,
                    start_angle_rad: 0.2,
                    signed_sweep_rad: sweep,
                }
            },
        },
    );
    let host = wall.id();
    let ty = OpeningType::new(
        "core.opening_type",
        OpeningTypeParams {
            name: "Door".into(),
            kind: OpeningKind::Door,
            width: 1.,
            height: 2.1,
            sill: 0.,
            family: Default::default(),
            window_operation: Default::default(),
            pane_position: Default::default(),
        },
    );
    let type_id = ty.id();
    let openings = [1., 7.].map(|offset| {
        Opening::new(
            "core.opening",
            OpeningParams {
                open_state: Default::default(),
                name: "Door".into(),
                host,
                offset,
                definition: OpeningDefinition::Typed { type_id },
                width_override: None,
                height_override: None,
                sill_override: None,
                pane_position_override: None,
                lite_side_override: None,
                hinge: Default::default(),
                swing: Default::default(),
            },
        )
    });
    let ids = [openings[0].id(), openings[1].id()];
    doc.execute(
        "Fixture",
        vec![
            Command::AddWall(wall),
            Command::AddOpeningType(ty),
            Command::AddOpening(openings[0].clone()),
            Command::AddOpening(openings[1].clone()),
        ],
    )
    .unwrap();
    doc.execute(
        "Lock",
        vec![
            lock(ids[0], ClearanceEnd::Start, 1.),
            lock(ids[1], ClearanceEnd::End, 2.),
        ],
    )
    .unwrap();
    (doc, host, type_id, ids)
}
fn lock(id: Id, end: ClearanceEnd, distance: f64) -> Command {
    Command::SetOpeningClearance {
        id,
        clearance: Some(OpeningClearance { end, distance }),
    }
}
fn offsets(doc: &Document, ids: [Id; 2]) -> [f64; 2] {
    ids.map(|id| doc.model().openings[&id].parameters.offset)
}

fn spaced(sweep: f64, extent: GapExtent) -> (Document, Id, Id, [Id; 4]) {
    let (doc, host, ty, [first, last]) = fixture(sweep);
    let mut model = doc.model().clone();
    if extent == GapExtent::WallEnds {
        model.opening_clearances.clear();
    }
    let [a, b] = [2.4, 5.2].map(|offset| {
        let mut p = model.openings[&first].parameters.clone();
        p.offset = offset;
        let o = Opening::new("core.opening", p);
        let id = o.id();
        model.openings.insert(id, o);
        id
    });
    let ids = [first, a, b, last];
    let locks = model.equal_gap_locks(&ids.into(), extent).unwrap();
    let mut doc = Document::from_model(model.clone()).unwrap();
    doc.execute(
        "Equal gaps",
        locks
            .into_iter()
            .map(|(id, lock)| Command::SetOpeningClearance {
                id,
                clearance: Some(lock),
            })
            .collect(),
    )
    .unwrap();
    let linked = doc.model().clone();
    assert!(doc.undo());
    assert_eq!(doc.model(), &model);
    assert!(doc.redo());
    assert_eq!(doc.model(), &linked);
    (doc, host, ty, ids)
}

fn assert_gaps(doc: &Document, ids: [Id; 4], extent: GapExtent) {
    let m = doc.model();
    let p = ids.map(|id| m.resolve_opening(&m.openings[&id].parameters).unwrap());
    let mut gaps = p
        .windows(2)
        .map(|w| w[1].offset - w[0].offset - w[0].width)
        .collect::<Vec<_>>();
    if extent == GapExtent::WallEnds {
        gaps.extend([
            p[0].offset,
            m.walls[&p[3].host].parameters.length() - p[3].width - p[3].offset,
        ]);
    }
    assert!(
        gaps.iter()
            .all(|g| *g >= 0.001 && (*g - gaps[0]).abs() < 1e-9),
        "{gaps:?}"
    );
}

fn pins(ids: impl IntoIterator<Item = Id>, pinned: bool) -> Command {
    Command::SetPositionPins {
        ids: ids.into_iter().collect(),
        pinned,
    }
}

#[test]
fn position_pin_guard_checks_solved_geometry_and_history() {
    for sweep in [0., 2., -2.] {
        let (mut doc, host, ty, ids) = spaced(sweep, GapExtent::OuterOpenings);
        let before = doc.model().clone();
        doc.execute("Pin", vec![pins([ids[1]], true)]).unwrap();
        let pinned = doc.model().clone();
        let history = doc.history_stats();
        assert!(pinned.is_pinned(ids[1]));
        let mut parameters = pinned.opening_types[&ty].parameters.clone();
        parameters.width = 1.1;
        let stretch = Command::UpdateWall {
            id: host,
            parameters: pinned.walls[&host].parameters.with_length(12.).unwrap(),
        };
        for change in [
            stretch.clone(),
            Command::UpdateOpeningType { id: ty, parameters },
            lock(ids[0], ClearanceEnd::Start, 0.5),
        ] {
            let batch = vec![Command::RenameProject("Should roll back".into()), change];
            assert!(
                doc.preview_commands(batch.clone())
                    .unwrap_err()
                    .to_string()
                    .contains("pinned")
            );
            assert!(doc.execute("Blocked", batch).is_err());
            assert_eq!(doc.model(), &pinned);
            assert_eq!(doc.history_stats(), history);
        }
        assert!(doc.undo());
        assert_eq!(doc.model(), &before);
        assert!(doc.redo());
        assert_eq!(doc.model(), &pinned);
        doc.execute("Release", vec![pins([ids[1]], false)]).unwrap();
        assert_eq!(doc.model(), &before);
        doc.execute("Extend", vec![stretch]).unwrap();
        assert_gaps(&doc, ids, GapExtent::OuterOpenings);
    }
}

#[test]
fn position_pin_rejects_deletion_and_invalid_targets_but_allows_nonplacement_edits() {
    let (mut doc, host, ty, [a, b]) = fixture(0.);
    let before = doc.model().clone();
    assert!(
        doc.execute("Invalid batch", vec![pins([host, ty], true)])
            .is_err()
    );
    assert_eq!(doc.model(), &before);
    doc.execute("Pin set", vec![pins([host, a, b], true)])
        .unwrap();
    let pinned = doc.model().clone();
    assert_eq!(pinned.position_pins().len(), 3);
    assert!(
        doc.execute("Remove", vec![Command::RemoveOpening(a)])
            .unwrap_err()
            .to_string()
            .contains("pinned")
    );
    assert!(
        doc.execute(
            "Stretch",
            vec![Command::UpdateWall {
                id: host,
                parameters: pinned.walls[&host].parameters.with_length(12.).unwrap()
            }]
        )
        .is_err()
    );
    let mut parameters = pinned.walls[&host].parameters.clone();
    parameters.name = "North".into();
    doc.execute(
        "Metadata",
        vec![
            Command::UpdateWall {
                id: host,
                parameters,
            },
            Command::SetOpeningMark {
                id: a,
                mark: Some("D01".into()),
            },
        ],
    )
    .unwrap();
    assert_eq!(doc.model().opening_mark(a), Some("D01"));
    doc.execute("Partial release", vec![pins([host, b], false)])
        .unwrap();
    let parameters = doc.model().walls[&host]
        .parameters
        .with_length(12.)
        .unwrap();
    doc.execute(
        "Extend past pinned start",
        vec![Command::UpdateWall {
            id: host,
            parameters,
        }],
    )
    .unwrap();
    assert_eq!(doc.model().position_pins(), &[a]);
    let mut malformed = pinned.clone();
    let refs = malformed
        .project
        .header
        .relationships
        .values_mut()
        .find(|refs| refs.contains(&host))
        .unwrap();
    refs.push(host);
    assert!(Document::from_model(malformed).is_err());
}

#[test]
fn equal_gaps_follow_widths_host_anchors_and_release_as_one_edit() {
    for sweep in [0., 2., -2.] {
        for extent in [GapExtent::WallEnds, GapExtent::OuterOpenings] {
            let (mut doc, host, ty, ids) = spaced(sweep, extent);
            assert_gaps(&doc, ids, extent);
            let before = doc.model().clone();
            let mut p = before.openings[&ids[2]].parameters.clone();
            p.width_override = Some(1.7);
            let mut t = before.opening_types[&ty].parameters.clone();
            t.width = 1.25;
            let history = doc.history_stats();
            doc.execute(
                "Resize",
                vec![
                    Command::UpdateOpening {
                        id: ids[2],
                        parameters: p,
                    },
                    Command::UpdateWall {
                        id: host,
                        parameters: before.walls[&host].parameters.with_length(12.).unwrap(),
                    },
                    Command::UpdateOpeningType {
                        id: ty,
                        parameters: t,
                    },
                ],
            )
            .unwrap();
            assert_eq!(doc.history_stats().undo_entries, history.undo_entries + 1);
            assert_gaps(&doc, ids, extent);
            let after = doc.model().clone();
            assert_ne!(
                after.openings[&ids[1]].parameters.offset,
                before.openings[&ids[1]].parameters.offset
            );
            assert!(doc.undo());
            assert_eq!(doc.model(), &before);
            assert!(doc.redo());
            assert_eq!(doc.model(), &after);
            if extent == GapExtent::OuterOpenings {
                assert_eq!(offsets(&doc, [ids[0], ids[3]]), [1., 8.75]);
                doc.execute(
                    "Move left anchor",
                    vec![lock(ids[0], ClearanceEnd::Start, 0.5)],
                )
                .unwrap();
                assert_gaps(&doc, ids, extent);
            }
            let linked = doc.model().clone();
            let members = linked.gap_members(ids[1]);
            assert_eq!(
                members.len(),
                if extent == GapExtent::WallEnds { 4 } else { 2 }
            );
            doc.execute(
                "Release EQ",
                members
                    .into_iter()
                    .map(|id| Command::SetOpeningClearance {
                        id,
                        clearance: None,
                    })
                    .collect(),
            )
            .unwrap();
            assert_eq!(doc.model().openings, linked.openings);
            assert!(doc.undo());
            assert_eq!(doc.model(), &linked);
        }
    }
}

fn parallel_opening(doc: &mut Document, source: Id, y: f64) -> Id {
    let mut opening = doc.model().openings[&source].parameters.clone();
    let mut wall = doc.model().walls[&opening.host].parameters.clone();
    wall.path = wall.path.translated(Point2::new(0., y));
    let wall = Wall::new("org.openstructure.walls.wall", wall);
    opening.host = wall.id();
    let opening = Opening::new("core.opening", opening);
    let id = opening.id();
    doc.execute(
        "Other host",
        vec![Command::AddWall(wall), Command::AddOpening(opening)],
    )
    .unwrap();
    id
}

fn align(id: Id, anchor: OpeningAnchor, reference: Id, target: AlignmentTarget) -> Command {
    Command::SetOpeningClearance {
        id,
        clearance: Some(
            OpeningAlignment {
                anchor,
                reference,
                target,
            }
            .clearance(),
        ),
    }
}

#[test]
fn opening_alignment_between_storeys_propagates_and_rolls_back_the_whole_edit() {
    use AlignmentTarget as Target;
    use OpeningAnchor as Anchor;
    for elevation in [4., -4.] {
        let (mut doc, host, _, [driver, _]) = fixture(0.);
        let mut wall = doc.model().walls[&host].parameters.clone();
        let level = Level::new(
            "core.level",
            LevelParams {
                name: "Other floor".into(),
                elevation,
                building: doc.model().levels[&wall.level].parameters.building,
            },
        );
        wall.level = level.id();
        let wall = Wall::new("org.openstructure.walls.wall", wall);
        let mut p = doc.model().openings[&driver].parameters.clone();
        p.host = wall.id();
        let follower = Opening::new("core.opening", p.clone());
        let id = follower.id();
        p.offset = 5.;
        doc.execute(
            "Other floor",
            vec![
                Command::AddLevel(level),
                Command::AddWall(wall),
                Command::AddOpening(follower),
                Command::AddOpening(Opening::new("core.opening", p)),
            ],
        )
        .unwrap();
        doc.execute(
            "Align across levels",
            vec![align(
                id,
                Anchor::Start,
                driver,
                Target::Opening(Anchor::End),
            )],
        )
        .unwrap();
        assert_eq!(offsets(&doc, [driver, id]), [1., 2.]);
        let before = doc.model().clone();
        let history = doc.history_stats();
        doc.execute("Move driver", vec![lock(driver, ClearanceEnd::Start, 2.)])
            .unwrap();
        assert_eq!(offsets(&doc, [driver, id]), [2., 3.]);
        assert_eq!(doc.history_stats().undo_entries, history.undo_entries + 1);
        let after = doc.model().clone();
        assert!(doc.undo());
        assert_eq!(doc.model(), &before);
        assert!(doc.redo());
        assert_eq!(doc.model(), &after);
        let history = doc.history_stats();
        for invalid in [
            // Only the other storey would collide.
            lock(driver, ClearanceEnd::Start, 4.),
            lock(driver, ClearanceEnd::AlignedTo(id), 0.),
            Command::RemoveOpening(driver),
        ] {
            assert!(doc.execute("Conflict", vec![invalid]).is_err());
            assert_eq!(doc.model(), &after);
            assert_eq!(doc.history_stats(), history);
        }
        // Matching XY coordinates across two separate buildings are not a reference.
        let mut foreign = after.clone();
        let building = Building::new(
            "core.building",
            foreign
                .buildings
                .values()
                .next()
                .unwrap()
                .parameters
                .clone(),
        );
        let level = foreign.walls[&host].parameters.level;
        foreign.levels.get_mut(&level).unwrap().parameters.building = building.id();
        foreign.buildings.insert(building.id(), building);
        for (reference, target) in [
            (driver, Target::Opening(Anchor::End)),
            (host, Target::LeftFace),
        ] {
            let rule = OpeningAlignment {
                anchor: Anchor::Start,
                reference,
                target,
            };
            assert!(
                foreign
                    .opening_projection(id, rule)
                    .unwrap_err()
                    .to_string()
                    .contains("same building")
            );
        }
        assert!(foreign.validate().is_err());
    }
}

#[test]
fn opening_alignment_all_jamb_pairs_follow_unequal_widths_in_both_directions() {
    use OpeningAnchor::{Center, End, Start};
    for reverse in [false, true] {
        let (mut doc, _, _, [reference, _]) = fixture(0.);
        let id = parallel_opening(&mut doc, reference, 4.);
        let host = doc.model().openings[&id].parameters.host;
        let mut wall = doc.model().walls[&host].parameters.clone();
        if reverse {
            wall.path = WallPath::Straight {
                start: wall.end(),
                end: wall.start(),
            };
        }
        doc.execute(
            "Directions",
            vec![
                Command::UpdateWall {
                    id: host,
                    parameters: wall,
                },
                lock(reference, ClearanceEnd::Start, 3.),
            ],
        )
        .unwrap();
        for anchor in [Start, Center, End] {
            for target in [Start, Center, End] {
                doc.execute(
                    "Align",
                    vec![align(
                        id,
                        anchor,
                        reference,
                        AlignmentTarget::Opening(target),
                    )],
                )
                .unwrap();
                let before = doc.model().clone();
                let mut other = before.openings[&reference].parameters.clone();
                other.width_override = Some(1.5);
                let mut follower = before.openings[&id].parameters.clone();
                follower.width_override = Some(0.75);
                doc.execute(
                    "Resize both",
                    vec![
                        Command::UpdateOpening {
                            id: reference,
                            parameters: other,
                        },
                        Command::UpdateOpening {
                            id,
                            parameters: follower,
                        },
                    ],
                )
                .unwrap();
                let m = doc.model();
                let x = 3. + 1.5 * target.fraction();
                let p = m.walls[&host]
                    .parameters
                    .path
                    .point(m.openings[&id].parameters.offset + 0.75 * anchor.fraction());
                assert!(
                    (p.x - x).abs() < 1e-8,
                    "{reverse} {anchor:?} {target:?} {p:?}"
                );
                assert!(doc.undo());
                assert_eq!(doc.model(), &before);
            }
        }
    }
}

fn grid_on(doc: &mut Document, start: Point2, end: Point2) -> Id {
    let grid = Grid::new(
        "core.grid",
        GridParams {
            building: *doc.model().buildings.keys().next().unwrap(),
            name: "A".into(),
            start,
            end,
        },
    );
    let id = grid.id();
    doc.execute("Grid", vec![Command::AddGrid(grid)]).unwrap();
    id
}

#[test]
fn opening_alignment_grid_drives_chain_and_rejects_lost_or_colliding_references() {
    use OpeningAnchor::{End, Start};
    let (mut doc, _, _, [id, _]) = fixture(0.);
    let next = parallel_opening(&mut doc, id, 4.);
    let grid = grid_on(&mut doc, Point2::new(2., -2.), Point2::new(4., 2.));
    doc.execute(
        "Align",
        vec![
            align(id, End, grid, AlignmentTarget::Grid),
            align(next, Start, id, AlignmentTarget::Opening(End)),
        ],
    )
    .unwrap();
    let before = doc.model().clone();
    assert_eq!(offsets(&doc, [id, next]), [2., 3.]);
    let change = |a, b| Command::UpdateGrid {
        id: grid,
        parameters: GridParams {
            start: a,
            end: b,
            ..before.grids[&grid].parameters.clone()
        },
    };
    let history = doc.history_stats();
    doc.execute(
        "Move grid",
        vec![change(Point2::new(5., 2.), Point2::new(3., -2.))],
    )
    .unwrap();
    let [a, b] = offsets(&doc, [id, next]);
    assert!((a - 3.).abs() < 1e-10 && (b - 4.).abs() < 1e-10);
    assert_eq!(doc.history_stats().undo_entries, history.undo_entries + 1);
    let after = doc.model().clone();
    assert!(doc.undo());
    assert_eq!(doc.model(), &before);
    assert!(doc.redo());
    assert_eq!(doc.model(), &after);
    let history = doc.history_stats();
    for invalid in [
        change(Point2::new(4., 1.), Point2::new(4., 2.)),
        change(Point2::new(3., 1.), Point2::new(5., 1.)),
        change(Point2::new(7.5, -2.), Point2::new(7.5, 2.)),
        Command::RemoveGrid(grid),
        align(id, Start, next, AlignmentTarget::Opening(End)),
        align(id, Start, grid, AlignmentTarget::WallAxis),
    ] {
        assert!(doc.execute("Invalid", vec![invalid]).is_err());
        assert_eq!(doc.model(), &after);
        assert_eq!(doc.history_stats(), history);
    }
}

#[test]
fn opening_alignment_wall_faces_follow_effective_layers_and_extended_axis() {
    use AlignmentTarget::{LeftFace, RightFace, WallAxis};
    let (mut doc, host, _, [id, _]) = fixture(0.);
    let mut p = doc.model().walls[&host].parameters.clone();
    p.path = WallPath::Straight {
        start: Point2::new(4., 2.),
        end: Point2::new(4., 5.),
    };
    let wall = Wall::new("org.openstructure.walls.wall", p);
    let reference = wall.id();
    let ty = WallType::new(
        "core.wall_type",
        WallTypeParams {
            name: "Composite".into(),
            layers: vec![
                WallLayer {
                    id: Id::new(),
                    name: "Core".into(),
                    thickness: 0.35,
                    function: LayerFunction::Structure,
                    material: None,
                },
                WallLayer {
                    id: Id::new(),
                    name: "Finish".into(),
                    thickness: 0.05,
                    function: LayerFunction::Finish,
                    material: None,
                },
            ],
        },
    );
    let type_id = ty.id();
    doc.execute(
        "Reference",
        vec![
            Command::AddWall(wall),
            Command::AddWallType(ty),
            Command::AssignWallType {
                wall: reference,
                assignment: Some(WallTypeAssignment {
                    type_id,
                    flipped: true,
                }),
            },
        ],
    )
    .unwrap();
    for (target, expected) in [(WallAxis, 4.), (RightFace, 4.2), (LeftFace, 3.8)] {
        doc.execute(
            "Align",
            vec![align(id, OpeningAnchor::Start, reference, target)],
        )
        .unwrap();
        assert!((doc.model().openings[&id].parameters.offset - expected).abs() < 1e-8);
    }
    let before = doc.model().clone();
    let mut parameters = before.wall_types[&type_id].parameters.clone();
    parameters.layers[0].thickness = 0.55;
    doc.execute(
        "Widen core",
        vec![Command::UpdateWallType {
            id: type_id,
            parameters,
        }],
    )
    .unwrap();
    assert!((doc.model().openings[&id].parameters.offset - 3.7).abs() < 1e-8);
    assert!(doc.undo());
    assert_eq!(doc.model(), &before);
    assert!(
        doc.execute("Delete", vec![Command::RemoveWall(reference)])
            .is_err()
    );
    assert_eq!(doc.model(), &before);
}

#[test]
fn opening_alignment_curved_faces_follow_direction_thickness_and_reference_edits() {
    use AlignmentTarget::{LeftFace, RightFace, WallAxis};
    for sign in [-1., 1.] {
        let (mut doc, host, _, [id, _]) = fixture(0.);
        // Axis crosses the horizontal host at x=2 and x=6, but only
        // the second crossing lies on the drawn sweep.
        let mut p = doc.model().walls[&host].parameters.clone();
        p.path = WallPath::CircularArc {
            center: Point2::new(4., 0.),
            radius: 2.,
            start_angle_rad: -0.8 * sign,
            signed_sweep_rad: 1.6 * sign,
        };
        let wall = Wall::new("org.openstructure.walls.wall", p);
        let reference = wall.id();
        doc.execute("Reference", vec![Command::AddWall(wall)])
            .unwrap();
        let offset = |m: &Model| m.openings[&id].parameters.offset;
        for (target, x) in [
            (WallAxis, 6.),
            (RightFace, 6. + 0.1 * sign),
            (LeftFace, 6. - 0.1 * sign),
        ] {
            doc.execute(
                "Align",
                vec![align(id, OpeningAnchor::End, reference, target)],
            )
            .unwrap();
            assert!((offset(doc.model()) + 1. - x).abs() < 1e-10);
        }
        let before = doc.model().clone();
        let mut parameters = before.walls[&reference].parameters.clone();
        parameters.thickness = 0.6;
        parameters.path = parameters.path.translated(Point2::new(-1., 0.));
        doc.execute(
            "Edit arc",
            vec![Command::UpdateWall {
                id: reference,
                parameters,
            }],
        )
        .unwrap();
        let after = doc.model().clone();
        assert!((offset(&after) - (4. - 0.3 * sign)).abs() < 1e-10);
        assert!(doc.undo());
        assert_eq!(doc.model(), &before);
        assert!(doc.redo());
        assert_eq!(doc.model(), &after);
    }
}

#[test]
fn opening_alignment_curved_wall_rejects_missing_tangent_and_ambiguous_sweeps_atomically() {
    let (mut doc, host, _, [id, _]) = fixture(0.);
    let mut p = doc.model().walls[&host].parameters.clone();
    let arc = |x, y, start, sweep| WallPath::CircularArc {
        center: Point2::new(x, y),
        radius: 2.,
        start_angle_rad: start,
        signed_sweep_rad: sweep,
    };
    // A crossing exactly at the reference's start is valid.
    p.path = arc(3., 0., 0., 1.);
    let wall = Wall::new("org.openstructure.walls.wall", p);
    let reference = wall.id();
    doc.execute(
        "Lock",
        vec![
            Command::AddWall(wall),
            align(
                id,
                OpeningAnchor::Center,
                reference,
                AlignmentTarget::WallAxis,
            ),
        ],
    )
    .unwrap();
    let before = doc.model().clone();
    assert!((before.openings[&id].parameters.offset - 4.5).abs() < 1e-10);
    let history = doc.history_stats();
    for (path, message) in [
        (arc(3., 0., 0.1, 0.9), "sweep"),
        (arc(3., 2., -2., 1.), "tangent"),
        (arc(3., 0., -0.1, 4.5), "Two arc crossings"),
        (arc(12., 0., -0.5, 1.), "finite"),
        (arc(5.5, 0., -0.5, 1.), "1 mm separation"),
    ] {
        let mut parameters = before.walls[&reference].parameters.clone();
        parameters.path = path;
        let err = doc
            .execute(
                "Invalid",
                vec![Command::UpdateWall {
                    id: reference,
                    parameters,
                }],
            )
            .unwrap_err();
        assert!(
            err.to_string()
                .to_lowercase()
                .contains(&message.to_lowercase()),
            "{err}"
        );
        assert_eq!(doc.model(), &before);
        assert_eq!(doc.history_stats(), history);
    }
}

#[test]
fn opening_alignment_arc_to_arc_uses_both_sweeps_and_exact_face_radius() {
    use AlignmentTarget::{LeftFace, RightFace, WallAxis};
    for host_sign in [-1., 1.] {
        for sign in [-1., 1.] {
            let (mut doc, host, _, [id, _]) = fixture(host_sign * 5.6);
            let mut p = doc.model().walls[&host].parameters.clone();
            let circle = |x, radius, start_angle_rad, signed_sweep_rad| WallPath::CircularArc {
                center: Point2::new(x, 0.),
                radius,
                start_angle_rad,
                signed_sweep_rad,
            };
            // Both intersections of these circles are on the host. The reference
            // reaches just (3, ±4), independently of its own travel direction.
            p.path = circle(6., 5., host_sign * 2.2 - sign, sign * 2.);
            let wall = Wall::new("org.openstructure.walls.wall", p);
            let reference = wall.id();
            doc.execute("Reference", vec![Command::AddWall(wall)])
                .unwrap();
            for (target, radius) in [
                (LeftFace, 5. - sign * 0.1),
                (RightFace, 5. + sign * 0.1),
                (WallAxis, 5.),
            ] {
                doc.execute(
                    "Align",
                    vec![align(id, OpeningAnchor::Center, reference, target)],
                )
                .unwrap();
                let model = doc.model();
                let point = model.walls[&host]
                    .parameters
                    .path
                    .point(model.openings[&id].parameters.offset + 0.5);
                assert!(point.y * host_sign > 0.);
                assert!((point.distance(Point2::new(6., 0.)) - radius).abs() < 1e-10);
                if target == WallAxis {
                    assert!(point.distance(Point2::new(3., 4. * host_sign)) < 1e-10);
                }
            }
            let before = doc.model().clone();
            for path in [
                circle(6., 5., 0., 5.9),
                circle(10., 5., 0., 5.9),
                circle(0., 5., 0., 5.9),
                circle(20., 5., 0., 5.9),
            ] {
                let mut parameters = before.walls[&reference].parameters.clone();
                parameters.path = path;
                assert!(
                    doc.execute(
                        "Invalid",
                        vec![Command::UpdateWall {
                            id: reference,
                            parameters
                        }]
                    )
                    .is_err()
                );
                assert_eq!(doc.model(), &before);
            }
        }
    }
}

#[test]
fn opening_alignment_arc_grid_uses_one_finite_crossing_for_both_sweeps() {
    for sign in [-1., 1.] {
        let (mut doc, host, _, [id, _]) = fixture(sign * 5.6);
        let path = doc.model().walls[&host].parameters.path;
        let p = path.point(3.);
        let far = Point2::new(p.x * 2., p.y * 2.);
        let grid = grid_on(&mut doc, Point2::default(), far);
        doc.execute(
            "Align",
            vec![align(id, OpeningAnchor::End, grid, AlignmentTarget::Grid)],
        )
        .unwrap();
        assert!((doc.model().openings[&id].parameters.offset - 2.).abs() < 1e-8);
        let before = doc.model().clone();
        let mut parameters = before.grids[&grid].parameters.clone();
        parameters.start = Point2::new(-far.x, -far.y);
        let err = doc
            .execute(
                "Ambiguous",
                vec![Command::UpdateGrid {
                    id: grid,
                    parameters,
                }],
            )
            .unwrap_err();
        assert!(err.to_string().contains("Two arc crossings"), "{err}");
        assert_eq!(doc.model(), &before);
    }
}

#[test]
fn aligned_opening_chains_follow_width_host_and_station_with_one_undo() {
    let (mut doc, host, _, [reference, _]) = fixture(0.);
    let middle = parallel_opening(&mut doc, reference, 3.);
    let end = parallel_opening(&mut doc, reference, 6.);
    let sibling = parallel_opening(&mut doc, reference, 9.);
    doc.execute(
        "Align",
        vec![
            lock(end, ClearanceEnd::AlignedTo(middle), 0.),
            lock(sibling, ClearanceEnd::AlignedTo(reference), 0.),
            lock(middle, ClearanceEnd::AlignedTo(reference), 0.),
        ],
    )
    .unwrap();
    let before = doc.model().clone();
    let history = doc.history_stats();
    let mut wall = before.walls[&host].parameters.clone();
    wall.path = wall.path.translated(Point2::new(0.5, 0.));
    let mut parameters = before.openings[&middle].parameters.clone();
    parameters.width_override = Some(1.4);
    doc.execute(
        "Change reference and follower",
        vec![
            Command::UpdateWall {
                id: host,
                parameters: wall,
            },
            lock(reference, ClearanceEnd::Start, 2.),
            Command::UpdateOpening {
                id: middle,
                parameters,
            },
        ],
    )
    .unwrap();
    assert_eq!(doc.history_stats().undo_entries, history.undo_entries + 1);
    assert_eq!(offsets(&doc, [middle, end]), [2.3, 2.5]);
    assert_eq!(offsets(&doc, [reference, sibling]), [2., 2.5]);
    let after = doc.model().clone();
    assert!(doc.undo());
    assert_eq!(doc.model(), &before);
    assert!(doc.redo());
    assert_eq!(doc.model(), &after);
    let history = doc.history_stats();
    let mut moved = after.openings[&end].parameters.clone();
    moved.offset += 0.1;
    let mut rotated = after.walls[&host].parameters.clone();
    rotated.path = WallPath::Straight {
        start: Point2::default(),
        end: Point2::new(0., 10.),
    };
    for invalid in [
        lock(reference, ClearanceEnd::AlignedTo(end), 0.),
        lock(reference, ClearanceEnd::AlignedTo(reference), 0.),
        lock(end, ClearanceEnd::AlignedTo(Id::new()), 0.),
        Command::RemoveOpening(middle),
        Command::UpdateOpening {
            id: end,
            parameters: moved,
        },
        Command::UpdateWall {
            id: host,
            parameters: rotated,
        },
    ] {
        assert!(doc.execute("Conflict", vec![invalid]).is_err());
        assert_eq!(doc.model(), &after);
        assert_eq!(doc.history_stats(), history);
    }
    doc.execute(
        "Unlock",
        vec![Command::SetOpeningClearance {
            id: end,
            clearance: None,
        }],
    )
    .unwrap();
    doc.execute("Remove reference", vec![Command::RemoveOpening(middle)])
        .unwrap();
    assert_eq!(doc.model().openings[&end].parameters.offset, 2.5);
}

#[test]
fn aligned_opening_solves_through_equal_gaps_and_rejects_indirect_cycle() {
    let (mut doc, _, _, [first, a, b, last]) = spaced(0., GapExtent::OuterOpenings);
    let reference = parallel_opening(&mut doc, first, 3.);
    let follower = parallel_opening(&mut doc, b, 6.);
    doc.execute(
        "Align",
        vec![
            lock(first, ClearanceEnd::AlignedTo(reference), 0.),
            lock(follower, ClearanceEnd::AlignedTo(b), 0.),
        ],
    )
    .unwrap();
    let mut parameters = doc.model().openings[&reference].parameters.clone();
    parameters.offset += 0.6;
    doc.execute(
        "Move reference",
        vec![Command::UpdateOpening {
            id: reference,
            parameters,
        }],
    )
    .unwrap();
    assert_gaps(&doc, [first, a, b, last], GapExtent::OuterOpenings);
    assert_eq!(offsets(&doc, [first, reference]), [1.6, 1.6]);
    assert_eq!(
        offsets(&doc, [b, follower])[0],
        offsets(&doc, [b, follower])[1]
    );
    let before = doc.model().clone();
    let history = doc.history_stats();
    let err = doc
        .execute(
            "Cycle",
            vec![lock(reference, ClearanceEnd::AlignedTo(follower), 0.)],
        )
        .unwrap_err();
    assert!(err.to_string().contains("Circular"), "{err}");
    assert_eq!(doc.model(), &before);
    assert_eq!(doc.history_stats(), history);
}

#[test]
fn equal_gaps_refuse_incomplete_duplicate_moved_cyclic_and_colliding_members() {
    for extent in [GapExtent::WallEnds, GapExtent::OuterOpenings] {
        let (mut doc, host, _, ids) = spaced(0., extent);
        let before = doc.model().clone();
        let history = doc.history_stats();
        let mut moved = before.openings[&ids[1]].parameters.clone();
        moved.offset += 0.1;
        let mut other = moved.clone();
        other.offset = before.openings[&ids[2]].parameters.offset;
        for command in [
            Command::UpdateOpening {
                id: ids[1],
                parameters: moved,
            },
            Command::RemoveOpening(ids[2]),
            Command::RemoveOpening(ids[0]),
            Command::SetOpeningClearance {
                id: ids[1],
                clearance: None,
            },
            Command::SetOpeningClearance {
                id: ids[1],
                clearance: Some(before.opening_clearances[&ids[2]]),
            },
            Command::SetOpeningClearance {
                id: ids[0],
                clearance: Some(
                    GapMember {
                        anchors: Some([ids[1], ids[3]]),
                        index: 0,
                        count: 1,
                    }
                    .clearance(),
                ),
            },
            Command::UpdateWall {
                id: host,
                parameters: before.walls[&host].parameters.with_length(4.).unwrap(),
            },
            Command::AddOpening(Opening::new("core.opening", other)),
        ] {
            assert!(doc.execute("Conflict", vec![command]).is_err());
            assert_eq!(doc.model(), &before);
            assert_eq!(doc.history_stats(), history);
        }
        let mut shifted = before.clone();
        shifted.openings.get_mut(&ids[1]).unwrap().parameters.offset += 1e-4;
        assert!(shifted.validate().is_err());
    }
}

#[test]
fn equal_clearance_tracks_host_type_and_override_and_rejects_conflicts_atomically() {
    for sweep in [0., 2., -2.] {
        let (mut doc, host, ty, ids) = fixture(sweep);
        let id = ids[1];
        let original = doc.model().clone();
        doc.execute("Keep centered", vec![lock(id, ClearanceEnd::Equal, 0.)])
            .unwrap();
        assert_eq!(offsets(&doc, ids), [1., 4.5]);
        let centered = doc.model().clone();
        assert!(doc.undo());
        assert_eq!(doc.model(), &original);
        assert!(doc.redo());
        assert_eq!(doc.model(), &centered);

        let wall = centered.walls[&host].parameters.with_length(12.).unwrap();
        let mut parameters = centered.opening_types[&ty].parameters.clone();
        parameters.width = 1.5;
        let history = doc.history_stats();
        doc.execute(
            "Resize",
            vec![
                Command::UpdateWall {
                    id: host,
                    parameters: wall,
                },
                Command::UpdateOpeningType { id: ty, parameters },
            ],
        )
        .unwrap();
        assert_eq!(doc.history_stats().undo_entries, history.undo_entries + 1);
        assert!((offsets(&doc, ids)[1] - 5.25).abs() < 1e-10);
        let resized = doc.model().clone();
        assert!(doc.undo());
        assert_eq!(doc.model(), &centered);
        assert!(doc.redo());
        assert_eq!(doc.model(), &resized);

        let mut parameters = resized.openings[&id].parameters.clone();
        parameters.width_override = Some(2.);
        doc.execute("Override", vec![Command::UpdateOpening { id, parameters }])
            .unwrap();
        assert!((offsets(&doc, ids)[1] - 5.).abs() < 1e-10);
        let before = doc.model().clone();
        let history = doc.history_stats();
        let mut moved = before.openings[&id].parameters.clone();
        moved.offset = 6.;
        let colliding = before.walls[&host].parameters.with_length(6.).unwrap();
        for conflict in [
            lock(id, ClearanceEnd::Equal, 0.1),
            lock(ids[0], ClearanceEnd::Equal, 0.),
            Command::UpdateOpening {
                id,
                parameters: moved.clone(),
            },
            Command::UpdateWall {
                id: host,
                parameters: colliding,
            },
        ] {
            assert!(doc.execute("Conflict", vec![conflict]).is_err());
            assert_eq!(doc.model(), &before);
            assert_eq!(doc.history_stats(), history);
        }
        doc.execute(
            "Unlock and move",
            vec![
                Command::SetOpeningClearance {
                    id,
                    clearance: None,
                },
                Command::UpdateOpening {
                    id,
                    parameters: moved,
                },
            ],
        )
        .unwrap();
        assert_eq!(offsets(&doc, ids), [1., 6.]);
        assert!(doc.undo());
        assert_eq!(doc.model(), &before);
    }
}

#[test]
fn clearance_lock_analytic_resize_type_width_batch_and_history() {
    for sweep in [0., 2., -2.] {
        let (mut doc, host, ty, ids) = fixture(sweep);
        let before = doc.model().clone();
        let history = doc.history_stats();
        let mut wall = before.walls[&host].parameters.clone();
        match &mut wall.path {
            WallPath::Straight { end, .. } => end.x = 12.,
            WallPath::CircularArc {
                signed_sweep_rad, ..
            } => *signed_sweep_rad *= 1.2,
        }
        let mut parameters = before.opening_types[&ty].parameters.clone();
        parameters.width = 1.5;
        doc.execute(
            "Resize host and type",
            vec![
                Command::UpdateWall {
                    id: host,
                    parameters: wall,
                },
                Command::UpdateOpeningType { id: ty, parameters },
            ],
        )
        .unwrap();
        assert_eq!(offsets(&doc, ids), [1., 8.5]);
        assert_eq!(doc.history_stats().undo_entries, history.undo_entries + 1);
        for id in ids {
            let mut expected = before.openings[&id].clone();
            expected.parameters.offset = doc.model().openings[&id].parameters.offset;
            assert_eq!(doc.model().openings[&id], expected);
        }
        let after = doc.model().clone();
        assert!(doc.undo());
        assert_eq!(doc.model(), &before);
        assert!(doc.redo());
        assert_eq!(doc.model(), &after);
        let commands = ids.map(|id| {
            let mut parameters = doc.model().openings[&id].parameters.clone();
            parameters.width_override = Some(2.);
            Command::UpdateOpening { id, parameters }
        });
        doc.execute("Batch widths", commands.to_vec()).unwrap();
        assert_eq!(offsets(&doc, ids), [1., 8.]);
    }
}

#[test]
fn clearance_lock_unrelated_copy_preserves_accepted_source_offset_exactly() {
    let (doc, host, _, ids) = fixture(0.);
    let mut model = doc.model().clone();
    // A loaded, valid offset need not have the exact bits produced by solving
    // the constraint again. It must survive unrelated transactions verbatim.
    model.openings.get_mut(&ids[1]).unwrap().parameters.offset = 7.0 + 1e-10;
    let mut doc = Document::from_model(model.clone()).unwrap();
    let mut copy = model.walls[&host].clone();
    copy.header.id = Id::new();
    let copied = copy.id();
    let commands = vec![Command::AddWall(copy)];
    let preview = doc.preview_commands(commands.clone()).unwrap();
    assert_eq!(preview.openings, model.openings);
    assert_eq!(doc.model(), &model);
    doc.execute("Unrelated copy", commands).unwrap();
    assert_eq!(doc.model().openings, model.openings);
    assert!(doc.model().walls.contains_key(&copied));
    assert!(doc.undo());
    assert_eq!(doc.model(), &model);
    assert!(doc.redo());
    assert_eq!(doc.model().openings, model.openings);
}

#[test]
fn clearance_lock_rejects_explicit_move_even_with_simultaneous_host_resize() {
    for resize in [false, true] {
        let (mut doc, host, _, ids) = fixture(0.);
        let before = doc.model().clone();
        let history = doc.history_stats();
        let mut parameters = before.openings[&ids[1]].parameters.clone();
        parameters.offset = 6.;
        let mut commands = vec![Command::UpdateOpening {
            id: ids[1],
            parameters,
        }];
        if resize {
            let mut wall = before.walls[&host].parameters.clone();
            *wall.path.straight_end_mut().unwrap() = Point2::new(12., 0.);
            commands.push(Command::UpdateWall {
                id: host,
                parameters: wall,
            });
        }
        let error = doc
            .execute("Conflicting move", commands)
            .unwrap_err()
            .to_string();
        assert!(error.contains("clearance lock"), "{error}");
        assert_eq!(doc.model(), &before);
        assert_eq!(doc.history_stats(), history);
    }
}

#[test]
fn clearance_lock_collision_fit_and_rehost_abort_atomically() {
    let (mut doc, host, ty, ids) = fixture(0.);
    let mut other = doc.model().walls[&host].clone();
    other.header.id = Id::new();
    let other_host = other.id();
    doc.execute("Other host", vec![Command::AddWall(other)])
        .unwrap();
    let before = doc.model().clone();
    let history = doc.history_stats();
    let mut wide = before.opening_types[&ty].parameters.clone();
    wide.width = 4.;
    let mut rehost = before.openings[&ids[0]].parameters.clone();
    rehost.host = other_host;
    for commands in [
        vec![Command::UpdateOpeningType {
            id: ty,
            parameters: wide,
        }],
        vec![lock(ids[0], ClearanceEnd::Start, 0.)],
        vec![lock(ids[0], ClearanceEnd::End, 100.)],
        vec![
            Command::UpdateOpening {
                id: ids[0],
                parameters: rehost,
            },
            Command::SetOpeningClearance {
                id: ids[0],
                clearance: None,
            },
        ],
    ] {
        assert!(doc.execute("Invalid", commands).is_err());
        assert_eq!(doc.model(), &before);
        assert_eq!(doc.history_stats(), history);
    }
}

#[test]
fn clearance_lock_edit_unlock_and_removal_preserve_geometry_and_ownership() {
    let (mut doc, _, _, ids) = fixture(-2.);
    doc.execute("Edit clearance", vec![lock(ids[1], ClearanceEnd::End, 1.5)])
        .unwrap();
    assert_eq!(offsets(&doc, ids), [1., 7.5]);
    let before = doc.model().clone();
    doc.execute(
        "Unlock",
        vec![Command::SetOpeningClearance {
            id: ids[1],
            clearance: None,
        }],
    )
    .unwrap();
    assert_eq!(doc.model().openings, before.openings);
    assert!(!doc.model().opening_clearances.contains_key(&ids[1]));
    doc.execute("Delete", vec![Command::RemoveOpening(ids[0])])
        .unwrap();
    assert!(!doc.model().opening_clearances.contains_key(&ids[0]));
    doc.undo();
    assert!(doc.model().opening_clearances.contains_key(&ids[0]));
}

#[test]
fn clearance_lock_document_split_accepts_exact_suffix_and_rejects_near_matches_atomically() {
    let (mut doc, host, _, ids) = fixture(0.);
    let before = doc.model().clone();
    let history = doc.history_stats();
    let mut start = before.walls[&host].parameters.clone();
    *start.path.straight_end_mut().unwrap() = Point2::new(5., 0.);
    let mut suffix = before.walls[&host].clone();
    suffix.header.id = Id::new();
    *suffix.parameters.path.straight_start_mut().unwrap() = Point2::new(5., 0.);
    let suffix_id = suffix.id();
    let lifecycle = before.element_lifecycle(host).unwrap();
    let mut transferred = before.openings[&ids[1]].parameters.clone();
    transferred.host = suffix_id;
    transferred.offset = 2.;
    let commands = vec![
        Command::UpdateWall {
            id: host,
            parameters: start.clone(),
        },
        Command::AddWall(suffix.clone()),
        Command::SetElementLifecycle {
            element: suffix_id,
            lifecycle,
        },
        Command::UpdateOpening {
            id: ids[1],
            parameters: transferred.clone(),
        },
    ];
    doc.execute("Preserve locked end on split", commands)
        .unwrap();
    let mut expected = before.clone();
    expected.walls.get_mut(&host).unwrap().parameters = start.clone();
    expected.walls.insert(suffix_id, suffix.clone());
    expected.element_lifecycles.insert(suffix_id, lifecycle);
    expected.openings.get_mut(&ids[1]).unwrap().parameters = transferred.clone();
    assert_eq!(doc.model(), &expected);
    assert_eq!(offsets(&doc, ids), [1., 2.]);
    assert_eq!(doc.model().opening_clearances, before.opening_clearances);
    assert_eq!(doc.history_stats().undo_entries, history.undo_entries + 1);
    assert!(doc.undo());
    assert_eq!(doc.model(), &before);
    assert!(doc.redo());
    assert_eq!(doc.model(), &expected);

    for case in ["misaligned cut", "changed lock", "cleared lock"] {
        let mut rejected = Document::from_model(before.clone()).unwrap();
        let unchanged_history = rejected.history_stats();
        let mut near_start = start.clone();
        let mut near_suffix = suffix.clone();
        // Keep the shared cut exact, but move it clearly beyond the 1e-8
        // collinearity tolerance. Both resulting walls remain otherwise valid.
        if case == "misaligned cut" {
            let cut = Point2::new(5., 1e-6);
            *near_start.path.straight_end_mut().unwrap() = cut;
            *near_suffix.parameters.path.straight_start_mut().unwrap() = cut;
        }
        let mut commands = vec![
            Command::UpdateWall {
                id: host,
                parameters: near_start,
            },
            Command::AddWall(near_suffix),
            Command::UpdateOpening {
                id: ids[1],
                parameters: transferred.clone(),
            },
        ];
        if case == "changed lock" {
            // A new lock could solve successfully, but must not authorize rehost.
            commands.push(lock(ids[1], ClearanceEnd::End, 1.5));
        } else if case == "cleared lock" {
            commands.push(Command::SetOpeningClearance {
                id: ids[1],
                clearance: None,
            });
        }
        let error = rejected.execute(case, commands).unwrap_err().to_string();
        assert!(error.contains("clearance lock"), "{case}: {error}");
        assert_eq!(rejected.model(), &before, "{case}");
        assert_eq!(rejected.history_stats(), unchanged_history, "{case}");
    }
}
