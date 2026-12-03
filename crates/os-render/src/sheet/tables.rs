//! Fixed typography, single-rectangle tables. Every value must fit before marks are appended.
use super::*;

pub struct PaperTable {
    pub heading: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// Full-width lines following the instance grid.
    pub footer: Vec<String>,
}

const TEXT_MM: f64 = 2.5;
const TITLE_MM: f64 = 8.0;
const ROW_MM: f64 = 6.0;
const PAD_MM: f64 = 2.0;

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

struct TableLayout {
    size_mm: Point2,
    widths: Vec<f64>,
    grid_width: f64,
    marks_needed: usize,
}

fn table_layout(table: &PaperTable) -> Result<TableLayout> {
    ensure(
        !table.columns.is_empty() && table.columns.len() <= 8,
        "schedule column overflow: requires 1 to 8 columns",
    )?;
    let row_count = table.rows.len().saturating_add(table.footer.len());
    ensure(row_count <= 10_000, "schedule row budget exceeds 10000")?;
    ensure(
        table.rows.iter().all(|r| r.len() == table.columns.len()),
        "schedule row has mismatched column count",
    )?;
    let required_height = TITLE_MM + ROW_MM * (row_count + 1) as f64;
    ensure(
        !table.heading.trim().is_empty(),
        "schedule heading is empty",
    )?;
    let mut spanning_width = text_width(&table.heading, "heading")?;
    for (index, text) in table.footer.iter().enumerate() {
        spanning_width = spanning_width.max(text_width(text, &format!("footer {}", index + 1))?);
    }
    spanning_width += 2.0 * PAD_MM;
    let mut widths = Vec::with_capacity(table.columns.len());
    for (index, column) in table.columns.iter().enumerate() {
        let mut width = text_width(column, &format!("column {} heading", index + 1))?;
        for (row, cells) in table.rows.iter().enumerate() {
            width = width.max(text_width(
                &cells[index],
                &format!("row {} column {}", row + 1, index + 1),
            )?);
        }
        widths.push(width + 2.0 * PAD_MM);
    }
    let grid_width: f64 = widths.iter().sum();
    let marks_needed = 1
        + table.columns.len() * (table.rows.len() + 1)
        + row_count
        + table.footer.len()
        + 3
        + table.columns.len()
        + 1;
    ensure(
        marks_needed <= MAX_SHEET_MARKS,
        "schedule mark budget overflow",
    )?;
    Ok(TableLayout {
        size_mm: Point2::new(grid_width.max(spanning_width), required_height),
        widths,
        grid_width,
        marks_needed,
    })
}

/// Minimum paper size in millimetres for the checked title, rows and footer.
pub fn minimum_schedule_size(table: &PaperTable) -> Result<Point2> {
    Ok(table_layout(table)?.size_mm)
}

pub fn append_schedule_table(
    mut page: SheetPage,
    rect: PaperRect,
    table: &PaperTable,
) -> Result<SheetPage> {
    rect.validate()?;
    ensure(
        rect.max_mm.x <= page.width_mm && rect.max_mm.y <= page.height_mm,
        "schedule table page overflow",
    )?;
    let TableLayout {
        size_mm,
        mut widths,
        grid_width,
        marks_needed,
    } = table_layout(table)?;
    let row_count = table.rows.len() + table.footer.len();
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
    let mut label = |x, y, text: &str| -> Result<()> {
        if !text.is_empty() {
            push_page_text(
                &mut marks,
                Point2::new(x, y),
                text,
                TEXT_MM,
                PaperColor::BLACK,
            )?;
        }
        Ok(())
    };
    label(rect.min_mm.x + PAD_MM, rect.min_mm.y + 5.0, &table.heading)?;
    for (row, cells) in std::iter::once(&table.columns)
        .chain(table.rows.iter())
        .enumerate()
    {
        let mut x = rect.min_mm.x;
        for (index, cell) in cells.iter().enumerate() {
            label(
                x + PAD_MM,
                rect.min_mm.y + TITLE_MM + row as f64 * ROW_MM + 4.0,
                cell,
            )?;
            x += widths[index];
        }
    }
    let footer_top = rect.min_mm.y + TITLE_MM + (table.rows.len() + 1) as f64 * ROW_MM;
    for (row, text) in table.footer.iter().enumerate() {
        label(
            rect.min_mm.x + PAD_MM,
            footer_top + row as f64 * ROW_MM + 4.0,
            text,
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
    let mut x = rect.min_mm.x;
    for index in 0..=widths.len() {
        let (top, end) = if index == 0 || index == widths.len() {
            (rect.min_mm.y, bottom)
        } else {
            (rect.min_mm.y + TITLE_MM, footer_top)
        };
        marks.push(path_mark(
            vec![Point2::new(x, top), Point2::new(x, end)],
            false,
            stroke,
            None,
            None,
        ));
        if index < widths.len() {
            x += widths[index];
        }
    }
    page.marks.extend(marks);
    page.validate()?;
    Ok(page)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn table() -> PaperTable {
        PaperTable {
            heading: "Doors".into(),
            columns: vec!["Name".into()],
            rows: vec![vec!["D01".into()]],
            footer: vec![],
        }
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
