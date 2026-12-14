//! Ordered schedule breaks. Each change starts from the captured paper layout.
//! No row content or paper graphics are stored in the document.
use super::*;
use os_model::SheetScheduleSegment;
use os_render::sheet::{schedule_height_mm, schedule_segment_ranges};
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Edit {
    Split(usize),
    Rows(usize),
    MergeInto(Id),
    Balance,
}

#[derive(Clone)]
pub(super) struct Layout {
    sheet: Id,
    params: SheetParams,
    peers: BTreeMap<Id, SheetParams>,
    selected: Id,
}

impl Layout {
    pub(super) fn capture(draft: &Draft, selected: Id) -> Self {
        Self {
            sheet: draft.sheet,
            params: draft.parameters.clone(),
            peers: draft.related.clone(),
            selected,
        }
    }

    pub(super) fn stage(self, draft: &mut Draft) {
        draft.parameters = self.params;
        draft.related = self.peers;
        draft.selected = Some(self.selected);
    }
}

pub(super) struct Sequence {
    pub(super) index: usize,
    pub(super) ranges: Vec<Range<usize>>,
    orders: Vec<u16>,
    limits: Vec<Option<u16>>,
    series: Option<Id>,
    schedule: Id,
    lines: usize,
}

impl Sequence {
    pub(super) fn read(
        draft: &Draft,
        editor: &Editor,
        placement: &SheetSchedulePlacement,
    ) -> Result<Self> {
        let table = crate::opening_schedule::paper_table_for_editor(editor, placement.schedule)?;
        let (series, index, orders, limits) = if let Some(segment) = placement.segment {
            let segments = draft.segments(editor);
            let orders = segments.orders(segment)?;
            (
                Some(segment.series),
                orders.range(..segment.order).count(),
                orders.keys().copied().collect(),
                orders.values().copied().collect(),
            )
        } else {
            (None, 0, vec![0], vec![None])
        };
        let lines = table.line_count();
        let ranges = schedule_segment_ranges(lines, &limits)?;
        Ok(Self {
            series,
            index,
            orders,
            limits,
            ranges,
            schedule: placement.schedule,
            lines,
        })
    }

    pub(super) fn rows(&self) -> usize {
        self.ranges[self.index].len()
    }

    pub(super) fn manual(&self) -> bool {
        self.limits[0].is_some()
    }

    fn limits_for_edit(&self) -> Vec<Option<u16>> {
        self.limits
            .iter()
            .zip(&self.ranges)
            .map(|(&limit, range)| Some(limit.unwrap_or(range.len().max(1) as u16)))
            .collect()
    }

    fn index_of(&self, p: &SheetSchedulePlacement) -> Option<usize> {
        let segment = p.segment?;
        if Some(segment.series) != self.series {
            return None;
        }
        self.orders.binary_search(&segment.order).ok()
    }

    pub(super) fn adjacent(&self, placement: &SheetSchedulePlacement) -> bool {
        self.index_of(placement)
            .is_some_and(|other| self.index.abs_diff(other) == 1)
    }

