use super::*;
use os_model::LengthDisplay;
use os_render::sheet::{
    PaperMarkKind, PaperSheetInfo, PaperViewport, SheetPage, compose_view_sheet,
};

fn measured(size: egui::Vec2, scale: f32) -> Harness {
    let mut h = Harness::new(size, scale);
    h.app
        .begin_dimension(h.view, os_model::DimensionLayout::Aligned);
    for p in [
        Point2::new(-1., 0.),
        Point2::new(1., 0.),
        Point2::new(0., 0.5),
    ] {
        h.click(h.point(p));
    }
    h.settle();
    assert_eq!(h.app.editor.document.model().dimensions.len(), 1);
    h
}

pub(super) fn sheet(editor: &crate::Editor, view: Id, screen: LengthDisplay) -> SheetPage {
    let ctx = editor.native_plan_context(view).unwrap();
    let mut drawing = editor.native_drawing(view).unwrap();
    drawing.set_screen_units(screen);
    compose_view_sheet(
        PaperSheetInfo {
            width_mm: 420.,
            height_mm: 297.,
            number: "A101",
            name: "Dimensions",
        },
        "Floor plan",
        PaperViewport {
            model_center_m: Point2::default(),
            center_mm: Point2::new(210., 135.),
            width_mm: 230.,
            height_mm: 180.,
            scale_denominator: ctx.scale_denominator,
        },
        ctx,
        &drawing,
    )
    .unwrap()
}

pub(super) fn assert_pdf_label(paper: &SheetPage, label: &str) {
    use std::fmt::Write;
    assert!(
        paper
            .marks()
            .iter()
            .any(|m| matches!(&m.kind,PaperMarkKind::Text{text,..} if text==label)),
        "Missing paper label {label}"
    );
    // The PDF writer emits WinAnsi bytes as a hexadecimal text operand.
    assert!(label.is_ascii());
    let mut operand = String::from("<");
    for b in label.bytes() {
        write!(&mut operand, "{b:02X}").unwrap();
    }
    operand.push_str("> Tj");
    let pdf = String::from_utf8(paper.to_pdf().unwrap()).unwrap();
    assert!(pdf.contains(&operand), "Missing PDF label {label}");
}
fn check_pdf(h: &Harness, label: &str) {
    assert_pdf_label(
        &sheet(&h.app.editor, h.view, crate::plan_units::get(&h.ctx)),
        label,
    );
}

#[test]
fn project_units_room_tag_area_recomputes_on_paper_after_boundary_edit() {
    let (mut app, room, _, view, separator) = crate::opening_schedule::rooms::tests::fixture();
    let tag = os_model::RoomTag::new(
        "core.room_tag",
        os_model::RoomTagParams {
            view,
            room,
            position: Point2::new(1., 1.),
        },
    );
    let id = tag.id();
    app.editor
        .command("Tag", os_document::Command::AddRoomTag(tag))
        .unwrap();
    app.editor.document.set_room_tag_area(id, true).unwrap();
    let check = |editor: &crate::Editor, expected: &str| {
        let page = sheet(editor, view, LengthDisplay::DecimalFeet);
        let p = &editor.document.model().rooms[&room].parameters;
        let label = format!("{} · {} · {expected} m²", p.number, p.name);
        let seed_prefix = format!("{} - {} - ", p.number, p.name);
        assert!(!page.marks().iter().any(
            |m| matches!(&m.kind,PaperMarkKind::Text{text,..} if text.starts_with(&seed_prefix))
        ));
        assert!(
            page.marks()
                .iter()
                .any(|m| matches!(&m.kind,PaperMarkKind::Text{text,..} if *text==label))
        );
        let pdf = String::from_utf8(page.to_pdf().unwrap()).unwrap();
        assert!(pdf.contains(if expected == "12.00" {
            "B72031322E3030206DB2> Tj"
        } else {
            "B720392E3030206DB2> Tj"
        }));
    };
    check(&app.editor, "12.00");
    let mut parameters = app.editor.document.model().room_separation_lines[&separator]
        .parameters
        .clone();
    parameters.start.x = 3.;
    parameters.end.x = 3.;
    app.editor
        .command(
            "Resize room",
            os_document::Command::UpdateRoomSeparationLine {
                id: separator,
                parameters,
            },
        )
        .unwrap();
    check(&app.editor, "9.00");
}

#[test]
fn project_units_room_sheet_tracks_history_independently_of_preview() {
    let (mut app, _, _, view, _) = crate::opening_schedule::rooms::tests::fixture();
    let check = |editor: &crate::Editor, preview, suffix: &str| {
        let page = sheet(editor, view, preview);
        assert!(page.marks().iter().any(
            |mark| matches!(&mark.kind, PaperMarkKind::Text{text,..} if text.ends_with(suffix))
        ));
        let pdf = String::from_utf8(page.to_pdf().unwrap()).unwrap();
        let operand = if suffix.ends_with("ft²") {
            "3132392E3137206674B2> Tj"
        } else {
            "31322E3030206DB2> Tj"
        };
        assert!(pdf.contains(operand));
    };
    check(&app.editor, LengthDisplay::FeetInches, "12.00 m²");
    app.editor
        .document
        .set_project_length_display(LengthDisplay::DecimalFeet)
        .unwrap();
    check(&app.editor, LengthDisplay::Millimetres, "129.17 ft²");
    assert!(app.editor.document.undo());
    check(&app.editor, LengthDisplay::FeetInches, "12.00 m²");
}

