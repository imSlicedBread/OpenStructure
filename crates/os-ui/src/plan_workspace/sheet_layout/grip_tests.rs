use super::super::breaks::{Edit, Layout, Sequence};
use super::super::grips::Grip;
use super::*;
use os_render::sheet::schedule_height_mm;

const SIZES: [(egui::Vec2, f32); 2] = [
    (egui::vec2(1280., 800.), 1.),
    (egui::vec2(1000., 650.), 1.5),
];

impl Harness {
    fn draft(&self) -> &Draft {
        self.app.plans.sheet_draft.as_ref().unwrap()
    }

    fn table_rect(&self, index: usize) -> egui::Rect {
        let r = self.draft().parameters.schedule_placements[index].paper_rect_mm;
        egui::Rect::from_min_max(self.point(r.min_mm), self.point(r.max_mm))
    }

    fn paper_scale(&self) -> f32 {
        sheet_fit_rect(self.draft().canvas_rect.unwrap(), 420., 297.)
            .unwrap()
            .1
    }

    fn grip_point(&mut self, kind: Grip, rows: usize) -> egui::Pos2 {
        self.frame(vec![]);
        let output = self.frame(vec![]);
        let index = self
            .draft()
            .parameters
            .schedule_placements
            .iter()
            .position(|p| Some(p.id) == self.draft().selected)
            .unwrap();
        let rect = self.table_rect(index);
        let bottom =
            (rect.top() + self.paper_scale() * schedule_height_mm(rows) as f32).min(rect.bottom());
        let point = match kind {
            Grip::Break => egui::pos2(rect.right() + 10., (rect.top() + bottom) * 0.5),
            Grip::Merge => rect.left_top() - egui::vec2(0., 10.),
            Grip::Rows => egui::pos2(rect.center().x, bottom + 7.),
        };
        assert!(
            self.draft().canvas_rect.unwrap().contains(point),
            "{point:?}"
        );
        assert!(
            output.shapes.iter().any(|s| match &s.shape {
                egui::Shape::Rect(r) =>
                    kind != Grip::Rows
                        && r.rect.center().distance(point) < 0.1
                        && r.rect.width() <= 17.,
                egui::Shape::Circle(c) => kind == Grip::Rows && c.center.distance(point) < 0.1,
                _ => false,
            }),
            "missing painted {kind:?} at {point:?}"
        );
        point
    }

    fn pointer(&mut self, at: egui::Pos2, pressed: bool) {
        self.frame(vec![
            egui::Event::PointerMoved(at),
            button(at, pressed, egui::Modifiers::NONE),
        ]);
    }

    fn gesture(&mut self, start: egui::Pos2, end: egui::Pos2) {
        self.pointer(start, true);
        assert!(self.draft().grip.is_some());
        assert!(self.draft().drag.is_none());
        self.frame(vec![egui::Event::PointerMoved(end)]);
        self.pointer(end, false);
        self.frame(vec![]);
        assert!(self.draft().grip.is_none());
    }

    fn limits(&self) -> Vec<Option<u16>> {
        let mut groups: Vec<_> = self
            .draft()
            .parameters
            .schedule_placements
            .iter()
            .map(|p| p.segment.unwrap())
            .collect();
        groups.sort_by_key(|s| s.order);
        groups.into_iter().map(|s| s.rows_per_segment).collect()
    }

    fn draft_labels(&self) -> Vec<String> {
        let page = self.draft().page(&self.app).unwrap();
        page.marks()
            .iter()
            .filter_map(|mark| match &mark.kind {
                PaperMarkKind::Text { text, .. }
                    if text.starts_with("Doors") || text.starts_with("D0") =>
                {
                    Some(text.clone())
                }
                _ => None,
            })
            .collect()
    }
}

