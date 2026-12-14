use super::*;
use std::{collections::BTreeSet, f64::consts::PI};

fn arc() -> SnapArc {
    // Clockwise through zero, omitting the lower left quadrant.
    SnapArc {
        entity: Id::new(),
        center: Point2::default(),
        radius: 5.0,
        start_angle_rad: PI,
        signed_sweep_rad: -1.5 * PI,
    }
}

fn crossing(p: Point2) -> SnapQuery {
    SnapQuery {
        endpoints: false,
        midpoints: false,
        nearest: false,
        intersections: true,
        ..query(p, 100.)
    }
}

fn hit(
    scene: &SnapScene,
    c: PlanContext,
    q: impl Into<SnapRequest> + Copy,
) -> Option<SnapCandidate> {
    scene.query(c, q).unwrap().candidate(c, q).unwrap()
}

#[test]
fn arc_targets_are_independent_ranked_and_revision_bound() {
    let c = context();
    let a = arc();
    let scene = SnapScene::new(c, vec![])
        .unwrap()
        .with_arcs(vec![a])
        .unwrap();
    let mut r = SnapRequest {
        query: query(Point2::new(0.12, 0.), 100.),
        centers: true,
        quadrants: true,
        tangent_from: None,
    };
    assert_eq!(hit(&scene, c, r).unwrap().kind, SnapKind::Center);
    assert!(hit(&scene, c, r.query).is_none());
    r.query.pointer.x += 0.01;
    assert!(hit(&scene, c, r).is_none());
    // 5.12 - 5 rounds slightly above 0.12 in model units.
    r.query = query(Point2::new(5.12, 0.), 100.);
    assert_eq!(hit(&scene, c, r).unwrap().kind, SnapKind::Quadrant);
    r.query.pointer.x += 0.01;
    assert!(hit(&scene, c, r).is_none());
    r.query = query(Point2::new(5., 0.05), 100.);
    let result = scene.query(c, r).unwrap();
    let p = result.candidate(c, r).unwrap().unwrap();
    assert_eq!(p.kind, SnapKind::Quadrant);
    assert_eq!(p.point, Point2::new(5., 0.));
    assert_eq!(hit(&scene, c, r.query).unwrap().kind, SnapKind::Nearest);
    assert!(
        result
            .candidate(
                c,
                SnapRequest {
                    quadrants: false,
                    ..r
                }
            )
            .is_err()
    );
    assert!(
        result
            .candidate(
                c,
                SnapRequest {
                    centers: false,
                    ..r
                }
            )
            .is_err()
    );
    assert!(
        result
            .candidate(
                PlanContext {
                    model_revision: 1,
                    ..c
                },
                r
            )
            .is_err()
    );
    r.query = query(Point2::new(-5., 0.), 100.);
    assert_eq!(hit(&scene, c, r).unwrap().kind, SnapKind::Endpoint);
    r.query.endpoints = false;
    assert_eq!(hit(&scene, c, r).unwrap().kind, SnapKind::Quadrant);
    r.query.perpendicular_from = Some(Point2::new(-8., 0.));
    assert_eq!(hit(&scene, c, r).unwrap().kind, SnapKind::Perpendicular);
}

