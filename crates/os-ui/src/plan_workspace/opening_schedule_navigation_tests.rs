//! Schedule navigation uses the clipped native symbol in an authored floor plan.
use super::*;

fn glyph_bounds(h: &Harness, view: Id, opening: Id) -> Option<(Point2, Point2)> {
    let context = h.app.editor.native_plan_context(view).unwrap();
    let drawing = h.app.editor.native_drawing(view).unwrap();
    let mut bounds = None::<(Point2, Point2)>;
    for line in drawing
        .provider_lines(context)
        .unwrap()
        .iter()
        .filter(|line| line.entity == opening)
    {
        for p in [line.start, line.end] {
            let (min, max) = bounds.get_or_insert((p, p));
            min.x = min.x.min(p.x);
            min.y = min.y.min(p.y);
            max.x = max.x.max(p.x);
            max.y = max.y.max(p.y);
        }
    }
    bounds
}

fn navigate(h: &mut Harness, opening: Id) {
    let before = h.app.editor.document.model().clone();
    let history = h.app.editor.document.history_stats();
    let revision = h.app.editor.document.revision();
    h.app.select_schedule_opening(opening);
    assert_eq!(h.app.editor.document.model(), &before);
    assert_eq!(h.app.editor.document.history_stats(), history);
    assert_eq!(h.app.editor.document.revision(), revision);
}

fn assert_centered(h: &Harness, opening: Id, view: Id, zoom: f64) {
    assert_eq!(h.app.plans.active, Some(view));
    assert_eq!(h.app.selected, Some(opening));
    let (min, max) = glyph_bounds(h, view, opening).unwrap();
    let center = Point2::new((min.x + max.x) / 2., (min.y + max.y) / 2.);
    let camera = h.app.plans.cameras[&view];
    assert!(
        camera.center.distance(center) < 1e-9,
        "expected glyph center {center:?}, got {camera:?}"
    );
    assert_eq!(camera.pixels_per_metre, zoom);
}

#[test]
fn schedule_navigation_prefers_current_floor_plan_and_centers_clipped_glyph_both_dpis() {
    for (size, scale) in PROFILES {
        let (mut h, opening) = Harness::movable(OpeningKind::Window, false, false, size, scale);
        let level = h.app.active_level;
        let other = h
            .app
            .editor
            .create_floor_plan("Another floor plan", level)
            .unwrap();
        // Prefer the current view even when a visible plan with a smaller ID exists.
        let active = h.view.max(other);
        let alternative = h.view.min(other);
        let mut params = h.app.editor.document.model().views[&active]
            .parameters
            .plan
            .unwrap();
        params.basis.origin = Point2::new(3., -2.);
        params.basis.rotation = 0.3;
        h.app
            .editor
            .update_floor_plan(active, "Rotated plan", level, params)
            .unwrap();
        let (min, max) = glyph_bounds(&h, active, opening).unwrap();
        let mid_x = (min.x + max.x) / 2.;
        params.crop = Some(os_model::PlanViewCrop {
            min: Point2::new(mid_x, min.y - 1.),
            max: Point2::new(max.x + 1., max.y + 1.),
        });
        h.app
            .editor
            .update_floor_plan(active, "Partly cropped", level, params)
            .unwrap();
        h.app.focus_plan(Some(active));
        h.settle();
        let (clipped_min, clipped_max) = glyph_bounds(&h, active, opening).unwrap();
        assert!(clipped_min.x >= mid_x - 1e-9 && clipped_max.x > clipped_min.x);
        assert!((clipped_min.x + clipped_max.x) / 2. > mid_x + 1e-3);
        assert!(glyph_bounds(&h, alternative, opening).is_some());
        let zoom = 72.;
        h.app.plans.cameras.insert(
            active,
            PlanCamera {
                center: Point2::new(42., -35.),
                pixels_per_metre: zoom,
            },
        );
        h.app.select(None);
        navigate(&mut h, opening);
        assert_centered(&h, opening, active, zoom);
    }
}

#[test]
fn schedule_navigation_skips_hidden_cropped_and_reflected_views_both_dpis() {
    for (size, scale) in PROFILES {
        let (mut h, opening) = Harness::movable(OpeningKind::Window, false, false, size, scale);
        let original = h.view;
        let level = h.app.active_level;
        let fallback = h
            .app
            .editor
            .create_floor_plan("Visible alternative", level)
            .unwrap();
        let reflected = h
            .app
            .editor
            .create_reflected_ceiling_plan("Ceiling plan", level)
            .unwrap();
        h.app
            .editor
            .document
            .execute(
                "Hide window in original plan",
                vec![Command::SetPlanHiddenOpenings {
                    view: original,
                    hidden: [opening].into(),
                }],
            )
            .unwrap();
        h.app.focus_plan(Some(original));
        h.settle();
        assert!(glyph_bounds(&h, original, opening).is_none());
        let saved = PlanCamera {
            center: Point2::new(-20., 25.),
            pixels_per_metre: 51.,
        };
        h.app.plans.cameras.insert(original, saved);
        h.app.plans.cameras.insert(
            fallback,
            PlanCamera {
                center: Point2::new(30., -45.),
                pixels_per_metre: 86.,
            },
        );
        navigate(&mut h, opening);
        assert_centered(&h, opening, fallback, 86.);
        assert_eq!(h.app.plans.cameras[&original], saved);

        // With the RCP active it must still navigate to the sole visible floor plan.
        h.app.focus_plan(Some(reflected));
        h.settle();
        navigate(&mut h, opening);
        assert_centered(&h, opening, fallback, 86.);

        let excluded = os_model::PlanViewCrop {
            min: Point2::new(40., 40.),
            max: Point2::new(45., 45.),
        };
        h.app
            .editor
            .document
            .execute(
                "Restore window in original plan",
                vec![Command::SetPlanHiddenOpenings {
                    view: original,
                    hidden: Default::default(),
                }],
            )
            .unwrap();
        let mut settings = h.app.editor.document.model().views[&original]
            .parameters
            .plan
            .unwrap();
        settings.crop = Some(excluded);
        h.app
            .editor
            .update_floor_plan(original, "Cropped away", level, settings)
            .unwrap();
        h.app.focus_plan(Some(original));
        h.settle();
        assert!(glyph_bounds(&h, original, opening).is_none());
        navigate(&mut h, opening);
        assert_centered(&h, opening, fallback, 86.);

        let mut settings = h.app.editor.document.model().views[&fallback]
            .parameters
            .plan
            .unwrap();
        settings.crop = Some(excluded);
        h.app
            .editor
            .update_floor_plan(fallback, "Also cropped", level, settings)
            .unwrap();
        h.app.focus_plan(Some(original));
        h.settle();
        assert!(glyph_bounds(&h, fallback, opening).is_none());
        let cameras = h.app.plans.cameras.clone();
        navigate(&mut h, opening);
        assert_eq!(h.app.plans.active, Some(original));
        assert_eq!(h.app.plans.cameras, cameras);
        assert_eq!(
            h.app.status,
            "No floor plan on its level shows this opening."
        );
    }
}
