//! Bounded paper-space vector pages and a deliberately limited single-page PDF adapter.
//!
//! Coordinates are millimetres from the upper-left paper corner. PDF text uses the
//! standard Helvetica/WinAnsi font; this adapter does not embed fonts or claim a
//! production typography, pagination, hyperlink, or publishing workflow.
use crate::plan::{
    PlanAngularDimension, PlanContext, PlanDimensionItem, PlanDrawing, PlanFloorItem, PlanGrid,
    PlanItem, PlanLine, PlanRoomItem,
};
use os_core::{Error, Point2, Result, ensure};
use os_geometry::plan::{PlanCrop, PlanRole};

pub const MAX_SHEET_MARKS: usize = 100_000;
pub const MAX_SHEET_POINTS: usize = 1_000_000;
const MAX_PDF_BYTES: usize = 64 * 1024 * 1024;
const MM_TO_PT: f64 = 72.0 / 25.4;
mod annotations;
pub(crate) use annotations::annotation_graphics_in;
mod tables;
pub use annotations::{AnnotationGraphic, AnnotationKind, annotation_graphics};
pub use tables::{
    PaperTable, SchedulePage, append_schedule_table, minimum_schedule_size, schedule_height_mm,
    schedule_line_range, schedule_row_capacity, schedule_segment_ranges,
};

/// Owned view-plane reference geometry. Identity and source freshness remain
/// with the caller; these marks never enter host picking, snapping or editing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlanReferenceLine {
    pub room_separator: bool,
    pub start: Point2,
    pub end: Point2,
    pub role: PlanRole,
}

impl PlanReferenceLine {
    pub fn is_dashed(self) -> bool {
        self.room_separator || self.role == PlanRole::Overhead
    }
}

const PLAN_REFERENCE_COLOR: PaperColor = PaperColor {
    red: 122,
    green: 132,
    blue: 145,
};
const MAX_PLAN_REFERENCE_COORDINATE: f64 = 1_000_000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaperRect {
    pub min_mm: Point2,
    pub max_mm: Point2,
}

impl PaperRect {
    pub fn validate(self) -> Result<()> {
        ensure(
            self.min_mm.is_finite()
                && self.max_mm.is_finite()
                && self.min_mm.x >= 0.0
                && self.min_mm.y >= 0.0
                && self.max_mm.x > self.min_mm.x
                && self.max_mm.y > self.min_mm.y
                && self.max_mm.x <= 5_000.0
                && self.max_mm.y <= 5_000.0,
            "invalid paper rectangle",
        )
    }
    pub fn contains(self, point: Point2) -> bool {
        point.is_finite()
            && point.x >= self.min_mm.x
            && point.y >= self.min_mm.y
            && point.x <= self.max_mm.x
            && point.y <= self.max_mm.y
    }
}

/// A 2D drawing viewport mapping. `model_center_m` uses source-view plane
/// coordinates; source-world transforms are resolved by the drawing context.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaperViewport {
    pub center_mm: Point2,
    pub width_mm: f64,
    pub height_mm: f64,
    pub model_center_m: Point2,
    pub scale_denominator: f64,
}

