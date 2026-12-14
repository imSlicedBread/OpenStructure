//! Fixed typography and live schedule segments. Measure all columns before splitting rows.
use super::*;
use os_model::ScheduleColumnAlignment;
use std::collections::{BTreeMap, BTreeSet};

pub struct PaperTable {
    pub heading: String,
    pub columns: Vec<String>,
    /// Empty means every column uses left alignment.
    pub column_alignments: Vec<ScheduleColumnAlignment>,
    pub rows: Vec<Vec<String>>,
    /// Full-width data rows. Only the first cell may contain text.
    pub spanning_rows: BTreeSet<usize>,
    /// Backgrounds of data cells (zero-based row and column).
    pub cell_backgrounds: BTreeMap<(usize, usize), PaperColor>,
    /// Full-width lines following the instance grid.
    pub footer: Vec<String>,
}

const TEXT_MM: f64 = 2.5;
const TITLE_MM: f64 = 8.0;
const ROW_MM: f64 = 6.0;
const PAD_MM: f64 = 2.0;

// Adobe Core 14 Helvetica advances in 1/1000 em, mapped to WinAnsi bytes 32–255.
const HELVETICA_WIDTHS: [u16; 224] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
    350, 556, 350, 222, 556, 333, 1000, 556, 556, 333, 1000, 667, 333, 1000, 350, 611, 350, 350,
    222, 222, 333, 333, 350, 556, 1000, 333, 1000, 500, 333, 944, 350, 500, 667, 278, 333, 556,
    556, 556, 556, 260, 556, 333, 737, 370, 556, 584, 333, 737, 333, 400, 584, 333, 333, 333, 556,
    537, 278, 333, 333, 365, 556, 834, 834, 834, 611, 667, 667, 667, 667, 667, 667, 1000, 722, 667,
    667, 667, 667, 278, 278, 278, 278, 722, 722, 778, 778, 778, 778, 778, 584, 778, 722, 722, 722,
    722, 667, 667, 611, 556, 556, 556, 556, 556, 556, 889, 500, 556, 556, 556, 556, 278, 278, 278,
    278, 556, 556, 556, 556, 556, 556, 556, 584, 611, 556, 556, 556, 556, 500, 556, 500,
];

/// Width of the encoded PDF text. Unsupported characters still fail at export.
pub(super) fn helvetica_advance_mm(text: &str, size_mm: f64) -> f64 {
    let units: u64 = text
        .chars()
        .map(|ch| {
            winansi_byte(ch).map_or(1050, |byte| {
                u64::from(HELVETICA_WIDTHS[usize::from(byte) - 32])
            })
        })
        .sum();
    units as f64 * size_mm / 1000.0
}

fn text_x(alignment: ScheduleColumnAlignment, left: f64, width: f64, text: &str) -> f64 {
    if alignment == ScheduleColumnAlignment::Left {
        return left + PAD_MM;
    }
    let advance = helvetica_advance_mm(text, TEXT_MM);
    match alignment {
        ScheduleColumnAlignment::Left => left + PAD_MM,
        ScheduleColumnAlignment::Center => left + (width - advance) / 2.0,
        ScheduleColumnAlignment::Right => left + width - PAD_MM - advance,
    }
}

// Conservative advance: every supported Helvetica/WinAnsi glyph fits within
// 1.05 em. Deliberately reserve this width rather than risk substituted-font clipping.
fn text_width(text: &str, context: &str) -> Result<f64> {
    ensure(
        text.len() <= 4096 && !text.chars().any(char::is_control),
        format!("schedule {context}: text exceeds 4096 bytes or contains controls"),
    )?;
    for ch in text.chars() {
        ensure(
            winansi_byte(ch).is_some(),
            format!(
                "schedule {context}: unsupported text U+{:04X} (Helvetica/WinAnsi)",
                u32::from(ch)
            ),
        )?;
    }
    Ok(text.chars().count() as f64 * TEXT_MM * 1.05)
}

/// One checked slice of a live schedule. Indices in the source table are preserved.
pub struct SchedulePage<'a> {
    table: &'a PaperTable,
    heading: String,
    rows: std::ops::Range<usize>,
    footer: std::ops::Range<usize>,
    size_mm: Point2,
    widths: Vec<f64>,
    grid_width: f64,
    marks_needed: usize,
}