#[test]
fn tangents_require_an_external_anchor_and_respect_signed_sweeps_axis_and_exclusions() {
    let c = context();
    let a = arc();
    let scene = SnapScene::new(c, vec![])
        .unwrap()
        .with_arcs(vec![a])
        .unwrap();
    let anchor = Point2::new(25. / 3., 0.);
    for y in [-4., 4.] {
        let foot = Point2::new(3., y);
        let r = SnapRequest {
            query: query(Point2::new(3.04, y), 100.),
            tangent_from: Some(anchor),
            ..crossing(foot).into()
        };
        let result = scene.query(c, r).unwrap();
        let hit = result.candidate(c, r).unwrap().unwrap();
        assert_eq!(hit.kind, SnapKind::Tangent);
        assert!(hit.point.distance(foot) < 1e-10);
        assert!(((anchor.x - hit.point.x) * hit.point.x - hit.point.y * hit.point.y).abs() < 1e-10);
        for x in [0., 5., 10.] {
            let other = SnapRequest {
                tangent_from: Some(Point2::new(x, 0.)),
                ..r
            };
            assert!(result.candidate(c, other).is_err());
            assert_eq!(
                scene
                    .query(c, other)
                    .unwrap()
                    .candidate(c, other)
                    .unwrap()
                    .unwrap()
                    .kind,
                SnapKind::Nearest
            );
        }
        let bad = SnapRequest {
            tangent_from: Some(Point2::new(f64::NAN, 1.)),
            ..r
        };
        assert!(scene.query(c, bad).is_err());
        let empty = BTreeSet::new();
        for dy in [0., 0.04] {
            let axis = SnapAxis {
                origin: Point2::new(0., y + dy),
                direction: Point2::new(1., 0.),
            };
            let result = scene.query_on_axis(c, r, &empty, axis).unwrap();
            assert_eq!(
                result
                    .candidate_on_axis(c, r, &empty, axis)
                    .unwrap()
                    .is_some(),
                dy == 0.
            );
        }
        let excluded = BTreeSet::from([a.entity]);
        let result = scene.query_excluding(c, r, &excluded).unwrap();
        assert!(
            result
                .candidate_excluding(c, r, &excluded)
                .unwrap()
                .is_none()
        );
        assert!(result.candidate(c, r).is_err());
    }
    let outside = Point2::new(-3., -4.);
    let r = SnapRequest {
        tangent_from: Some(Point2::new(-anchor.x, 0.)),
        ..crossing(outside).into()
    };
    assert!(hit(&scene, c, r).is_none());
}

#[test]
fn cropped_nearest_retains_true_sweep_and_never_creates_endpoints_or_hidden_centers() {
    let a = arc();
    for (min, max, pointer) in [
        (
            Point2::new(3., 3.5),
            Point2::new(3.5, 4.5),
            Point2::new(2.96, 4.03),
        ),
        (
            Point2::new(2.5, 4.),
            Point2::new(3.5, 4.5),
            Point2::new(3.04, 3.97),
        ),
    ] {
        let c = PlanContext {
            crop: Some(PlanCrop { min, max }),
            ..context()
        };
        let scene = SnapScene::new(c, vec![])
            .unwrap()
            .with_arcs(vec![a])
            .unwrap();
        let mut q = query(pointer, 100.);
        let snap = hit(&scene, c, q).unwrap();
        assert_eq!(snap.kind, SnapKind::Nearest);
        assert!(snap.point.distance(Point2::new(3., 4.)) < 1e-10);
        q.nearest = false;
        assert!(hit(&scene, c, q).is_none());
        let r = SnapRequest {
            centers: true,
            ..query(a.center, 100.).into()
        };
        assert!(hit(&scene, c, r).is_none());
    }
    let c = PlanContext {
        crop: Some(PlanCrop {
            min: Point2::new(-1., -1.),
            max: Point2::new(1., 1.),
        }),
        ..context()
    };
    let scene = SnapScene::new(c, vec![])
        .unwrap()
        .with_arcs(vec![a])
        .unwrap();
    assert!(
        hit(
            &scene,
            c,
            SnapRequest {
                centers: true,
                ..query(a.center, 100.).into()
            }
        )
        .is_none()
    );
}