impl PaperViewport {
    pub fn validate(self) -> Result<()> {
        ensure(
            self.center_mm.is_finite()
                && self.model_center_m.is_finite()
                && (10.0..=5_000.0).contains(&self.width_mm)
                && (10.0..=5_000.0).contains(&self.height_mm)
                && (0.001..=1_000_000.0).contains(&self.scale_denominator)
                && self.width_mm.is_finite()
                && self.height_mm.is_finite()
                && self.scale_denominator.is_finite(),
            "invalid sheet viewport mapping",
        )
    }
    pub fn paper_rect(self) -> Result<PaperRect> {
        self.validate()?;
        let rect = PaperRect {
            min_mm: Point2::new(
                self.center_mm.x - self.width_mm * 0.5,
                self.center_mm.y - self.height_mm * 0.5,
            ),
            max_mm: Point2::new(
                self.center_mm.x + self.width_mm * 0.5,
                self.center_mm.y + self.height_mm * 0.5,
            ),
        };
        rect.validate()?;
        Ok(rect)
    }
    /// Convert source-view-plane metres to paper millimetres at the persisted scale.
    pub fn model_to_paper(self, point_m: Point2) -> Result<Point2> {
        self.validate()?;
        ensure(point_m.is_finite(), "invalid sheet model coordinate")?;
        let millimetres_per_metre = 1_000.0 / self.scale_denominator;
        let point = Point2::new(
            self.center_mm.x + (point_m.x - self.model_center_m.x) * millimetres_per_metre,
            self.center_mm.y - (point_m.y - self.model_center_m.y) * millimetres_per_metre,
        );
        ensure(point.is_finite(), "sheet projection overflow")?;
        Ok(point)
    }
    /// The source-plane rectangle visible through this viewport.
    pub fn model_bounds(self) -> Result<os_geometry::plan::PlanCrop> {
        self.validate()?;
        let half_width = self.width_mm * self.scale_denominator / 2_000.0;
        let half_height = self.height_mm * self.scale_denominator / 2_000.0;
        let bounds = os_geometry::plan::PlanCrop {
            min: Point2::new(
                self.model_center_m.x - half_width,
                self.model_center_m.y - half_height,
            ),
            max: Point2::new(
                self.model_center_m.x + half_width,
                self.model_center_m.y + half_height,
            ),
        };
        bounds.validate()?;
        Ok(bounds)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaperColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl PaperColor {
    pub const BLACK: Self = Self {
        red: 0,
        green: 0,
        blue: 0,
    };
    pub const WHITE: Self = Self {
        red: 255,
        green: 255,
        blue: 255,
    };

    pub fn contrasting_text(self) -> Self {
        let [red, green, blue] = [self.red, self.green, self.blue].map(|channel| {
            let channel = f64::from(channel) / 255.0;
            if channel <= 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        });
        let luminance = 0.2126 * red + 0.7152 * green + 0.0722 * blue;
        if luminance >= 0.179 {
            Self::BLACK
        } else {
            Self::WHITE
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaperStroke {
    pub color: PaperColor,
    pub width_mm: f64,
    pub dashed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PaperMarkKind {
    Path {
        points_mm: Vec<Point2>,
        closed: bool,
        stroke: Option<PaperStroke>,
        fill: Option<PaperColor>,
    },
    Text {
        baseline_mm: Point2,
        text: String,
        size_mm: f64,
        color: PaperColor,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct PaperMark {
    /// When present, clip the mark to this page-space rectangle.
    pub clip: Option<PaperRect>,
    pub kind: PaperMarkKind,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SheetPage {
    pub width_mm: f64,
    pub height_mm: f64,
    marks: Vec<PaperMark>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaperSheetInfo<'a> {
    pub width_mm: f64,
    pub height_mm: f64,
    pub number: &'a str,
    pub name: &'a str,
}

impl PaperSheetInfo<'_> {
    /// Check the editable name and number against the fixed title block cells.
    pub fn validate_title_block(&self) -> Result<()> {
        ensure(
            self.name.chars().count() as f64 * 4.0 * 1.05 <= self.width_mm - 161.0,
            "sheet name overflows title block; shorten the sheet name",
        )?;
        ensure(
            self.number.chars().count() as f64 * 4.0 * 1.05 <= 125.0,
            "sheet number overflows title block; shorten the sheet number",
        )?;
        self.name
            .chars()
            .chain(self.number.chars())
            .try_for_each(|character| pdf_text_byte(character).map(|_| ()))
    }
}

impl SheetPage {
    pub fn new(width_mm: f64, height_mm: f64, marks: Vec<PaperMark>) -> Result<Self> {
        let page = Self {
            width_mm,
            height_mm,
            marks,
        };
        page.validate()?;
        Ok(page)
    }
    pub fn marks(&self) -> &[PaperMark] {
        &self.marks
    }
    pub fn validate(&self) -> Result<()> {
        ensure(
            self.width_mm.is_finite()
                && self.height_mm.is_finite()
                && (10.0..=5_000.0).contains(&self.width_mm)
                && (10.0..=5_000.0).contains(&self.height_mm)
                && self.marks.len() <= MAX_SHEET_MARKS,
            "invalid sheet page or mark count",
        )?;
        let page_bounds = PaperRect {
            min_mm: Point2::new(0.0, 0.0),
            max_mm: Point2::new(self.width_mm, self.height_mm),
        };
        let mut points = 0usize;
        let mut estimated_pdf_bytes = 1_024usize;
        for mark in &self.marks {
            if let Some(clip) = mark.clip {
                clip.validate()?;
                ensure(
                    clip.max_mm.x <= self.width_mm && clip.max_mm.y <= self.height_mm,
                    "sheet mark clip exceeds page",
                )?;
            }
            match &mark.kind {
                PaperMarkKind::Path {
                    points_mm,
                    closed,
                    stroke,
                    fill,
                } => {
                    points = points.saturating_add(points_mm.len());
                    estimated_pdf_bytes = estimated_pdf_bytes
                        .saturating_add(points_mm.len().saturating_mul(48))
                        .saturating_add(160);
                    ensure(
                        points_mm.len() >= if *closed { 3 } else { 2 }
                            && points_mm.len() <= MAX_SHEET_POINTS
                            && points_mm.iter().all(|p| {
                                p.is_finite()
                                    && p.x.abs() <= 1_000_000.0
                                    && p.y.abs() <= 1_000_000.0
                            })
                            && (stroke.is_some() || fill.is_some())
                            && stroke.is_none_or(|s| {
                                s.width_mm.is_finite() && (0.0..=100.0).contains(&s.width_mm)
                            }),
                        "invalid sheet path",
                    )?;
                    if *closed && fill.is_none() && stroke.is_none() {
                        return Err(Error::Invalid("empty sheet path style".into()));
                    }
                }
                PaperMarkKind::Text {
                    baseline_mm,
                    text,
                    size_mm,
                    ..
                } => {
                    estimated_pdf_bytes = estimated_pdf_bytes
                        .saturating_add(text.len().saturating_mul(2))
                        .saturating_add(160);
                    ensure(
                        baseline_mm.is_finite()
                            && baseline_mm.x.abs() <= 1_000_000.0
                            && baseline_mm.y.abs() <= 1_000_000.0
                            && !text.is_empty()
                            && text.len() <= 4096
                            && !text.chars().any(char::is_control)
                            && size_mm.is_finite()
                            && (0.1..=100.0).contains(size_mm),
                        "invalid sheet text",
                    )?;
                }
            }
            ensure(
                points <= MAX_SHEET_POINTS && estimated_pdf_bytes <= MAX_PDF_BYTES,
                "sheet exceeds vector output budget",
            )?;
        }
        ensure(page_bounds.max_mm.is_finite(), "invalid sheet page bounds")
    }

    /// Write a single vector PDF page using the PDF-standard Helvetica font.
    /// Non-WinAnsi text is rejected rather than silently transliterated.
    pub fn to_pdf(&self) -> Result<Vec<u8>> {
        Self::ordered_pdf(std::slice::from_ref(self))
    }

    /// A bounded, ordered vector document with one page tree and shared font.
    pub fn ordered_pdf(pages: &[Self]) -> Result<Vec<u8>> {
        ensure(
            !pages.is_empty() && pages.len() <= 100,
            "issue requires 1-100 pages",
        )?;
        let kids = (0..pages.len())
            .map(|i| format!("{} 0 R", 4 + i * 2))
            .collect::<Vec<_>>()
            .join(" ");
        let mut objects = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", pages.len()).into_bytes(),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
                .to_vec(),
        ];
        let mut total = 0usize;
        for (i, page) in pages.iter().enumerate() {
            page.validate()?;
            let content = page.content_stream()?;
            total = total.saturating_add(content.len());
            ensure(total <= MAX_PDF_BYTES, "issue PDF exceeds output limit")?;
            objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.6} {:.6}] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",page.width_mm * MM_TO_PT,page.height_mm * MM_TO_PT,5+i*2).into_bytes());
            let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
            stream.extend_from_slice(&content);
            stream.extend_from_slice(b"endstream");
            objects.push(stream);
        }
        let mut output = b"%PDF-1.4\n%OpenStructure\n".to_vec();
        let mut offsets = Vec::with_capacity(objects.len() + 1);
        offsets.push(0usize);
        for (index, object) in objects.iter().enumerate() {
            offsets.push(output.len());
            output.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
            output.extend_from_slice(object);
            output.extend_from_slice(b"\nendobj\n");
            ensure(
                output.len() <= MAX_PDF_BYTES,
                "sheet PDF exceeds output limit",
            )?;
        }
        let xref = output.len();
        output.extend_from_slice(format!("xref\n0 {}\n", offsets.len()).as_bytes());
        output.extend_from_slice(b"0000000000 65535 f \n");
        for offset in offsets.into_iter().skip(1) {
            ensure(
                offset <= 9_999_999_999,
                "sheet PDF offset exceeds xref limit",
            )?;
            output.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        output.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objects.len() + 1
            )
            .as_bytes(),
        );
        ensure(
            output.len() <= MAX_PDF_BYTES,
            "sheet PDF exceeds output limit",
        )?;
        Ok(output)
    }

    fn content_stream(&self) -> Result<Vec<u8>> {
        let mut content = Vec::new();
        content.extend_from_slice(b"q\n1 J\n1 j\n");
        for mark in &self.marks {
            if let Some(clip) = mark.clip {
                write_clip(&mut content, clip, self.height_mm);
            } else {
                content.extend_from_slice(b"q\n");
            }
            match &mark.kind {
                PaperMarkKind::Path {
                    points_mm,
                    closed,
                    stroke,
                    fill,
                } => write_path(
                    &mut content,
                    points_mm,
                    *closed,
                    *stroke,
                    *fill,
                    self.height_mm,
                ),
                PaperMarkKind::Text {
                    baseline_mm,
                    text,
                    size_mm,
                    color,
                } => write_text(
                    &mut content,
                    *baseline_mm,
                    text,
                    *size_mm,
                    *color,
                    self.height_mm,
                )?,
            }
            content.extend_from_slice(b"Q\n");
        }
        content.extend_from_slice(b"Q\n");
        Ok(content)
    }
}

/// Compose currently supported native 2D-view graphics into one paper viewport.
/// This deliberately uses the same checked `PlanDrawing` consumed by the editor;
/// stale or unresolved provider geometry is rejected instead of silently omitted.
pub fn compose_view_sheet(
    paper: PaperSheetInfo<'_>,
    viewport_title: &str,
    viewport: PaperViewport,
    context: PlanContext,
    drawing: &PlanDrawing,
) -> Result<SheetPage> {
    compose_sheet_views(paper, &[(viewport_title, viewport, context, drawing)])
}

/// Compose up to 64 checked drawings, with independent mappings and clips.
pub fn compose_sheet_views(
    paper: PaperSheetInfo<'_>,
    views: &[(&str, PaperViewport, PlanContext, &PlanDrawing)],
) -> Result<SheetPage> {
    compose_sheet_views_checked(paper, views, false)
}

/// Checks visible geometry before viewport clipping. Source crops remain intentional.
pub fn compose_issue_sheet_views(
    paper: PaperSheetInfo<'_>,
    views: &[(&str, PaperViewport, PlanContext, &PlanDrawing)],
) -> Result<SheetPage> {
    compose_sheet_views_checked(paper, views, true)
}

/// Compose checked host drawings with independently captured, paint-only
/// references, one slice per viewport. References share source cropping, paper
/// clipping and strict issue preflight with the host, and paint beneath it.
/// Caller must check linked-source freshness before supplying the owned lines.
pub fn compose_sheet_views_with_references(
    paper: PaperSheetInfo<'_>,
    views: &[(&str, PaperViewport, PlanContext, &PlanDrawing)],
    references: &[&[PlanReferenceLine]],
    strict: bool,
) -> Result<SheetPage> {
    compose_sheet_views_impl(paper, views, Some(references), strict)
}

fn compose_sheet_views_checked(
    paper: PaperSheetInfo<'_>,
    views: &[(&str, PaperViewport, PlanContext, &PlanDrawing)],
    strict: bool,
) -> Result<SheetPage> {
    compose_sheet_views_impl(paper, views, None, strict)
}

fn compose_sheet_views_impl(
    paper: PaperSheetInfo<'_>,
    views: &[(&str, PaperViewport, PlanContext, &PlanDrawing)],
    references: Option<&[&[PlanReferenceLine]]>,
    strict: bool,
) -> Result<SheetPage> {
    ensure(views.len() <= 64, "sheet supports up to 64 viewports")?;
    ensure(
        views
            .iter()
            .all(|(_, _, _, drawing)| !drawing.is_temporary()),
        "Temporary Hide/Isolate drawings cannot be placed on sheets. Refresh the saved view.",
    )?;
    if let Some(references) = references {
        ensure(
            references.len() == views.len(),
            "sheet reference slices must match viewports",
        )?;
        let count = references
            .iter()
            .fold(0usize, |count, lines| count.saturating_add(lines.len()));
        ensure(
            count <= MAX_SHEET_MARKS,
            "sheet reference line budget exceeded",
        )?;
        ensure(
            references
                .iter()
                .flat_map(|lines| lines.iter())
                .all(|line| {
                    [line.start, line.end].into_iter().all(|point| {
                        point.is_finite()
                            && point.x.abs() <= MAX_PLAN_REFERENCE_COORDINATE
                            && point.y.abs() <= MAX_PLAN_REFERENCE_COORDINATE
                    })
                }),
            "invalid or unbounded sheet reference line",
        )?;
    }
    let mut marks = Vec::new();
    if views.is_empty() {
        ensure(
            paper.height_mm > 56.0,
            "paper is too short for the title block",
        )?;
        paper.validate_title_block()?;
        append_title_block(&mut marks, paper)?;
    }
    for (index, (title, viewport, context, drawing)) in views.iter().enumerate() {
        let rect = viewport.paper_rect()?;
        if views.len() == 1 && !strict {
            // Preserve the original single-viewport renderer contract. The
            // reserved title-block layout applies to the new combined-sheet
            // composition; existing callers may intentionally use the full page.
            ensure(
                rect.max_mm.x <= paper.width_mm && rect.max_mm.y <= paper.height_mm,
                "sheet viewport lies outside paper",
            )?;
        } else {
            ensure(
                rect.min_mm.x >= 8.0
                    && rect.min_mm.y >= 8.0
                    && rect.max_mm.x <= paper.width_mm - 8.0
                    && rect.max_mm.y <= paper.height_mm - 48.0,
                "viewport overlaps paper frame or title block",
            )?;
        }
        for (_, other, _, _) in &views[..index] {
            let other = other.paper_rect()?;
            ensure(
                !(rect.min_mm.x < other.max_mm.x
                    && rect.max_mm.x > other.min_mm.x
                    && rect.min_mm.y < other.max_mm.y
                    && rect.max_mm.y > other.min_mm.y),
                "drawing viewports overlap",
            )?;
        }
        let page = compose_view_marks(
            paper,
            title,
            *viewport,
            *context,
            drawing,
            index,
            views.len(),
            strict,
            references.map_or(&[], |references| references[index]),
        )?;
        marks.extend(page.marks);
        ensure(marks.len() <= MAX_SHEET_MARKS, "sheet mark budget exceeded")?;
    }
    if strict {
        for mark in &marks {
            if matches!(mark.kind, PaperMarkKind::Text { .. }) {
                ensure_mark_fits(
                    mark,
                    mark.clip.unwrap_or(PaperRect {
                        min_mm: Point2::new(8.0, paper.height_mm - 48.0),
                        max_mm: Point2::new(paper.width_mm - 8.0, paper.height_mm - 8.0),
                    }),
                    mark.clip.is_some(),
                )?;
            }
        }
    }
    SheetPage::new(paper.width_mm, paper.height_mm, marks)
}

fn append_title_block(marks: &mut Vec<PaperMark>, paper: PaperSheetInfo<'_>) -> Result<()> {
    let frame = PaperRect {
        min_mm: Point2::new(8.0, 8.0),
        max_mm: Point2::new(paper.width_mm - 8.0, paper.height_mm - 8.0),
    };
    marks.push(path_mark(
        vec![
            frame.min_mm,
            Point2::new(frame.max_mm.x, frame.min_mm.y),
            frame.max_mm,
            Point2::new(frame.min_mm.x, frame.max_mm.y),
        ],
        true,
        Some(PaperStroke {
            color: PaperColor::BLACK,
            width_mm: 0.25,
            dashed: false,
        }),
        None,
        None,
    ));
    marks.push(path_mark(
        vec![
            Point2::new(frame.min_mm.x, paper.height_mm - 48.0),
            Point2::new(frame.max_mm.x, paper.height_mm - 48.0),
        ],
        false,
        Some(PaperStroke {
            color: PaperColor::BLACK,
            width_mm: 0.25,
            dashed: false,
        }),
        None,
        None,
    ));
    marks.push(path_mark(
        vec![
            Point2::new(paper.width_mm - 145.0, paper.height_mm - 48.0),
            Point2::new(paper.width_mm - 145.0, frame.max_mm.y),
        ],
        false,
        Some(PaperStroke {
            color: PaperColor::BLACK,
            width_mm: 0.18,
            dashed: false,
        }),
        None,
        None,
    ));
    push_page_text(
        marks,
        Point2::new(frame.min_mm.x + 4.0, paper.height_mm - 30.0),
        paper.name,
        4.0,
        PaperColor::BLACK,
    )?;
    push_page_text(
        marks,
        Point2::new(paper.width_mm - 137.0, paper.height_mm - 30.0),
        paper.number,
        4.0,
        PaperColor::BLACK,
    )?;
    Ok(())
}

fn ensure_mark_fits(mark: &PaperMark, rect: PaperRect, text_clip: bool) -> Result<()> {
    let fits = match &mark.kind {
        PaperMarkKind::Path {
            points_mm, stroke, ..
        } => {
            let half = stroke.as_ref().map_or(0.0, |s| s.width_mm / 2.0);
            points_mm.iter().all(|p| {
                rect.contains(Point2::new(p.x - half, p.y - half))
                    && rect.contains(Point2::new(p.x + half, p.y + half))
            })
        }
        PaperMarkKind::Text {
            baseline_mm,
            text,
            size_mm,
            ..
        } => {
            // Reserve a conservative extent in the viewport and title block.
            // Inside a bounded label, check its actual Helvetica glyph advances.
            let width = if text_clip {
                tables::helvetica_advance_mm(text, *size_mm)
            } else {
                text.chars().count() as f64 * size_mm * 1.05
            };
            rect.contains(Point2::new(baseline_mm.x, baseline_mm.y - size_mm))
                && rect.contains(Point2::new(
                    baseline_mm.x + width,
                    baseline_mm.y + size_mm * 0.5,
                ))
        }
    };
    ensure(
        fits,
        "issue blocked: drawing or text clips/overflows its allocated paper area",
    )
}

#[allow(clippy::too_many_arguments)]
fn compose_view_marks(
    paper: PaperSheetInfo<'_>,
    viewport_title: &str,
    viewport: PaperViewport,
    context: PlanContext,
    drawing: &PlanDrawing,
    index: usize,
    count: usize,
    strict: bool,
    references: &[PlanReferenceLine],
) -> Result<SheetPage> {
    ensure(
        !paper.number.trim().is_empty()
            && paper.number.len() <= 64
            && !paper.number.chars().any(char::is_control)
            && !paper.name.trim().is_empty()
            && paper.name.len() <= 256
            && !paper.name.chars().any(char::is_control)
            && !viewport_title.trim().is_empty()
            && viewport_title.len() <= 256
            && !viewport_title.chars().any(char::is_control),
        "invalid sheet title-block text",
    )?;
    let viewport_rect = viewport.paper_rect()?;
    ensure(
        viewport_rect.max_mm.x <= paper.width_mm && viewport_rect.max_mm.y <= paper.height_mm,
        "sheet viewport lies outside paper",
    )?;
    let unavailable = drawing.unavailable(context)?;
    ensure(
        unavailable.is_empty(),
        format!(
            "sheet export blocked: {} view element(s) have unavailable graphics",
            unavailable.len()
        ),
    )?;
    let model_bounds = if strict {
        Some(context.crop.unwrap_or(PlanCrop {
            min: Point2::new(-1e9, -1e9),
            max: Point2::new(1e9, 1e9),
        }))
    } else {
        intersect_crop(context.crop, Some(viewport.model_bounds()?))
    };
    let mut marks = Vec::new();
    let clip = Some(viewport_rect);
    if let Some(bounds) = model_bounds {
        let section_references = drawing.section_reference_lines(context)?;
        for line in references.iter().chain(
            section_references
                .iter()
                .filter(|line| line.role == PlanRole::Projected),
        ) {
            append_reference_line(&mut marks, *line, bounds, viewport, clip)?;
        }
        let viewport_color = PaperColor::BLACK;
        if drawing.is_section_drawing() {
            for line in drawing
                .provider_lines(context)?
                .iter()
                .filter(|l| l.role != PlanRole::Cut)
            {
                append_line(
                    &mut marks,
                    line,
                    bounds,
                    viewport,
                    clip,
                    drawing.line_appearance(context, line)?,
                )?;
            }
        }
        for fill in drawing.section_fills(context)? {
            let points = crate::plan::clip_section_polygon(&fill.points, Some(bounds))?;
            if points.is_empty() {
                continue;
            }
            ensure(marks.len() < MAX_SHEET_MARKS, "sheet mark budget exceeded")?;
            let [red, green, blue] = drawing
                .surface_color(fill.surface)
                .unwrap_or([232, 232, 232]);
            marks.push(path_mark(
                points
                    .into_iter()
                    .map(|point| viewport.model_to_paper(point))
                    .collect::<Result<Vec<_>>>()?,
                true,
                None,
                Some(PaperColor { red, green, blue }),
                clip,
            ));
        }
        for hatch in drawing.section_hatches(context)? {
            if let Some((a, b)) = clip_segment(hatch.start, hatch.end, bounds) {
                ensure(marks.len() < MAX_SHEET_MARKS, "sheet mark budget exceeded")?;
                marks.push(path_mark(
                    vec![viewport.model_to_paper(a)?, viewport.model_to_paper(b)?],
                    false,
                    Some(PaperStroke {
                        color: PaperColor::BLACK,
                        width_mm: crate::plan::SECTION_HATCH_WEIGHT_MM,
                        dashed: false,
                    }),
                    None,
                    clip,
                ));
            }
        }
        for line in section_references
            .iter()
            .filter(|line| line.role == PlanRole::Cut)
        {
            append_reference_line(&mut marks, *line, bounds, viewport, clip)?;
        }
        // Plan slabs have opaque paper fills. Paint them beneath wall cuts,
        // grids and opening symbols, as in the native plan canvas.
        for floor in drawing.floors(context)? {
            append_floor(
                &mut marks,
                floor,
                bounds,
                viewport,
                clip,
                drawing.appearance(context, floor.entity, floor.role)?,
            )?;
        }
        for ceiling in drawing.ceilings(context)? {
            append_floor(
                &mut marks,
                ceiling,
                bounds,
                viewport,
                clip,
                drawing.appearance(context, ceiling.entity, ceiling.role)?,
            )?;
        }
        // A coordination underlay shows through the active slab but stays
        // behind host cuts, opening graphics and annotation.
        for line in drawing.underlay(context)? {
            append_reference_line(&mut marks, *line, bounds, viewport, clip)?;
        }
        for item in drawing
            .items(context)?
            .iter()
            .chain(drawing.columns(context)?)
            .chain(drawing.casework(context)?)
        {
            append_item(
                &mut marks,
                item,
                bounds,
                viewport,
                clip,
                drawing.appearance(context, item.entity, item.footprint.role)?,
                drawing.surface_color(item.surface),
            )?;
        }
        for grid in drawing.grids(context)? {
            append_grid(&mut marks, grid, bounds, viewport, clip)?;
        }
        for line in drawing.provider_lines(context)? {
            if drawing.is_section_drawing() && line.role != PlanRole::Cut {
                continue;
            }
            append_line(
                &mut marks,
                line,
                bounds,
                viewport,
                clip,
                drawing
                    .is_native_line(line.entity)
                    .then(|| drawing.line_appearance(context, line))
                    .transpose()?
                    .flatten(),
            )?;
        }
        let tagged_areas: std::collections::BTreeSet<_> = drawing
            .room_tags(context)?
            .iter()
            .filter(|tag| {
                tag.shows_area && tag.diagnostic.is_none() && bounds_contains(bounds, tag.anchor)
            })
            .map(|tag| tag.room)
            .collect();
        for room in drawing.rooms(context)? {
            append_room(
                &mut marks,
                room,
                (!tagged_areas.contains(&room.entity)).then_some(drawing.project_units),
                bounds,
                viewport,
                clip,
                drawing.appearance(context, room.entity, PlanRole::Projected)?,
            )?;
        }
        for line in drawing.room_separation_lines(context)? {
            if let Some((start, end)) = clip_segment(line.start, line.end, bounds) {
                let stroke = drawing
                    .appearance(context, line.entity, PlanRole::Projected)?
                    .map(paper_stroke)
                    .unwrap_or(PaperStroke {
                        color: PaperColor::BLACK,
                        width_mm: crate::plan::ROOM_SEPARATOR_WEIGHT_MM,
                        dashed: false,
                    });
                push_line(&mut marks, start, end, stroke, viewport, clip)?;
            }
        }
        for tag in drawing.room_tags(context)? {
            // Other annotation adapters below use the same checked context.
            if bounds_contains(bounds, tag.anchor) {
                push_text(
                    &mut marks,
                    tag.anchor,
                    &tag.label,
                    2.5,
                    viewport,
                    clip,
                    viewport_color,
                )?;
            }
        }
        for note in drawing
            .text_notes(context)?
            .iter()
            .filter(|_| context.annotation_crop.is_none())
        {
            let layout = note.layout(viewport.scale_denominator)?;
            let a = viewport.model_to_paper(Point2::new(bounds.min.x, bounds.max.y))?;
            let b = viewport.model_to_paper(Point2::new(bounds.max.x, bounds.min.y))?;
            let note_rect = PaperRect {
                min_mm: Point2::new(
                    a.x.max(viewport_rect.min_mm.x),
                    a.y.max(viewport_rect.min_mm.y),
                ),
                max_mm: Point2::new(
                    b.x.min(viewport_rect.max_mm.x),
                    b.y.min(viewport_rect.max_mm.y),
                ),
            };
            if note_rect.min_mm.x >= note_rect.max_mm.x || note_rect.min_mm.y >= note_rect.max_mm.y
            {
                continue;
            }
            let note_clip = Some(note_rect);
            let cell = note.parameters.text_height_mm * viewport.scale_denominator / 1000.;
            for (anchor, character) in layout.glyphs {
                if anchor.x + cell < bounds.min.x
                    || anchor.x > bounds.max.x
                    || anchor.y + cell < bounds.min.y
                    || anchor.y > bounds.max.y
                {
                    continue;
                }
                marks.push(PaperMark {
                    clip: note_clip,
                    kind: PaperMarkKind::Text {
                        baseline_mm: viewport.model_to_paper(anchor)?,
                        text: character.to_string(),
                        size_mm: note.parameters.text_height_mm,
                        color: PaperColor::BLACK,
                    },
                });
            }
            for (a, b) in layout.leader {
                if let Some((a, b)) = clip_segment(a, b, bounds) {
                    push_line(
                        &mut marks,
                        a,
                        b,
                        PaperStroke {
                            color: PaperColor::BLACK,
                            width_mm: 0.25,
                            dashed: false,
                        },
                        viewport,
                        note_clip,
                    )?;
                }
            }
        }
        for callout in drawing.callouts(context)? {
            let corners = callout.corners();
            for i in 0..4 {
                if let Some((a, b)) = clip_segment(corners[i], corners[(i + 1) % 4], bounds) {
                    push_line(
                        &mut marks,
                        a,
                        b,
                        PaperStroke {
                            color: PaperColor::BLACK,
                            width_mm: 0.25,
                            dashed: true,
                        },
                        viewport,
                        clip,
                    )?;
                }
            }
            if bounds_contains(bounds, callout.anchor()) {
                push_text(
                    &mut marks,
                    callout.anchor(),
                    &callout.label,
                    2.5,
                    viewport,
                    clip,
                    viewport_color,
                )?;
            }
        }
        for tag in drawing
            .opening_tags(context)?
            .iter()
            .filter(|_| context.annotation_crop.is_none())
        {
            append_opening_tag(&mut marks, tag, bounds, viewport)?;
        }
        for dimension in drawing
            .dimensions(context)?
            .iter()
            .filter(|_| context.annotation_crop.is_none())
        {
            append_dimension(
                &mut marks,
                dimension,
                bounds,
                viewport,
                clip,
                drawing.project_units,
            )?;
        }
        for dimension in drawing
            .angular_dimensions(context)?
            .iter()
            .filter(|_| context.annotation_crop.is_none())
        {
            append_angular_dimension(&mut marks, dimension, context, bounds, viewport, clip)?;
        }
        for dimension in drawing
            .arc_length_dimensions(context)?
            .iter()
            .filter(|_| context.annotation_crop.is_none())
        {
            append_arc_length_dimension(
                &mut marks,
                dimension,
                context,
                bounds,
                viewport,
                clip,
                drawing.project_units,
            )?;
        }
        for line in drawing
            .detail_lines(context)?
            .iter()
            .filter(|_| context.annotation_crop.is_none())
        {
            if let Some((start, end)) = clip_segment(line.start, line.end, bounds) {
                push_line(
                    &mut marks,
                    start,
                    end,
                    PaperStroke {
                        color: PaperColor::BLACK,
                        width_mm: crate::plan::DETAIL_LINE_WEIGHT_MM,
                        dashed: false,
                    },
                    viewport,
                    clip,
                )?;
            }
        }
    }
    if let Some(bounds) = context.annotation_crop {
        let bounds = if strict {
            Some(bounds)
        } else {
            intersect_crop(Some(bounds), Some(viewport.model_bounds()?))
        };
        if let Some(bounds) = bounds {
            for graphic in annotation_graphics(context, drawing, viewport, bounds)? {
                marks.extend(graphic.marks);
            }
        }
    }
    // Larger layouts own their captions inside each viewport, not in an
    // unbounded horizontal row in the page title block. Reserve a 7 mm footer
    // without changing the viewport's model mapping or persisted frame.
    let caption = (count > 2).then_some(PaperRect {
        min_mm: Point2::new(viewport_rect.min_mm.x, viewport_rect.max_mm.y - 7.0),
        max_mm: viewport_rect.max_mm,
    });
    if strict {
        let content = PaperRect {
            min_mm: viewport_rect.min_mm,
            max_mm: Point2::new(
                viewport_rect.max_mm.x,
                viewport_rect.max_mm.y - if count > 2 { 7.0 } else { 0.0 },
            ),
        };
        for mark in &marks {
            ensure_mark_fits(mark, content, false)?;
        }
    }
    if strict || caption.is_some() {
        // The strict source bounds may cover the whole model. Only bound
        // the paint clips after testing the original marks for overflow.
        let content = PaperRect {
            max_mm: Point2::new(
                viewport_rect.max_mm.x,
                caption.map_or(viewport_rect.max_mm.y, |c| c.min_mm.y),
            ),
            ..viewport_rect
        };
        marks.retain_mut(|mark| {
            let original = mark.clip.unwrap_or(viewport_rect);
            let clip = PaperRect {
                min_mm: Point2::new(
                    original.min_mm.x.max(content.min_mm.x),
                    original.min_mm.y.max(content.min_mm.y),
                ),
                max_mm: Point2::new(
                    original.max_mm.x.min(content.max_mm.x),
                    original.max_mm.y.min(content.max_mm.y),
                ),
            };
            mark.clip = Some(clip);
            clip.min_mm.x < clip.max_mm.x && clip.min_mm.y < clip.max_mm.y
        });
    }
    let geometry_count = marks.len();
    if index == 0 {
        if count > 2 || strict {
            paper.validate_title_block()?;
        }
        append_title_block(&mut marks, paper)?;
        // Put the single page frame/title block before the first viewport.
        marks.rotate_left(geometry_count);
    }
    let title = format!("{viewport_title} - 1:{}", viewport.scale_denominator);
    if count > 1 {
        ensure(
            title.chars().count() as f64 * 2.5 * 1.05
                <= caption.map_or(190.0, |r| r.max_mm.x - r.min_mm.x - 4.0),
            "viewport title overflow; shorten source name or title",
        )?;
    }
    push_page_text(
        &mut marks,
        caption.map_or(
            Point2::new(12.0 + index as f64 * 200.0, paper.height_mm - 39.0),
            |r| Point2::new(r.min_mm.x + 2.0, r.max_mm.y - 2.0),
        ),
        &title,
        2.5,
        PaperColor::BLACK,
    )?;
    if let Some(caption) = caption {
        marks.last_mut().expect("viewport caption").clip = Some(caption);
    }
    let viewport_frame = [
        viewport_rect.min_mm,
        Point2::new(viewport_rect.max_mm.x, viewport_rect.min_mm.y),
        viewport_rect.max_mm,
        Point2::new(viewport_rect.min_mm.x, viewport_rect.max_mm.y),
    ];
    marks.push(path_mark(
        viewport_frame.to_vec(),
        true,
        Some(PaperStroke {
            color: PaperColor {
                red: 128,
                green: 128,
                blue: 128,
            },
            width_mm: 0.15,
            dashed: false,
        }),
        None,
        None,
    ));
    SheetPage::new(paper.width_mm, paper.height_mm, marks)
}

fn intersect_crop(first: Option<PlanCrop>, second: Option<PlanCrop>) -> Option<PlanCrop> {
    match (first, second) {
        (Some(a), Some(b)) => {
            let crop = PlanCrop {
                min: Point2::new(a.min.x.max(b.min.x), a.min.y.max(b.min.y)),
                max: Point2::new(a.max.x.min(b.max.x), a.max.y.min(b.max.y)),
            };
            (crop.min.x < crop.max.x && crop.min.y < crop.max.y).then_some(crop)
        }
        (Some(crop), None) | (None, Some(crop)) => Some(crop),
        (None, None) => None,
    }
}

/// Half width in paper millimetres for layout and leader termination.
/// Annotation-cropped plans use the outlined annotation box.
pub fn opening_tag_half_width_mm(label: &str, annotation_crop: bool) -> f64 {
    if annotation_crop {
        (label.len() as f64 * 1.25 + 1.).max(5.)
    } else {
        let advance = tables::helvetica_advance_mm(label, 2.5);
        (advance * 0.55 + 0.6).clamp(5., 160. * 2.5 / 12.)
    }
}

/// Opening tags have an explicit centered paper label box. The baseline is
/// inset in that box and text is clipped to it, so neither PDF nor sheet preview
/// can paint text across the leader. This does not alter other sheet text.
fn append_opening_tag(
    marks: &mut Vec<PaperMark>,
    tag: &crate::plan::PlanOpeningTag,
    bounds: PlanCrop,
    viewport: PaperViewport,
) -> Result<()> {
    if !bounds_contains(bounds, tag.anchor) {
        return Ok(());
    }
    let center = viewport.model_to_paper(tag.anchor)?;
    let size = 2.5;
    // A leader touches the printed label, even for narrow letters. Keep
    // the original minimum and maximum badge widths in paper millimetres.
    let half = opening_tag_half_width_mm(&tag.label, false);
    let crop_min = viewport.model_to_paper(Point2::new(bounds.min.x, bounds.max.y))?;
    let crop_max = viewport.model_to_paper(Point2::new(bounds.max.x, bounds.min.y))?;
    let label = PaperRect {
        min_mm: Point2::new(
            (center.x - half).max(crop_min.x),
            (center.y - size).max(crop_min.y),
        ),
        max_mm: Point2::new(
            (center.x + half).min(crop_max.x),
            (center.y + size).min(crop_max.y),
        ),
    };
    let crop = PlanCrop {
        min: crop_min,
        max: crop_max,
    };
    if let Some(source) = tag.leader_source {
        for (a, b) in tag
            .leader_path(
                viewport.model_to_paper(source)?,
                [label.min_mm, label.max_mm],
                0.1,
            )
            .into_iter()
            .flatten()
            .filter_map(|(a, b)| clip_segment(a, b, crop))
            .filter(|(a, b)| a.distance(*b) > 1e-9)
        {
            marks.push(path_mark(
                vec![a, b],
                false,
                Some(PaperStroke {
                    color: PaperColor::BLACK,
                    width_mm: 0.18,
                    dashed: false,
                }),
                None,
                Some(PaperRect {
                    min_mm: crop_min,
                    max_mm: crop_max,
                }),
            ));
        }
    }
    // Padding protects text from the leader stroke, including font descenders.
    let pad = 0.5_f64
        .min((label.max_mm.x - label.min_mm.x) * 0.25)
        .min((label.max_mm.y - label.min_mm.y) * 0.25);
    marks.push(PaperMark {
        clip: Some(PaperRect {
            min_mm: Point2::new(label.min_mm.x + pad, label.min_mm.y + pad),
            max_mm: Point2::new(label.max_mm.x - pad, label.max_mm.y - pad),
        }),
        kind: PaperMarkKind::Text {
            baseline_mm: Point2::new(
                label.min_mm.x + pad,
                (label.min_mm.y + label.max_mm.y) * 0.5 + size * 0.3,
            ),
            text: tag.label.clone(),
            size_mm: size,
            color: PaperColor::BLACK,
        },
    });
    Ok(())
}

fn bounds_contains(bounds: PlanCrop, point: Point2) -> bool {
    point.x >= bounds.min.x
        && point.x <= bounds.max.x
        && point.y >= bounds.min.y
        && point.y <= bounds.max.y
}

fn clip_segment(start: Point2, end: Point2, bounds: PlanCrop) -> Option<(Point2, Point2)> {
    if !start.is_finite() || !end.is_finite() {
        return None;
    }
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let mut enter: f64 = 0.0;
    let mut leave: f64 = 1.0;
    for (p, q) in [
        (-dx, start.x - bounds.min.x),
        (dx, bounds.max.x - start.x),
        (-dy, start.y - bounds.min.y),
        (dy, bounds.max.y - start.y),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                enter = enter.max(t);
            } else {
                leave = leave.min(t);
            }
            if enter > leave {
                return None;
            }
        }
    }
    Some((
        Point2::new(start.x + dx * enter, start.y + dy * enter),
        Point2::new(start.x + dx * leave, start.y + dy * leave),
    ))
}

fn clip_polygon(points: &[Point2], bounds: PlanCrop) -> Vec<Point2> {
    let mut output = points.to_vec();
    for edge in 0..4 {
        let input = std::mem::take(&mut output);
        if input.is_empty() {
            break;
        }
        let inside = |point: Point2| match edge {
            0 => point.x >= bounds.min.x,
            1 => point.x <= bounds.max.x,
            2 => point.y >= bounds.min.y,
            _ => point.y <= bounds.max.y,
        };
        let intersect = |a: Point2, b: Point2| match edge {
            0 | 1 => {
                let x = if edge == 0 {
                    bounds.min.x
                } else {
                    bounds.max.x
                };
                let t = (x - a.x) / (b.x - a.x);
                Point2::new(x, a.y + t * (b.y - a.y))
            }
            2 | 3 => {
                let y = if edge == 2 {
                    bounds.min.y
                } else {
                    bounds.max.y
                };
                let t = (y - a.y) / (b.y - a.y);
                Point2::new(a.x + t * (b.x - a.x), y)
            }
            _ => unreachable!(),
        };
        let mut previous = *input.last().expect("nonempty polygon");
        for current in input {
            let previous_inside = inside(previous);
            let current_inside = inside(current);
            match (previous_inside, current_inside) {
                (true, true) => output.push(current),
                (true, false) => output.push(intersect(previous, current)),
                (false, true) => {
                    output.push(intersect(previous, current));
                    output.push(current);
                }
                (false, false) => {}
            }
            previous = current;
        }
    }
    output
}

fn append_reference_line(
    marks: &mut Vec<PaperMark>,
    line: PlanReferenceLine,
    bounds: PlanCrop,
    viewport: PaperViewport,
    clip: Option<PaperRect>,
) -> Result<()> {
    if let Some((start, end)) = clip_segment(line.start, line.end, bounds) {
        ensure(marks.len() < MAX_SHEET_MARKS, "sheet mark budget exceeded")?;
        let stroke = PaperStroke {
            color: PLAN_REFERENCE_COLOR,
            dashed: line.is_dashed(),
            ..style_for_role(line.role)
        };
        push_line(marks, start, end, stroke, viewport, clip)?;
    }
    Ok(())
}

fn style_for_role(role: PlanRole) -> PaperStroke {
    PaperStroke {
        color: match role {
            PlanRole::Depth => PaperColor {
                red: 128,
                green: 128,
                blue: 128,
            },
            _ => PaperColor::BLACK,
        },
        width_mm: match role {
            PlanRole::Cut => 0.35,
            PlanRole::Projected => 0.18,
            PlanRole::Overhead => 0.18,
            PlanRole::Depth => 0.12,
        },
        dashed: role == PlanRole::Overhead,
    }
}

fn paper_stroke(stroke: crate::plan::PlanStroke) -> PaperStroke {
    PaperStroke {
        color: PaperColor {
            red: stroke.color[0],
            green: stroke.color[1],
            blue: stroke.color[2],
        },
        width_mm: stroke.weight_mm,
        dashed: stroke.dashed,
    }
}

fn path_mark(
    points_mm: Vec<Point2>,
    closed: bool,
    stroke: Option<PaperStroke>,
    fill: Option<PaperColor>,
    clip: Option<PaperRect>,
) -> PaperMark {
    PaperMark {
        clip,
        kind: PaperMarkKind::Path {
            points_mm,
            closed,
            stroke,
            fill,
        },
    }
}

fn push_line(
    marks: &mut Vec<PaperMark>,
    start: Point2,
    end: Point2,
    stroke: PaperStroke,
    viewport: PaperViewport,
    clip: Option<PaperRect>,
) -> Result<()> {
    let start = viewport.model_to_paper(start)?;
    let end = viewport.model_to_paper(end)?;
    if clip.is_none_or(|rect| rect.contains(start) || rect.contains(end)) {
        marks.push(path_mark(vec![start, end], false, Some(stroke), None, clip));
    } else if let Some(rect) = clip
        && (start.x.min(end.x) <= rect.max_mm.x
            && start.x.max(end.x) >= rect.min_mm.x
            && start.y.min(end.y) <= rect.max_mm.y
            && start.y.max(end.y) >= rect.min_mm.y)
    {
        marks.push(path_mark(vec![start, end], false, Some(stroke), None, clip));
    }
    Ok(())
}

fn push_text(
    marks: &mut Vec<PaperMark>,
    anchor_m: Point2,
    text: &str,
    size_mm: f64,
    viewport: PaperViewport,
    clip: Option<PaperRect>,
    color: PaperColor,
) -> Result<()> {
    let baseline_mm = viewport.model_to_paper(anchor_m)?;
    if clip.is_none_or(|rect| rect.contains(baseline_mm)) {
        marks.push(PaperMark {
            clip,
            kind: PaperMarkKind::Text {
                baseline_mm,
                text: text.to_owned(),
                size_mm,
                color,
            },
        });
    }
    Ok(())
}

fn append_item(
    marks: &mut Vec<PaperMark>,
    item: &PlanItem,
    bounds: PlanCrop,
    viewport: PaperViewport,
    clip: Option<PaperRect>,
    appearance: Option<crate::plan::PlanStroke>,
    surface_color: Option<[u8; 3]>,
) -> Result<()> {
    let polygon = clip_polygon(item.footprint.vertices(), bounds);
    if polygon.len() < 3 {
        return Ok(());
    }
    let points_mm = polygon
        .into_iter()
        .map(|point| viewport.model_to_paper(point))
        .collect::<Result<Vec<_>>>()?;
    let [red, green, blue] = surface_color.unwrap_or([232, 232, 232]);
    let fill = (item.footprint.role == PlanRole::Cut).then_some(PaperColor { red, green, blue });
    if let Some(style) = appearance {
        if fill.is_some() {
            marks.push(path_mark(points_mm, true, None, fill, clip));
        }
        for (start, end) in item.outline() {
            if let Some((start, end)) = clip_segment(start, end, bounds) {
                push_line(marks, start, end, paper_stroke(style), viewport, clip)?;
            }
        }
        return Ok(());
    }
    marks.push(path_mark(
        points_mm,
        true,
        item.hidden_edges
            .is_empty()
            .then(|| style_for_role(item.footprint.role)),
        fill,
        clip,
    ));
    if !item.hidden_edges.is_empty() {
        for (a, b) in item.outline() {
            if let Some((a, b)) = clip_segment(a, b, bounds) {
                push_line(
                    marks,
                    a,
                    b,
                    style_for_role(item.footprint.role),
                    viewport,
                    clip,
                )?;
            }
        }
    }
    Ok(())
}

fn append_grid(
    marks: &mut Vec<PaperMark>,
    grid: &PlanGrid,
    bounds: PlanCrop,
    viewport: PaperViewport,
    clip: Option<PaperRect>,
) -> Result<()> {
    if let Some((start, end)) = clip_segment(grid.start, grid.end, bounds) {
        let stroke = PaperStroke {
            color: PaperColor {
                red: 90,
                green: 90,
                blue: 90,
            },
            width_mm: 0.18,
            dashed: false,
        };
        push_line(marks, start, end, stroke, viewport, clip)?;
        push_text(marks, start, &grid.name, 2.2, viewport, clip, stroke.color)?;
        push_text(marks, end, &grid.name, 2.2, viewport, clip, stroke.color)?;
    }
    Ok(())
}

fn append_line(
    marks: &mut Vec<PaperMark>,
    line: &PlanLine,
    bounds: PlanCrop,
    viewport: PaperViewport,
    clip: Option<PaperRect>,
    appearance: Option<crate::plan::PlanStroke>,
) -> Result<()> {
    if let Some((start, end)) = clip_segment(line.start, line.end, bounds) {
        push_line(
            marks,
            start,
            end,
            appearance.map_or_else(|| style_for_role(line.role), paper_stroke),
            viewport,
            clip,
        )?;
    }
    Ok(())
}

fn append_floor(
    marks: &mut Vec<PaperMark>,
    floor: &PlanFloorItem,
    bounds: PlanCrop,
    viewport: PaperViewport,
    clip: Option<PaperRect>,
    appearance: Option<crate::plan::PlanStroke>,
) -> Result<()> {
    let fill = PaperColor {
        red: 245,
        green: 245,
        blue: 245,
    };
    if floor.role != PlanRole::Overhead {
        for triangle in &floor.triangles {
            let points = triangle.map(|index| floor.vertices[index as usize]);
            let clipped = clip_polygon(&points, bounds);
            if clipped.len() >= 3 {
                marks.push(path_mark(
                    clipped
                        .into_iter()
                        .map(|point| viewport.model_to_paper(point))
                        .collect::<Result<Vec<_>>>()?,
                    true,
                    None,
                    Some(fill),
                    clip,
                ));
            }
        }
    }
    let stroke = appearance.map_or(
        PaperStroke {
            color: PaperColor {
                red: 100,
                green: 100,
                blue: 100,
            },
            width_mm: 0.15,
            dashed: false,
        },
        paper_stroke,
    );
    let rings = std::iter::once(&floor.boundary).chain(floor.holes.iter());
    if appearance.is_some() && rings.clone().all(|ring| boundary_inside_crop(bounds, ring)) {
        for ring in rings {
            let points = ring
                .iter()
                .map(|point| viewport.model_to_paper(*point))
                .collect::<Result<Vec<_>>>()?;
            marks.push(path_mark(points, true, Some(stroke), None, clip));
        }
        return Ok(());
    }
    for ring in rings {
        for (start, end) in ring
            .iter()
            .copied()
            .zip(ring.iter().copied().cycle().skip(1))
            .take(ring.len())
        {
            if let Some((a, b)) = clip_segment(start, end, bounds) {
                push_line(marks, a, b, stroke, viewport, clip)?;
            }
        }
    }
    Ok(())
}

fn boundary_inside_crop(bounds: PlanCrop, boundary: &[Point2]) -> bool {
    boundary.iter().all(|p| {
        p.x >= bounds.min.x && p.x <= bounds.max.x && p.y >= bounds.min.y && p.y <= bounds.max.y
    })
}

fn append_room(
    marks: &mut Vec<PaperMark>,
    room: &PlanRoomItem,
    seed_units: Option<crate::plan::LengthDisplay>,
    bounds: PlanCrop,
    viewport: PaperViewport,
    clip: Option<PaperRect>,
    appearance: Option<crate::plan::PlanStroke>,
) -> Result<()> {
    let stroke = appearance.map(paper_stroke).unwrap_or(PaperStroke {
        color: PaperColor {
            red: 110,
            green: 110,
            blue: 110,
        },
        width_mm: 0.15,
        dashed: false,
    });
    for (start, end) in room
        .boundary
        .iter()
        .copied()
        .zip(room.boundary.iter().copied().cycle().skip(1))
        .take(room.boundary.len())
    {
        if let Some((a, b)) = clip_segment(start, end, bounds) {
            push_line(marks, a, b, stroke, viewport, clip)?;
        }
    }
    let Some(units) = seed_units else {
        return Ok(());
    };
    let label = if room.diagnostic.is_some() {
        format!("{} - boundary unavailable", room.number)
    } else {
        format!(
            "{} - {} - {}",
            room.number,
            room.name,
            units.area(room.area_m2)
        )
    };
    if bounds_contains(bounds, room.seed) {
        push_text(
            marks,
            room.seed,
            &label,
            2.5,
            viewport,
            clip,
            PaperColor::BLACK,
        )?;
    }
    Ok(())
}

fn append_dimension(
    marks: &mut Vec<PaperMark>,
    root: &PlanDimensionItem,
    bounds: PlanCrop,
    viewport: PaperViewport,
    clip: Option<PaperRect>,
    units: crate::plan::LengthDisplay,
) -> Result<()> {
    let stroke = PaperStroke {
        color: if root.diagnostic.is_some() {
            PaperColor {
                red: 170,
                green: 0,
                blue: 0,
            }
        } else {
            PaperColor::BLACK
        },
        width_mm: 0.15,
        dashed: false,
    };
    for dimension in root.graphics() {
        for (start, end) in dimension.lines() {
            if let Some((a, b)) = clip_segment(start, end, bounds) {
                push_line(marks, a, b, stroke, viewport, clip)?;
            }
        }
        let (anchor, text) = if let Some(value) = dimension.value_m {
            (
                Point2::new(
                    (dimension.line_start.x + dimension.line_end.x) * 0.5,
                    (dimension.line_start.y + dimension.line_end.y) * 0.5,
                ),
                units.length(value),
            )
        } else {
            (dimension.orphan_hint, dimension.label())
        };
        if bounds_contains(bounds, anchor) {
            let size_mm = 2.2;
            let mut baseline_mm = viewport.model_to_paper(anchor)?;
            if dimension.value_m.is_some() {
                let dx = dimension.line_end.x - dimension.line_start.x;
                let dy = dimension.line_end.y - dimension.line_start.y;
                let length = dx.hypot(dy);
                ensure(length > 0.0 && length.is_finite(), "Invalid dimension span")?;
                let advance = tables::helvetica_advance_mm(&text, size_mm);
                let delta = dimension_label_offset(dx / length, dy / length, advance, size_mm);
                baseline_mm.x += delta.x;
                baseline_mm.y += delta.y;
            }
            marks.push(PaperMark {
                clip,
                kind: PaperMarkKind::Text {
                    baseline_mm,
                    text,
                    size_mm,
                    color: stroke.color,
                },
            });
        }
    }
    Ok(())
}

/// Keep labels horizontal, centered along the span and 1 mm clear of it.
/// Pick the same paper normal regardless of which witness was drawn first.
fn dimension_label_offset(dx: f64, dy: f64, width: f64, height: f64) -> Point2 {
    // Model Y is up. Positive paper Y points down.
    let flip = if dx.abs() >= dy.abs() {
        dx < 0.
    } else {
        dy > 0.
    };
    let (nx, ny) = if flip { (dy, dx) } else { (-dy, -dx) };
    let clearance = 1. + 0.5 * (nx.abs() * width + ny.abs() * height);
    Point2::new(nx * clearance - width * 0.5, ny * clearance + height * 0.3)
}

fn append_arc_length_dimension(
    marks: &mut Vec<PaperMark>,
    dimension: &crate::plan::PlanArcLengthDimension,
    context: PlanContext,
    bounds: PlanCrop,
    viewport: PaperViewport,
    clip: Option<PaperRect>,
    units: crate::plan::LengthDisplay,
) -> Result<()> {
    let stroke = PaperStroke {
        color: if dimension.diagnostic.is_some() {
            PaperColor {
                red: 170,
                green: 0,
                blue: 0,
            }
        } else {
            PaperColor::BLACK
        },
        width_mm: 0.15,
        dashed: false,
    };
    for (start, end) in dimension.segments(context)? {
        if let Some((a, b)) = clip_segment(start, end, bounds) {
            push_line(marks, a, b, stroke, viewport, clip)?;
        }
    }
    let anchor = if dimension.diagnostic.is_some() {
        dimension.orphan_hint
    } else {
        dimension.point(0.5)
    };
    if bounds_contains(bounds, anchor) {
        push_text(
            marks,
            anchor,
            &dimension.label_in(units),
            2.2,
            viewport,
            clip,
            stroke.color,
        )?;
    }
    Ok(())
}

fn append_angular_dimension(
    marks: &mut Vec<PaperMark>,
    dimension: &PlanAngularDimension,
    context: PlanContext,
    bounds: PlanCrop,
    viewport: PaperViewport,
    clip: Option<PaperRect>,
) -> Result<()> {
    let stroke = PaperStroke {
        color: if dimension.diagnostic.is_some() {
            PaperColor {
                red: 170,
                green: 0,
                blue: 0,
            }
        } else {
            PaperColor::BLACK
        },
        width_mm: 0.15,
        dashed: false,
    };
    for (start, end) in dimension.segments(context)? {
        if let Some((a, b)) = clip_segment(start, end, bounds) {
            push_line(marks, a, b, stroke, viewport, clip)?;
        }
    }
    let anchor = if dimension.diagnostic.is_some() {
        dimension.orphan_hint
    } else {
        dimension.point(0.5)
    };
    if bounds_contains(bounds, anchor) {
        push_text(
            marks,
            anchor,
            &dimension.label(),
            2.2,
            viewport,
            clip,
            stroke.color,
        )?;
    }
    Ok(())
}

fn push_page_text(
    marks: &mut Vec<PaperMark>,
    baseline_mm: Point2,
    text: &str,
    size_mm: f64,
    color: PaperColor,
) -> Result<()> {
    ensure(
        !text.is_empty()
            && text.len() <= 4096
            && !text.chars().any(char::is_control)
            && baseline_mm.is_finite()
            && (0.1..=100.0).contains(&size_mm),
        "invalid sheet title-block text",
    )?;
    marks.push(PaperMark {
        clip: None,
        kind: PaperMarkKind::Text {
            baseline_mm,
            text: text.to_owned(),
            size_mm,
            color,
        },
    });
    Ok(())
}

fn write_clip(output: &mut Vec<u8>, rect: PaperRect, page_height_mm: f64) {
    let x = rect.min_mm.x * MM_TO_PT;
    let y = (page_height_mm - rect.max_mm.y) * MM_TO_PT;
    let width = (rect.max_mm.x - rect.min_mm.x) * MM_TO_PT;
    let height = (rect.max_mm.y - rect.min_mm.y) * MM_TO_PT;
    output
        .extend_from_slice(format!("q\n{x:.6} {y:.6} {width:.6} {height:.6} re W n\n").as_bytes());
}

fn write_path(
    output: &mut Vec<u8>,
    points: &[Point2],
    closed: bool,
    stroke: Option<PaperStroke>,
    fill: Option<PaperColor>,
    page_height_mm: f64,
) {
    if let Some(stroke) = stroke {
        write_color(output, stroke.color, true);
        output.extend_from_slice(format!("{:.6} w\n", stroke.width_mm * MM_TO_PT).as_bytes());
        if stroke.dashed {
            output.extend_from_slice(
                format!("[{} {}] 0 d\n", 3.0 * MM_TO_PT, 1.5 * MM_TO_PT).as_bytes(),
            );
        } else {
            output.extend_from_slice(b"[] 0 d\n");
        }
    }
    if let Some(fill) = fill {
        write_color(output, fill, false);
    }
    for (index, point) in points.iter().enumerate() {
        let x = point.x * MM_TO_PT;
        let y = (page_height_mm - point.y) * MM_TO_PT;
        output.extend_from_slice(
            format!("{x:.6} {y:.6} {}\n", if index == 0 { "m" } else { "l" }).as_bytes(),
        );
    }
    if closed {
        output.extend_from_slice(b"h\n");
    }
    output.extend_from_slice(match (fill.is_some(), stroke.is_some()) {
        (true, true) => b"B\n",
        (true, false) => b"f\n",
        (false, true) => b"S\n",
        (false, false) => b"n\n",
    });
}

fn write_color(output: &mut Vec<u8>, color: PaperColor, stroke: bool) {
    let operator = if stroke { "RG" } else { "rg" };
    output.extend_from_slice(
        format!(
            "{:.6} {:.6} {:.6} {operator}\n",
            f64::from(color.red) / 255.0,
            f64::from(color.green) / 255.0,
            f64::from(color.blue) / 255.0
        )
        .as_bytes(),
    );
}

fn winansi_byte(character: char) -> Option<u8> {
    let code = u32::from(character);
    if (0x20..=0x7e).contains(&code) || (0xa0..=0xff).contains(&code) {
        return Some(code as u8);
    }
    Some(match character {
        '\u{20ac}' => 0x80,
        '\u{201a}' => 0x82,
        '\u{0192}' => 0x83,
        '\u{201e}' => 0x84,
        '\u{2026}' => 0x85,
        '\u{2020}' => 0x86,
        '\u{2021}' => 0x87,
        '\u{02c6}' => 0x88,
        '\u{2030}' => 0x89,
        '\u{0160}' => 0x8a,
        '\u{2039}' => 0x8b,
        '\u{0152}' => 0x8c,
        '\u{017d}' => 0x8e,
        '\u{2018}' => 0x91,
        '\u{2019}' => 0x92,
        '\u{201c}' => 0x93,
        '\u{201d}' => 0x94,
        '\u{2022}' => 0x95,
        '\u{2013}' => 0x96,
        '\u{2014}' => 0x97,
        '\u{02dc}' => 0x98,
        '\u{2122}' => 0x99,
        '\u{0161}' => 0x9a,
        '\u{203a}' => 0x9b,
        '\u{0153}' => 0x9c,
        '\u{017e}' => 0x9e,
        '\u{0178}' => 0x9f,
        _ => return None,
    })
}

fn pdf_text_byte(character: char) -> Result<u8> {
    winansi_byte(character).ok_or_else(|| {
        Error::Unsupported(format!(
            "PDF Helvetica output does not support U+{:04X}",
            u32::from(character)
        ))
    })
}

fn write_text(
    output: &mut Vec<u8>,
    baseline: Point2,
    text: &str,
    size_mm: f64,
    color: PaperColor,
    page_height_mm: f64,
) -> Result<()> {
    let mut encoded = Vec::with_capacity(text.len());
    for character in text.chars() {
        encoded.push(pdf_text_byte(character)?);
    }
    let x = baseline.x * MM_TO_PT;
    let y = (page_height_mm - baseline.y) * MM_TO_PT;
    write_color(output, color, false);
    output.extend_from_slice(
        format!(
            "BT /F1 {:.6} Tf 1 0 0 1 {x:.6} {y:.6} Tm <",
            size_mm * MM_TO_PT
        )
        .as_bytes(),
    );
    for byte in encoded {
        output.extend_from_slice(format!("{byte:02X}").as_bytes());
    }
    output.extend_from_slice(b"> Tj ET\n");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::PlanGrid;
    use os_core::Id;
    use os_geometry::plan::{HorizontalBasis, PlanRange};
    use std::collections::BTreeMap;

    #[test]
    fn issue_preflight_rejects_viewport_clipping_stroke_edges_and_title_cell_overflow() {
        let context = PlanContext {
            annotation_crop: None,
            session_id: Id::new(),
            model_revision: 1,
            view_id: Id::new(),
            settings_revision: 0,
            basis: HorizontalBasis::default(),
            range: PlanRange::default(),
            crop: None,
            scale_denominator: 100.0,
            show_walls: true,
            show_extensions: false,
        };
        let viewport = PaperViewport {
            center_mm: Point2::new(110.0, 100.0),
            width_mm: 100.0,
            height_mm: 80.0,
            model_center_m: Point2::default(),
            scale_denominator: 100.0,
        };
        let paper = PaperSheetInfo {
            width_mm: 420.0,
            height_mm: 297.0,
            number: "A101",
            name: "Issue",
        };
        let drawing = PlanDrawing::from_prisms(context, &BTreeMap::new(), vec![])
            .unwrap()
            .with_grids(vec![PlanGrid {
                entity: Id::new(),
                name: "A".into(),
                start: Point2::new(-20.0, 0.0),
                end: Point2::new(20.0, 0.0),
            }])
            .unwrap();
        assert!(compose_sheet_views(paper, &[("Plan", viewport, context, &drawing)]).is_ok());
        assert!(
            compose_issue_sheet_views(paper, &[("Plan", viewport, context, &drawing)])
                .unwrap_err()
                .to_string()
                .contains("overflow")
        );
        let cropped = PlanContext {
            crop: Some(PlanCrop {
                min: Point2::new(-2.0, -2.0),
                max: Point2::new(2.0, 2.0),
            }),
            ..context
        };
        let drawing = PlanDrawing::from_prisms(cropped, &BTreeMap::new(), vec![])
            .unwrap()
            .with_grids(vec![PlanGrid {
                entity: Id::new(),
                name: "A".into(),
                start: Point2::new(-20.0, 0.0),
                end: Point2::new(20.0, 0.0),
            }])
            .unwrap();
        assert!(
            compose_issue_sheet_views(paper, &[("Plan", viewport, cropped, &drawing)]).is_ok(),
            "intentional source crop is retained"
        );
        let empty = PlanDrawing::from_prisms(context, &BTreeMap::new(), vec![]).unwrap();
        let long = "N".repeat(70);
        let bad = PaperSheetInfo {
            name: &long,
            ..paper
        };
        for views in [
            vec![("Plan", viewport, context, &empty)],
            vec![
                ("Plan", viewport, context, &empty),
                (
                    "Other",
                    PaperViewport {
                        center_mm: Point2::new(310.0, 100.0),
                        ..viewport
                    },
                    context,
                    &empty,
                ),
            ],
        ] {
            assert!(
                compose_issue_sheet_views(bad, &views)
                    .unwrap_err()
                    .to_string()
                    .contains("title block")
            );
        }
        let rect = viewport.paper_rect().unwrap();
        let stroke = PaperMark {
            clip: Some(rect),
            kind: PaperMarkKind::Path {
                points_mm: vec![rect.min_mm, rect.max_mm],
                closed: false,
                stroke: Some(PaperStroke {
                    color: PaperColor::BLACK,
                    width_mm: 0.25,
                    dashed: false,
                }),
                fill: None,
            },
        };
        assert!(ensure_mark_fits(&stroke, rect, false).is_err());
    }

    #[test]
    fn ordered_issue_pdf_has_valid_offsets_and_preserves_page_order() {
        let page = |text: &str| {
            SheetPage::new(
                420.0,
                297.0,
                vec![PaperMark {
                    clip: None,
                    kind: PaperMarkKind::Text {
                        baseline_mm: Point2::new(20.0, 30.0),
                        text: text.into(),
                        size_mm: 4.0,
                        color: PaperColor::BLACK,
                    },
                }],
            )
            .unwrap()
        };
        let bytes = SheetPage::ordered_pdf(&[page("Second"), page("First")]).unwrap();
        let pdf = String::from_utf8(bytes.clone()).unwrap();
        assert!(pdf.contains("/Kids [4 0 R 6 0 R] /Count 2"));
        assert!(pdf.find("<5365636F6E64> Tj").unwrap() < pdf.find("<4669727374> Tj").unwrap());
        let xref = pdf.find("xref\n").unwrap();
        for (i, line) in pdf[xref..].lines().skip(3).take(7).enumerate() {
            let offset = line[..10].parse::<usize>().unwrap();
            assert!(pdf[offset..].starts_with(&format!("{} 0 obj", i + 1)));
        }
        assert!(SheetPage::ordered_pdf(&[]).is_err());
        assert!(SheetPage::ordered_pdf(&vec![page("A"); 101]).is_err());
    }

    #[test]
    fn plan_slabs_never_mask_wall_cuts_or_opening_symbols_in_preview_and_issue() {
        let context = reference_context();
        let viewport = reference_viewport();
        let ring = |x0, x1, y: f64| {
            vec![
                Point2::new(x0, -y),
                Point2::new(x1, -y),
                Point2::new(x1, y),
                Point2::new(x0, y),
            ]
        };
        let boundary = ring(-3., 3., 2.);
        let mesh = os_geometry::floor_holes::triangulate_floor_rings(&boundary, &[]).unwrap();
        let slab = PlanFloorItem {
            entity: Id::new(),
            role: PlanRole::Projected,
            boundary,
            holes: vec![],
            vertices: mesh.vertices,
            triangles: mesh.triangles,
            area_m2: mesh.net_area,
        };
        let wall =
            os_geometry::plan::PlanFootprint::from_convex(PlanRole::Cut, ring(-2., -1., 0.1), None)
                .unwrap()
                .unwrap();
        let opening = Id::new();
        let symbol = PlanLine {
            entity: opening,
            feature: 0,
            start: Point2::new(-1., 0.),
            end: Point2::new(1., 0.),
            role: PlanRole::Cut,
        };
        let expected = [symbol.start, symbol.end].map(|p| viewport.model_to_paper(p).unwrap());
        let drawing = PlanDrawing::from_layered_footprints(
            context,
            &BTreeMap::from([(Id::new(), vec![(Default::default(), wall)])]),
            vec![opening],
        )
        .unwrap()
        .with_floors(vec![slab.clone()])
        .unwrap()
        .with_ceilings(vec![PlanFloorItem {
            entity: Id::new(),
            ..slab
        }])
        .unwrap()
        .with_native_lines(BTreeMap::from([(opening, vec![symbol])]))
        .unwrap();
        let views = [("Plan", viewport, context, &drawing)];
        for page in [
            compose_sheet_views(reference_paper(), &views).unwrap(),
            compose_issue_sheet_views(reference_paper(), &views).unwrap(),
        ] {
            let marks = page.marks();
            let slab = marks
                .iter()
                .rposition(|m| {
                    matches!(&m.kind,
                PaperMarkKind::Path{points_mm,fill:Some(_),..} if points_mm.len()==3)
                })
                .unwrap();
            let cut=marks.iter().position(|m|matches!(&m.kind,
                PaperMarkKind::Path{points_mm,fill:Some(_),..} if m.clip.is_some() && points_mm.len()==4)).unwrap();
            let symbol = marks
                .iter()
                .position(|m| {
                    matches!(&m.kind,
                PaperMarkKind::Path{points_mm,stroke:Some(_),..} if points_mm.as_slice()==expected)
                })
                .unwrap();
            assert!(slab < cut && cut < symbol);
        }
    }

    #[test]
    fn vector_sheet_floor_fill_and_outlines_keep_the_slab_opening() {
        let boundary = vec![
            Point2::new(0., 0.),
            Point2::new(10., 0.),
            Point2::new(10., 10.),
            Point2::new(0., 10.),
        ];
        let holes = vec![vec![
            Point2::new(4., 4.),
            Point2::new(6., 4.),
            Point2::new(6., 6.),
            Point2::new(4., 6.),
        ]];
        let triangulation =
            os_geometry::floor_holes::triangulate_floor_rings(&boundary, &holes).unwrap();
        let floor = PlanFloorItem {
            entity: Id::new(),
            role: PlanRole::Projected,
            boundary,
            holes,
            vertices: triangulation.vertices,
            triangles: triangulation.triangles,
            area_m2: triangulation.net_area,
        };
        let viewport = PaperViewport {
            center_mm: Point2::new(100.0, 100.0),
            width_mm: 200.0,
            height_mm: 200.0,
            model_center_m: Point2::new(5.0, 5.0),
            scale_denominator: 50.0,
        };
        let mut marks = Vec::new();
        append_floor(
            &mut marks,
            &floor,
            PlanCrop {
                min: Point2::new(-1., -1.),
                max: Point2::new(11., 11.),
            },
            viewport,
            None,
            None,
        )
        .unwrap();
        let filled = marks
            .iter()
            .filter(|mark| matches!(&mark.kind, PaperMarkKind::Path { fill: Some(_), .. }))
            .count();
        let outlines = marks.len() - filled;
        assert_eq!(filled, floor.triangles.len());
        assert_eq!(
            outlines, 8,
            "outer and inner boundary rings must both print"
        );
    }

    #[test]
    fn printed_dimension_labels_clear_spans_in_both_directions() {
        let (width, height) = (9., 2.2);
        for (dx, dy) in [(1., 0.), (0., 1.), (0.8, 0.6), (-0.6, 0.8)] {
            let p = dimension_label_offset(dx, dy, width, height);
            assert_eq!(p, dimension_label_offset(-dx, -dy, width, height));
            let center = Point2::new(p.x + width * 0.5, p.y - height * 0.3);
            assert!((center.x * dx - center.y * dy).abs() < 1e-10);
            for x in [center.x - width * 0.5, center.x + width * 0.5] {
                for y in [center.y - height * 0.5, center.y + height * 0.5] {
                    assert!((x * dy + y * dx).abs() >= 1. - 1e-10);
                }
            }
        }
    }

    #[test]
    fn issue_opening_tags_use_finite_clips_and_keep_real_overflow_checks() {
        let viewport = reference_viewport();
        let rect = viewport.paper_rect().unwrap();
        let issue = |context: PlanContext, label: &str, source: Point2| {
            let tag = crate::plan::PlanOpeningTag {
                entity: Id::new(),
                view: context.view_id,
                opening: Id::new(),
                anchor: Point2::default(),
                label: label.into(),
                diagnostic: None,
                leader_style: Default::default(),
                leader_source: Some(source),
            };
            let drawing = PlanDrawing::from_prisms(context, &BTreeMap::new(), vec![])?
                .with_opening_tags(vec![tag])?;
            compose_issue_sheet_views(reference_paper(), &[("Plan", viewport, context, &drawing)])
        };
        for crop in [
            None,
            Some(PlanCrop {
                min: Point2::new(-40., -20.),
                max: Point2::new(40., 20.),
            }),
        ] {
            let context = PlanContext {
                crop,
                ..reference_context()
            };
            let page = issue(context, "Screen glazing", Point2::new(3., 0.)).unwrap();
            assert!(
                page.marks().iter().any(
                    |m| matches!(&m.kind,PaperMarkKind::Text{text,..} if text=="Screen glazing")
                )
            );
            for clip in page.marks().iter().filter_map(|m| m.clip) {
                assert!(rect.contains(clip.min_mm) && rect.contains(clip.max_mm));
                clip.validate().unwrap();
            }
            assert!(page.to_pdf().unwrap().starts_with(b"%PDF"));
            // A leader outside the frame and a wide label inside a narrow
            // badge must both fail even though a paint clip could hide them.
            for (label, source) in [
                ("D1", Point2::new(6., 0.)),
                ("WWWWWWWWWWWWWWWWWWWWWWWWWWWWWW", Point2::new(3., 0.)),
            ] {
                let err = issue(context, label, source).unwrap_err();
                assert!(err.to_string().contains("overflow"), "{err}");
            }
        }
    }

    #[test]
    fn opening_tag_elbow_and_hidden_leader_paths_reach_pdf() {
        use os_model::OpeningTagLeader::*;
        let viewport = PaperViewport {
            center_mm: Point2::new(100., 100.),
            width_mm: 100.,
            height_mm: 100.,
            model_center_m: Point2::default(),
            scale_denominator: 100.,
        };
        let bounds = PlanCrop {
            min: Point2::new(-4., -4.),
            max: Point2::new(4., 4.),
        };
        let mut tag = crate::plan::PlanOpeningTag {
            entity: Id::new(),
            view: Id::new(),
            opening: Id::new(),
            anchor: Point2::default(),
            label: "D1".into(),
            diagnostic: None,
            leader_style: Elbow,
            leader_source: Some(Point2::new(-2., -2.)),
        };
        for style in [Elbow, Hidden] {
            tag.leader_style = style;
            let mut marks = Vec::new();
            append_opening_tag(&mut marks, &tag, bounds, viewport).unwrap();
            assert_eq!(marks.len(), if style == Elbow { 3 } else { 1 });
            let pdf =
                String::from_utf8(SheetPage::new(210., 297., marks).unwrap().to_pdf().unwrap())
                    .unwrap();
            assert!(pdf.contains("<4431> Tj"));
            for (x, y, u, v) in [(80., 120., 80., 100.), (80., 100., 95., 100.)] {
                let path = format!(
                    "{:.6} {:.6} m\n{:.6} {:.6} l",
                    x * MM_TO_PT,
                    (297. - y) * MM_TO_PT,
                    u * MM_TO_PT,
                    (297. - v) * MM_TO_PT
                );
                assert_eq!(pdf.contains(&path), style == Elbow);
            }
        }
    }

    #[test]
    fn opening_tag_sheet_box_termination_crop_orphan_and_vector_pdf() {
        let viewport = PaperViewport {
            center_mm: Point2::new(100., 100.),
            width_mm: 100.,
            height_mm: 100.,
            model_center_m: Point2::default(),
            scale_denominator: 100.,
        };
        let bounds = PlanCrop {
            min: Point2::new(-4., -4.),
            max: Point2::new(4., 4.),
        };
        let mut tag = crate::plan::PlanOpeningTag {
            entity: Id::new(),
            view: Id::new(),
            opening: Id::new(),
            anchor: Point2::default(),
            label: "D1".into(),
            diagnostic: None,
            leader_style: Default::default(),
            leader_source: None,
        };
        for (source, start, end) in [
            (
                Point2::new(-10., 0.),
                Point2::new(60., 100.),
                Point2::new(95., 100.),
            ),
            (
                Point2::new(10., 0.),
                Point2::new(140., 100.),
                Point2::new(105., 100.),
            ),
            (
                Point2::new(0., 10.),
                Point2::new(100., 60.),
                Point2::new(100., 97.5),
            ),
            (
                Point2::new(0., -10.),
                Point2::new(100., 140.),
                Point2::new(100., 102.5),
            ),
        ] {
            tag.leader_source = Some(source);
            let mut marks = Vec::new();
            append_opening_tag(&mut marks, &tag, bounds, viewport).unwrap();
            assert_eq!(marks.len(), 2);
            let PaperMarkKind::Path {
                points_mm,
                closed,
                stroke,
                fill,
            } = &marks[0].kind
            else {
                panic!("leader precedes text")
            };
            assert_eq!(points_mm, &[start, end]);
            assert!(!closed && stroke.is_some() && fill.is_none());
            let text_clip = marks[1].clip.unwrap();
            assert!(
                !text_clip.contains(end),
                "leader must stop outside actual text clip"
            );
            let PaperMarkKind::Text { baseline_mm, .. } = &marks[1].kind else {
                panic!("vector text")
            };
            assert_eq!(*baseline_mm, Point2::new(95.5, 100.75));
            assert!(text_clip.contains(*baseline_mm));
            let page = SheetPage::new(210., 297., marks).unwrap();
            let pdf = String::from_utf8(page.to_pdf().unwrap()).unwrap();
            let path = format!(
                "{:.6} {:.6} m\n{:.6} {:.6} l",
                start.x * MM_TO_PT,
                (297. - start.y) * MM_TO_PT,
                end.x * MM_TO_PT,
                (297. - end.y) * MM_TO_PT
            );
            assert!(pdf.contains(" re W n"));
            assert!(pdf.find(&path).unwrap() < pdf.find("<4431> Tj").unwrap());
        }
        for source in [None, Some(Point2::default()), Some(Point2::new(0., 0.259))] {
            tag.leader_source = source;
            let mut marks = Vec::new();
            append_opening_tag(&mut marks, &tag, bounds, viewport).unwrap();
            assert_eq!(marks.len(), 1, "orphan, overlap or touch emits only text");
        }
        tag.leader_source = Some(Point2::new(-10., 0.));
        tag.anchor = Point2::new(-3.9, 0.);
        let mut marks = Vec::new();
        append_opening_tag(&mut marks, &tag, bounds, viewport).unwrap();
        assert_eq!(
            marks.len(),
            1,
            "leader entirely outside clipped label is omitted"
        );
        assert!(marks[0].clip.unwrap().min_mm.x >= 60.);
        tag.anchor = Point2::new(4.1, 0.);
        let mut marks = Vec::new();
        append_opening_tag(&mut marks, &tag, bounds, viewport).unwrap();
        assert!(marks.is_empty(), "outside-crop label hides its leader too");
    }

    #[test]
    fn scale_conversion_page_bounds_and_pdf_media_box_are_measurable() {
        let viewport = PaperViewport {
            center_mm: Point2::new(210.0, 148.5),
            width_mm: 390.0,
            height_mm: 240.0,
            model_center_m: Point2::new(8.0, -2.0),
            scale_denominator: 100.0,
        };
        let origin = viewport.model_to_paper(viewport.model_center_m).unwrap();
        let one_metre = viewport.model_to_paper(Point2::new(9.0, -2.0)).unwrap();
        assert_eq!(origin, Point2::new(210.0, 148.5));
        assert_eq!(one_metre.x - origin.x, 10.0);
        let bounds = viewport.model_bounds().unwrap();
        assert_eq!(bounds.min, Point2::new(-11.5, -14.0));
        assert_eq!(bounds.max, Point2::new(27.5, 10.0));

        let page = SheetPage::new(
            420.0,
            297.0,
            vec![PaperMark {
                clip: Some(viewport.paper_rect().unwrap()),
                kind: PaperMarkKind::Path {
                    points_mm: vec![origin, one_metre],
                    closed: false,
                    stroke: Some(PaperStroke {
                        color: PaperColor::BLACK,
                        width_mm: 0.25,
                        dashed: false,
                    }),
                    fill: None,
                },
            }],
        )
        .unwrap();
        let pdf = String::from_utf8(page.to_pdf().unwrap()).unwrap();
        assert!(pdf.contains("/MediaBox [0 0 1190.551181 841.889764]"));
        assert!(pdf.contains("595.275591 420.944882 m\n623.622047 420.944882 l"));
        assert!(pdf.contains("/BaseFont /Helvetica /Encoding /WinAnsiEncoding"));
        assert!(pdf.contains(" re W n"));
        assert!(pdf.ends_with("%%EOF\n"));
    }

    #[test]
    fn pdf_text_is_searchable_and_unsupported_scripts_fail_explicitly() {
        let page = SheetPage::new(
            420.0,
            297.0,
            vec![PaperMark {
                clip: None,
                kind: PaperMarkKind::Text {
                    baseline_mm: Point2::new(20.0, 30.0),
                    text: "Door - Café".into(),
                    size_mm: 2.5,
                    color: PaperColor::BLACK,
                },
            }],
        )
        .unwrap();
        let pdf = String::from_utf8(page.to_pdf().unwrap()).unwrap();
        assert!(pdf.contains("<446F6F72202D20436166E9> Tj"));
        let unsupported = SheetPage::new(
            420.0,
            297.0,
            vec![PaperMark {
                clip: None,
                kind: PaperMarkKind::Text {
                    baseline_mm: Point2::new(20.0, 30.0),
                    text: "東京".into(),
                    size_mm: 2.5,
                    color: PaperColor::BLACK,
                },
            }],
        )
        .unwrap();
        assert!(unsupported.to_pdf().is_err());
    }

    #[test]
    fn page_and_viewport_validation_reject_nonfinite_and_out_of_page_bounds() {
        assert!(
            PaperViewport {
                center_mm: Point2::new(20.0, 20.0),
                width_mm: 20.0,
                height_mm: 20.0,
                model_center_m: Point2::default(),
                scale_denominator: f64::NAN,
            }
            .validate()
            .is_err()
        );
        assert!(SheetPage::new(f64::INFINITY, 297.0, vec![]).is_err());
        assert!(
            SheetPage::new(
                420.0,
                297.0,
                vec![PaperMark {
                    clip: Some(PaperRect {
                        min_mm: Point2::new(400.0, 10.0),
                        max_mm: Point2::new(440.0, 100.0),
                    }),
                    kind: PaperMarkKind::Path {
                        points_mm: vec![Point2::new(400.0, 10.0), Point2::new(410.0, 20.0)],
                        closed: false,
                        stroke: Some(PaperStroke {
                            color: PaperColor::BLACK,
                            width_mm: 0.2,
                            dashed: false,
                        }),
                        fill: None,
                    },
                }]
            )
            .is_err()
        );
    }

    #[test]
    fn plan_composition_reuses_checked_drawings_clips_to_viewport_and_rejects_stale_or_missing() {
        let context = PlanContext {
            annotation_crop: None,
            session_id: Id::new(),
            model_revision: 3,
            view_id: Id::new(),
            settings_revision: 2,
            basis: HorizontalBasis {
                origin: Point2::new(12.0, -7.0),
                rotation: 0.63,
            },
            range: PlanRange::default(),
            crop: Some(PlanCrop {
                min: Point2::new(-5.0, -2.0),
                max: Point2::new(5.0, 2.0),
            }),
            scale_denominator: 100.0,
            show_walls: true,
            show_extensions: true,
        };
        let grid = PlanGrid {
            entity: Id::new(),
            name: "A".into(),
            start: Point2::new(-10.0, 0.0),
            end: Point2::new(10.0, 0.0),
        };
        let drawing = PlanDrawing::from_prisms(context, &BTreeMap::new(), vec![])
            .unwrap()
            .with_grids(vec![grid])
            .unwrap();
        let viewport = PaperViewport {
            center_mm: Point2::new(210.0, 130.0),
            width_mm: 100.0,
            height_mm: 40.0,
            model_center_m: Point2::default(),
            scale_denominator: 100.0,
        };
        let page = compose_view_sheet(
            PaperSheetInfo {
                width_mm: 420.0,
                height_mm: 297.0,
                number: "A101",
                name: "Level 1 Plan",
            },
            "Level 1",
            viewport,
            context,
            &drawing,
        )
        .unwrap();
        let first = page
            .marks()
            .iter()
            .find(|mark| mark.clip.is_some())
            .unwrap();
        let PaperMarkKind::Path { points_mm, .. } = &first.kind else {
            panic!("the first plan mark is the clipped grid line")
        };
        assert_eq!(points_mm[0], Point2::new(160.0, 130.0));
        assert_eq!(points_mm[1], Point2::new(260.0, 130.0));
        assert_eq!(first.clip, Some(viewport.paper_rect().unwrap()));
        let pdf = String::from_utf8(page.to_pdf().unwrap()).unwrap();
        assert!(pdf.contains("453.543307 473.385827 m\n737.007874 473.385827 l"));

        let mut stale = context;
        stale.model_revision += 1;
        assert!(
            compose_view_sheet(
                PaperSheetInfo {
                    width_mm: 420.0,
                    height_mm: 297.0,
                    number: "A101",
                    name: "Level 1 Plan",
                },
                "Level 1",
                viewport,
                stale,
                &drawing,
            )
            .is_err()
        );

        let unavailable =
            PlanDrawing::from_prisms(context, &BTreeMap::new(), vec![Id::new()]).unwrap();
        assert!(
            compose_view_sheet(
                PaperSheetInfo {
                    width_mm: 420.0,
                    height_mm: 297.0,
                    number: "A101",
                    name: "Level 1 Plan",
                },
                "Level 1",
                viewport,
                context,
                &unavailable,
            )
            .is_err()
        );
    }

    #[test]
    fn two_drawings_have_independent_scales_clips_and_one_page_frame() {
        let context = PlanContext {
            annotation_crop: None,
            session_id: Id::new(),
            model_revision: 1,
            view_id: Id::new(),
            settings_revision: 0,
            basis: HorizontalBasis::default(),
            range: PlanRange::default(),
            crop: None,
            scale_denominator: 100.0,
            show_walls: true,
            show_extensions: false,
        };
        let second = PlanContext {
            view_id: Id::new(),
            ..context
        };
        let make = |context| {
            PlanDrawing::from_prisms(context, &BTreeMap::new(), vec![])
                .unwrap()
                .with_grids(vec![PlanGrid {
                    entity: Id::new(),
                    name: "Axis".into(),
                    start: Point2::new(-20.0, 0.0),
                    end: Point2::new(20.0, 0.0),
                }])
                .unwrap()
        };
        let a = make(context);
        let b = make(second);
        let left = PaperViewport {
            center_mm: Point2::new(110.0, 128.0),
            width_mm: 184.0,
            height_mm: 220.0,
            model_center_m: Point2::default(),
            scale_denominator: 100.0,
        };
        let right = PaperViewport {
            center_mm: Point2::new(310.0, 128.0),
            scale_denominator: 50.0,
            ..left
        };
        assert_eq!(
            left.model_to_paper(Point2::new(1.0, 0.0)).unwrap().x - left.center_mm.x,
            10.0
        );
        assert_eq!(
            right.model_to_paper(Point2::new(1.0, 0.0)).unwrap().x - right.center_mm.x,
            20.0
        );
        let paper = PaperSheetInfo {
            width_mm: 420.0,
            height_mm: 297.0,
            number: "A101",
            name: "Combined",
        };
        let page = compose_sheet_views(
            paper,
            &[("Plan", left, context, &a), ("Section", right, second, &b)],
        )
        .unwrap();
        assert!(
            page.marks()[0].clip.is_none(),
            "page frame precedes viewport geometry"
        );
        for viewport in [left, right] {
            let rect = viewport.paper_rect().unwrap();
            let paths: Vec<_> = page
                .marks()
                .iter()
                .filter(|m| m.clip == Some(rect))
                .filter_map(|m| match &m.kind {
                    PaperMarkKind::Path { points_mm, .. } => Some(points_mm),
                    _ => None,
                })
                .collect();
            assert_eq!(paths.len(), 1);
            assert_eq!(paths[0][0].x, rect.min_mm.x);
            assert_eq!(paths[0][1].x, rect.max_mm.x);
        }
        assert_eq!(
            page.marks()
                .iter()
                .filter(|m| matches!(&m.kind,PaperMarkKind::Text { text,.. } if text=="Combined"))
                .count(),
            1
        );
        assert_eq!(
            page.marks()
                .iter()
                .filter(|m| matches!(&m.kind,PaperMarkKind::Text { text,.. } if text=="A101"))
                .count(),
            1
        );
        assert!(page.to_pdf().unwrap().starts_with(b"%PDF"));
        assert!(
            compose_sheet_views(
                paper,
                &[("Plan", left, context, &a), ("Section", left, second, &b)]
            )
            .is_err()
        );
        assert!(
            compose_sheet_views(
                paper,
                &[("Plan", left, context, &a), ("Section", right, context, &b)]
            )
            .is_err()
        );
        // Independent placements may reuse a source without losing clips or
        // scales. The title block is emitted exactly once for any count.
        let frames: Vec<_> = (0..4)
            .map(|i| PaperViewport {
                center_mm: Point2::new(
                    if i % 2 == 0 { 110.0 } else { 310.0 },
                    if i < 2 { 60.0 } else { 160.0 },
                ),
                width_mm: 180.0,
                height_mm: 80.0,
                scale_denominator: if i % 2 == 0 { 100.0 } else { 50.0 },
                ..left
            })
            .collect();
        let views: Vec<_> = frames
            .iter()
            .enumerate()
            .map(|(i, frame)| {
                (
                    ["Plan", "Left elevation", "Right elevation", "Section"][i],
                    *frame,
                    context,
                    &a,
                )
            })
            .collect();
        let multi = compose_sheet_views(paper, &views).unwrap();
        assert_eq!(multi, compose_sheet_views(paper, &views).unwrap());
        assert_eq!(
            multi.to_pdf().unwrap(),
            compose_sheet_views(paper, &views)
                .unwrap()
                .to_pdf()
                .unwrap()
        );
        for frame in frames {
            let mut content = frame.paper_rect().unwrap();
            content.max_mm.y -= 7.0;
            assert!(multi.marks().iter().any(|m| m.clip == Some(content)));
            assert_eq!(
                frame.model_to_paper(Point2::new(1.0, 0.0)).unwrap().x - frame.center_mm.x,
                1000.0 / frame.scale_denominator
            );
        }
        assert_eq!(
            multi
                .marks()
                .iter()
                .filter(|m| matches!(&m.kind, PaperMarkKind::Text { text, .. } if text == "A101"))
                .count(),
            1
        );
        assert!(compose_sheet_views(paper, &vec![("Too many", left, context, &a); 65]).is_err());
    }

    #[test]
    fn multi_view_captions_and_estimated_text_extents_stay_in_allocated_bounds() {
        let context = PlanContext {
            annotation_crop: None,
            session_id: Id::new(),
            model_revision: 0,
            view_id: Id::new(),
            settings_revision: 0,
            basis: HorizontalBasis::default(),
            range: PlanRange::default(),
            crop: None,
            scale_denominator: 100.0,
            show_walls: true,
            show_extensions: false,
        };
        let drawing = PlanDrawing::from_prisms(context, &BTreeMap::new(), vec![]).unwrap();
        let paper = PaperSheetInfo {
            width_mm: 420.0,
            height_mm: 297.0,
            number: "A101",
            name: "Coordinated",
        };
        for count in [4, 8, 64] {
            let columns = if count == 64 { 8 } else { 4 };
            let frames: Vec<_> = (0..count)
                .map(|i| PaperViewport {
                    center_mm: Point2::new(
                        18.0 + (i % columns) as f64 * (384.0 / columns as f64) + 22.0,
                        18.0 + (i / columns) as f64 * 28.0 + 13.0,
                    ),
                    width_mm: 44.0,
                    height_mm: 26.0,
                    model_center_m: Point2::default(),
                    scale_denominator: if i % 2 == 0 { 50.0 } else { 100.0 },
                })
                .collect();
            let views: Vec<_> = frames
                .iter()
                .map(|v| ("View", *v, context, &drawing))
                .collect();
            let page = compose_sheet_views(paper, &views).unwrap();
            let mut captions = 0;
            for mark in page.marks() {
                if let PaperMarkKind::Text {
                    baseline_mm,
                    text,
                    size_mm,
                    ..
                } = &mark.kind
                {
                    // Conservative width plus full em ascent and half em
                    // descent: check extents, not merely the baseline point.
                    let min = Point2::new(baseline_mm.x, baseline_mm.y - size_mm);
                    let max = Point2::new(
                        baseline_mm.x + text.chars().count() as f64 * size_mm * 1.05,
                        baseline_mm.y + size_mm * 0.5,
                    );
                    assert!(
                        min.x >= 8.0 && min.y >= 8.0 && max.x <= 412.0 && max.y <= 289.0,
                        "{count}: {text} {min:?} {max:?}"
                    );
                    if text.starts_with("View - 1:") {
                        let frame = frames[captions].paper_rect().unwrap();
                        let caption = mark
                            .clip
                            .expect("caption is clipped to its allocated footer");
                        assert_eq!(
                            caption.min_mm,
                            Point2::new(frame.min_mm.x, frame.max_mm.y - 7.0)
                        );
                        assert_eq!(caption.max_mm, frame.max_mm);
                        assert!(caption.contains(min) && caption.contains(max));
                        assert!(
                            max.y <= 249.0,
                            "viewport caption cannot enter reserved title block"
                        );
                        captions += 1;
                    } else {
                        assert!(
                            min.y >= 249.0,
                            "page titles stay in the reserved title block"
                        );
                        if text == paper.name {
                            assert!(max.x <= 271.0);
                        }
                        if text == paper.number {
                            assert!(min.x >= 283.0);
                        }
                    }
                }
            }
            assert_eq!(captions, count);
            assert_eq!(
                page.to_pdf().unwrap(),
                compose_sheet_views(paper, &views)
                    .unwrap()
                    .to_pdf()
                    .unwrap()
            );
            let mut too_long = views.clone();
            too_long[2].0 = "Caption too long for its allocated viewport";
            assert!(
                compose_sheet_views(paper, &too_long)
                    .unwrap_err()
                    .to_string()
                    .contains("title overflow")
            );
            assert!(
                compose_sheet_views(
                    PaperSheetInfo {
                        name: &"N".repeat(100),
                        ..paper
                    },
                    &views
                )
                .is_err()
            );
        }
    }

    fn reference_context() -> PlanContext {
        PlanContext {
            annotation_crop: None,
            session_id: Id::new(),
            model_revision: 1,
            view_id: Id::new(),
            settings_revision: 0,
            basis: HorizontalBasis::default(),
            range: PlanRange::default(),
            crop: None,
            scale_denominator: 100.,
            show_walls: true,
            show_extensions: false,
        }
    }

    fn reference_host(context: PlanContext) -> PlanDrawing {
        let id = Id::new();
        PlanDrawing::from_prisms(context, &BTreeMap::new(), vec![id])
            .unwrap()
            .with_native_lines(BTreeMap::from([(
                id,
                vec![PlanLine {
                    entity: id,
                    feature: 0,
                    start: Point2::new(-1., 0.),
                    end: Point2::new(1., 0.),
                    role: PlanRole::Projected,
                }],
            )]))
            .unwrap()
    }

    fn reference_paper() -> PaperSheetInfo<'static> {
        PaperSheetInfo {
            width_mm: 420.,
            height_mm: 297.,
            number: "A101",
            name: "References",
        }
    }

    fn reference_viewport() -> PaperViewport {
        PaperViewport {
            center_mm: Point2::new(110., 100.),
            width_mm: 100.,
            height_mm: 80.,
            model_center_m: Point2::default(),
            scale_denominator: 100.,
        }
    }

    #[test]
    fn plan_underlay_is_context_bound_non_recursive_and_native_only() {
        let band = reference_context();
        let active = PlanContext {
            crop: Some(PlanCrop {
                min: Point2::new(-0.25, -1.),
                max: Point2::new(0.5, 1.),
            }),
            show_extensions: true,
            ..band
        };
        let blank = || PlanDrawing::from_prisms(active, &BTreeMap::new(), vec![]).unwrap();
        for stale in [
            PlanContext {
                model_revision: 2,
                ..band
            },
            PlanContext {
                settings_revision: 1,
                ..band
            },
            PlanContext {
                session_id: Id::new(),
                ..band
            },
            PlanContext {
                view_id: Id::new(),
                ..band
            },
            PlanContext {
                crop: active.crop,
                ..band
            },
        ] {
            assert!(blank().with_underlay(reference_host(stale)).is_err());
        }
        let nested = reference_host(band)
            .with_underlay(reference_host(band))
            .unwrap();
        assert!(blank().with_underlay(nested).is_err());
        let id = Id::new();
        let missing = || PlanDrawing::from_prisms(band, &BTreeMap::new(), vec![id]).unwrap();
        assert!(blank().with_underlay(missing()).is_err());
        let extension = missing()
            .with_provider_lines(BTreeMap::from([(
                id,
                vec![PlanLine {
                    entity: id,
                    feature: 0,
                    start: Point2::new(-1., 0.),
                    end: Point2::new(1., 0.),
                    role: PlanRole::Cut,
                }],
            )]))
            .unwrap();
        assert!(
            blank()
                .with_underlay(extension)
                .unwrap()
                .underlay(active)
                .unwrap()
                .is_empty()
        );
        let drawing = blank().with_underlay(reference_host(band)).unwrap();
        let lines = drawing.underlay(active).unwrap();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].start, Point2::new(-0.25, 0.));
        assert_eq!(lines[0].end, Point2::new(0.5, 0.));
        assert!(drawing.provider_lines(active).unwrap().is_empty());
        assert_eq!(drawing.pick(active, Point2::default()).unwrap(), None);
        assert!(drawing.with_underlay(reference_host(band)).is_err());
    }

    #[test]
    fn reference_lines_are_view_specific_clipped_muted_under_host_and_shared_with_pdf() {
        let first = PlanContext {
            crop: Some(PlanCrop {
                min: Point2::new(-2., -2.),
                max: Point2::new(2., 2.),
            }),
            ..reference_context()
        };
        let second = PlanContext {
            view_id: Id::new(),
            crop: None,
            ..first
        };
        let a = reference_host(first);
        let b = reference_host(second);
        let left = reference_viewport();
        let right = PaperViewport {
            center_mm: Point2::new(310., 100.),
            scale_denominator: 50.,
            ..left
        };
        let views = [("Prior", left, first, &a), ("Target", right, second, &b)];
        let horizontal = [PlanReferenceLine {
            room_separator: false,
            start: Point2::new(-20., 0.),
            end: Point2::new(20., 0.),
            role: PlanRole::Cut,
        }];
        let vertical = [PlanReferenceLine {
            room_separator: false,
            start: Point2::new(1., -20.),
            end: Point2::new(1., 20.),
            role: PlanRole::Overhead,
        }];
        let page = compose_sheet_views_with_references(
            reference_paper(),
            &views,
            &[&horizontal, &vertical],
            false,
        )
        .unwrap();
        let refs = page
            .marks()
            .iter()
            .enumerate()
            .filter_map(|(index, mark)| match &mark.kind {
                PaperMarkKind::Path {
                    points_mm,
                    stroke: Some(stroke),
                    ..
                } if stroke.color == PLAN_REFERENCE_COLOR => Some((index, mark, points_mm, stroke)),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(refs.len(), 2);
        for (index, viewport, start, end, dashed, weight) in [
            (
                0,
                left,
                Point2::new(-2., 0.),
                Point2::new(2., 0.),
                false,
                0.35,
            ),
            (
                1,
                right,
                Point2::new(1., -2.),
                Point2::new(1., 2.),
                true,
                0.18,
            ),
        ] {
            let (reference_index, mark, points, stroke) = refs[index];
            assert_eq!(mark.clip, Some(viewport.paper_rect().unwrap()));
            let expected = [
                viewport.model_to_paper(start).unwrap(),
                viewport.model_to_paper(end).unwrap(),
            ];
            assert_eq!(points.len(), expected.len());
            assert!(
                points
                    .iter()
                    .zip(expected)
                    .all(|(actual, expected)| actual.distance(expected) < 1e-8)
            );
            assert_eq!(stroke.dashed, dashed);
            assert_eq!(stroke.width_mm, weight);
            let host_points = [
                viewport.model_to_paper(Point2::new(-1., 0.)).unwrap(),
                viewport.model_to_paper(Point2::new(1., 0.)).unwrap(),
            ];
            let host_index = page.marks().iter().position(|mark| matches!(&mark.kind,
                PaperMarkKind::Path {points_mm,stroke:Some(stroke),..} if stroke.color==PaperColor::BLACK && points_mm.as_slice()==host_points.as_slice())).unwrap();
            assert!(
                reference_index < host_index,
                "references must paint below host geometry"
            );
        }
        let pdf = page.to_pdf().unwrap();
        let pdf = String::from_utf8_lossy(&pdf);
        assert!(pdf.starts_with("%PDF"));
        assert_eq!(pdf.matches("0.478431 0.517647 0.568627 RG").count(), 2);
        for (_, _, points, _) in refs {
            let command = format!(
                "{:.6} {:.6} m\n{:.6} {:.6} l\n",
                points[0].x * MM_TO_PT,
                (page.height_mm - points[0].y) * MM_TO_PT,
                points[1].x * MM_TO_PT,
                (page.height_mm - points[1].y) * MM_TO_PT
            );
            assert!(
                pdf.contains(&command),
                "PDF must use the same clipped paper segments"
            );
        }
        let legacy = compose_sheet_views(reference_paper(), &views).unwrap();
        assert_eq!(
            legacy,
            compose_sheet_views_with_references(reference_paper(), &views, &[&[], &[]], false)
                .unwrap()
        );
    }

    #[test]
    fn separator_and_overhead_references_use_muted_dashes_in_sheet_and_pdf() {
        let context = reference_context();
        let drawing = reference_host(context);
        let views = [("Plan", reference_viewport(), context, &drawing)];
        for (role, room_separator) in [(PlanRole::Projected, true), (PlanRole::Overhead, false)] {
            let line = PlanReferenceLine {
                start: Point2::new(-1., 1.),
                end: Point2::new(1., 1.),
                role,
                room_separator,
            };
            let page =
                compose_sheet_views_with_references(reference_paper(), &views, &[&[line]], true)
                    .unwrap();
            assert!(page.marks().iter().any(|mark| matches!(&mark.kind,
                PaperMarkKind::Path {stroke: Some(stroke), ..}
                    if stroke.color == PLAN_REFERENCE_COLOR && stroke.dashed && stroke.width_mm == 0.18
            )));
            let pdf = page.to_pdf().unwrap();
            let dash = format!("[{} {}] 0 d", 3.0 * MM_TO_PT, 1.5 * MM_TO_PT);
            assert!(String::from_utf8_lossy(&pdf).contains(dash.as_str()));
        }
    }

    #[test]
    fn references_cannot_publish_stale_or_unavailable_host_drawings_and_share_strict_preflight() {
        let context = reference_context();
        let drawing = reference_host(context);
        let viewport = reference_viewport();
        let lines = [PlanReferenceLine {
            room_separator: false,
            start: Point2::new(-1., 1.),
            end: Point2::new(1., 1.),
            role: PlanRole::Projected,
        }];
        let stale = PlanContext {
            model_revision: context.model_revision + 1,
            ..context
        };
        for strict in [false, true] {
            assert!(
                compose_sheet_views_with_references(
                    reference_paper(),
                    &[("Host", viewport, stale, &drawing)],
                    &[&lines],
                    strict
                )
                .is_err()
            );
            let unavailable =
                PlanDrawing::from_prisms(context, &BTreeMap::new(), vec![Id::new()]).unwrap();
            assert!(
                compose_sheet_views_with_references(
                    reference_paper(),
                    &[("Host", viewport, context, &unavailable)],
                    &[&lines],
                    strict
                )
                .is_err()
            );
        }
        let views = [("Host", viewport, context, &drawing)];
        assert!(
            compose_sheet_views_with_references(reference_paper(), &views, &[&lines], true).is_ok()
        );
        assert_eq!(
            compose_issue_sheet_views(reference_paper(), &views).unwrap(),
            compose_sheet_views_with_references(reference_paper(), &views, &[&[]], true).unwrap()
        );
        let crossing = [PlanReferenceLine {
            room_separator: false,
            start: Point2::new(-20., 0.),
            end: Point2::new(20., 0.),
            role: PlanRole::Projected,
        }];
        assert!(
            compose_sheet_views_with_references(reference_paper(), &views, &[&crossing], false)
                .is_ok()
        );
        assert!(
            compose_sheet_views_with_references(reference_paper(), &views, &[&crossing], true)
                .unwrap_err()
                .to_string()
                .contains("overflow")
        );
    }

    #[test]
    fn reference_alignment_coordinates_and_input_budget_are_checked_before_clipping() {
        let context = reference_context();
        let drawing = reference_host(context);
        let viewport = reference_viewport();
        let views = [("Host", viewport, context, &drawing)];
        assert!(
            compose_sheet_views_with_references(reference_paper(), &views, &[], false).is_err()
        );
        let valid = PlanReferenceLine {
            room_separator: false,
            start: Point2::new(0., 0.),
            end: Point2::new(1., 0.),
            role: PlanRole::Depth,
        };
        for coordinate in [f64::NAN, f64::INFINITY, MAX_PLAN_REFERENCE_COORDINATE + 1.] {
            let bad = [PlanReferenceLine {
                start: Point2::new(coordinate, 0.),
                ..valid
            }];
            assert!(
                compose_sheet_views_with_references(reference_paper(), &views, &[&bad], false)
                    .is_err()
            );
        }
        let excess = vec![valid; MAX_SHEET_MARKS + 1];
        assert!(
            compose_sheet_views_with_references(reference_paper(), &views, &[&excess], false)
                .unwrap_err()
                .to_string()
                .contains("reference line budget")
        );
    }
}
