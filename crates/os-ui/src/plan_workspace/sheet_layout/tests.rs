use super::super::sheet_tests::{app_with_section, raw_input};
use super::*;
use std::time::{Duration, Instant};
#[path = "grip_tests.rs"]
mod grip_tests;

struct Harness {
    app: DesktopApp,
    ctx: egui::Context,
    size: egui::Vec2,
    scale: f32,
    time: f64,
}
impl Harness {
    fn frame(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
        self.frame_with_modifiers(events, egui::Modifiers::NONE)
    }
    fn frame_with_modifiers(
        &mut self,
        events: Vec<egui::Event>,
        modifiers: egui::Modifiers,
    ) -> egui::FullOutput {
        self.time += 0.1;
        let mut input = raw_input(self.size, self.scale, self.time, events);
        input.modifiers = modifiers;
        self.ctx.run(input, |ctx| self.app.plan_workspace(ctx))
    }
    fn click(&mut self, label: &str) {
        self.frame(vec![]);
        let output = self.frame(vec![]);
        let at = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.job.text == label => {
                    Some(egui::Rect::from_min_size(t.pos, t.galley.size()).center())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing visible control {label}"));
        assert!(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size).contains(at));
        for pressed in [true, false] {
            self.frame(vec![
                egui::Event::PointerMoved(at),
                button(at, pressed, egui::Modifiers::NONE),
            ]);
        }
    }
    fn replace_text(&mut self, old: &str, new: &str) {
        self.click(old);
        self.frame(vec![
            egui::Event::Key {
                key: egui::Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            },
            egui::Event::Text(new.into()),
        ]);
    }
    fn settle(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            self.frame(vec![]);
            let parameters = &self.app.plans.sheet_draft.as_ref().unwrap().parameters;
            let page = self.app.sheet_page_for(parameters);
            if page.is_ok() {
                return;
            }
            assert!(Instant::now() < deadline, "{page:?}");
            std::thread::yield_now();
        }
    }
    fn point(&self, point: Point2) -> egui::Pos2 {
        let canvas = self
            .app
            .plans
            .sheet_draft
            .as_ref()
            .unwrap()
            .canvas_rect
            .unwrap();
        let (paper, scale) = sheet_fit_rect(canvas, 420.0, 297.0).unwrap();
        paper_to_screen(point, paper, scale)
    }
    fn drag(&mut self, a: Point2, b: Point2, modifiers: egui::Modifiers) -> egui::FullOutput {
        let start = self.point(a);
        let end = self.point(b);
        self.frame_with_modifiers(
            vec![
                egui::Event::PointerMoved(start),
                button(start, true, modifiers),
            ],
            modifiers,
        );
        self.frame_with_modifiers(vec![egui::Event::PointerMoved(end)], modifiers);
        let preview = self.frame_with_modifiers(vec![egui::Event::PointerMoved(end)], modifiers);
        self.frame_with_modifiers(vec![button(end, false, modifiers)], modifiers);
        preview
    }
}
fn button(pos: egui::Pos2, pressed: bool, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers,
    }
}
fn escape() -> egui::Event {
    egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

fn fixture(size: egui::Vec2, scale: f32) -> (Harness, Id, [Id; 4], Id, Id) {
    let (mut app, section) = app_with_section();
    let wall = *app.editor.document.model().walls.keys().next().unwrap();
    let opening = Opening::new(
        "core.opening",
        OpeningParams {
            name: "D01".into(),
            host: wall,
            offset: 1.0,
            definition: OpeningDefinition::Legacy {
                kind: OpeningKind::Door,
                width: 0.9,
                height: 2.1,
                sill: 0.0,
            },
            open_state: Default::default(),
            width_override: None,
            height_override: None,
            sill_override: None,
            pane_position_override: None,
            lite_side_override: None,
            hinge: Default::default(),
            swing: Default::default(),
        },
    );
    let door = opening.id();
    let mut params = os_model::ScheduleParams::new("Doors", os_model::ScheduleCategory::Door);
    params.columns = vec![
        os_model::ScheduleColumn::Name,
        os_model::ScheduleColumn::Width,
    ];
    let schedule = os_model::Schedule::new("core.schedule", params);
    let schedule_id = schedule.id();
    app.editor
        .document
        .execute(
            "Fixtures",
            vec![Command::AddOpening(opening), Command::AddSchedule(schedule)],
        )
        .unwrap();
    let plan = app
        .editor
        .create_floor_plan("Floor plan", app.active_level)
        .unwrap();
    let left = app
        .editor
        .create_wall_elevation("Left elevation", wall, os_model::ElevationSide::Left)
        .unwrap();
    let right = app
        .editor
        .create_wall_elevation("Right elevation", wall, os_model::ElevationSide::Right)
        .unwrap();
    app.focus_plan(Some(plan));
    app.create_sheet_from_active_view();
    let sheet = app.plans.active_sheet.unwrap();
    let ctx = egui::Context::default();
    theme::apply(&ctx);
    (
        Harness {
            app,
            ctx,
            size,
            scale,
            time: 0.0,
        },
        sheet,
        [plan, left, right, section],
        schedule_id,
        door,
    )
}

fn arrange(h: &mut Harness, views: [Id; 4], schedule: Id) {
    h.frame(vec![]);
    for view in &views[1..] {
        let before = h
            .app
            .plans
            .sheet_draft
            .as_ref()
            .unwrap()
            .parameters
            .viewports
            .clone();
        h.app.plans.sheet_draft.as_mut().unwrap().source = Some(*view);
        h.click("Add linked view");
        let after = &h
            .app
            .plans
            .sheet_draft
            .as_ref()
            .unwrap()
            .parameters
            .viewports;
        assert_eq!(
            &after[..before.len()],
            &before,
            "adding must not rearrange existing placements"
        );
    }
    let draft = h.app.plans.sheet_draft.as_mut().unwrap();
    for (i, v) in draft.parameters.viewports.iter_mut().enumerate() {
        v.paper_center_mm = Point2::new(
            if i % 2 == 0 { 109.0 } else { 310.0 },
            if i < 2 { 53.0 } else { 133.0 },
        );
        v.width_mm = 182.0;
        v.height_mm = 64.0;
        v.scale_denominator = if i == 1 { 50.0 } else { 100.0 };
        v.model_center_m = if i == 0 {
            Point2::new(4.0, 0.0)
        } else {
            Point2::new(4.0, 1.5)
        };
        v.title_override = Some(format!("Detail {}", i + 1));
    }
    draft.schedule = Some(schedule);
    h.click("Add saved schedule to sheet");
    h.settle();
}

fn alignment_guide_count(output: &egui::FullOutput) -> usize {
    output
        .shapes
        .iter()
        .filter(|shape| {
            matches!(
                &shape.shape,
                egui::Shape::LineSegment { stroke, .. }
                    if stroke.color == theme::ACCENT.gamma_multiply(0.65)
            )
        })
        .count()
}

fn split_fixture(size: egui::Vec2, scale: f32) -> (Harness, Id, Id, Id, Id) {
    let (mut h, _, _, schedule, door) = fixture(size, scale);
    let first = Sheet::new("core.sheet", SheetParams::new("B101", "Door list"));
    let next = Sheet::new("core.sheet", SheetParams::new("B102", "Continuation"));
    let ids = (first.id(), next.id());
    let mut commands = vec![Command::AddSheet(first), Command::AddSheet(next)];
    for n in 2..=5 {
        let mut params = h.app.editor.document.model().openings[&door]
            .parameters
            .clone();
        params.name = format!("D{n:02}");
        params.offset = f64::from(n) * 1.2;
        commands.push(Command::AddOpening(Opening::new("core.opening", params)));
    }
    h.app.editor.commands("Schedule fixture", commands).unwrap();
    h.app.open_sheet(ids.0);
    h.settle();
    (h, ids.0, ids.1, schedule, door)
}

fn check_segment(page: &SheetPage, title: &str, doors: &[&str]) {
    let labels: Vec<_> = page
        .marks()
        .iter()
        .filter_map(|m| match &m.kind {
            os_render::sheet::PaperMarkKind::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        labels
            .iter()
            .any(|s| s.starts_with("Doors") && s.ends_with(title)),
        "{labels:?}"
    );
    assert!(labels.contains(&"Instance / name"), "{labels:?}");
    let actual: Vec<_> = labels
        .iter()
        .copied()
        .filter(|s| s.starts_with("D0"))
        .collect();
    assert_eq!(actual, doors);
    let pdf = String::from_utf8(page.to_pdf().unwrap()).unwrap();
    for door in doors {
        let hex: String = door.bytes().map(|b| format!("{b:02X}")).collect();
        assert!(pdf.contains(&format!("<{hex}> Tj")));
    }
}

#[test]
fn split_schedule_across_sheets_is_atomic_live_and_searchable_both_dpis() {
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut h, first, next, schedule, door) = split_fixture(size, scale);
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats().undo_entries;
        h.click("Split & Place");
        h.click("B102 — Continuation");
        h.frame(vec![escape()]);
        assert!(h.app.plans.sheet_draft.as_ref().unwrap().split.is_none());
        assert_eq!(h.app.editor.document.model(), &before);
        h.click("Split & Place");
        h.click("B102 — Continuation");
        assert_eq!(h.app.editor.document.model(), &before);
        h.click("Place segments");
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history + 1,
            "{}",
            h.app.status
        );
        let placed = h.app.editor.document.model().clone();
        let a = &placed.sheets[&first].parameters.schedule_placements[0];
        let b = &placed.sheets[&next].parameters.schedule_placements[0];
        assert_eq!(a.schedule, schedule);
        assert_eq!(a.paper_rect_mm.min_mm, b.paper_rect_mm.min_mm);
        assert_eq!(a.segment.unwrap().series, b.segment.unwrap().series);
        assert_ne!(a.id, b.id);
        let page = h.app.sheet_page().unwrap();
        check_segment(&page, "(1/2)", &["D01", "D02", "D03"]);
        let continuation = h
            .app
            .sheet_page_for(&placed.sheets[&next].parameters)
            .unwrap();
        check_segment(&continuation, "(2/2)", &["D04", "D05"]);
        assert!(
            SheetPage::ordered_pdf(&[page, continuation])
                .unwrap()
                .starts_with(b"%PDF-")
        );
        h.app.editor.undo().unwrap();
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.editor.redo().unwrap();
        assert_eq!(h.app.editor.document.model(), &placed);
        h.app
            .editor
            .command("Remove first", Command::RemoveOpening(door))
            .unwrap();
        check_segment(&h.app.sheet_page().unwrap(), "(1/2)", &["D02", "D03"]);
        check_segment(
            &h.app
                .sheet_page_for(&placed.sheets[&next].parameters)
                .unwrap(),
            "(2/2)",
            &["D04", "D05"],
        );
        h.app.editor.undo().unwrap();
        let mut new = placed.openings[&door].parameters.clone();
        new.name = "D06".into();
        new.offset = 7.0;
        h.app
            .editor
            .command(
                "Add door",
                Command::AddOpening(Opening::new("core.opening", new)),
            )
            .unwrap();
        check_segment(
            &h.app
                .sheet_page_for(&placed.sheets[&next].parameters)
                .unwrap(),
            "(2/2)",
            &["D04", "D05", "D06"],
        );
        let mut small = placed.sheets[&next].parameters.clone();
        let p = &mut small.schedule_placements[0];
        p.paper_rect_mm.max_mm.y =
            p.paper_rect_mm.min_mm.y + os_render::sheet::schedule_height_mm(2);
        assert!(
            h.app
                .sheet_page_for(&small)
                .unwrap_err()
                .to_string()
                .contains("row overflow")
        );
        h.app.editor.undo().unwrap();
        let draft = Draft::new(&h.app.editor, first);
        let copy = h.app.duplicate_sheet_layout(&draft, false).unwrap();
        check_segment(
            &h.app
                .sheet_page_for(&h.app.editor.document.model().sheets[&copy].parameters)
                .unwrap(),
            "(1/2)",
            &["D01", "D02", "D03"],
        );
        h.app
            .editor
            .command("Remove continuation", Command::RemoveSheet(next))
            .unwrap();
        check_segment(
            &h.app.sheet_page().unwrap(),
            "",
            &["D01", "D02", "D03", "D04", "D05"],
        );
    }
}