#[test]
fn line_arc_crossings_keep_both_keys_crops_and_finite_limits() {
    let c = context();
    let a = arc();
    let line = SnapSegment {
        start: Point2::new(-8., 4.),
        end: Point2::new(8., 4.),
        feature: 17,
        ..segment()
    };
    let make = |c, line| {
        SnapScene::new(c, vec![line])
            .unwrap()
            .with_arcs(vec![a])
            .unwrap()
            .with_annotation_entities(BTreeSet::from([line.entity]))
    };
    let scene = make(c, line);
    let mut keys = [(line.entity, 17), (a.entity, 0)];
    keys.sort();
    for p in [Point2::new(-3., 4.), Point2::new(3., 4.)] {
        let q = crossing(p);
        let snap = hit(&scene, c, q).unwrap();
        assert_eq!(snap.kind, SnapKind::Intersection);
        assert_eq!([(snap.entity, snap.feature), snap.other.unwrap()], keys);
        assert!(snap.point.distance(p) < 1e-10);
        for id in [a.entity, line.entity] {
            assert!(
                hit(
                    &scene,
                    c,
                    SnapQuery {
                        exclude_entity: Some(id),
                        ..q
                    }
                )
                .is_none()
            );
        }
        let crop = Some(PlanCrop {
            min: Point2::new(-10., -10.),
            max: Point2::new(10., 3.99),
        });
        for clipped in [
            PlanContext {
                annotation_crop: crop,
                ..c
            },
            PlanContext { crop, ..c },
        ] {
            assert!(hit(&make(clipped, line), clipped, q).is_none());
        }
    }
    let short = SnapSegment {
        end: Point2::new(2.999, 4.),
        ..line
    };
    assert!(hit(&make(c, short), c, crossing(Point2::new(3., 4.))).is_none());
    for y in [5., 5.001, -4.] {
        let l = SnapSegment {
            start: Point2::new(-8., y),
            end: Point2::new(8., y),
            ..line
        };
        let p = if y < 0. {
            Point2::new(-3., y)
        } else {
            Point2::new(0., 5.)
        };
        assert_eq!(hit(&make(c, l), c, crossing(p)).is_some(), y == 5.);
    }
}

#[test]
fn arc_pairs_find_two_roots_and_tangency_but_no_concentric_or_extended_crossings() {
    let c = context();
    let a = arc();
    let b = SnapArc {
        center: Point2::new(6., 0.),
        start_angle_rad: 0.,
        signed_sweep_rad: 1.5 * PI,
        ..arc()
    };
    let make = |arcs| SnapScene::new(c, vec![]).unwrap().with_arcs(arcs).unwrap();
    for y in [-4., 4.] {
        let p = Point2::new(3., y);
        let forward = hit(&make(vec![a, b]), c, crossing(p)).unwrap();
        let backward = hit(&make(vec![b, a]), c, crossing(p)).unwrap();
        assert_eq!(forward, backward);
        assert!(forward.point.distance(p) < 1e-10);
        assert_eq!(forward.entity, a.entity.min(b.entity));
        assert_eq!(forward.other, Some((a.entity.max(b.entity), 0)));
    }
    for (x, radius, expected) in [
        (10., 5., true),
        (10.001, 5., false),
        (0., 5., false),
        (2., 3., true),
        (1.999, 3., false),
    ] {
        let second = SnapArc {
            center: Point2::new(x, 0.),
            radius,
            ..b
        };
        assert_eq!(
            hit(&make(vec![a, second]), c, crossing(Point2::new(5., 0.))).is_some(),
            expected
        );
    }
    let short = SnapArc {
        signed_sweep_rad: PI,
        ..b
    };
    assert!(hit(&make(vec![a, short]), c, crossing(Point2::new(3., -4.))).is_none());
}

#[test]
fn nearby_feature_bound_is_shared_and_duplicate_keys_are_rejected() {
    let c = context();
    let a = arc();
    let line = SnapSegment {
        start: Point2::new(0., 4.),
        end: Point2::new(6., 4.),
        ..segment()
    };
    assert!(
        SnapScene::new(c, vec![line])
            .unwrap()
            .with_arcs(vec![SnapArc {
                entity: line.entity,
                ..a
            }])
            .is_err()
    );
    let arcs = (0..256).map(|_| arc()).collect();
    let scene = SnapScene::new(c, vec![line])
        .unwrap()
        .with_arcs(arcs)
        .unwrap();
    let q = crossing(Point2::new(3., 4.));
    assert!(
        scene
            .query(c, q)
            .err()
            .unwrap()
            .to_string()
            .contains("256 nearby")
    );
    assert!(
        scene
            .query(
                c,
                SnapQuery {
                    exclude_entity: Some(line.entity),
                    ..q
                }
            )
            .is_ok()
    );
    assert!(
        scene
            .query(
                c,
                SnapQuery {
                    intersections: false,
                    ..q
                }
            )
            .is_ok()
    );
}
