//! Saved, noninteractive plan underlays in real desktop frames.
use super::*;
use os_model::{PlanUnderlay, UnderlayDirection};
use os_render::sheet::{PlanReferenceLine, compose_issue_sheet_views};

fn stacked(profile: usize, kind: OpeningKind) -> (Harness, Id, Id, Id, Id) {
    let (mut h, id, reference) = fixture(kind, false, false, false, profile);
    let mut m = h.app.editor.document.model().clone();
    let host = m.openings[&reference].parameters.host;
    let mut level = m.levels[&m.walls[&host].parameters.level]
        .parameters
        .clone();
    let mut add = |name: &str, elevation| {
        level.name = name.into();
        level.elevation = elevation;
        let item = os_model::Level::new("core.level", level.clone());
        let id = item.id();
        m.levels.insert(id, item);
        id
    };
    // Neither level needs another view.
    let loft = add("Loft", 5.);
    let roof = add("Roof", 8.);
    m.walls.get_mut(&host).unwrap().parameters.level = loft;
    m.views
        .get_mut(&h.view)
        .unwrap()
        .parameters
        .plan
        .as_mut()
        .unwrap()
        .basis
        .rotation = 0.36;
    install(&mut h, m, id);
    (h, id, reference, loft, roof)
}

fn strokes(h: &Harness) -> &[PlanReferenceLine] {
    let c = h.app.editor.native_plan_context(h.view).unwrap();
    h.app.plans.drawing.as_ref().unwrap().underlay(c).unwrap()
}

/// A click as soon as the modal opens must reach the displayed control,
/// even with another combo box immediately below it.
fn underlay_menu(h: &mut Harness, from: &str, to: &str) {
    h.frame(vec![]);
    h.text_click(from);
    h.text_click(to);
    h.frame(vec![]);
}

#[test]
fn plan_underlay_desktop_settings_apply_cancel_history_navigation_and_paper() {
    for profile in 0..2 {
        let (mut h, _, reference, loft, roof) = stacked(profile, OpeningKind::Door);
        let before = h.app.editor.document.model().clone();
        let scene = h.app.editor.scene.clone();
        let original = h.app.editor.native_plan_context(h.view).unwrap();
        assert!(strokes(&h).is_empty());
        for action in ["Cancel plan settings", "Apply plan settings"] {
            h.text_click("Plan settings");
            underlay_menu(&mut h, "No underlay", "Loft (+5.00 m)");
            assert!(h.has_text("Roof (+8.00 m)"));
            h.text_click("Look up");
            if action.starts_with("Cancel") {
                h.text_click("Roof (+8.00 m)");
                h.text_click("Unbounded");
                assert!(h.has_text("Unbounded"));
            } else {
                h.text_click("Look down");
            }
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.history_stats().undo_entries, 0);
            h.text_click(action);
            h.settle();
            assert!(h.app.plan_draft.is_none());
            if action.starts_with("Cancel") {
                assert_eq!(h.app.editor.document.model(), &before);
                assert!(strokes(&h).is_empty());
            }
        }
        let expected = PlanUnderlay {
            base: loft,
            top: Some(roof),
            direction: UnderlayDirection::LookDown,
        };
        assert_eq!(
            h.app.editor.document.model().views[&h.view]
                .parameters
                .plan
                .unwrap()
                .underlay,
            Some(expected)
        );
        assert_eq!(h.app.editor.document.history_stats().undo_entries, 1);
        assert_eq!(h.app.editor.scene, scene);
        let c = h.app.editor.native_plan_context(h.view).unwrap();
        let drawing = h.app.plans.drawing.as_ref().unwrap();
        assert!(drawing.underlay(original).is_err());
        assert!(strokes(&h).len() > 8);
        assert!(h.output.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::LineSegment { stroke,.. } if stroke.color == egui::Color32::from_rgb(122,132,145))));
        let p = &before.openings[&reference].parameters;
        let axis = before.walls[&p.host].parameters.path;
        let jamb = c.basis.world_to_plane(axis.point(p.offset)).unwrap();
        assert!(
            drawing
                .provider_lines(c)
                .unwrap()
                .iter()
                .all(|l| l.entity != reference && l.entity != p.host)
        );
        assert_eq!(drawing.pick(c, jamb).unwrap(), None);
        let camera = h.app.plans.cameras[&h.view];
        let viewport = [600., 450.];
        let snap = os_render::snapping::SnapQuery {
            camera,
            viewport,
            pointer: camera.project(jamb, viewport).unwrap(),
            radius_pixels: 10.,
            endpoints: true,
            midpoints: true,
            intersections: true,
            perpendicular_from: None,
            nearest: true,
            axis_extensions: false,
            exclude_entity: None,
        };
        assert!(
            drawing
                .snap(c, snap)
                .unwrap()
                .candidate(c, snap)
                .unwrap()
                .is_none()
        );
        let paper = PaperSheetInfo {
            width_mm: 420.,
            height_mm: 297.,
            number: "A105",
            name: "Coordination",
        };
        let viewport = PaperViewport {
            center_mm: Point2::new(200., 125.),
            width_mm: 320.,
            height_mm: 210.,
            model_center_m: Point2::default(),
            scale_denominator: c.scale_denominator,
        };
        let views = [("Entry", viewport, c, drawing)];
        let preview = compose_sheet_views(paper, &views).unwrap();
        let issue = compose_issue_sheet_views(paper, &views).unwrap();
        assert_eq!(preview, issue);
        assert_eq!(issue.marks().iter().filter(|mark|matches!(&mark.kind, PaperMarkKind::Path{stroke:Some(s),..} if s.color==PaperColor{red:122,green:132,blue:145})).count(),strokes(&h).len());
        assert!(issue.to_pdf().unwrap().starts_with(b"%PDF-"));
        let pos = reference_point(&h, reference);
        h.click(pos);
        assert_ne!(h.app.selected, Some(reference));
        assert_ne!(h.app.selected, Some(p.host));
        let camera = h.app.plans.cameras[&h.view];
        h.drag(pos, pos + egui::vec2(24., 14.));
        assert_ne!(h.app.plans.cameras[&h.view], camera);
        let saved = strokes(&h).to_vec();
        h.app.history(false);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &before);
        assert!(strokes(&h).is_empty());
        h.app.history(true);
        h.settle();
        assert_eq!(strokes(&h), saved);
        h.text_click("Plan settings");
        underlay_menu(&mut h, "Loft (+5.00 m)", "No underlay");
        h.text_click("Apply plan settings");
        h.settle();
        assert!(strokes(&h).is_empty());
        assert_eq!(h.app.editor.scene, scene);
    }
}

