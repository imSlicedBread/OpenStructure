use super::*;

fn context() -> PlanContext {
    PlanContext {
        annotation_crop: None,
        session_id: Id::new(),
        model_revision: 0,
        view_id: Id::new(),
        settings_revision: 0,
        basis: Default::default(),
        range: Default::default(),
        crop: None,
        scale_denominator: 100.,
        show_walls: true,
        show_extensions: true,
    }
}

fn badge(x: f64, y: f64) -> Badge {
    Badge {
        center: Point2::new(x, y),
        half: Point2::new(0.5, 0.25),
        legs: [None; 2],
    }
}

#[test]
fn opening_tag_crossings_tangency_and_parallel_clearance() {
    let p = Point2::new;
    let line = (p(-2., -2.), p(2., 2.));
    for (other, expected) in [
        ((p(-2., 2.), p(2., -2.)), true),
        ((p(2., 2.), p(4., 2.)), true),
        ((p(1., 1.), p(3., 3.)), true),
        ((p(3., 3.), p(4., 4.)), false),
        ((p(-2., -1.), p(1., 2.)), false),
        ((p(-2., 1.), p(-1., 2.)), false),
    ] {
        assert_eq!(leaders_intersect(line, other), expected);
        assert_eq!(leaders_intersect(other, (line.1, line.0)), expected);
    }
    let mut a = badge(2.5, 0.);
    a.legs[0] = Some((p(-2., 0.), p(2., 0.)));
    let mut b = badge(0., 2.25);
    b.legs[0] = Some((p(0., -2.), p(0., 2.)));
    assert!(a.conflicts(b) && b.conflicts(a));
    let edge = badge(0., 0.25);
    assert!(edge.conflicts(a) && a.conflicts(edge));
    assert!(!a.conflicts(badge(0., 0.251)));
    assert!(!edge.intersects((p(-1., 0.4), p(0., 1.4))));
}

#[test]
fn opening_tag_reserved_sources_and_fixed_anchor_updates() {
    let mut layout = Layout {
        badges: vec![badge(0., 0.)],
        sources: vec![Point2::new(-7., 0.), Point2::new(3., 0.)],
    };
    assert!(!layout.fits(badge(0., 0.), None));
    assert!(layout.fits(badge(0., 0.), Some(0)));
    assert!(!layout.fits(badge(3., 0.), None));
    let mut other = badge(0., 3.);
    other.legs[0] = Some((Point2::new(0., -3.), Point2::new(0., 2.75)));
    layout.badges.push(other);
    assert!(!layout.fits(badge(0., 0.), Some(0)));
}

#[test]
fn opening_tag_no_route_through_a_blocked_source_or_a_label() {
    let ctx = context();
    let source = Point2::default();
    let up = Point2::new(0., 1.);
    let tag = badge(0., 0.);
    let mut layout = Layout::default();
    let first = tag
        .place(ctx, source, up, Default::default(), &layout)
        .unwrap();
    layout.sources.push(first.center);
    let next = tag
        .place(ctx, source, up, Default::default(), &layout)
        .unwrap();
    assert_ne!(first.center, next.center);
    layout.badges.push(badge(0., 0.));
    assert!(
        tag.place(ctx, source, up, Default::default(), &layout)
            .is_none()
    );
}

#[test]
fn opening_tag_leaders_use_paper_metrics_and_drop_invisible_segments() {
    let mut ctx = context();
    let mut tag = PlanOpeningTag {
        entity: Id::new(),
        view: ctx.view_id,
        opening: Id::new(),
        anchor: Point2::new(4., 0.),
        leader_style: Default::default(),
        leader_source: Some(Point2::new(-2., 0.)),
        label: "iiiiiiiiiiii".into(),
        diagnostic: None,
    };
    let narrow = Badge::for_tag(&tag, ctx);
    tag.label = "WWWWWWWWWWWW".into();
    let wide = Badge::for_tag(&tag, ctx);
    assert!(wide.half.x > narrow.half.x);
    assert!((wide.legs[0].unwrap().1.x - wide.bounds()[0].x).abs() < 1e-9);
    ctx.crop = Some(os_geometry::plan::PlanCrop {
        min: Point2::new(0., -1.),
        max: Point2::new(3., 1.),
    });
    assert!(Badge::for_tag(&tag, ctx).legs.iter().all(Option::is_none));
    ctx.annotation_crop = Some(os_geometry::plan::PlanCrop {
        min: Point2::new(-1., -1.),
        max: Point2::new(6., 1.),
    });
    let clipped = Badge::for_tag(&tag, ctx);
    assert!((clipped.legs[0].unwrap().0.x + 1.).abs() < 1e-9);
    tag.diagnostic = Some("Missing reference".into());
    assert!(Badge::for_tag(&tag, ctx).legs.iter().all(Option::is_none));
}