#[test]
fn split_schedule_on_one_sheet_fits_independent_frames_and_merges_on_removal() {
    let (mut h, sheet, _, _, _) = split_fixture(egui::vec2(1000., 650.), 1.5);
    h.click("Add saved schedule to sheet");
    h.click("Apply layout");
    h.settle();
    let before = h.app.editor.document.model().clone();
    let original = &before.sheets[&sheet].parameters.schedule_placements[0];
    h.click("Split selected");
    h.click("Add column on this sheet");
    h.click("Place segments");
    let placements = &h.app.editor.document.model().sheets[&sheet]
        .parameters
        .schedule_placements;
    assert_eq!(placements.len(), 2, "{}", h.app.status);
    assert_eq!(placements[0].id, original.id);
    assert!(placements[0].paper_rect_mm.max_mm.x < placements[1].paper_rect_mm.min_mm.x);
    let mut draft = Draft::new(&h.app.editor, sheet);
    draft.fit_schedule(&h.app.editor).unwrap();
    let rect = draft.parameters.schedule_placements[0].paper_rect_mm;
    assert_eq!(
        rect.max_mm.y - rect.min_mm.y,
        os_render::sheet::schedule_height_mm(3)
    );
    draft.parameters.schedule_placements.pop();
    assert!(draft.page(&h.app).is_err());
    draft.fit_schedule(&h.app.editor).unwrap();
    check_segment(
        &draft.page(&h.app).unwrap(),
        "",
        &["D01", "D02", "D03", "D04", "D05"],
    );
    h.app.editor.undo().unwrap();
    assert_eq!(h.app.editor.document.model(), &before);
}

#[test]
fn sheet_frame_drag_aligns_and_guides_stay_in_preview_both_dpis() {
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut h, sheet, views, schedule, _) = fixture(size, scale);
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        arrange(&mut h, views, schedule);
        let loose = h.drag(
            Point2::new(109., 53.),
            Point2::new(111., 55.),
            egui::Modifiers::ALT,
        );
        assert_eq!(alignment_guide_count(&loose), 0);
        let draft = h.app.plans.sheet_draft.as_ref().unwrap();
        let loose_center = draft.parameters.viewports[0].paper_center_mm;
        assert!((loose_center.x - 111.).abs() < 0.1 && (loose_center.y - 55.).abs() < 0.1);

        let preview = h.drag(loose_center, Point2::new(101., 54.), egui::Modifiers::NONE);
        assert_eq!(alignment_guide_count(&preview), 2);
        let moved = &h
            .app
            .plans
            .sheet_draft
            .as_ref()
            .unwrap()
            .parameters
            .viewports[0];
        assert_eq!(moved.paper_center_mm, Point2::new(99., 53.));
        assert_eq!((moved.width_mm, moved.height_mm), (182., 64.));

        let preview = h.drag(
            Point2::new(402., 238.),
            Point2::new(411., 247.),
            egui::Modifiers::NONE,
        );
        assert_eq!(alignment_guide_count(&preview), 2);
        let draft = h.app.plans.sheet_draft.as_ref().unwrap();
        assert_eq!(
            draft.parameters.schedule_placements[0].paper_rect_mm,
            SheetPaperRect {
                min_mm: Point2::new(18., 178.),
                max_mm: LAYOUT_AREA.max_mm,
            }
        );
        let fitted = draft.parameters.clone();
        assert_eq!(alignment_guide_count(&h.frame(vec![])), 0);
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
        h.click("Apply layout");
        assert_eq!(
            h.app.editor.document.model().sheets[&sheet].parameters,
            fitted
        );
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        h.app.editor.undo().unwrap();
        assert_eq!(h.app.editor.document.model(), &before);
    }
}