/// Paper height of a title, one header and the supplied number of data/total lines.
pub fn schedule_height_mm(lines: usize) -> f64 {
    TITLE_MM + ROW_MM * (1.0 + lines as f64)
}

/// Complete lines which fit below the repeated heading.
pub fn schedule_row_capacity(height_mm: f64) -> usize {
    ((height_mm - schedule_height_mm(0)) / ROW_MM).floor() as usize
}

/// Divide the ordered stream of body and footer rows exactly once. Custom
/// segments have a fixed capacity except the last, which takes all excess.
pub fn schedule_line_range(
    lines: usize,
    index: usize,
    count: usize,
    rows_per_segment: Option<u16>,
) -> Result<std::ops::Range<usize>> {
    ensure(
        (1..=os_model::MAX_SHEETS).contains(&count)
            && index < count
            && rows_per_segment != Some(0)
            && lines <= 10_000,
        "invalid schedule segment or row count",
    )?;
    let boundary = |i: usize| {
        if i == count {
            lines
        } else if let Some(limit) = rows_per_segment {
            (i * usize::from(limit)).min(lines)
        } else {
            i * (lines / count) + i.min(lines % count)
        }
    };
    Ok(boundary(index)..boundary(index + 1))
}

/// Partition the complete live row stream, including footer lines. A manual
/// break only consumes the indicated capacity. The last order takes the tail.
pub fn schedule_segment_ranges(
    lines: usize,
    limits: &[Option<u16>],
) -> Result<Vec<std::ops::Range<usize>>> {
    let count = limits.len();
    ensure(
        (1..=os_model::MAX_SHEETS).contains(&count) && lines <= 10_000,
        "invalid schedule segment or row count",
    )?;
    if limits.iter().all(Option::is_none) {
        return (0..count)
            .map(|i| schedule_line_range(lines, i, count, None))
            .collect();
    }
    let mut start = 0;
    limits
        .iter()
        .enumerate()
        .map(|(index, &limit)| {
            let Some(limit @ 1..=10_000) = limit else {
                return Err(Error::Invalid(
                    "schedule segment limits must all be positive or all be automatic".into(),
                ));
            };
            let end = if index + 1 == count {
                lines
            } else {
                (start + usize::from(limit)).min(lines)
            };
            let range = start..end;
            start = end;
            Ok(range)
        })
        .collect()
}

impl PaperTable {
    pub fn line_count(&self) -> usize {
        self.rows.len().saturating_add(self.footer.len())
    }