#[test]
fn schedule_grips_split_adjust_resplit_merge_and_undo_both_dpis() {
    for (size, scale) in SIZES {
        let (mut h, sheet, _, _, _) = split_fixture(size, scale);
        h.click("Add saved schedule to sheet");
        h.click("Apply layout");
        h.settle();
        let original = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats().undo_entries;
        let first = h.draft().parameters.schedule_placements[0].clone();
        let z = h.grip_point(Grip::Break, 5);
        h.gesture(z, z);
        assert_eq!(h.limits(), [Some(3), Some(2)]);
        let p = &h.draft().parameters.schedule_placements[0];
        assert_eq!(p.id, first.id);
        assert_eq!(p.paper_rect_mm.min_mm, first.paper_rect_mm.min_mm);
        assert_eq!(
            h.draft_labels(),
            [
                "Doors  (1/2)",
                "D01",
                "D02",
                "D03",
                "Doors  (2/2)",
                "D04",
                "D05"
            ]
        );
        let dot = h.grip_point(Grip::Rows, 3);
        let up = dot - egui::vec2(0., 6. * h.paper_scale());
        h.pointer(dot, true);
        h.frame(vec![egui::Event::PointerMoved(up)]);
        assert_eq!(
            h.draft_labels(),
            [
                "Doors  (1/2)",
                "D01",
                "D02",
                "Doors  (2/2)",
                "D03",
                "D04",
                "D05"
            ]
        );
        assert_eq!(h.app.editor.document.model(), &original);
        assert_eq!(h.app.editor.document.history_stats().undo_entries, history);
        h.pointer(up, false);
        assert_eq!(h.limits(), [Some(2), Some(2)]);
        let z = h.grip_point(Grip::Break, 2);
        h.gesture(z, z);
        assert_eq!(h.limits(), [Some(1), Some(1), Some(2)]);
        let placements = &h.draft().parameters.schedule_placements;
        assert_eq!(placements[2].segment.unwrap().order, 2);
        let receiver = placements[1].id;
        assert_eq!(
            h.draft_labels(),
            [
                "Doors  (1/3)",
                "D01",
                "Doors  (2/3)",
                "D02",
                "Doors  (3/3)",
                "D03",
                "D04",
                "D05"
            ]
        );
        let arrows = h.grip_point(Grip::Merge, 1);
        // Hit an unrelated order before dropping onto the actual neighbour.
        h.gesture(arrows, h.table_rect(2).center());
        assert_eq!(h.limits(), [Some(1), Some(1), Some(2)]);
        h.gesture(arrows, h.table_rect(1).center());
        assert_eq!(h.draft().selected, Some(receiver));
        assert_eq!(h.limits(), [Some(2), Some(2)]);
        h.click("Balance rows");
        assert_eq!(h.limits(), [None, None]);
        assert_eq!(h.app.editor.document.model(), &original);
        let staged = h.draft().parameters.clone();
        h.click("Apply layout");
        h.frame(vec![]);
        let applied = h.app.editor.document.model().clone();
        assert_eq!(applied.sheets[&sheet].parameters, staged);
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history + 1
        );
        // Moving the merge handle onto an adjacent earlier order rejoins them.
        let last = h.table_rect(1).center();
        h.pointer(last, true);
        h.pointer(last, false);
        assert_eq!(
            h.draft().selected,
            Some(h.draft().parameters.schedule_placements[1].id)
        );
        let at = h.grip_point(Grip::Merge, 2);
        h.gesture(at, h.table_rect(0).center());
        assert!(
            h.draft().parameters.schedule_placements[0]
                .segment
                .is_none()
        );
        assert_eq!(
            h.draft_labels(),
            ["Doors", "D01", "D02", "D03", "D04", "D05"]
        );
        h.click("Apply layout");
        h.app.editor.undo().unwrap();
        assert_eq!(h.app.editor.document.model(), &applied);
        h.app.editor.undo().unwrap();
        assert_eq!(h.app.editor.document.model(), &original);
        h.app.editor.redo().unwrap();
        assert_eq!(h.app.editor.document.model(), &applied);
    }
}