#[test]
fn coordinated_sheet_four_sources_schedule_draft_pointer_history_refresh_and_pdf_both_dpis() {
    for (size, scale) in [
        (egui::vec2(1280.0, 800.0), 1.0),
        (egui::vec2(1000.0, 650.0), 1.5),
    ] {
        let (mut h, sheet, views, schedule, door) = fixture(size, scale);
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        arrange(&mut h, views, schedule);
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
        assert_eq!(
            h.app.plans.active,
            Some(views[0]),
            "adding sources must not navigate"
        );
        h.drag(
            Point2::new(109.0, 53.0),
            Point2::new(112.0, 55.0),
            egui::Modifiers::ALT,
        );
        let moved = h
            .app
            .plans
            .sheet_draft
            .as_ref()
            .unwrap()
            .parameters
            .viewports[0]
            .clone();
        assert!(
            (moved.paper_center_mm.x - 112.0).abs() < 0.1,
            "{:?}",
            moved.paper_center_mm
        );
        h.drag(
            Point2::new(203.0, 87.0),
            Point2::new(207.0, 90.0),
            egui::Modifiers::ALT,
        );
        let resized = &h
            .app
            .plans
            .sheet_draft
            .as_ref()
            .unwrap()
            .parameters
            .viewports[0];
        assert!(
            (resized.width_mm - 186.0).abs() < 0.1,
            "{}",
            resized.width_mm
        );
        assert_eq!(h.app.editor.document.model(), &before);
        let draft_page = h
            .app
            .sheet_page_for(&h.app.plans.sheet_draft.as_ref().unwrap().parameters)
            .unwrap();
        let exact = h.app.plans.sheet_draft.as_ref().unwrap().parameters.clone();
        h.click("Apply layout");
        assert!(!h.app.status_error, "{}", h.app.status);
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        assert_eq!(
            h.app.editor.document.model().sheets[&sheet].parameters,
            exact
        );
        let committed = h.app.editor.document.model().clone();
        h.app.editor.undo().unwrap();
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.editor.redo().unwrap();
        assert_eq!(h.app.editor.document.model(), &committed);
        h.settle();
        let page = h.app.sheet_page().unwrap();
        assert_eq!(page, draft_page);
        h.app.plans.pdf_path = "coordinated.pdf".into();
        h.app.prepare_sheet_pdf(&page);
        assert_eq!(
            h.app.plans.pending_pdf.as_ref().unwrap().bytes,
            page.to_pdf().unwrap()
        );
        let mut parameters = h.app.editor.document.model().openings[&door]
            .parameters
            .clone();
        if let OpeningDefinition::Legacy { width, .. } = &mut parameters.definition {
            *width = 1.4;
        }
        h.app
            .editor
            .command(
                "Widen door",
                Command::UpdateOpening {
                    id: door,
                    parameters,
                },
            )
            .unwrap();
        assert!(
            h.app.sheet_page().is_err(),
            "stale sheet must fail before polling"
        );
        h.frame(vec![]);
        assert!(h.app.plans.pending_pdf.is_none());
        h.settle();
        let live = h.app.sheet_page().unwrap();
        for viewport in &exact.viewports {
            let mut rect = PaperViewport {
                center_mm: viewport.paper_center_mm,
                width_mm: viewport.width_mm,
                height_mm: viewport.height_mm,
                model_center_m: viewport.model_center_m,
                scale_denominator: viewport.scale_denominator,
            }
            .paper_rect()
            .unwrap();
            rect.max_mm.y -= 7.0; // Multi-view frames reserve a caption footer.
            let marks = |page: &SheetPage| {
                page.marks()
                    .iter()
                    .filter(|m| m.clip == Some(rect))
                    .cloned()
                    .collect::<Vec<_>>()
            };
            assert_ne!(
                marks(&page),
                marks(&live),
                "source {} must refresh",
                viewport.view
            );
        }
        assert!(
            String::from_utf8(live.to_pdf().unwrap())
                .unwrap()
                .contains("<312E343030> Tj")
        );
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("coordinated.osb");
        let saved = h.app.editor.document.model().clone();
        h.app.editor.save(&path).unwrap();
        h.app.editor.open(&path).unwrap();
        h.app.plans.poll(&h.app.editor);
        h.app.open_sheet(sheet);
        h.settle();
        assert_eq!(h.app.editor.document.model(), &saved);
        assert_eq!(h.app.sheet_page().unwrap(), live);
        h.app.plans.sheet_draft.as_mut().unwrap().selected = Some(exact.viewports[1].id);
        h.click("Edit source elevation");
        assert_eq!(h.app.plans.active, Some(views[1]));
        assert!(h.app.plans.active_sheet.is_none());
    }
}

#[test]
fn coordinated_sheet_cancel_invalid_fit_stale_and_export_fail_closed() {
    let (mut h, sheet, views, schedule, _) = fixture(egui::vec2(1000.0, 650.0), 1.5);
    let before = h.app.editor.document.model().clone();
    arrange(&mut h, views, schedule);
    let good = h.app.plans.sheet_draft.as_ref().unwrap().parameters.clone();
    for invalid in 0..5 {
        let draft = h.app.plans.sheet_draft.as_mut().unwrap();
        draft.parameters = good.clone();
        match invalid {
            0 => {
                draft.parameters.viewports[1].paper_center_mm =
                    draft.parameters.viewports[0].paper_center_mm
            }
            1 => draft.parameters.viewports[0].paper_center_mm.x = 0.0,
            2 => draft.parameters.viewports[0].scale_denominator = 0.0,
            3 => {
                draft.parameters.schedule_placements[0]
                    .paper_rect_mm
                    .max_mm
                    .y = 179.0
            }
            _ => draft.parameters.viewports[0].view = Id::new(),
        }
        h.click("Apply layout");
        assert!(h.app.status_error);
        assert_eq!(h.app.editor.document.model(), &before);
    }
    h.app.plans.sheet_draft.as_mut().unwrap().parameters = good;
    h.frame(vec![escape()]);
    assert!(h.app.plans.sheet_draft.is_none());
    assert_eq!(h.app.editor.document.model(), &before);
    h.settle();
    let page = h.app.sheet_page().unwrap();
    h.app.plans.pdf_path = "draft.pdf".into();
    h.app
        .plans
        .sheet_draft
        .as_mut()
        .unwrap()
        .parameters
        .viewports[0]
        .scale_denominator = 200.0;
    h.app.prepare_sheet_pdf(&page);
    assert!(h.app.plans.pending_pdf.is_none());
    let mut stale = Draft::new(&h.app.editor, sheet);
    stale.parameters.viewports[0].scale_denominator = 150.0;
    let mut parameters = before.sheets[&sheet].parameters.clone();
    parameters.name = "Changed externally".into();
    h.app
        .editor
        .command(
            "Change",
            Command::UpdateSheet {
                id: sheet,
                parameters,
            },
        )
        .unwrap();
    assert!(!stale.current(&h.app.editor, Some(sheet)));
    assert!(h.app.apply_sheet_draft(&stale).is_err());
    h.app.plans.poll(&h.app.editor);
    assert!(h.app.plans.sheet_draft.is_none());
    assert!(!Draft::new(&h.app.editor, sheet).current(&h.app.editor, None));
}