    /// Make a complete candidate first. A blocked continuation must not leave
    /// an earlier sheet with a different order, row limit, or frame.
    pub(super) fn edit(&self, editor: &Editor, base: &Layout, edit: Edit) -> Result<Layout> {
        let model = editor.document.model();
        let table = crate::opening_schedule::paper_table_for_editor(editor, self.schedule)?;
        os_core::ensure(
            table.line_count() == self.lines,
            "Schedule rows changed during the edit",
        )?;
        let mut limits = self.limits_for_edit();
        let mut positions: Vec<_> = (0..limits.len()).collect();
        let at = self.index;
        let mut next = base.clone();
        let mut focus = base.selected;
        let mut new_segment = None;
        let series = self.series.unwrap_or_default();
        let source_index = base
            .params
            .schedule_placements
            .iter()
            .position(|p| p.id == base.selected)
            .ok_or_else(|| Error::Invalid("Missing schedule placement".into()))?;
        match edit {
            Edit::Split(first) => {
                os_core::ensure(
                    (1..self.rows()).contains(&first),
                    "Split between two schedule rows",
                )?;
                os_core::ensure(
                    base.params.schedule_placements.len() < os_model::MAX_SHEET_SCHEDULES,
                    "Sheet already has 16 tables",
                )?;
                os_core::ensure(
                    limits.len() < os_model::MAX_SHEETS,
                    "Schedule has too many segments",
                )?;
                limits[at] = Some(first as u16);
                limits.insert(at + 1, Some((self.rows() - first) as u16));
                for position in positions.iter_mut().skip(at + 1) {
                    *position += 1;
                }
                new_segment = Some(at + 1);
            }
            Edit::Rows(n) => {
                let remaining = self.lines - self.ranges[at].start;
                os_core::ensure(
                    at + 1 < limits.len() && (1..remaining).contains(&n),
                    "Leave at least one row for the next segment",
                )?;
                if n == self.rows() {
                    return Ok(next);
                }
                limits[at] = Some(n as u16);
            }
            Edit::MergeInto(target) => {
                let dest = base
                    .params
                    .schedule_placements
                    .iter()
                    .find(|p| p.id == target && self.adjacent(p))
                    .ok_or_else(|| {
                        Error::Invalid("Drop onto the preceding or following segment".into())
                    })?;
                let other = self.index_of(dest).expect("checked adjacent order");
                let first = at.min(other);
                let rows = self.rows() + self.ranges[other].len();
                limits[first] = Some(rows.max(1) as u16);
                limits.remove(first + 1);
                for position in positions.iter_mut().skip(first + 1) {
                    *position -= 1;
                }
                focus = target;
                next.params
                    .schedule_placements
                    .retain(|p| p.id != base.selected);
            }
            Edit::Balance => limits.fill(None),
        }

        let ranges = schedule_segment_ranges(self.lines, &limits)?;
        // All segments use the same measurements, including the widest page number.
        let width = table.segment_with_limits(0, &limits)?.size_mm().x;
        let segment = |i: usize| {
            (limits.len() > 1).then(|| SheetScheduleSegment {
                series,
                order: i as u16,
                rows_per_segment: limits[i],
            })
        };
        let update = |sheet: &mut SheetParams| -> Result<()> {
            for p in &mut sheet.schedule_placements {
                let original = if p.id == base.selected {
                    at
                } else if let Some(i) = self.index_of(p) {
                    i
                } else {
                    continue;
                };
                os_core::ensure(
                    !matches!(edit, Edit::MergeInto(_)) || original != at,
                    "Remove other copies of the dragged segment before merging it",
                )?;
                let i = positions[original];
                p.segment = segment(i);
                let rect = p.paper_rect_mm;
                let height = schedule_height_mm(ranges[i].len());
                let fit = sized_frame(rect.min_mm, Point2::new(width, height));
                // A whole table can start in the wide default frame. Reclaim
                // that space so its continuation can sit next to it.
                if p.id == focus && matches!(edit, Edit::Split(_)) {
                    p.paper_rect_mm = fit;
                } else {
                    p.paper_rect_mm.max_mm.x = rect.max_mm.x.max(fit.max_mm.x);
                    p.paper_rect_mm.max_mm.y = if p.id == focus && !matches!(edit, Edit::Balance) {
                        fit.max_mm.y
                    } else {
                        rect.max_mm.y.max(fit.max_mm.y)
                    };
                }
            }
            Ok(())
        };
        update(&mut next.params)?;
        for sheet in model.sheets.values().filter(|s| s.id() != base.sheet) {
            let params = base.peers.get(&sheet.id()).unwrap_or(&sheet.parameters);
            if !params
                .schedule_placements
                .iter()
                .any(|p| self.index_of(p).is_some())
            {
                continue;
            }
            let mut changed = params.clone();
            update(&mut changed)?;
            changed
                .validate(model)
                .map_err(|e| Error::Invalid(format!("Sheet {}: {e}", changed.number)))?;
            if changed == sheet.parameters {
                next.peers.remove(&sheet.id());
            } else {
                next.peers.insert(sheet.id(), changed);
            }
        }
        if let Some(i) = new_segment {
            let left = next
                .params
                .schedule_placements
                .iter()
                .find(|p| p.id == focus)
                .expect("source retained")
                .paper_rect_mm;
            let size = Point2::new(width, schedule_height_mm(ranges[i].len()));
            let frames = placement_frames(&next.params);
            let preferred = [
                Point2::new(left.max_mm.x + 6., left.min_mm.y),
                Point2::new(left.min_mm.x - size.x - 6., left.min_mm.y),
                Point2::new(left.min_mm.x, left.max_mm.y + 6.),
            ];
            let rect = free_table_frame(&frames, size, &preferred)?;
            // Keep text extraction and the placement picker in segment order.
            next.params.schedule_placements.insert(
                source_index + 1,
                SheetSchedulePlacement {
                    id: Id::new(),
                    schedule: self.schedule,
                    paper_rect_mm: rect,
                    segment: segment(i),
                },
            );
        }
        next.params.validate(model)?;
        next.selected = focus;
        Ok(next)
    }
}