    pub fn segment(
        &self,
        index: usize,
        count: usize,
        rows_per_segment: Option<u16>,
    ) -> Result<SchedulePage<'_>> {
        let lines = schedule_line_range(self.line_count(), index, count, rows_per_segment)?;
        self.layout_segment(index, count, lines)
    }

    pub fn segment_with_limits(
        &self,
        index: usize,
        limits: &[Option<u16>],
    ) -> Result<SchedulePage<'_>> {
        let ranges = schedule_segment_ranges(self.line_count(), limits)?;
        let lines = ranges
            .get(index)
            .ok_or_else(|| Error::Invalid("missing schedule segment".into()))?;
        self.layout_segment(index, ranges.len(), lines.clone())
    }

    fn layout_segment(
        &self,
        index: usize,
        count: usize,
        lines: std::ops::Range<usize>,
    ) -> Result<SchedulePage<'_>> {
        let table = self;
        let rows = lines.start.min(table.rows.len())..lines.end.min(table.rows.len());
        let footer = lines.start.saturating_sub(table.rows.len())
            ..lines.end.saturating_sub(table.rows.len());
        ensure(
            !table.columns.is_empty() && table.columns.len() <= 8,
            "schedule column overflow: requires 1 to 8 columns",
        )?;
        ensure(
            table.column_alignments.is_empty()
                || table.column_alignments.len() == table.columns.len(),
            "schedule column alignment count must match the number of columns",
        )?;
        let row_count = lines.len();
        ensure(
            table.rows.iter().all(|r| r.len() == table.columns.len()),
            "schedule row has mismatched column count",
        )?;
        ensure(
            table.spanning_rows.iter().all(|row| {
                table
                    .rows
                    .get(*row)
                    .is_some_and(|cells| cells[1..].iter().all(String::is_empty))
            }),
            "invalid spanning schedule row",
        )?;
        ensure(
            table.cell_backgrounds.keys().all(|&(row, column)| {
                row < table.rows.len()
                    && column < table.columns.len()
                    && !table.spanning_rows.contains(&row)
            }),
            "invalid schedule cell background position",
        )?;
        let required_height = schedule_height_mm(row_count);
        ensure(
            !table.heading.trim().is_empty(),
            "schedule heading is empty",
        )?;
        let heading = if count == 1 {
            table.heading.clone()
        } else {
            format!("{}  ({}/{count})", table.heading, index + 1)
        };
        // Reserve the same width even when the segment number gains a digit.
        let mut spanning_width = text_width(&heading, "heading")?
            + (count.ilog10() - (index + 1).ilog10()) as f64 * TEXT_MM * 1.05;
        for (index, text) in table.footer.iter().enumerate() {
            spanning_width =
                spanning_width.max(text_width(text, &format!("footer {}", index + 1))?);
        }
        for &row in &table.spanning_rows {
            spanning_width = spanning_width.max(text_width(
                &table.rows[row][0],
                &format!("row {}", row + 1),
            )?);
        }
        spanning_width += 2.0 * PAD_MM;
        let mut widths = Vec::with_capacity(table.columns.len());
        for (index, column) in table.columns.iter().enumerate() {
            let mut width = text_width(column, &format!("column {} heading", index + 1))?;
            for (row, cells) in table.rows.iter().enumerate() {
                if table.spanning_rows.contains(&row) {
                    continue;
                }
                width = width.max(text_width(
                    &cells[index],
                    &format!("row {} column {}", row + 1, index + 1),
                )?);
            }
            widths.push(width + 2.0 * PAD_MM);
        }
        let grid_width: f64 = widths.iter().sum();
        let marks_needed = 1
            + table.columns.len() * (rows.len() + 1)
            + row_count
            + footer.len()
            + 3
            + table.columns.len()
            + 1
            + table.spanning_rows.range(rows.clone()).count() * (table.columns.len() - 1)
            + table
                .cell_backgrounds
                .range((rows.start, 0)..(rows.end, 0))
                .count();
        ensure(
            marks_needed <= MAX_SHEET_MARKS,
            "schedule mark budget overflow",
        )?;
        Ok(SchedulePage {
            table,
            heading,
            rows,
            footer,
            size_mm: Point2::new(grid_width.max(spanning_width), required_height),
            widths,
            grid_width,
            marks_needed,
        })
    }
}

/// Minimum paper size in millimetres for the checked title, rows and footer.
pub fn minimum_schedule_size(table: &PaperTable) -> Result<Point2> {
    Ok(table.segment(0, 1, None)?.size_mm())
}

pub fn append_schedule_table(
    page: SheetPage,
    rect: PaperRect,
    table: &PaperTable,
) -> Result<SheetPage> {
    table.segment(0, 1, None)?.append(page, rect)
}