#[test]
fn fit_selected_schedule_keeps_anchor_and_commits_only_on_apply_both_dpis() {
    use os_render::sheet::{PaperRect, append_schedule_table};

    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut h, sheet, views, schedule, _) = fixture(size, scale);
        arrange(&mut h, views, schedule);
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        let revision = h.app.editor.document.revision();
        let initial = h.app.plans.sheet_draft.as_ref().unwrap().parameters.clone();
        let placement = &initial.schedule_placements[0];
        assert_eq!(
            h.app.plans.sheet_draft.as_ref().unwrap().selected,
            Some(placement.id)
        );

        // A 5 mm frame fits just left of a viewport, or just above the title block.
        // Growing it at the same anchor would intrude into the respective reserved space.
        for anchor in [Point2::new(9., 40.), Point2::new(30., 240.)] {
            let draft = h.app.plans.sheet_draft.as_mut().unwrap();
            let small = SheetPaperRect {
                min_mm: anchor,
                max_mm: Point2::new(anchor.x + 5., anchor.y + 5.),
            };
            draft.set_frame(placement.id, small);
            draft.validate(&h.app.editor).unwrap();
            let prior = draft.parameters.clone();
            h.click("Fit schedule to content");
            assert_eq!(h.app.plans.sheet_draft.as_ref().unwrap().parameters, prior);
            assert_eq!(h.app.editor.document.model(), &before);
            assert_eq!(h.app.editor.document.history_stats(), history);
        }

        // Start narrower and taller than the table, at a non-default anchor.
        let anchor = Point2::new(27., 181.);
        let old = SheetPaperRect {
            min_mm: anchor,
            max_mm: Point2::new(47., 239.),
        };
        h.app
            .plans
            .sheet_draft
            .as_mut()
            .unwrap()
            .set_frame(placement.id, old);
        h.click("Fit schedule to content");
        let draft = h.app.plans.sheet_draft.as_ref().unwrap();
        let fitted = draft.parameters.schedule_placements[0].paper_rect_mm;
        assert_eq!(fitted.min_mm, anchor);
        assert!(fitted.max_mm.x > old.max_mm.x && fitted.max_mm.y < old.max_mm.y);
        let mut expected = initial;
        expected.schedule_placements[0].paper_rect_mm = fitted;
        assert_eq!(draft.parameters, expected);
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
        assert_eq!(h.app.editor.document.revision(), revision);

        let table = crate::opening_schedule::paper_table(&before, schedule).unwrap();
        let renders = |max_mm| {
            append_schedule_table(
                SheetPage::new(420., 297., vec![]).unwrap(),
                PaperRect {
                    min_mm: anchor,
                    max_mm,
                },
                &table,
            )
            .is_ok()
        };
        assert!(renders(fitted.max_mm));
        assert!(!renders(Point2::new(
            fitted.max_mm.x - 0.01,
            fitted.max_mm.y
        )));
        assert!(!renders(Point2::new(
            fitted.max_mm.x,
            fitted.max_mm.y - 0.01
        )));

        h.click("Apply layout");
        h.settle();
        assert_eq!(
            h.app.editor.document.model().sheets[&sheet].parameters,
            expected
        );
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        h.app.editor.undo().unwrap();
        assert_eq!(h.app.editor.document.model(), &before);
    }
}

#[test]
fn second_schedule_auto_places_without_moving_first_and_applies_once_both_dpis() {
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut h, sheet, _, first, _) = fixture(size, scale);
        let mut params = h.app.editor.document.model().schedules[&first]
            .parameters
            .clone();
        params.name = "Door widths".into();
        params.columns = vec![os_model::ScheduleColumn::Width];
        let second = os_model::Schedule::new("core.schedule", params);
        let second_id = second.id();
        h.app
            .editor
            .command("Save second schedule", Command::AddSchedule(second))
            .unwrap();
        h.frame(vec![]);
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        let revision = h.app.editor.document.revision();
        let table = crate::opening_schedule::paper_table(&before, second_id).unwrap();
        let measured = os_render::sheet::minimum_schedule_size(&table).unwrap();
        let draft = h.app.plans.sheet_draft.as_mut().unwrap();
        let viewport = &mut draft.parameters.viewports[0];
        viewport.paper_center_mm = Point2::new(110., 60.);
        viewport.width_mm = 180.;
        viewport.height_mm = 80.;
        draft.schedule = Some(first);
        h.click("Add saved schedule to sheet");
        let draft = h.app.plans.sheet_draft.as_mut().unwrap();
        let one = draft.parameters.clone();
        assert_eq!(one.schedule_placements.len(), 1);
        let first_frame = &one.schedule_placements[0];
        assert_eq!(first_frame.schedule, first);
        assert_eq!(
            first_frame.paper_rect_mm,
            SheetPaperRect {
                min_mm: Point2::new(18., 178.),
                max_mm: Point2::new(402., 238.),
            }
        );

        // Tile the entire printable area with two legal, touching frames.
        draft.set_frame(
            one.viewports[0].id,
            SheetPaperRect {
                min_mm: Point2::new(8., 8.),
                max_mm: Point2::new(412., 170.),
            },
        );
        draft.set_frame(
            first_frame.id,
            SheetPaperRect {
                min_mm: Point2::new(8., 170.),
                max_mm: Point2::new(412., 249.),
            },
        );
        draft.validate(&h.app.editor).unwrap();
        let full = draft.parameters.clone();
        draft.schedule = Some(second_id);
        h.click("Add saved schedule to sheet");
        let draft = h.app.plans.sheet_draft.as_mut().unwrap();
        assert_eq!(draft.parameters, full);
        assert_eq!(draft.selected, Some(first_frame.id));
        assert_eq!(h.app.editor.document.model(), &before);

        draft.parameters = one.clone();
        draft.schedule = Some(second_id);
        h.click("Add saved schedule to sheet");
        let draft = h.app.plans.sheet_draft.as_ref().unwrap();
        let two = draft.parameters.clone();
        assert_eq!(two.viewports, one.viewports);
        assert_eq!(two.schedule_placements.len(), 2, "{}", h.app.status);
        assert_eq!(&two.schedule_placements[0], first_frame);
        let placed = &two.schedule_placements[1];
        assert_eq!(placed.schedule, second_id);
        assert_ne!(placed.id, first_frame.id);
        assert_eq!(draft.selected, Some(placed.id));
        let rect = placed.paper_rect_mm;
        assert!((rect.max_mm.x - rect.min_mm.x - measured.x).abs() < 1e-8);
        assert!((rect.max_mm.y - rect.min_mm.y - measured.y).abs() < 1e-8);
        for (_, other) in draft
            .frames()
            .into_iter()
            .filter(|(id, _)| *id != placed.id)
        {
            assert!(
                rect.max_mm.x <= other.min_mm.x
                    || other.max_mm.x <= rect.min_mm.x
                    || rect.max_mm.y <= other.min_mm.y
                    || other.max_mm.y <= rect.min_mm.y
            );
        }
        draft.validate(&h.app.editor).unwrap();
        h.settle();
        let draft_page = h.app.sheet_page_for(&two).unwrap();
        let first_table = crate::opening_schedule::paper_table(&before, first).unwrap();
        for heading in [&first_table.heading, &table.heading] {
            assert!(draft_page.marks().iter().any(|mark| matches!(
                &mark.kind,
                os_render::sheet::PaperMarkKind::Text { text, .. } if text == heading
            )));
        }
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
        assert_eq!(h.app.editor.document.revision(), revision);

        h.click("Apply layout");
        h.settle();
        let committed_page = h.app.sheet_page().unwrap();
        assert_eq!(committed_page, draft_page);
        let pdf = String::from_utf8_lossy(&committed_page.to_pdf().unwrap()).into_owned();
        // PDF writes heading text as hexadecimal WinAnsi bytes.
        assert!(pdf.contains("<446F6F7273> Tj")); // Doors
        assert!(pdf.contains("<446F6F7220776964746873> Tj")); // Door widths
        let mut expected = before.clone();
        expected.sheets.get_mut(&sheet).unwrap().parameters = two;
        assert_eq!(h.app.editor.document.model(), &expected);
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        h.app.editor.undo().unwrap();
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.editor.redo().unwrap();
        assert_eq!(h.app.editor.document.model(), &expected);
    }
}