#[test]
fn project_units_save_reopen_history_session_and_pdf() {
    for (size, scale) in PROFILES {
        let mut h = measured(size, scale);
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("original.osb");
        let changed = dir.path().join("imperial.osb");
        h.app.editor.save(&original).unwrap();
        let before = h.app.editor.document.model().clone();
        let scene = h.app.editor.scene.clone();
        let history = h.app.editor.document.history_stats();
        xy_control(&mut h, "Units");
        xy_control(&mut h, "Feet and inches (1/16)");
        assert_eq!(crate::plan_units::get(&h.ctx), LengthDisplay::FeetInches);
        assert!(!h.app.editor.is_dirty());
        check_pdf(&h, "2.000 m");
        xy_control(&mut h, "Units");
        xy_control(&mut h, "Use for project");
        h.settle();
        let after = h.app.editor.document.model().clone();
        assert_eq!(
            after.project.length_display(),
            LengthDisplay::FeetInches,
            "{}",
            h.app.status
        );
        assert!(h.app.editor.is_dirty());
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        assert_eq!(h.app.editor.scene, scene);
        assert_eq!(before.dimensions, after.dimensions);
        check_pdf(&h, "6'-6 3/4\"");
        h.app.editor.save(&changed).unwrap();
        h.app.history(false);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(crate::plan_units::get(&h.ctx), LengthDisplay::Metres);
        check_pdf(&h, "2.000 m");
        h.app.history(true);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &after);
        assert!(!h.app.editor.is_dirty());
        xy_control(&mut h, "Units");
        xy_control(&mut h, "Millimetres");
        check_pdf(&h, "6'-6 3/4\"");
        xy_control(&mut h, "Units");
        xy_control(&mut h, "Restore project units");
        assert_eq!(crate::plan_units::get(&h.ctx), LengthDisplay::FeetInches);
        for (path, model) in [(&original, &before), (&changed, &after)] {
            h.app.open_path(path).unwrap();
            // Let the desktop clear its old view and camera on session change.
            h.frame(vec![]);
            assert_eq!(h.app.opened_path.as_deref(), Some(path.as_path()));
            h.app.focus_plan(Some(h.view));
            h.settle();
            assert_eq!(h.app.editor.document.model(), model);
            assert_eq!(
                crate::plan_units::get(&h.ctx),
                model.project.length_display()
            );
            check_pdf(&h, &model.project.length_display().length(2.));
        }
    }
}

#[test]
fn project_units_events_invalidate_view_and_dimensions_and_skip_noop() {
    let mut h = measured(PROFILES[0].0, PROFILES[0].1);
    let d = &mut h.app.editor.document;
    d.drain_events();
    let id = *d.model().dimensions.keys().next().unwrap();
    d.set_project_length_display(LengthDisplay::FeetInches)
        .unwrap();
    let history = d.history_stats();
    d.set_project_length_display(LengthDisplay::FeetInches)
        .unwrap();
    assert_eq!(d.history_stats(), history);
    d.undo();
    d.redo();
    let events = d.drain_events();
    assert_eq!(events.len(), 3);
    for event in events {
        assert!(event.changed.contains(&d.model().project.id()));
        assert!(event.invalidated.contains(&h.view));
        assert!(event.invalidated.contains(&id));
    }
}

#[test]
fn project_units_annotation_crop_separates_paper_and_screen() {
    let mut h = measured(PROFILES[0].0, PROFILES[0].1);
    let editor = &mut h.app.editor;
    let v = editor.document.model().views[&h.view].parameters.clone();
    let mut plan = v.plan.unwrap();
    plan.crop = Some(os_model::PlanViewCrop {
        min: Point2::new(-2., -2.),
        max: Point2::new(2., 2.),
    });
    plan.annotation_crop = plan.crop;
    editor
        .update_floor_plan(h.view, &v.name, v.level.unwrap(), plan)
        .unwrap();
    editor
        .document
        .set_project_length_display(LengthDisplay::Millimetres)
        .unwrap();
    let ctx = editor.native_plan_context(h.view).unwrap();
    let mut drawing = editor.native_drawing(h.view).unwrap();
    drawing.set_screen_units(LengthDisplay::DecimalFeet);
    let labels = |marks: &[os_render::sheet::PaperMark]| {
        marks
            .iter()
            .filter_map(|m| match &m.kind {
                PaperMarkKind::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect::<String>()
    };
    let graphics = drawing
        .native_annotation_graphics(ctx, Point2::default())
        .unwrap();
    assert!(graphics.iter().any(|g| labels(&g.marks) == "6.562 ft"));
    let paper = sheet(editor, h.view, LengthDisplay::DecimalFeet);
    assert!(labels(paper.marks()).contains("2000 mm"));
    assert!(!labels(paper.marks()).contains("6.562 ft"));
}

#[test]
fn project_units_metadata_roundtrip_and_unknown_values_are_preserved() {
    let mut d = Document::new("Units").unwrap();
    let initial = d.model().clone();
    d.set_project_length_display(LengthDisplay::Metres).unwrap();
    assert!(!d.can_undo());
    for units in [
        LengthDisplay::Millimetres,
        LengthDisplay::DecimalFeet,
        LengthDisplay::FeetInches,
        LengthDisplay::Metres,
    ] {
        d.set_project_length_display(units).unwrap();
        assert_eq!(d.model().project.length_display(), units);
    }
    assert_eq!(d.model(), &initial);
    let mut unknown = initial;
    unknown.project.header.properties.insert(
        "org.openstructure.project.length-display.v1".into(),
        "future".into(),
    );
    let mut d = Document::from_model(unknown.clone()).unwrap();
    assert!(
        d.set_project_length_display(LengthDisplay::DecimalFeet)
            .is_err()
    );
    assert_eq!(d.model(), &unknown);
    assert!(!d.can_undo());
}
