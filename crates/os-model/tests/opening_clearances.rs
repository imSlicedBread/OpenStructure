use os_core::Point2;
use os_model::{ClearanceEnd, OpeningClearance, WallPath};

#[test]
fn opening_alignment_encodes_one_canonical_lock_and_remaps_jamb_and_wall_references() {
    use os_model::{AlignmentTarget as Target, OpeningAlignment, OpeningAnchor as Anchor};
    let id = os_core::Id::new();
    let copy = os_core::Id::new();
    let legacy = OpeningAlignment::centers(id);
    assert_eq!(legacy.clearance(), OpeningClearance::aligned_to(id));
    assert!(
        OpeningClearance {
            end: ClearanceEnd::Align(legacy),
            distance: 0.
        }
        .validate()
        .is_err()
    );
    for target in [
        Target::Opening(Anchor::Start),
        Target::WallAxis,
        Target::LeftFace,
        Target::RightFace,
        Target::Grid,
    ] {
        let rule = OpeningAlignment {
            anchor: Anchor::End,
            reference: id,
            target,
        };
        let lock = rule.clearance();
        assert_eq!(lock.alignment_rule(), Some(rule));
        assert!(lock.validate().is_ok());
        assert!(lock.offset(5., 0.9).is_err());
        assert!(
            OpeningClearance {
                distance: 1.,
                ..lock
            }
            .validate()
            .is_err()
        );
        assert!(lock.remap(&Default::default()).is_err());
        let mapped = lock.remap(&[(id, copy)].into());
        if target == Target::Grid {
            assert!(mapped.is_err());
        } else {
            assert_eq!(
                mapped.unwrap().alignment_rule(),
                Some(OpeningAlignment {
                    reference: copy,
                    ..rule
                })
            );
        }
    }
}

#[test]
fn aligned_opening_requires_a_canonical_lock_and_complete_copy() {
    let id = os_core::Id::new();
    let copy = os_core::Id::new();
    let lock = OpeningClearance::aligned_to(id);
    assert_eq!(lock.alignment(), Some(id));
    assert!(lock.offset(10., 1.).is_err());
    assert!(lock.remap(&Default::default()).is_err());
    assert_eq!(
        lock.remap(&[(id, copy)].into()).unwrap(),
        OpeningClearance::aligned_to(copy)
    );
    for distance in [-0., 0.1, f64::NAN] {
        assert!(OpeningClearance { distance, ..lock }.validate().is_err());
    }
}

#[test]
fn equal_gaps_member_order_bounds_and_jamb_motion() {
    let member = os_model::GapMember {
        anchors: None,
        index: 0,
        count: 3,
    };
    let lock = member.clearance();
    assert!(lock.validate().is_ok());
    assert!(lock.offset(12., 1.).is_err());
    for (index, count) in [(0, 1), (0, 257), (3, 3), (65535, 0)] {
        assert!(
            os_model::GapMember {
                index,
                count,
                ..member
            }
            .clearance()
            .validate()
            .is_err()
        );
    }
    let anchor = os_core::Id::new();
    assert!(
        os_model::GapMember {
            anchors: Some([anchor, anchor]),
            ..member
        }
        .clearance()
        .validate()
        .is_err()
    );
    assert_eq!(member.resized_width(2., 1., 1.75, true).unwrap(), 2.);
    assert_eq!(member.resized_width(2., 1., 3.75, false).unwrap(), 2.);
    assert!(member.resized_width(2., 1., 2.25, true).is_err());
    assert!(member.resized_width(2., 1., f64::NAN, true).is_err());
}

#[test]
fn clearance_lock_math_uses_analytic_signed_arcs_and_rejects_invalid_distances() {
    for sweep in [2., -2., 5.6, -5.6] {
        let path = WallPath::CircularArc {
            center: Point2::new(4., -3.),
            radius: 5.,
            start_angle_rad: 0.7,
            signed_sweep_rad: sweep,
        };
        for width in [0.9, 1.5] {
            let offset = OpeningClearance::EQUAL
                .offset(path.length(), width)
                .unwrap();
            assert!((offset + width * 0.5 - 2.5 * sweep.abs()).abs() < 1e-12);
            assert_eq!(
                OpeningClearance {
                    end: ClearanceEnd::Start,
                    distance: 0.4
                }
                .offset(path.length(), width)
                .unwrap(),
                0.4
            );
            assert_eq!(
                OpeningClearance {
                    end: ClearanceEnd::End,
                    distance: 0.4
                }
                .offset(path.length(), width)
                .unwrap(),
                5. * sweep.abs() - width - 0.4
            );
        }
    }
    for distance in [-0., 0.1, -1., f64::NAN, f64::INFINITY] {
        assert!(
            OpeningClearance {
                end: ClearanceEnd::Equal,
                distance
            }
            .offset(10., 1.)
            .is_err()
        );
    }
    for distance in [-1., f64::NAN, f64::INFINITY] {
        assert!(
            OpeningClearance {
                end: ClearanceEnd::End,
                distance
            }
            .offset(10., 1.)
            .is_err()
        );
    }
}