#[test]
fn transfer_saved_schedule_placement_preserves_identity_and_is_one_undo() {
    let (mut h, source, views, schedule, _) = fixture(egui::vec2(1280., 800.), 1.);
    let mut from = h.app.editor.document.model().sheets[&source]
        .parameters
        .clone();
    let placement = SheetSchedulePlacement {
        id: Id::new(),
        schedule,
        segment: None,
        paper_rect_mm: SheetPaperRect {
            min_mm: Point2::new(43.25, 171.5),
            max_mm: Point2::new(237.75, 219.25),
        },
    };
    let viewport = &mut from.viewports[0];
    viewport.paper_center_mm = Point2::new(110., 60.);
    viewport.width_mm = 180.;
    viewport.height_mm = 80.;
    let mut destination_viewport = viewport.clone();
    destination_viewport.id = Id::new();
    destination_viewport.view = views[2];
    let mut obstacle = viewport.clone();
    obstacle.id = Id::new();
    obstacle.view = views[1];
    obstacle.paper_center_mm = Point2::new(145., 183.);
    from.schedule_placements.push(placement.clone());
    let mut blocked = os_model::Sheet::new("core.sheet", SheetParams::new("T-01", "Occupied"));
    blocked.parameters.viewports.push(obstacle);
    let blocked_id = blocked.id();
    let mut free = os_model::Sheet::new("core.sheet", SheetParams::new("T-02", "Schedules"));
    free.parameters.viewports.push(destination_viewport);
    let target = free.id();
    h.app
        .editor
        .commands(
            "Transfer fixture",
            vec![
                Command::UpdateSheet {
                    id: source,
                    parameters: from,
                },
                Command::AddSheet(blocked),
                Command::AddSheet(free),
            ],
        )
        .unwrap();
    let before = h.app.editor.document.model().clone();
    let history = h.app.editor.document.history_stats();
    let revision = h.app.editor.document.revision();
    for invalid in [blocked_id, source] {
        assert!(
            h.app
                .move_sheet_placement(source, invalid, placement.id)
                .is_err()
        );
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
        assert_eq!(h.app.editor.document.revision(), revision);
    }

    h.settle();
    let draft = h.app.plans.sheet_draft.as_mut().unwrap();
    assert!(!draft.dirty());
    draft.selected = Some(placement.id);
    h.click("Move placement to sheet");
    h.click("T-02");
    let mut expected = before.clone();
    expected
        .sheets
        .get_mut(&source)
        .unwrap()
        .parameters
        .schedule_placements
        .clear();
    expected
        .sheets
        .get_mut(&target)
        .unwrap()
        .parameters
        .schedule_placements
        .push(placement);
    assert_eq!(h.app.editor.document.model(), &expected);
    assert_eq!(
        h.app.editor.document.history_stats().undo_entries,
        history.undo_entries + 1
    );
    h.app.editor.undo().unwrap();
    assert_eq!(h.app.editor.document.model(), &before);
    h.app.editor.redo().unwrap();
    assert_eq!(h.app.editor.document.model(), &expected);
}

#[test]
fn duplicate_preserves_callout_destinations_and_legacy_viewport_bounds() {
    let (mut h, source, views, _, _) = fixture(egui::vec2(1280., 800.), 1.);
    let parent = h
        .app
        .editor
        .create_floor_plan("Callout parent", h.app.active_level)
        .unwrap();
    let mut parameters = os_model::PlanCalloutParams {
        parent,
        target: views[0],
        owns_target: false,
        boundary: os_model::PlanViewCrop {
            min: Point2::new(0., -1.),
            max: Point2::new(5., 1.),
        },
        destination: None,
    };
    let callout = os_model::PlanCallout::new("core.plan_callout", parameters.clone());
    let callout_id = callout.id();
    h.app
        .editor
        .command("Add callout", Command::AddPlanCallout(callout))
        .unwrap();
    h.settle();
    let draft = Draft::new(&h.app.editor, source);
    let existing = &draft.parameters.viewports[0];
    let before = h.app.editor.document.model().clone();
    let history = h.app.editor.document.history_stats();
    let reference = before.callout_reference(&parameters);
    assert!(matches!(
        reference,
        os_model::CalloutReference::Placed { .. }
    ));
    let error = h.app.duplicate_sheet_layout(&draft, false).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("Choose an explicit callout destination")
    );
    assert_eq!(h.app.editor.document.model(), &before);
    assert_eq!(h.app.editor.document.history_stats(), history);

    parameters.destination = Some(existing.id);
    h.app
        .editor
        .command(
            "Pin callout",
            Command::UpdatePlanCallout {
                id: callout_id,
                parameters: parameters.clone(),
            },
        )
        .unwrap();
    h.settle();
    let draft = Draft::new(&h.app.editor, source);
    let copy = h.app.duplicate_sheet_layout(&draft, false).unwrap();
    let model = h.app.editor.document.model();
    let copied = &model.sheets[&copy].parameters.viewports[0];
    let mut expected = existing.clone();
    assert_ne!(copied.id, expected.id);
    expected.id = copied.id;
    assert_eq!(copied, &expected);
    assert_eq!(model.callout_reference(&parameters), reference);
}

#[test]
fn duplicate_applied_sheet_layout_opens_fresh_placements_in_one_undo_both_dpis() {
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut h, source, views, schedule, _) = fixture(size, scale);
        let reserved = os_model::Sheet::new("core.sheet", SheetParams::new(" a102 ", "Reserved"));
        h.app
            .editor
            .commands("Reserve sheet number", vec![Command::AddSheet(reserved)])
            .unwrap();
        arrange(&mut h, views, schedule);
        h.app
            .plans
            .sheet_draft
            .as_mut()
            .unwrap()
            .parameters
            .viewports[1]
            .detail_number = "E-07".into();
        h.click("Apply layout");
        h.settle();

        let before = h.app.editor.document.model().clone();
        let original = &before.sheets[&source].parameters;
        assert_eq!(original.number, "A101");
        assert_eq!(original.viewports.len(), 4);
        assert_eq!(original.viewports[1].detail_number, "E-07");
        assert_eq!(original.schedule_placements.len(), 1);
        let history = h.app.editor.document.history_stats();

        h.click("Duplicate sheet layout");
        let duplicate = h.app.plans.active_sheet.unwrap();
        assert!(!before.sheets.contains_key(&duplicate), "{}", h.app.status);
        let after = h.app.editor.document.model().clone();
        let mut without_duplicate = after.clone();
        let copied = without_duplicate
            .sheets
            .remove(&duplicate)
            .unwrap()
            .parameters;
        assert_eq!(without_duplicate, before);

        // Replacing only the independent identities and number must reproduce every layout field.
        let mut expected = original.clone();
        expected.number = "A103".into();
        let mut ids: std::collections::BTreeSet<_> = original
            .viewports
            .iter()
            .map(|v| v.id)
            .chain(original.schedule_placements.iter().map(|p| p.id))
            .chain(before.sheets.keys().copied())
            .collect();
        assert!(ids.insert(duplicate));
        for (v, copy) in expected.viewports.iter_mut().zip(&copied.viewports) {
            assert!(ids.insert(copy.id));
            v.id = copy.id;
        }
        for (p, copy) in expected
            .schedule_placements
            .iter_mut()
            .zip(&copied.schedule_placements)
        {
            assert!(ids.insert(copy.id));
            p.id = copy.id;
        }
        assert_eq!(copied, expected);
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        h.app.editor.undo().unwrap();
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.editor.redo().unwrap();
        assert_eq!(h.app.editor.document.model(), &after);
    }
}

