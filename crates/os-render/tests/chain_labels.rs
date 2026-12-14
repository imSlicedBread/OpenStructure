use os_core::{Id, Point2};
use os_geometry::plan::{HorizontalBasis, PlanCrop, PlanRange};
use os_render::plan::{PlanCamera, PlanContext, PlanDimensionItem, PlanDrawing};

fn context() -> PlanContext {
    PlanContext {
        session_id: Id::new(),
        model_revision: 0,
        view_id: Id::new(),
        settings_revision: 0,
        basis: HorizontalBasis::default(),
        range: PlanRange::default(),
        crop: None,
        annotation_crop: None,
        scale_denominator: 100.,
        show_walls: true,
        show_extensions: true,
    }
}

fn street() -> PlanDimensionItem {
    let entity = Id::new();
    let mut start = -4.5;
    let mut spans: Vec<_> = [0.8, 1.6, 1.6, 1., 1.6, 1.6, 0.8]
        .into_iter()
        .enumerate()
        .map(|(i, d)| {
            let end = start + d;
            let item = PlanDimensionItem {
                entity,
                spans: vec![],
                shared_start_witness: i > 0,
                witness_start: Point2::new(start, 0.6),
                witness_end: Point2::new(end, 0.6),
                line_start: Point2::new(start, 0.),
                line_end: Point2::new(end, 0.),
                value_m: Some(d),
                orphan_hint: Point2::default(),
                diagnostic: None,
            };
            start = end;
            item
        })
        .collect();
    let mut first = spans.remove(0);
    first.spans = spans;
    first
}

#[test]
fn crowded_street_chain_keeps_precision_and_selects_at_the_painted_positions() {
    let ctx = context();
    let root = street();
    let original = root.clone();
    let drawing = PlanDrawing::from_prisms(ctx, &Default::default(), vec![])
        .unwrap()
        .with_dimensions(vec![root.clone()])
        .unwrap();
    for (width, scale) in [(330., 28.), (480., 40.), (940., 85.)] {
        let camera = PlanCamera {
            pixels_per_metre: scale,
            ..Default::default()
        };
        let size = [width, 180.];
        let labels = root.screen_labels(ctx, camera, size).unwrap();
        let mut rects = Vec::new();
        for (span, bounds) in root.graphics().zip(labels) {
            let [a, b] = bounds.unwrap();
            assert_eq!(span.label(), format!("{:.3} m", span.value_m.unwrap()));
            assert!(a.x >= 0. && b.x <= width);
            assert!(rects.iter().all(|r: &[Point2; 2]| r[1].x + 2. <= a.x
                || r[0].x >= b.x + 2.
                || r[1].y + 2. <= a.y
                || r[0].y >= b.y + 2.));
            rects.push([a, b]);
            let p = Point2::new((a.x + b.x) / 2., (a.y + b.y) / 2.);
            assert_eq!(
                drawing
                    .pick_dimension_screen(ctx, camera, size, p, 0.1)
                    .unwrap(),
                Some(root.entity)
            );
        }
        assert_eq!(rects.len(), 7);
        // The facade arrowhead is centered 0.4 m beyond the dimension line.
        let tip = 90. + 0.4 * scale;
        assert!(rects[3][1].y < 90.);
        assert!(
            !rects
                .iter()
                .any(|r| r[0].x < width / 2. + 6. && r[1].x > width / 2. - 6. && r[1].y >= tip)
        );
        if scale < 60. {
            assert!(rects.iter().any(|r| r[0].y > 90.));
            assert!(rects.iter().any(|r| r[1].y < 90.));
            let old = root.label_bounds(ctx, camera, size).unwrap().unwrap();
            assert_eq!(
                drawing
                    .pick_dimension_screen(
                        ctx,
                        camera,
                        size,
                        Point2::new(old[0].x + 1., old[0].y + 1.),
                        0.1
                    )
                    .unwrap(),
                None
            );
        }
    }
    assert_eq!(root, original);
}

#[test]
fn fractional_chain_staggers_dense_labels_and_picks_every_row() {
    use os_render::plan::LengthDisplay;
    let ctx = context();
    let mut root = street();
    let mut x = -2.8;
    let mut set_span = |span: &mut PlanDimensionItem| {
        span.line_start.x = x;
        span.line_end.x = x + 0.8;
        span.witness_start.x = x;
        span.witness_end.x = x + 0.8;
        span.value_m = Some(0.8);
        x += 0.8;
    };
    set_span(&mut root);
    root.spans.iter_mut().for_each(set_span);
    let mut drawing = PlanDrawing::from_prisms(ctx, &Default::default(), vec![])
        .unwrap()
        .with_dimensions(vec![root.clone()])
        .unwrap();
    let units = LengthDisplay::FeetInches;
    drawing.set_screen_units(units);
    let camera = PlanCamera {
        pixels_per_metre: 28.,
        ..Default::default()
    };
    let viewport = [330., 180.];
    let labels = root.screen_labels_in(ctx, camera, viewport, units).unwrap();
    let mut occupied = Vec::new();
    for label in labels {
        let [a, b] = label.unwrap();
        assert!(occupied.iter().all(|r: &[Point2; 2]| r[1].x + 2. <= a.x
            || r[1].y + 2. <= a.y
            || b.x + 2. <= r[0].x
            || b.y + 2. <= r[0].y));
        occupied.push([a, b]);
        let edge = Point2::new(b.x - 1., (a.y + b.y) * 0.5);
        assert_eq!(
            drawing
                .pick_dimension_screen(ctx, camera, viewport, edge, 0.1)
                .unwrap(),
            Some(root.entity)
        );
    }
    assert_eq!(occupied.len(), 7);
    assert_eq!(root.label(), "0.800 m");
}

#[test]
fn stagger_respects_crop_and_leaves_baseline_and_single_labels_alone() {
    let mut root = street();
    let mut ctx = context();
    let camera = PlanCamera {
        pixels_per_metre: 40.,
        ..Default::default()
    };
    let size = [460., 180.];
    ctx.crop = Some(PlanCrop {
        min: Point2::new(-4.2, -0.01),
        max: Point2::new(4.2, 1.),
    });
    let labels = root.screen_labels(ctx, camera, size).unwrap();
    assert!(labels[0].is_none() && labels[6].is_none());
    assert!(labels.iter().flatten().all(|r| r[1].y < 90.));
    ctx.crop = None;
    for d in &mut root.spans {
        d.shared_start_witness = false;
    }
    for _ in 0..2 {
        assert_eq!(
            root.screen_labels(ctx, camera, size).unwrap(),
            root.graphics()
                .map(|s| s.label_bounds(ctx, camera, size).unwrap())
                .collect::<Vec<_>>()
        );
        root.spans.clear();
    }
}