#[test]
fn schedule_grips_abort_restores_prior_draft_and_blocks_stale_apply_both_dpis() {
    for (size, scale) in SIZES {
        let (mut h, _, _, _, _) = split_fixture(size, scale);
        h.click("Add saved schedule to sheet");
        let base = h.draft().parameters.clone();
        let model = h.app.editor.document.model().clone();
        let at = h.grip_point(Grip::Break, 5);
        let one = at - egui::vec2(0., 12. * h.paper_scale());
        h.pointer(at, true);
        h.frame(vec![egui::Event::PointerMoved(one)]);
        assert_eq!(h.limits(), [Some(1), Some(4)]);
        h.frame(vec![escape()]);
        h.pointer(one, false);
        assert_eq!(h.draft().parameters, base);
        assert!(h.draft().grip.is_none());
        h.pointer(at, true);
        h.frame(vec![egui::Event::PointerGone]);
        h.pointer(at, false);
        assert_eq!(h.draft().parameters, base);
        h.gesture(at, egui::pos2(1., 1.));
        assert_eq!(h.draft().parameters, base);
        assert_eq!(h.app.editor.document.model(), &model);

        h.gesture(at, one);
        let placed = h.draft().parameters.clone();
        assert_eq!(h.limits(), [Some(1), Some(4)]);
        let dot = h.grip_point(Grip::Rows, 1);
        h.gesture(dot, dot + egui::vec2(0., 24. * h.paper_scale()));
        assert_eq!(h.draft().parameters, placed);
        assert!(h.draft().grip_notice.is_some());
        h.pointer(dot, true);
        assert!(h.draft().grip.is_some());
        h.app
            .editor
            .command(
                "Another edit",
                Command::AddSheet(Sheet::new("core.sheet", SheetParams::new("B105", "New"))),
            )
            .unwrap();
        let changed = h.app.editor.document.model().clone();
        h.pointer(dot, false);
        assert!(!h.draft().dirty());
        assert_eq!(h.app.editor.document.model(), &changed);
    }
}

#[test]
fn schedule_grips_cross_sheet_resize_preserves_copies_and_checks_remote_fit() {
    let (mut h, first, next, _, _) = split_fixture(egui::vec2(1280., 800.), 1.);
    h.click("Split & Place");
    h.click("B102 — Continuation");
    h.click("Place segments");
    h.settle();
    let draft = Draft::new(&h.app.editor, first);
    let mirror = h.app.duplicate_sheet_layout(&draft, false).unwrap();
    let before = h.app.editor.document.model().clone();
    let history = h.app.editor.document.history_stats().undo_entries;
    let dot = h.grip_point(Grip::Rows, 3);
    let up = dot - egui::vec2(0., 12. * h.paper_scale());
    h.gesture(dot, up);
    assert_eq!(h.draft().related.len(), 2);
    check_segment(&h.draft().page(&h.app).unwrap(), "(1/2)", &["D01"]);
    assert_eq!(h.app.editor.document.model(), &before);
    h.click("Apply layout");
    let applied = h.app.editor.document.model().clone();
    assert_eq!(
        h.app.editor.document.history_stats().undo_entries,
        history + 1
    );
    for id in [first, mirror] {
        let params = &applied.sheets[&id].parameters;
        check_segment(&h.app.sheet_page_for(params).unwrap(), "(1/2)", &["D01"]);
        assert_eq!(
            params.schedule_placements[0]
                .segment
                .unwrap()
                .rows_per_segment,
            Some(1)
        );
    }
    check_segment(
        &h.app
            .sheet_page_for(&applied.sheets[&next].parameters)
            .unwrap(),
        "(2/2)",
        &["D02", "D03", "D04", "D05"],
    );
    h.app.editor.undo().unwrap();
    assert_eq!(h.app.editor.document.model(), &before);
    h.app.editor.redo().unwrap();
    assert_eq!(h.app.editor.document.model(), &applied);
    h.app.editor.undo().unwrap();

    let mut params = before.sheets[&next].parameters.clone();
    let p = &mut params.schedule_placements[0];
    p.paper_rect_mm.min_mm.y = 223.;
    p.paper_rect_mm.max_mm.y = 249.;
    h.app
        .editor
        .command(
            "Tight frame",
            Command::UpdateSheet {
                id: next,
                parameters: params,
            },
        )
        .unwrap();
    let original = h.app.editor.document.model().clone();
    h.frame(vec![]);
    let d = h.draft();
    let p = &d.parameters.schedule_placements[0];
    let seq = Sequence::read(d, &h.app.editor, p).unwrap();
    let err = seq
        .edit(&h.app.editor, &Layout::capture(d, p.id), Edit::Rows(1))
        .err()
        .unwrap();
    assert!(err.to_string().contains("B102"), "{err}");
    let dot = h.grip_point(Grip::Rows, 3);
    h.gesture(dot, dot - egui::vec2(0., 12. * h.paper_scale()));
    assert!(!h.draft().dirty());
    assert!(h.draft().related.is_empty());
    assert_eq!(h.app.editor.document.model(), &original);
}