#[test]
fn metadata_only_sheet_edit_previews_title_and_preserves_legacy_frame_both_dpis() {
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut h, sheet, _, _, _) = fixture(size, scale);
        let mut legacy = h.app.editor.document.model().sheets[&sheet]
            .parameters
            .clone();
        // A valid single-viewport sheet can extend into the reserved title-block area.
        legacy.viewports[0].paper_center_mm.y = 150.;
        let reserved = os_model::Sheet::new("core.sheet", SheetParams::new("M201", "Mechanical"));
        h.app
            .editor
            .commands(
                "Legacy sheet fixture",
                vec![
                    Command::UpdateSheet {
                        id: sheet,
                        parameters: legacy,
                    },
                    Command::AddSheet(reserved),
                ],
            )
            .unwrap();
        h.settle();
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        let revision = h.app.editor.document.revision();
        let draft = h.app.plans.sheet_draft.as_ref().unwrap();
        assert!(!inside_layout(draft.frames()[0].1));
        h.replace_text(
            &before.sheets[&sheet].parameters.name,
            "Ground floor coordination",
        );
        h.replace_text("A101", " m201 ");

        let draft = h.app.plans.sheet_draft.as_ref().unwrap();
        assert_eq!(draft.parameters.number, " m201 ");
        assert!(
            draft
                .validate(&h.app.editor)
                .unwrap_err()
                .to_string()
                .contains("sheet number must be unique")
        );
        h.click("Apply layout");
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
        assert_eq!(h.app.editor.document.revision(), revision);

        h.replace_text(" m201 ", "A205");
        let mut oversized = Draft::new(&h.app.editor, sheet);
        oversized.parameters.name = "X".repeat(62);
        assert!(
            oversized
                .validate(&h.app.editor)
                .unwrap_err()
                .to_string()
                .contains("sheet name overflows")
        );
        let draft = h.app.plans.sheet_draft.as_ref().unwrap();
        draft.validate(&h.app.editor).unwrap();
        let parameters = draft.parameters.clone();
        let preview = h.app.sheet_page_for(&parameters).unwrap();
        for title in ["A205", "Ground floor coordination"] {
            assert!(preview.marks().iter().any(|mark| matches!(
                &mark.kind, os_render::sheet::PaperMarkKind::Text { text, .. } if text == title
            )));
        }
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);

        h.click("Apply layout");
        let mut expected = before.clone();
        let saved = &mut expected.sheets.get_mut(&sheet).unwrap().parameters;
        saved.number = "A205".into();
        saved.name = "Ground floor coordination".into();
        assert_eq!(h.app.editor.document.model(), &expected);
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        h.app.editor.undo().unwrap();
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.editor.redo().unwrap();
        assert_eq!(h.app.editor.document.model(), &expected);
    }
}

#[test]
fn batch_sheet_renumber_rejects_duplicate_then_swaps_in_one_undo_both_dpis() {
    fn enter_number(h: &mut Harness, sheet: Id, value: &str) {
        h.frame(vec![]);
        let id = egui::Id::new(("batch_sheet_number", sheet));
        assert!(
            h.ctx.read_response(id).is_some(),
            "missing sheet number field"
        );
        h.ctx.memory_mut(|memory| memory.request_focus(id));
        h.frame(vec![
            egui::Event::Key {
                key: egui::Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            },
            egui::Event::Key {
                key: egui::Key::A,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            },
            egui::Event::Text(value.into()),
        ]);
        let output = h.frame(vec![]);
        assert!(
            output.shapes.iter().any(|s| matches!(
                &s.shape, egui::Shape::Text(t) if t.galley.job.text == value
            )),
            "sheet number field did not display {value:?}"
        );
    }

    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut h, first, views, _, _) = fixture(size, scale);
        let mut params = SheetParams::new("A102", "Elevations");
        let mut placement = h.app.editor.document.model().sheets[&first]
            .parameters
            .viewports[0]
            .clone();
        placement.id = Id::new();
        placement.view = views[1];
        params.viewports.push(placement);
        let sheet = os_model::Sheet::new("core.sheet", params);
        let second = sheet.id();
        h.app
            .editor
            .command("Second sheet", Command::AddSheet(sheet))
            .unwrap();
        h.settle();

        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        let revision = h.app.editor.document.revision();
        assert_eq!(before.sheets[&first].parameters.number, "A101");
        h.click("Renumber sheets");
        enter_number(&mut h, first, " a102 ");
        h.click("Apply numbers");
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
        assert_eq!(h.app.editor.document.revision(), revision);

        enter_number(&mut h, first, "A日本");
        h.click("Apply numbers");
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
        h.frame(vec![escape()]);
        assert!(
            h.app
                .plans
                .sheet_draft
                .as_ref()
                .is_none_or(|draft| draft.renumber.is_none())
        );
        assert_eq!(h.app.editor.document.revision(), revision);

        h.click("Renumber sheets");
        enter_number(&mut h, first, "A102");
        enter_number(&mut h, second, "A101");
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
        h.click("Apply numbers");

        let mut expected = before.clone();
        expected.sheets.get_mut(&first).unwrap().parameters.number = "A102".into();
        expected.sheets.get_mut(&second).unwrap().parameters.number = "A101".into();
        assert_eq!(h.app.editor.document.model(), &expected, "{}", h.app.status);
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        h.app.editor.undo().unwrap();
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.editor.redo().unwrap();
        assert_eq!(h.app.editor.document.model(), &expected);
    }
}