#[test]
fn plan_underlay_rotated_crop_visibility_phase_and_live_reference_changes() {
    let (mut h, id, reference, loft, roof) = stacked(0, OpeningKind::Window);
    let mut m = h.app.editor.document.model().clone();
    let setting = PlanUnderlay::at_level(&m, loft).unwrap();
    let plan = m
        .views
        .get_mut(&h.view)
        .unwrap()
        .parameters
        .plan
        .as_mut()
        .unwrap();
    plan.underlay = Some(setting);
    let settings = *plan;
    let name = m.views[&h.view].parameters.name.clone();
    let level = m.walls[&h.wall].parameters.level;
    install(&mut h, m.clone(), id);
    let visible = strokes(&h).to_vec();
    assert!(visible.len() > 8);
    let mut hidden = settings;
    hidden.visibility.windows = false;
    h.app
        .editor
        .update_floor_plan(h.view, &name, level, hidden)
        .unwrap();
    h.settle();
    let outlines = strokes(&h).to_vec();
    assert!(!outlines.is_empty() && outlines.len() < visible.len());
    for phase in [false, true] {
        let mut test = m.clone();
        if phase {
            let old = test.latest_phase();
            test.views
                .get_mut(&h.view)
                .unwrap()
                .parameters
                .plan
                .as_mut()
                .unwrap()
                .target_phase = old;
            let order = test
                .phases
                .values()
                .map(|p| p.parameters.order)
                .max()
                .unwrap()
                + 1;
            let future = os_model::new_phase("Later", order);
            test.element_lifecycles.insert(
                reference,
                os_model::ElementLifecycle {
                    created_in: future.id(),
                    demolished_in: None,
                },
            );
            test.phases.insert(future.id(), future);
        } else {
            // Instance hiding is scoped to openings on the associated level.
            // Coordinate a second band of this same level for this case.
            test.views.get_mut(&h.view).unwrap().parameters.level = Some(loft);
            test.plan_hidden_openings.insert(h.view, [reference].into());
        }
        install(&mut h, test, if phase { id } else { reference });
        if phase {
            // A future insert has neither a cut nor a symbol in this phase.
            assert!(strokes(&h).len() < visible.len());
        } else {
            assert_eq!(strokes(&h), outlines);
        }
    }
    install(&mut h, m.clone(), id);
    let mut crop = settings;
    crop.crop = Some(os_model::PlanViewCrop {
        min: Point2::new(-3., -3.),
        max: Point2::new(0., 3.),
    });
    h.app
        .editor
        .update_floor_plan(h.view, &name, level, crop)
        .unwrap();
    h.settle();
    assert!(!strokes(&h).is_empty());
    assert!(strokes(&h).len() < visible.len());
    for line in strokes(&h) {
        assert!(line.start.x <= 1e-9 && line.end.x <= 1e-9);
        assert!(
            line.start.x.abs() > 1e-9 || line.end.x.abs() > 1e-9,
            "crop created a fake edge"
        );
    }
    h.app.history(false);
    h.settle();
    assert_eq!(strokes(&h), visible);
    let mut parameters = m.levels[&roof].parameters.clone();
    parameters.elevation = 4.;
    assert!(
        h.app
            .editor
            .command(
                "Cross base",
                os_document::Command::UpdateLevel {
                    id: roof,
                    parameters
                }
            )
            .is_err()
    );
    assert_eq!(h.app.editor.document.model(), &m);
    assert_eq!(h.app.editor.document.history_stats().undo_entries, 0);
    let mut parameters = m.openings[&reference].parameters.clone();
    parameters.offset += 0.45;
    h.app
        .editor
        .command(
            "Slide window",
            os_document::Command::UpdateOpening {
                id: reference,
                parameters,
            },
        )
        .unwrap();
    h.settle();
    assert_ne!(strokes(&h), visible);
    h.app.history(false);
    h.settle();
    assert_eq!(strokes(&h), visible);
}