impl SchedulePage<'_> {
    pub fn size_mm(&self) -> Point2 {
        self.size_mm
    }

    pub fn append(self, mut page: SheetPage, rect: PaperRect) -> Result<SheetPage> {
        rect.validate()?;
        ensure(
            rect.max_mm.x <= page.width_mm && rect.max_mm.y <= page.height_mm,
            "schedule table page overflow",
        )?;
        let Self {
            table,
            rows,
            footer,
            heading,
            size_mm,
            mut widths,
            grid_width,
            marks_needed,
        } = self;
        let row_count = rows.len() + footer.len();
        let width = rect.max_mm.x - rect.min_mm.x;
        let height = rect.max_mm.y - rect.min_mm.y;
        ensure(
            size_mm.y <= height,
            format!(
                "schedule row overflow: {row_count} rows need {:.2} mm height; available {height:.2} mm",
                size_mm.y
            ),
        )?;
        ensure(
            size_mm.x <= width,
            format!(
                "schedule column/heading overflow: need {:.2} mm width; available {width:.2} mm. Enlarge the table or reduce saved columns/text",
                size_mm.x
            ),
        )?;
        ensure(
            page.marks.len().saturating_add(marks_needed) <= MAX_SHEET_MARKS,
            "schedule mark budget overflow",
        )?;
        let extra = (width - grid_width) / widths.len() as f64;
        for value in &mut widths {
            *value += extra;
        }
        let mut marks = Vec::with_capacity(marks_needed);
        for (&(source, column), &color) in
            table.cell_backgrounds.range((rows.start, 0)..(rows.end, 0))
        {
            let row = source - rows.start;
            let left = rect.min_mm.x + widths[..column].iter().sum::<f64>();
            let right = left + widths[column];
            let top = rect.min_mm.y + TITLE_MM + (row + 1) as f64 * ROW_MM;
            marks.push(path_mark(
                vec![
                    Point2::new(left, top),
                    Point2::new(right, top),
                    Point2::new(right, top + ROW_MM),
                    Point2::new(left, top + ROW_MM),
                ],
                true,
                None,
                Some(color),
                None,
            ));
        }
        let mut label = |x, y, text: &str, color| -> Result<()> {
            if !text.is_empty() {
                push_page_text(&mut marks, Point2::new(x, y), text, TEXT_MM, color)?;
            }
            Ok(())
        };
        label(
            rect.min_mm.x + PAD_MM,
            rect.min_mm.y + 5.0,
            &heading,
            PaperColor::BLACK,
        )?;
        for (row, cells) in std::iter::once(&table.columns)
            .chain(table.rows[rows.clone()].iter())
            .enumerate()
        {
            let mut x = rect.min_mm.x;
            let spanning = row > 0 && table.spanning_rows.contains(&(rows.start + row - 1));
            for (index, cell) in cells.iter().enumerate() {
                let alignment = if spanning {
                    ScheduleColumnAlignment::Left
                } else {
                    table
                        .column_alignments
                        .get(index)
                        .copied()
                        .unwrap_or_default()
                };
                let color = row
                    .checked_sub(1)
                    .and_then(|row| table.cell_backgrounds.get(&(rows.start + row, index)))
                    .map_or(PaperColor::BLACK, |fill| fill.contrasting_text());
                label(
                    text_x(alignment, x, widths[index], cell),
                    rect.min_mm.y + TITLE_MM + row as f64 * ROW_MM + 4.0,
                    cell,
                    color,
                )?;
                x += widths[index];
            }
        }
        let footer_top = rect.min_mm.y + TITLE_MM + (rows.len() + 1) as f64 * ROW_MM;
        for (row, text) in table.footer[footer].iter().enumerate() {
            label(
                rect.min_mm.x + PAD_MM,
                footer_top + row as f64 * ROW_MM + 4.0,
                text,
                PaperColor::BLACK,
            )?;
        }
        let stroke = Some(PaperStroke {
            color: PaperColor::BLACK,
            width_mm: 0.18,
            dashed: false,
        });
        let bottom = rect.min_mm.y + size_mm.y;
        for y in std::iter::once(rect.min_mm.y)
            .chain((0..=row_count + 1).map(|row| rect.min_mm.y + TITLE_MM + row as f64 * ROW_MM))
        {
            marks.push(path_mark(
                vec![Point2::new(rect.min_mm.x, y), Point2::new(rect.max_mm.x, y)],
                false,
                stroke,
                None,
                None,
            ));
        }
        let mut grid_runs = Vec::new();
        let mut start = rect.min_mm.y + TITLE_MM;
        for &source in table.spanning_rows.range(rows.clone()) {
            let row = source - rows.start;
            let top = rect.min_mm.y + TITLE_MM + (row + 1) as f64 * ROW_MM;
            if start < top {
                grid_runs.push((start, top));
            }
            start = top + ROW_MM;
        }
        if start < footer_top {
            grid_runs.push((start, footer_top));
        }
        let border = [(rect.min_mm.y, bottom)];
        let mut x = rect.min_mm.x;
        for index in 0..=widths.len() {
            let runs = if index == 0 || index == widths.len() {
                &border[..]
            } else {
                grid_runs.as_slice()
            };
            for &(top, end) in runs {
                marks.push(path_mark(
                    vec![Point2::new(x, top), Point2::new(x, end)],
                    false,
                    stroke,
                    None,
                    None,
                ));
            }
            if index < widths.len() {
                x += widths[index];
            }
        }
        page.marks.extend(marks);
        page.validate()?;
        Ok(page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn table() -> PaperTable {
        PaperTable {
            heading: "Doors".into(),
            columns: vec!["Name".into()],
            column_alignments: Vec::new(),
            rows: vec![vec!["D01".into()]],
            spanning_rows: Default::default(),
            cell_backgrounds: Default::default(),
            footer: vec![],
        }
    }

    #[test]
    fn independent_breaks_preserve_rows_and_put_excess_in_last_segment() {
        let limits = [Some(3), Some(1), Some(4), Some(2)];
        assert_eq!(
            schedule_segment_ranges(13, &limits).unwrap(),
            [0..3, 3..4, 4..8, 8..13]
        );
        assert_eq!(
            schedule_segment_ranges(2, &limits).unwrap(),
            [0..2, 2..2, 2..2, 2..2]
        );
        for len in 0..=64 {
            for repeated in [None, Some(3)] {
                let parts = schedule_segment_ranges(len, &[repeated; 4]).unwrap();
                for (i, range) in parts.into_iter().enumerate() {
                    assert_eq!(range, schedule_line_range(len, i, 4, repeated).unwrap());
                }
            }
        }
        let mut data = table();
        data.rows = (0..7).map(|i| vec![format!("D{i}")]).collect();
        data.footer = vec!["Subtotal".into(), "Total".into()];
        let third = data.segment_with_limits(2, &limits).unwrap();
        assert_eq!(third.rows, 4..7);
        assert_eq!(third.footer, 0..1);
        assert_eq!(data.segment_with_limits(3, &limits).unwrap().footer, 1..2);
        for invalid in [&[][..], &[None, Some(1)], &[Some(0)], &[Some(10_001)]] {
            assert!(data.segment_with_limits(0, invalid).is_err());
        }
        assert!(data.segment_with_limits(4, &limits).is_err());
    }

    #[test]
    fn split_schedule_balances_or_limits_rows_and_never_drops_tail() {
        for count in 1..=8 {
            for len in 0..=80 {
                for limit in [None, Some(1), Some(9), Some(40)] {
                    let parts = (0..count)
                        .map(|i| schedule_line_range(len, i, count, limit).unwrap())
                        .collect::<Vec<_>>();
                    assert_eq!(
                        parts.iter().cloned().flatten().collect::<Vec<_>>(),
                        (0..len).collect::<Vec<_>>()
                    );
                    if let Some(cap) = limit {
                        assert!(
                            parts[..count - 1]
                                .iter()
                                .all(|range| range.len() <= usize::from(cap))
                        );
                    } else {
                        assert!(parts[0].len() <= parts[count - 1].len() + 1);
                    }
                }
            }
        }
        assert_eq!(schedule_line_range(12, 2, 3, Some(3)).unwrap(), 6..12);
        assert_eq!(schedule_row_capacity(25.99), 1);
        assert_eq!(schedule_row_capacity(schedule_height_mm(37)), 37);
        for args in [(0, 0, None), (1, 1, None), (0, 2, Some(0)), (0, 1001, None)] {
            assert!(schedule_line_range(2, args.0, args.1, args.2).is_err());
        }
        assert!(schedule_line_range(10001, 0, 2, None).is_err());
    }

    #[test]
    fn split_schedule_repeats_headings_preserves_width_and_rebases_spans_fills_and_footer() {
        let mut data = table();
        data.columns.push("Level".into());
        data.rows = vec![
            vec!["Very wide first floor entry".into(), "L1".into()],
            vec!["D02".into(), "L1".into()],
            vec!["Level 2".into(), String::new()],
            vec!["D03".into(), "L2".into()],
        ];
        data.footer = vec!["Grand total 3".into()];
        data.spanning_rows.insert(2);
        data.cell_backgrounds.insert((3, 1), PaperColor::BLACK);
        let first = data.segment(0, 2, Some(2)).unwrap();
        let second = data.segment(1, 2, Some(2)).unwrap();
        assert_eq!(first.widths, second.widths);
        assert_eq!(first.size_mm.y, 26.);
        assert_eq!(second.size_mm.y, 32.);
        for (index, part) in [first, second].into_iter().enumerate() {
            let rect = PaperRect {
                min_mm: Point2::new(10., 10.),
                max_mm: Point2::new(210., 42.),
            };
            let page = part
                .append(SheetPage::new(230., 60., vec![]).unwrap(), rect)
                .unwrap();
            let labels: Vec<_> = page
                .marks()
                .iter()
                .filter_map(|m| match &m.kind {
                    PaperMarkKind::Text { text, .. } => Some(text.as_str()),
                    _ => None,
                })
                .collect();
            if index == 0 {
                assert_eq!(
                    labels,
                    [
                        "Doors  (1/2)",
                        "Name",
                        "Level",
                        "Very wide first floor entry",
                        "L1",
                        "D02",
                        "L1"
                    ]
                );
            } else {
                assert_eq!(
                    labels,
                    [
                        "Doors  (2/2)",
                        "Name",
                        "Level",
                        "Level 2",
                        "D03",
                        "L2",
                        "Grand total 3"
                    ]
                );
                assert!(page.marks().iter().any(|m| matches!(&m.kind, PaperMarkKind::Text {color:PaperColor::WHITE, text,..} if text=="L2")));
                assert!(page.marks().iter().any(|m| matches!(&m.kind, PaperMarkKind::Path { fill: Some(PaperColor::BLACK),points_mm,.. } if points_mm[0].y==30.)));
                assert!(!page.marks().iter().any(|m| matches!(&m.kind, PaperMarkKind::Path {points_mm:p,..} if p.len()==2 && p[0].x==p[1].x && p[0].x>10. && p[0].x<210. && p[0].y<30. && p[1].y>24.)));
            }
            page.to_pdf().unwrap();
        }
        // A footer can itself need a continuation, with no duplicated body rows.
        let last = data.segment(2, 3, Some(2)).unwrap();
        assert!(last.rows.is_empty());
        assert_eq!(last.footer, 0..1);
        assert_eq!(last.size_mm.y, 20.);
    }

    #[test]
    fn cell_fills_render_below_contrasting_text_and_reject_spanning_targets() {
        let mut table = table();
        let background = PaperColor {
            red: 16,
            green: 24,
            blue: 32,
        };
        table.cell_backgrounds.insert((0, 0), background);
        let page = append_schedule_table(
            SheetPage::new(280.0, 180.0, vec![]).unwrap(),
            rect(),
            &table,
        )
        .unwrap();
        let fill = page
            .marks
            .iter()
            .position(|m| {
                matches!(&m.kind,
                    PaperMarkKind::Path { fill: Some(color), .. } if *color == background
                )
            })
            .unwrap();
        let text = page
            .marks
            .iter()
            .position(|m| {
                matches!(&m.kind,
                    PaperMarkKind::Text { color: PaperColor::WHITE, text, .. } if text == "D01"
                )
            })
            .unwrap();
        assert!(fill < text);
        assert!(page.to_pdf().is_ok());

        table.spanning_rows.insert(0);
        assert!(minimum_schedule_size(&table).is_err());
        table.spanning_rows.clear();
        table.cell_backgrounds.insert((1, 0), background);
        assert!(minimum_schedule_size(&table).is_err());
    }

    #[test]
    fn aligned_cells_use_helvetica_advances_but_spanning_rows_stay_left() {
        use ScheduleColumnAlignment::{Center, Left, Right};
        let mut table = table();
        table.columns = vec!["Field".into(); 3];
        table.column_alignments = vec![Left, Center, Right];
        table.rows = vec![
            vec!["Band".into(), String::new(), String::new()],
            vec!["Wi".into(); 3],
        ];
        table.spanning_rows.insert(0);
        let rect = PaperRect {
            min_mm: Point2::new(10.0, 10.0),
            max_mm: Point2::new(190.0, 90.0),
        };
        let page =
            append_schedule_table(SheetPage::new(200.0, 100.0, vec![]).unwrap(), rect, &table)
                .unwrap();
        let advance = 2.915; // Helvetica W (944) + i (222), at 2.5 mm.
        let expected = [
            12.0,
            70.0 + (60.0 - advance) / 2.0,
            190.0 - PAD_MM - advance,
        ];
        let positions: Vec<_> = page
            .marks
            .iter()
            .filter_map(|mark| match &mark.kind {
                PaperMarkKind::Text {
                    baseline_mm, text, ..
                } if text == "Wi" => Some(baseline_mm.x),
                PaperMarkKind::Text {
                    baseline_mm, text, ..
                } if text == "Band" => {
                    assert_eq!(baseline_mm.x, 12.0);
                    None
                }
                _ => None,
            })
            .collect();
        assert_eq!(positions.len(), expected.len());
        for (x, expected) in positions.into_iter().zip(expected) {
            assert!((x - expected).abs() < 1e-9);
        }
        table.column_alignments.pop();
        assert!(minimum_schedule_size(&table).is_err());
    }

    #[test]
    fn spanning_rows_use_combined_width_and_reject_ambiguous_cells() {
        let mut table = table();
        table.columns.push("Mark".into());
        table.rows[0].push("1".into());
        let header = "Group title across the two table columns";
        table.rows.insert(0, vec![header.into(), String::new()]);
        let unmerged = minimum_schedule_size(&table).unwrap().x;
        table.spanning_rows.insert(0);
        let merged = minimum_schedule_size(&table).unwrap().x;
        assert!(merged < unmerged);
        assert_eq!(merged, text_width(header, "test").unwrap() + 2.0 * PAD_MM);
        table.rows[0][1] = "Unexpected second cell".into();
        assert!(minimum_schedule_size(&table).is_err());
        table.rows[0][1].clear();
        table.spanning_rows.insert(2);
        assert!(minimum_schedule_size(&table).is_err());
    }

    fn rect() -> PaperRect {
        PaperRect {
            min_mm: Point2::new(10.0, 10.0),
            max_mm: Point2::new(80.0, 30.0),
        }
    }
    #[test]
    fn exact_height_searchable_text_and_one_row_overflow() {
        let page = SheetPage::new(420.0, 297.0, vec![]).unwrap();
        let mut data = table();
        let composed = append_schedule_table(page.clone(), rect(), &data).unwrap();
        let pdf = String::from_utf8(composed.to_pdf().unwrap()).unwrap();
        for text in ["Doors", "Name", "D01"] {
            assert!(composed.marks().iter().any(
                |m| matches!(&m.kind, PaperMarkKind::Text {text: value, ..} if value == text)
            ));
            let hex: String = text.bytes().map(|b| format!("{b:02X}")).collect();
            assert!(pdf.contains(&format!("<{hex}> Tj")));
        }
        data.rows.push(vec!["D02".into()]);
        assert!(
            append_schedule_table(page, rect(), &data)
                .unwrap_err()
                .to_string()
                .contains("row overflow")
        );
    }
    #[test]
    fn full_width_footer_counts_toward_fit_and_ends_column_dividers() {
        let page = SheetPage::new(420.0, 297.0, vec![]).unwrap();
        let mut data = table();
        data.columns.push("Area (m²)".into());
        data.rows[0].push("12.00".into());
        data.footer.push("Area subtotal: 12.00 m²".into());
        assert!(
            append_schedule_table(page.clone(), rect(), &data)
                .unwrap_err()
                .to_string()
                .contains("row overflow")
        );
        let mut placement = rect();
        placement.max_mm.y += ROW_MM;
        let composed = append_schedule_table(page, placement, &data).unwrap();
        assert!(composed.marks().iter().any(|m| matches!(&m.kind,
            PaperMarkKind::Text { text, baseline_mm, .. }
            if text == &data.footer[0] && baseline_mm.y == rect().max_mm.y + 4.0)));
        assert!(composed.marks().iter().any(|m| matches!(&m.kind,
            PaperMarkKind::Path { points_mm, .. }
            if points_mm.len() == 2
                && points_mm[0].x == points_mm[1].x
                && points_mm[0].x > placement.min_mm.x
                && points_mm[0].x < placement.max_mm.x
                && points_mm[1].y == rect().max_mm.y)));
    }

    #[test]
    fn width_encoding_page_and_mark_limits_fail_explicitly() {
        let page = SheetPage::new(420.0, 297.0, vec![]).unwrap();
        let mut data = table();
        data.rows[0][0] = "W".repeat(50);
        assert!(
            append_schedule_table(page.clone(), rect(), &data)
                .unwrap_err()
                .to_string()
                .contains("column/heading overflow")
        );
        data.rows[0][0] = "Door 🚪".into();
        assert!(
            append_schedule_table(page.clone(), rect(), &data)
                .unwrap_err()
                .to_string()
                .contains("unsupported text U+1F6AA")
        );
        data = table();
        let mut outside = rect();
        outside.max_mm.x = 421.0;
        assert!(
            append_schedule_table(page.clone(), outside, &data)
                .unwrap_err()
                .to_string()
                .contains("page overflow")
        );
        let mark = PaperMark {
            clip: None,
            kind: PaperMarkKind::Text {
                baseline_mm: Point2::new(10.0, 10.0),
                text: "A".into(),
                size_mm: 2.5,
                color: PaperColor::BLACK,
            },
        };
        let full = SheetPage::new(420.0, 297.0, vec![mark; MAX_SHEET_MARKS]).unwrap();
        assert!(
            append_schedule_table(full, rect(), &data)
                .unwrap_err()
                .to_string()
                .contains("mark budget")
        );
    }
}