#[test]
fn duplicate_sheet_with_plan_copies_reuses_one_detailed_plan_both_dpis() {
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut h, source, [plan, elevation, _, section], schedule, _) = fixture(size, scale);
        let mut note = os_model::TextNoteParams::new(plan);
        note.text = "Verify clear opening".into();
        note.position = Point2::new(3.0, 1.0);
        note.leader = Some(Point2::new(2.0, 0.0));
        h.app
            .editor
            .command(
                "Detail floor plan",
                Command::AddTextNote(os_model::TextNote::new("core.text_note", note.clone())),
            )
            .unwrap();
        arrange(&mut h, [plan, elevation, plan, section], schedule);
        h.click("Apply layout");
        h.settle();
        let before = h.app.editor.document.model().clone();
        let original = &before.sheets[&source].parameters;
        assert_eq!(
            original
                .viewports
                .iter()
                .map(|v| v.view)
                .collect::<Vec<_>>(),
            [plan, elevation, plan, section]
        );
        assert_eq!(original.schedule_placements[0].schedule, schedule);
        let history = h.app.editor.document.history_stats();

        h.click("Duplicate with plan copies");
        let duplicate = h.app.plans.active_sheet.unwrap();
        assert!(!before.sheets.contains_key(&duplicate), "{}", h.app.status);
        let after = h.app.editor.document.model().clone();
        let mut remainder = after.clone();
        let copied = remainder.sheets.remove(&duplicate).unwrap().parameters;
        let independent_plan = copied.viewports[0].view;
        assert!(!before.views.contains_key(&independent_plan));
        let copied_view = remainder.views.remove(&independent_plan).unwrap();
        let original_view = &before.views[&plan].parameters;
        assert_eq!(copied_view.parameters.kind, original_view.kind);
        assert_eq!(copied_view.parameters.level, original_view.level);
        assert_eq!(copied_view.parameters.plan, original_view.plan);

        let copied_note = remainder
            .text_notes
            .values()
            .find(|n| n.parameters.view == independent_plan)
            .unwrap()
            .id();
        assert!(!before.text_notes.contains_key(&copied_note));
        note.view = independent_plan;
        assert_eq!(
            remainder
                .text_notes
                .remove(&copied_note)
                .unwrap()
                .parameters,
            note
        );
        assert_eq!(
            remainder, before,
            "only the sheet, floor plan and note are new"
        );

        let mut expected = original.clone();
        expected.number = "A102".into();
        let mut ids: std::collections::BTreeSet<_> = original
            .viewports
            .iter()
            .map(|v| v.id)
            .chain(original.schedule_placements.iter().map(|p| p.id))
            .collect();
        for (v, placed) in expected.viewports.iter_mut().zip(&copied.viewports) {
            assert!(ids.insert(placed.id));
            v.id = placed.id;
            if v.view == plan {
                v.title_override
                    .get_or_insert_with(|| original_view.name.clone());
                v.view = independent_plan;
            }
        }
        for (p, placed) in expected
            .schedule_placements
            .iter_mut()
            .zip(&copied.schedule_placements)
        {
            assert!(ids.insert(placed.id));
            p.id = placed.id;
        }
        assert_eq!(copied, expected);
        h.settle();
        let page = h.app.sheet_page().unwrap();
        let pdf = page.to_pdf().unwrap();
        // Fixed-cell notes write a separate WinAnsi text operation for each glyph.
        let glyphs: String = String::from_utf8_lossy(&pdf)
            .lines()
            .filter_map(|line| line.split_once(" Tm <"))
            .filter_map(|(_, text)| text.strip_suffix("> Tj ET"))
            .filter(|hex| hex.len() == 2)
            .filter_map(|hex| u8::from_str_radix(hex, 16).ok())
            .map(char::from)
            .collect();
        assert_eq!(glyphs.matches("Verify clear opening").count(), 2);
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        h.app.editor.undo().unwrap();
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.editor.redo().unwrap();
        assert_eq!(h.app.editor.document.model(), &after);
    }
}

#[test]
fn blank_sheet_from_3d_previews_exports_and_accepts_only_a_schedule_both_dpis() {
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut h, _, _, schedule, _) = fixture(size, scale);
        h.click("3D");
        assert_eq!(h.app.plans.active, None);
        assert_eq!(h.app.plans.active_sheet, None);
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        h.click("Sheets");
        h.click("New blank sheet");

        let sheet = h.app.plans.active_sheet.expect("new sheet should open");
        h.settle();
        let blank = h.app.editor.document.model().clone();
        let mut without_sheet = blank.clone();
        let params = without_sheet.sheets.remove(&sheet).unwrap().parameters;
        assert_eq!(without_sheet, before);
        assert!(params.viewports.is_empty() && params.schedule_placements.is_empty());
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );

        let page = h.app.sheet_page().unwrap();
        for title in [&params.number, &params.name] {
            assert!(page.marks().iter().any(|mark| matches!(
                &mark.kind, os_render::sheet::PaperMarkKind::Text { text, .. } if text == title
            )));
        }
        h.app.plans.pdf_path = "blank-sheet-preview.pdf".into();
        h.app.prepare_sheet_pdf(&page);
        let pending = h.app.plans.pending_pdf.take().expect("blank sheet PDF");
        assert_eq!(pending.sheet, Some(sheet));
        assert!(pending.bytes.starts_with(b"%PDF-"));
        assert_eq!(pending.bytes, page.to_pdf().unwrap());

        h.app.plans.sheet_draft.as_mut().unwrap().schedule = Some(schedule);
        h.click("Add saved schedule to sheet");
        h.settle();
        let draft = &h.app.plans.sheet_draft.as_ref().unwrap().parameters;
        assert!(draft.viewports.is_empty());
        assert_eq!(draft.schedule_placements.len(), 1);
        assert_eq!(draft.schedule_placements[0].schedule, schedule);
        let preview = h.app.sheet_page_for(draft).unwrap();
        let table = crate::opening_schedule::paper_table(&blank, schedule).unwrap();
        assert!(preview.marks().iter().any(|mark| matches!(
            &mark.kind, os_render::sheet::PaperMarkKind::Text { text, .. } if text == &table.heading
        )));
        assert_eq!(h.app.editor.document.model(), &blank);
        let mut expected = blank.clone();
        expected.sheets.get_mut(&sheet).unwrap().parameters = draft.clone();
        h.click("Apply layout");
        assert_eq!(h.app.editor.document.model(), &expected);
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 2
        );
        assert_eq!(h.app.sheet_page().unwrap(), preview);
        h.app.editor.undo().unwrap();
        assert_eq!(h.app.editor.document.model(), &blank);
        h.app.editor.undo().unwrap();
        assert_eq!(h.app.editor.document.model(), &before);
        h.app.editor.redo().unwrap();
        assert_eq!(h.app.editor.document.model(), &blank);
        h.app.editor.redo().unwrap();
        assert_eq!(h.app.editor.document.model(), &expected);
    }
}

#[test]
fn sheet_index_filters_by_number_and_name_and_opens_blank_sheet_both_dpis() {
    fn has_result(output: &egui::FullOutput, label: &str) -> bool {
        output.shapes.iter().any(|shape| {
            matches!(
                &shape.shape, egui::Shape::Text(text) if text.galley.job.text == label
            )
        })
    }

    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut h, source, _, _, _) = fixture(size, scale);
        let blank = os_model::Sheet::new("core.sheet", SheetParams::new("M702", "Plant details"));
        let target = blank.id();
        h.app
            .editor
            .command("Add index destination", Command::AddSheet(blank))
            .unwrap();
        h.settle();
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        let revision = h.app.editor.document.revision();
        let active = &before.sheets[&source].parameters;
        let source_result = format!("{} — {}", active.number, active.name);
        let target_result = "M702 — Plant details";

        h.click(&format!("{} - {}", active.number, active.name));
        h.click("Sheet index");
        h.frame(vec![]);
        let initial = h.frame(vec![]);
        assert!(has_result(&initial, &source_result));
        assert!(has_result(&initial, target_result));

        let search = egui::Id::new("sheet_index_search");
        assert!(h.ctx.read_response(search).is_some());
        h.ctx.memory_mut(|memory| memory.request_focus(search));
        h.frame(vec![egui::Event::Text("101".into())]);
        let by_number = h.frame(vec![]);
        assert!(has_result(&by_number, &source_result));
        assert!(!has_result(&by_number, target_result));

        h.replace_text("101", "Plant");
        let by_name = h.frame(vec![]);
        assert!(!has_result(&by_name, &source_result));
        assert!(has_result(&by_name, target_result));
        assert_eq!(h.app.plans.active_sheet, Some(source));
        h.click(target_result);
        h.settle();
        assert_eq!(h.app.plans.active_sheet, Some(target));
        assert_eq!(h.app.plans.sheet_draft.as_ref().unwrap().sheet, target);
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.revision(), revision);
        assert_eq!(h.app.editor.document.history_stats(), history);
    }
}