#[test]
fn plan_underlay_only_includes_higher_walls_when_the_top_extends_past_them() {
    let (mut h, id, reference, loft, roof) = stacked(1, OpeningKind::Door);
    let mut m = h.app.editor.document.model().clone();
    let host = m.openings[&reference].parameters.host;
    m.walls.get_mut(&host).unwrap().parameters.level = roof;
    let mut setting = PlanUnderlay::at_level(&m, loft).unwrap();
    m.views
        .get_mut(&h.view)
        .unwrap()
        .parameters
        .plan
        .as_mut()
        .unwrap()
        .underlay = Some(setting);
    install(&mut h, m.clone(), id);
    assert!(
        strokes(&h).is_empty(),
        "upper level leaked through top limit"
    );
    setting.top = None;
    let mut s = os_model::PlanSettings::reflected_ceiling();
    s.underlay = Some(setting);
    m.views.get_mut(&h.view).unwrap().parameters.plan = Some(s);
    install(&mut h, m, id);
    assert!(!strokes(&h).is_empty());
    assert!(strokes(&h).iter().all(|l| l.is_dashed()));
}

#[test]
fn plan_underlay_look_up_shows_ceiling_without_changing_the_active_floor_plan() {
    let (mut h, id, _, loft, _) = stacked(0, OpeningKind::Window);
    let mut m = h.app.editor.document.model().clone();
    let ceiling = os_model::Ceiling::new(
        "core.ceiling",
        os_model::CeilingParams {
            name: "Cloud".into(),
            level: loft,
            material: None,
            boundary_room: None,
            boundary: vec![
                Point2::new(-3., 1.),
                Point2::new(-2., 1.),
                Point2::new(-2., 2.),
                Point2::new(-3., 2.),
            ],
            holes: vec![],
            thickness: 0.1,
            elevation_offset: 2.5,
        },
    );
    m.ceilings.insert(ceiling.id(), ceiling);
    let mut setting = PlanUnderlay::at_level(&m, loft).unwrap();
    setting.top = None;
    for (direction, visible, expected) in [
        (UnderlayDirection::LookDown, true, 0),
        (UnderlayDirection::LookUp, true, 4),
        (UnderlayDirection::LookUp, false, 0),
    ] {
        setting.direction = direction;
        let s = m
            .views
            .get_mut(&h.view)
            .unwrap()
            .parameters
            .plan
            .as_mut()
            .unwrap();
        s.visibility.walls = false;
        s.visibility.windows = false;
        s.visibility.ceilings = visible;
        s.underlay = Some(setting);
        install(&mut h, m.clone(), id);
        let c = h.app.editor.native_plan_context(h.view).unwrap();
        assert!(
            h.app
                .plans
                .drawing
                .as_ref()
                .unwrap()
                .ceilings(c)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            strokes(&h).len(),
            expected,
            "{direction:?} visible={visible}"
        );
    }
}