#[test]
fn confirmed_sheet_index_pdf_contains_only_filtered_sheets() {
    let (mut h, source, _, _, _) = fixture(egui::vec2(1280., 800.), 1.);
    let included_name = "Plant details";
    let target = os_model::Sheet::new("core.sheet", SheetParams::new("M702", included_name));
    h.app
        .editor
        .command("Add index row", Command::AddSheet(target))
        .unwrap();
    h.settle();
    let before = h.app.editor.document.model().clone();
    let active = &before.sheets[&source].parameters;
    let revision = h.app.editor.document.revision();
    let history = h.app.editor.document.history_stats();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("filtered-index.pdf");

    h.click(&format!("{} - {}", active.number, active.name));
    h.click("Sheet index");
    for (field, value) in [
        ("sheet_index_search", "M702"),
        ("sheet_index_pdf_path", path.to_str().unwrap()),
    ] {
        h.frame(vec![]);
        let id = egui::Id::new(field);
        assert!(h.ctx.read_response(id).is_some(), "missing {field}");
        h.ctx.memory_mut(|memory| memory.request_focus(id));
        h.frame(vec![
            egui::Event::Key {
                key: egui::Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            },
            egui::Event::Key {
                key: egui::Key::A,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            },
            egui::Event::Text(value.into()),
        ]);
    }
    h.click("Export index PDF");
    assert!(!path.exists(), "export must wait for confirmation");

    // The desktop frame also renders export confirmations outside the workspace.
    let mut desktop_frame = |events| {
        h.time += 0.1;
        h.ctx
            .run(raw_input(h.size, h.scale, h.time, events), |ctx| {
                h.app.show(ctx)
            })
    };
    desktop_frame(vec![]);
    let confirmation = desktop_frame(vec![]);
    let at = confirmation
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.job.text == "Export PDF" => {
                Some(egui::Rect::from_min_size(text.pos, text.galley.size()).center())
            }
            _ => None,
        })
        .expect("missing export confirmation");
    for pressed in [true, false] {
        desktop_frame(vec![
            egui::Event::PointerMoved(at),
            button(at, pressed, egui::Modifiers::NONE),
        ]);
    }

    let bytes = std::fs::read(&path).unwrap();
    assert!(bytes.starts_with(b"%PDF-"));
    let pdf = String::from_utf8_lossy(&bytes);
    // The sheet renderer emits WinAnsi text as hexadecimal PDF strings.
    let encoded = |name: &str| name.bytes().map(|b| format!("{b:02X}")).collect::<String>();
    assert!(pdf.contains(&encoded(included_name)));
    assert!(!pdf.contains(&encoded(&active.name)));
    assert_eq!(h.app.editor.document.model(), &before);
    assert_eq!(h.app.editor.document.revision(), revision);
    assert_eq!(h.app.editor.document.history_stats(), history);
}

#[test]
fn align_left_moves_only_selected_frames_in_the_draft_both_dpis() {
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut h, sheet, views, schedule, _) = fixture(size, scale);
        arrange(&mut h, views, schedule);
        let draft = h.app.plans.sheet_draft.as_mut().unwrap();
        // The anchor, narrower viewport and table occupy three different rows.
        draft.parameters.viewports[2].paper_center_mm.x = 131.;
        draft.parameters.viewports[2].width_mm = 148.;
        let rect = &mut draft.parameters.schedule_placements[0].paper_rect_mm;
        rect.min_mm.x = 43.;
        rect.max_mm.x = 382.;
        h.click("Apply layout");
        h.settle();

        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        let revision = h.app.editor.document.revision();
        let saved = &before.sheets[&sheet].parameters;
        let anchor = &saved.viewports[0];
        let left = anchor.paper_center_mm.x - anchor.width_mm / 2.;
        let viewport_label = |index: usize| {
            let v = &saved.viewports[index];
            format!(
                "Viewport {} — {}",
                v.detail_number,
                v.title_override.as_deref().unwrap()
            )
        };
        let table_label = format!("Table 1 — {}", before.schedules[&schedule].parameters.name);
        h.app.plans.sheet_draft.as_mut().unwrap().selected = Some(anchor.id);
        h.click("Align placements");
        h.click(&viewport_label(2));
        h.click(&table_label);
        h.click("Align left");

        let mut expected = before.clone();
        let aligned = &mut expected.sheets.get_mut(&sheet).unwrap().parameters;
        aligned.viewports[2].paper_center_mm.x = left + saved.viewports[2].width_mm / 2.;
        let table = &mut aligned.schedule_placements[0].paper_rect_mm;
        let width = table.max_mm.x - table.min_mm.x;
        table.min_mm.x = left;
        table.max_mm.x = left + width;
        assert_eq!(
            &h.app.plans.sheet_draft.as_ref().unwrap().parameters,
            aligned
        );
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
        assert_eq!(h.app.editor.document.revision(), revision);

        h.click("Apply layout");
        assert_eq!(h.app.editor.document.model(), &expected);
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        h.app.editor.undo().unwrap();
        assert_eq!(h.app.editor.document.model(), &before);

        h.settle();
        let history = h.app.editor.document.history_stats();
        let revision = h.app.editor.document.revision();
        h.app.plans.sheet_draft.as_mut().unwrap().selected = Some(anchor.id);
        h.click("Align placements");
        h.click(&viewport_label(1)); // This viewport shares the anchor's row.
        h.click("Align left");
        assert_eq!(&h.app.plans.sheet_draft.as_ref().unwrap().parameters, saved);
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
        assert_eq!(h.app.editor.document.revision(), revision);
    }
}

#[test]
fn distribute_horizontally_equalizes_edge_gaps_and_moves_middle_reference_both_dpis() {
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let (mut h, sheet, views, schedule, _) = fixture(size, scale);
        arrange(&mut h, views, schedule);
        let draft = h.app.plans.sheet_draft.as_mut().unwrap();
        // Stored order is middle, right, left. The left viewport is on a different row.
        for (viewport, (x, width)) in
            draft
                .parameters
                .viewports
                .iter_mut()
                .zip([(155., 100.), (325., 110.), (65., 70.)])
        {
            viewport.paper_center_mm.x = x;
            viewport.width_mm = width;
        }
        h.click("Apply layout");
        h.settle();
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        let revision = h.app.editor.document.revision();
        let saved = &before.sheets[&sheet].parameters;
        h.app.plans.sheet_draft.as_mut().unwrap().selected = Some(saved.viewports[0].id);
        h.click("Align placements");
        for v in [&saved.viewports[1], &saved.viewports[2]] {
            h.click(&format!(
                "Viewport {} — {}",
                v.detail_number,
                v.title_override.as_deref().unwrap()
            ));
        }
        h.click("Distribute horizontally");

        // Fixed outer edges at x=100 and x=270 leave two 35 mm gaps around the 100 mm frame.
        let mut expected = before.clone();
        let distributed = &mut expected.sheets.get_mut(&sheet).unwrap().parameters;
        distributed.viewports[0].paper_center_mm.x = 185.;
        assert_eq!(
            &h.app.plans.sheet_draft.as_ref().unwrap().parameters,
            distributed
        );
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
        assert_eq!(h.app.editor.document.revision(), revision);

        h.click("Apply layout");
        assert_eq!(h.app.editor.document.model(), &expected);
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        h.app.editor.undo().unwrap();
        assert_eq!(h.app.editor.document.model(), &before);
    }
}
