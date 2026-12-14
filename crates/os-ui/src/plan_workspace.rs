//! Native plan workspace. One native worker plus one optional provider composition
//! worker; obsolete work drains before replacement in each lane.
use super::*;
use crate::plan_gesture::WallEdit;
mod arc_dimensions;
mod callouts;
mod casework;
#[cfg(test)]
mod casework_tests;
mod ceilings;
mod column_move;
#[cfg(test)]
mod column_tests;
mod columns;
mod crop;
mod curtain_properties;
#[cfg(test)]
mod curtain_tests;
mod curtains;
mod demolition;
mod detail_lines;
mod drafting_views;
mod drawing_issues;
mod elevation_dimensions;
mod elevations;
mod facades;
#[cfg(test)]
mod graphics_tests;
mod groups;
mod hidden_openings;
mod junctions;
#[cfg(test)]
mod linked_plan_tests;
#[cfg(test)]
mod linked_room_tests;
mod navigation;
mod opening_align;
mod opening_array;
mod opening_batch;
mod opening_batch_edit;
mod opening_pose;
mod opening_renumber;
mod opening_tag_batch;
mod opening_tags;
mod opening_type_assignment;
mod overlap_selection;
mod placement_orientation;
pub(crate) mod placement_position;
mod placement_snap;
mod placement_width;
mod plan_duplication;
#[cfg(test)]
mod railing_tests;
mod railings;
#[cfg(test)]
mod ramp_tests;
mod ramps;
mod roofs;
mod room_labels;
mod room_materials;
#[cfg(test)]
mod room_separation_line_tests;
mod room_separation_lines;
mod room_tags;
mod section_callouts;
mod section_dimensions;
mod section_editor;
mod section_fills;
mod selection;
mod selection_filters;
mod sheet_index;
mod sheet_layout;
mod sheet_sources;
#[cfg(test)]
mod stair_tests;
mod stairs;
pub(super) mod temporary;
mod text_notes;
mod transforms;
mod wall_assembly_array;
mod wall_level_copy;
mod wall_set_copy;
mod wall_set_move;
mod wall_snaps;
use os_model::{
    DimensionEndpoint, DimensionParams, DimensionReference, Opening, OpeningDefinition,
    OpeningKind, OpeningParams, OpeningType, OpeningTypeParams, ResolvedOpening, Sheet,
    SheetParams, SheetViewport,
};
use os_render::{
    plan::{PlanCamera, PlanContext, PlanDimensionItem, PlanDrawing, PlanFloorItem},
    sheet::{
        PaperColor, PaperMarkKind, PaperSheetInfo, PaperViewport, SheetPage, compose_sheet_views,
    },
};
use std::{
    collections::BTreeMap,
    io::Write,
    path::{Path, PathBuf},
    thread::JoinHandle,
};
#[cfg(test)]
mod ceiling_tests;
#[cfg(test)]
mod detail_line_tests;
#[cfg(test)]
mod endpoint_tests;
mod floor_properties;
#[cfg(test)]
mod floor_tests;
#[cfg(test)]
mod opening_tests;
#[cfg(feature = "external-plugins")]
mod providers;
#[cfg(test)]
mod roof_tests;
#[cfg(test)]
mod section_dimension_tests;
#[cfg(test)]
mod section_drafting_tests;
#[cfg(test)]
mod section_tests;
#[cfg(test)]
mod sheet_tests;
#[cfg(test)]
mod standalone_drafting_tests;

const ENDPOINT_RADIUS: f32 = 6.0;
const ENDPOINT_HIT_RADIUS: f32 = 10.0;
const FLOOR_VERTEX_RADIUS: f32 = 6.0;
const FLOOR_VERTEX_HIT_RADIUS: f32 = 10.0;
const SECTION_VIEW_PADDING_M: f64 = 0.25;
const SHEET_VIEWPORT_CENTER_MM: Point2 = Point2 { x: 210.0, y: 128.0 };
const SHEET_VIEWPORT_SIZE_MM: Point2 = Point2 { x: 360.0, y: 220.0 };

fn next_sheet_number(model: &Model) -> Result<String> {
    (101..=9_999)
        .map(|index| format!("A{index:03}"))
        .find(|number| {
            !model
                .sheets
                .values()
                .any(|sheet| sheet.parameters.number.trim().eq_ignore_ascii_case(number))
        })
        .ok_or_else(|| Error::Invalid("no available A-series sheet number".into()))
}

#[cfg(test)]
fn next_sheet_detail_number(viewports: &[SheetViewport]) -> String {
    (1..=os_model::MAX_SHEET_VIEWPORTS + 1)
        .map(|number| number.to_string())
        .find(|number| {
            !viewports
                .iter()
                .any(|viewport| viewport.detail_number == *number)
        })
        .expect("a sheet with at most 64 viewports has an available detail number")
}

struct PendingSheetPdf {
    sheet: Option<Id>,
    path: PathBuf,
    bytes: Vec<u8>,
    replace: bool,
    session: Id,
    revision: u64,
    provider_signature: Vec<(String, Id)>,
}

fn sheet_pdf_path(text: &str) -> Result<PathBuf> {
    let path = PathBuf::from(text.trim());
    os_core::ensure(
        !path.as_os_str().is_empty()
            && path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf")),
        "Choose a file path ending in .pdf.",
    )?;
    Ok(path)
}

fn write_sheet_pdf(path: &Path, bytes: &[u8], replace: bool) -> Result<()> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(parent)
        .map_err(|error| Error::Storage(error.to_string()))?;
    file.write_all(bytes)
        .and_then(|()| file.as_file_mut().sync_all())
        .map_err(|error| Error::Storage(error.to_string()))?;
    if replace {
        file.persist(path)
            .map_err(|error| Error::Storage(error.to_string()))?;
    } else {
        file.persist_noclobber(path)
            .map_err(|error| Error::Storage(error.to_string()))?;
    }
    Ok(())
}

fn sheet_fit_rect(
    available: egui::Rect,
    width_mm: f64,
    height_mm: f64,
) -> Option<(egui::Rect, f32)> {
    if !width_mm.is_finite() || !height_mm.is_finite() || width_mm <= 0.0 || height_mm <= 0.0 {
        return None;
    }
    let available = available.shrink(24.0);
    if available.width() <= 0.0 || available.height() <= 0.0 {
        return None;
    }
    let scale = (available.width() / width_mm as f32).min(available.height() / height_mm as f32);
    if !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let size = egui::vec2(width_mm as f32 * scale, height_mm as f32 * scale);
    Some((
        egui::Rect::from_center_size(available.center(), size),
        scale,
    ))
}

fn paper_to_screen(point_mm: Point2, page: egui::Rect, scale: f32) -> egui::Pos2 {
    page.min + egui::vec2(point_mm.x as f32 * scale, point_mm.y as f32 * scale)
}

fn paint_sheet_page(painter: &egui::Painter, bounds: egui::Rect, page: &SheetPage) -> Result<()> {
    let Some((page_rect, scale)) = sheet_fit_rect(bounds, page.width_mm, page.height_mm) else {
        return Err(Error::Invalid("sheet preview has no usable area".into()));
    };
    painter.rect_filled(page_rect, 0.0, egui::Color32::WHITE);
    painter.rect_stroke(
        page_rect,
        0.0,
        egui::Stroke::new(1.0, egui::Color32::DARK_GRAY),
        egui::StrokeKind::Inside,
    );
    paint_paper_marks(painter, page_rect, scale, page.marks())
}

fn paint_paper_marks(
    painter: &egui::Painter,
    page_rect: egui::Rect,
    scale: f32,
    marks: &[os_render::sheet::PaperMark],
) -> Result<()> {
    let color = |color: PaperColor| egui::Color32::from_rgb(color.red, color.green, color.blue);
    for mark in marks {
        let clip = mark.clip.map_or(page_rect, |clip| {
            egui::Rect::from_min_max(
                paper_to_screen(clip.min_mm, page_rect, scale),
                paper_to_screen(clip.max_mm, page_rect, scale),
            )
            .intersect(page_rect)
        });
        if clip.is_negative() {
            continue;
        }
        let painter = painter.with_clip_rect(clip);
        match &mark.kind {
            PaperMarkKind::Path {
                points_mm,
                closed,
                stroke,
                fill,
            } => {
                let points: Vec<_> = points_mm
                    .iter()
                    .map(|point| paper_to_screen(*point, page_rect, scale))
                    .collect();
                let egui_stroke = stroke.map_or(egui::Stroke::NONE, |stroke| {
                    egui::Stroke::new(
                        (stroke.width_mm as f32 * scale).clamp(0.35, 8.0),
                        color(stroke.color),
                    )
                });
                let dashed = stroke.is_some_and(|stroke| stroke.dashed);
                if *closed && let Some(fill) = fill {
                    painter.add(egui::Shape::convex_polygon(
                        points.clone(),
                        color(*fill),
                        if dashed {
                            egui::Stroke::NONE
                        } else {
                            egui_stroke
                        },
                    ));
                }
                if !(*closed && fill.is_some() && !dashed) {
                    let plan_stroke = stroke.map(|stroke| os_render::plan::PlanStroke {
                        color: [stroke.color.red, stroke.color.green, stroke.color.blue],
                        weight_mm: stroke.width_mm,
                        dashed: stroke.dashed,
                    });
                    let mut phase = 0.0;
                    for segment in points.windows(2) {
                        paint_plan_line(
                            &painter,
                            segment[0],
                            segment[1],
                            plan_stroke,
                            egui_stroke,
                            scale,
                            &mut phase,
                        )?;
                    }
                    if *closed && let (Some(first), Some(last)) = (points.first(), points.last()) {
                        paint_plan_line(
                            &painter,
                            *last,
                            *first,
                            plan_stroke,
                            egui_stroke,
                            scale,
                            &mut phase,
                        )?;
                    }
                }
            }
            PaperMarkKind::Text {
                baseline_mm,
                text,
                size_mm,
                color: text_color,
            } => {
                painter.text(
                    paper_to_screen(*baseline_mm, page_rect, scale),
                    egui::Align2::LEFT_BOTTOM,
                    text,
                    egui::FontId::proportional((*size_mm as f32 * scale).max(1.0)),
                    color(*text_color),
                );
            }
        }
    }
    Ok(())
}

fn paint_native_annotation_marks(
    painter: &egui::Painter,
    rect: egui::Rect,
    context: PlanContext,
    camera: PlanCamera,
    marks: &[os_render::sheet::PaperMark],
) -> Result<()> {
    let scale = context.scale_denominator * camera.pixels_per_metre / 1000.;
    let offset = Point2::new(
        2500. - f64::from(rect.width()) / (2. * scale),
        2500. - f64::from(rect.height()) / (2. * scale),
    );
    let local = |p: Point2| Point2::new(p.x - offset.x, p.y - offset.y);
    // Rebase in f64 before conversion to egui coordinates, including at large zoom.
    let marks: Vec<_> = marks
        .iter()
        .cloned()
        .map(|mut m| {
            if let Some(c) = &mut m.clip {
                c.min_mm = local(c.min_mm);
                c.max_mm = local(c.max_mm);
            }
            match &mut m.kind {
                PaperMarkKind::Path { points_mm, .. } => {
                    for p in points_mm {
                        *p = local(*p);
                    }
                }
                PaperMarkKind::Text { baseline_mm, .. } => *baseline_mm = local(*baseline_mm),
            }
            m
        })
        .collect();
    paint_paper_marks(painter, rect, scale as f32, &marks)
}

struct EndpointDrag {
    mode: WallEdit,
    origin: egui::Pos2,
    moved: bool,
}

fn endpoint_handles(
    wall: &WallParams,
    context: PlanContext,
    camera: PlanCamera,
    rect: egui::Rect,
) -> Vec<(WallEdit, egui::Pos2)> {
    if !wall.path.is_straight() {
        return Vec::new();
    }
    [
        (WallEdit::ResizeStart, wall.start()),
        (WallEdit::ResizeEnd, wall.end()),
    ]
    .into_iter()
    .filter_map(|(mode, point)| {
        let point = context.basis.world_to_plane(point).ok()?;
        if context.crop.is_some_and(|crop| {
            point.x < crop.min.x
                || point.x > crop.max.x
                || point.y < crop.min.y
                || point.y > crop.max.y
        }) {
            return None;
        }
        let screen = camera
            .project(point, [f64::from(rect.width()), f64::from(rect.height())])
            .ok()?;
        let pos = rect.min + egui::vec2(screen.x as f32, screen.y as f32);
        (pos.is_finite() && rect.contains(pos)).then_some((mode, pos))
    })
    .collect()
}

fn hit_endpoint(handles: &[(WallEdit, egui::Pos2)], pointer: egui::Pos2) -> Option<WallEdit> {
    handles
        .iter()
        .filter_map(|(mode, pos)| {
            let distance = pos.distance_sq(pointer);
            (distance <= ENDPOINT_HIT_RADIUS * ENDPOINT_HIT_RADIUS).then_some((*mode, distance))
        })
        // Start precedes end in the handles list; min_by preserves the first tie.
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(mode, _)| mode)
}

fn floor_vertex_handles(
    floor: &PlanFloorItem,
    context: PlanContext,
    camera: PlanCamera,
    rect: egui::Rect,
) -> Vec<(usize, usize, egui::Pos2)> {
    let size = [f64::from(rect.width()), f64::from(rect.height())];
    std::iter::once(&floor.boundary)
        .chain(floor.holes.iter())
        .enumerate()
        .flat_map(|(ring_index, ring)| {
            ring.iter()
                .enumerate()
                .filter_map(move |(vertex_index, point)| {
                    if !point_in_plan_crop(context, *point) {
                        return None;
                    }
                    let screen = camera.project(*point, size).ok()?;
                    let position = rect.min + egui::vec2(screen.x as f32, screen.y as f32);
                    (position.is_finite() && rect.contains(position)).then_some((
                        ring_index,
                        vertex_index,
                        position,
                    ))
                })
        })
        .collect()
}

fn hit_floor_vertex(
    handles: &[(usize, usize, egui::Pos2)],
    pointer: egui::Pos2,
) -> Option<(usize, usize, f32)> {
    handles
        .iter()
        .filter_map(|(ring_index, vertex_index, position)| {
            let distance = position.distance_sq(pointer);
            (distance <= FLOOR_VERTEX_HIT_RADIUS * FLOOR_VERTEX_HIT_RADIUS).then_some((
                *ring_index,
                *vertex_index,
                distance,
            ))
        })
        .min_by(|a, b| {
            a.2.total_cmp(&b.2)
                .then_with(|| a.0.cmp(&b.0))
                .then_with(|| a.1.cmp(&b.1))
        })
}

pub(super) fn point_in_plan_crop(context: PlanContext, point: Point2) -> bool {
    context.crop.is_none_or(|crop| {
        point.x >= crop.min.x
            && point.x <= crop.max.x
            && point.y >= crop.min.y
            && point.y <= crop.max.y
    })
}

fn point_in_annotation_crop(context: PlanContext, point: Point2) -> bool {
    point_in_plan_crop(
        PlanContext {
            crop: context.annotation_bounds(),
            ..context
        },
        point,
    )
}

fn screen_rect_inside_plan_crop(
    context: PlanContext,
    camera: PlanCamera,
    rect: egui::Rect,
    size: [f64; 2],
    bounds: egui::Rect,
) -> Result<bool> {
    if context.crop.is_none() {
        return Ok(true);
    }
    for corner in [
        bounds.min,
        egui::pos2(bounds.max.x, bounds.min.y),
        bounds.max,
        egui::pos2(bounds.min.x, bounds.max.y),
    ] {
        let local = corner - rect.min;
        let point = camera.unproject(Point2::new(f64::from(local.x), f64::from(local.y)), size)?;
        if !point_in_plan_crop(context, point) {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(super) fn clip_plan_segment(
    a: Point2,
    b: Point2,
    crop: Option<os_geometry::plan::PlanCrop>,
) -> Option<(Point2, Point2)> {
    let Some(crop) = crop else {
        return Some((a, b));
    };
    let delta = Point2::new(b.x - a.x, b.y - a.y);
    let mut enter: f64 = 0.0;
    let mut leave: f64 = 1.0;
    for (p, q) in [
        (-delta.x, a.x - crop.min.x),
        (delta.x, crop.max.x - a.x),
        (-delta.y, a.y - crop.min.y),
        (delta.y, crop.max.y - a.y),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
            continue;
        }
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
    Some((
        Point2::new(a.x + delta.x * enter, a.y + delta.y * enter),
        Point2::new(a.x + delta.x * leave, a.y + delta.y * leave),
    ))
}

fn paint_room_outline(
    painter: &egui::Painter,
    boundary: &[Point2],
    context: PlanContext,
    camera: PlanCamera,
    rect: egui::Rect,
    stroke: egui::Stroke,
    appearance: Option<os_render::plan::PlanStroke>,
) -> Result<()> {
    let size = [f64::from(rect.width()), f64::from(rect.height())];
    let mut phase_mm = 0.0;
    for (a, b) in boundary
        .iter()
        .zip(boundary.iter().cycle().skip(1))
        .take(boundary.len())
    {
        let Some((a, b)) = clip_plan_segment(*a, *b, context.crop) else {
            continue;
        };
        let a = camera.project(a, size)?;
        let b = camera.project(b, size)?;
        os_core::ensure(
            [a.x, a.y, b.x, b.y]
                .iter()
                .all(|coordinate| coordinate.abs() < f64::from(f32::MAX) / 2.0),
            "room boundary exceeds screen coordinate range",
        )?;
        paint_plan_line(
            painter,
            egui::pos2(rect.left() + a.x as f32, rect.top() + a.y as f32),
            egui::pos2(rect.left() + b.x as f32, rect.top() + b.y as f32),
            appearance,
            stroke,
            (camera.pixels_per_metre * context.scale_denominator / 1000.0) as f32,
            &mut phase_mm,
        )?;
    }
    Ok(())
}

fn paint_floor_graphic(
    painter: &egui::Painter,
    context: PlanContext,
    camera: PlanCamera,
    rect: egui::Rect,
    floor: &PlanFloorItem,
    selected: bool,
    appearance: Option<os_render::plan::PlanStroke>,
) -> Result<()> {
    let size = [f64::from(rect.width()), f64::from(rect.height())];
    let clip = if let Some(crop) = context.crop {
        let a = camera.project(Point2::new(crop.min.x, crop.max.y), size)?;
        let b = camera.project(Point2::new(crop.max.x, crop.min.y), size)?;
        os_core::ensure(
            [a.x, a.y, b.x, b.y]
                .iter()
                .all(|coordinate| coordinate.is_finite() && coordinate.abs() < 1e8),
            "floor crop exceeds screen coordinate range",
        )?;
        rect.intersect(egui::Rect::from_min_max(
            rect.min + egui::vec2(a.x as f32, a.y as f32),
            rect.min + egui::vec2(b.x as f32, b.y as f32),
        ))
    } else {
        rect
    };
    if clip.is_negative() {
        return Ok(());
    }
    let clipped = painter.with_clip_rect(clip);
    let screen: Vec<_> = floor
        .vertices
        .iter()
        .map(|point| {
            let point = camera.project(*point, size)?;
            os_core::ensure(
                point.x.abs() < f64::from(f32::MAX) / 2.0
                    && point.y.abs() < f64::from(f32::MAX) / 2.0,
                "floor exceeds screen coordinate range",
            )?;
            Ok(rect.min + egui::vec2(point.x as f32, point.y as f32))
        })
        .collect::<Result<_>>()?;
    let fill = if selected {
        theme::SELECTED
    } else {
        theme::SURFACE.gamma_multiply(0.32)
    };
    if floor.role != os_geometry::plan::PlanRole::Overhead {
        for [a, b, c] in &floor.triangles {
            clipped.add(egui::Shape::convex_polygon(
                vec![
                    screen[*a as usize],
                    screen[*b as usize],
                    screen[*c as usize],
                ],
                fill,
                egui::Stroke::NONE,
            ));
        }
    }
    let stroke = egui::Stroke::new(
        if selected { 2.0 } else { 1.0 },
        if selected {
            theme::ACCENT
        } else {
            theme::MUTED
        },
    );
    let px_per_paper_mm = (camera.pixels_per_metre * context.scale_denominator / 1000.0) as f32;
    let appearance = appearance.map(|mut style| {
        if selected {
            let [red, green, blue, _] = theme::ACCENT.to_array();
            style.color = [red, green, blue];
        }
        style
    });
    let mut phase_mm = 0.0;
    let mut vertex_offset = 0;
    for ring in std::iter::once(&floor.boundary).chain(floor.holes.iter()) {
        let ring_screen = &screen[vertex_offset..vertex_offset + ring.len()];
        for (a, b) in ring_screen
            .iter()
            .zip(ring_screen.iter().cycle().skip(1))
            .take(ring_screen.len())
        {
            paint_plan_line(
                &clipped,
                *a,
                *b,
                appearance,
                stroke,
                px_per_paper_mm,
                &mut phase_mm,
            )?;
        }
        vertex_offset += ring.len();
    }
    Ok(())
}

fn paint_plan_line(
    painter: &egui::Painter,
    start: egui::Pos2,
    end: egui::Pos2,
    appearance: Option<os_render::plan::PlanStroke>,
    fallback: egui::Stroke,
    pixels_per_paper_mm: f32,
    phase_mm: &mut f32,
) -> Result<()> {
    let Some(style) = appearance else {
        painter.line_segment([start, end], fallback);
        return Ok(());
    };
    os_core::ensure(
        pixels_per_paper_mm.is_finite() && pixels_per_paper_mm > 0.0,
        "invalid screen scale for plan appearance",
    )?;
    let color = egui::Color32::from_rgb(style.color[0], style.color[1], style.color[2]);
    let stroke = egui::Stroke::new(
        (style.weight_mm as f32 * pixels_per_paper_mm).max(0.1),
        color,
    );
    if !style.dashed {
        painter.line_segment([start, end], stroke);
        return Ok(());
    }
    let delta = end - start;
    let length = delta.length();
    if length <= f32::EPSILON {
        return Ok(());
    }
    let length_mm = length / pixels_per_paper_mm;
    os_core::ensure(
        length_mm.is_finite() && length_mm <= 20_000.0,
        "dashed plan stroke exceeds the display segment budget",
    )?;
    let mut offset = 0.0_f32;
    let mut count = 0usize;
    while offset < length_mm {
        count += 1;
        os_core::ensure(
            count <= 4096,
            "dashed plan stroke exceeds the display segment budget",
        )?;
        let phase = (*phase_mm + offset).rem_euclid(4.5);
        let (advance, draw) = if phase < 3.0 {
            ((3.0 - phase).min(length_mm - offset), true)
        } else {
            ((4.5 - phase).min(length_mm - offset), false)
        };
        if draw {
            let a = start + delta * (offset / length_mm);
            let b = start + delta * ((offset + advance) / length_mm);
            painter.line_segment([a, b], stroke);
        }
        offset += advance.max(f32::EPSILON);
    }
    *phase_mm = (*phase_mm + length_mm).rem_euclid(4.5);
    Ok(())
}

fn paint_dimension_graphic(
    painter: &egui::Painter,
    context: PlanContext,
    camera: PlanCamera,
    rect: egui::Rect,
    size: [f64; 2],
    dimension: &PlanDimensionItem,
    selected: bool,
) -> Result<()> {
    let color = if dimension.diagnostic.is_some() {
        theme::ERROR
    } else if selected {
        theme::ACCENT
    } else {
        theme::TEXT
    };
    let screen = |point: Point2| -> Result<egui::Pos2> {
        let point = camera.project(point, size)?;
        os_core::ensure(
            point.x.abs() < f64::from(f32::MAX) / 2.0 && point.y.abs() < f64::from(f32::MAX) / 2.0,
            "dimension exceeds screen coordinate range",
        )?;
        Ok(egui::pos2(
            rect.left() + point.x as f32,
            rect.top() + point.y as f32,
        ))
    };
    for dimension in dimension.graphics() {
        if dimension.value_m.is_some() {
            let stroke = egui::Stroke::new(if selected { 1.8 } else { 1.2 }, color);
            for (start, end) in dimension.lines() {
                if let Some((start, end)) = clip_plan_segment(start, end, context.crop) {
                    painter.line_segment([screen(start)?, screen(end)?], stroke);
                }
            }
            if let Some((clipped_start, clipped_end)) =
                clip_plan_segment(dimension.line_start, dimension.line_end, context.crop)
            {
                let start = screen(clipped_start)?;
                let end = screen(clipped_end)?;
                let dx = end.x - start.x;
                let dy = end.y - start.y;
                let length = dx.hypot(dy);
                if length.is_finite() && length > 1e-3 {
                    let tick = egui::vec2(-dy / length * 4.0, dx / length * 4.0);
                    for (at, original_endpoint) in
                        [(start, dimension.line_start), (end, dimension.line_end)]
                    {
                        let tick_start = at - tick;
                        let tick_end = at + tick;
                        let tick_bounds = egui::Rect::from_two_pos(tick_start, tick_end);
                        if point_in_plan_crop(context, original_endpoint)
                            && screen_rect_inside_plan_crop(
                                context,
                                camera,
                                rect,
                                size,
                                tick_bounds,
                            )?
                        {
                            painter.line_segment([tick_start, tick_end], stroke);
                        }
                    }
                }
            }
        } else if point_in_plan_crop(context, dimension.orphan_hint) {
            let at = screen(dimension.orphan_hint)?;
            let marker_bounds = egui::Rect::from_center_size(at, egui::vec2(12.0, 12.0));
            if screen_rect_inside_plan_crop(context, camera, rect, size, marker_bounds)? {
                painter.circle_filled(at, 6.0, color);
                painter.text(
                    at,
                    egui::Align2::CENTER_CENTER,
                    "!",
                    egui::FontId::proportional(11.0),
                    theme::CANVAS,
                );
            }
        }
    }
    let units = crate::plan_units::get(painter.ctx());
    let labels = dimension.screen_labels_in(context, camera, size, units)?;
    let chain = dimension.spans.iter().any(|s| s.shared_start_witness);
    for (dimension, label) in dimension.graphics().zip(labels) {
        if let Some([min, max]) = label {
            let bounds = egui::Rect::from_min_max(
                rect.min + egui::vec2(min.x as f32, min.y as f32),
                rect.min + egui::vec2(max.x as f32, max.y as f32),
            );
            if chain {
                // Mask witness strokes directly behind a short measurement.
                painter.rect_filled(bounds.shrink2(egui::vec2(1., 0.)), 0., theme::CANVAS);
            }
            painter
                .with_clip_rect(painter.clip_rect().intersect(bounds))
                .text(
                    bounds.center(),
                    egui::Align2::CENTER_CENTER,
                    dimension.label_in(units),
                    egui::FontId::monospace(12.0),
                    color,
                );
        }
    }
    Ok(())
}

fn paint_angular_graphic(
    painter: &egui::Painter,
    context: PlanContext,
    camera: PlanCamera,
    rect: egui::Rect,
    graphic: &os_render::plan::PlanAngularDimension,
    selected: bool,
) -> Result<()> {
    let size = [f64::from(rect.width()), f64::from(rect.height())];
    let color = if graphic.diagnostic.is_some() {
        theme::ERROR
    } else if selected {
        theme::ACCENT
    } else {
        theme::TEXT
    };
    let screen = |p| -> Result<egui::Pos2> {
        let p = camera.project(p, size)?;
        os_core::ensure(
            p.x.abs() < f64::from(f32::MAX) / 2.0 && p.y.abs() < f64::from(f32::MAX) / 2.0,
            "angular screen coordinate overflow",
        )?;
        Ok(rect.min + egui::vec2(p.x as f32, p.y as f32))
    };
    for (a, b) in graphic.segments(context)? {
        painter.line_segment(
            [screen(a)?, screen(b)?],
            egui::Stroke::new(if selected { 1.8 } else { 1.2 }, color),
        );
    }
    if let Some([a, b]) = graphic.label_bounds(context, camera, size)? {
        let bounds = egui::Rect::from_min_max(
            rect.min + egui::vec2(a.x as f32, a.y as f32),
            rect.min + egui::vec2(b.x as f32, b.y as f32),
        );
        painter
            .with_clip_rect(painter.clip_rect().intersect(bounds))
            .text(
                bounds.center(),
                egui::Align2::CENTER_CENTER,
                graphic.label(),
                egui::FontId::monospace(12.0),
                color,
            );
    }
    Ok(())
}

fn preview_dimension(
    first: Point2,
    second: Point2,
    placement: Point2,
    entity: Id,
) -> Option<PlanDimensionItem> {
    let dx = second.x - first.x;
    let dy = second.y - first.y;
    let value_m = dx.hypot(dy);
    if !value_m.is_finite() || value_m <= 1e-6 {
        return None;
    }
    let normal = Point2::new(-dy / value_m, dx / value_m);
    let offset = (placement.x - first.x) * normal.x + (placement.y - first.y) * normal.y;
    let offset = Point2::new(normal.x * offset, normal.y * offset);
    Some(PlanDimensionItem {
        spans: Vec::new(),
        shared_start_witness: false,
        entity,
        witness_start: first,
        witness_end: second,
        line_start: Point2::new(first.x + offset.x, first.y + offset.y),
        line_end: Point2::new(second.x + offset.x, second.y + offset.y),
        value_m: Some(value_m),
        orphan_hint: placement,
        diagnostic: None,
    })
}

/// Session preferences; never stored as model geometry or history.
#[derive(Clone, Copy)]
struct SnapOptions {
    enabled: bool,
    endpoints: bool,
    intersections: bool,
    perpendicular: bool,
    tangents: bool,
    centers: bool,
    quadrants: bool,
    midpoints: bool,
    nearest: bool,
    axis_extensions: bool,
}
impl Default for SnapOptions {
    fn default() -> Self {
        Self {
            enabled: true,
            endpoints: true,
            intersections: true,
            perpendicular: true,
            tangents: true,
            centers: true,
            quadrants: true,
            midpoints: true,
            nearest: true,
            axis_extensions: false,
        }
    }
}

impl SnapOptions {
    /// Shared free-point policy. Host station and label tools have narrower targets.
    fn point_query(
        self,
        camera: PlanCamera,
        viewport: [f64; 2],
        pointer: Point2,
        anchor: Option<Point2>,
        exclude_entity: Option<Id>,
    ) -> os_render::snapping::SnapRequest {
        os_render::snapping::SnapRequest {
            query: os_render::snapping::SnapQuery {
                camera,
                viewport,
                pointer,
                radius_pixels: 12.0,
                endpoints: self.enabled && self.endpoints,
                midpoints: self.enabled && self.midpoints,
                intersections: self.enabled && self.intersections,
                perpendicular_from: anchor.filter(|_| self.enabled && self.perpendicular),
                nearest: self.enabled && self.nearest,
                axis_extensions: self.enabled && self.axis_extensions,
                exclude_entity,
            },
            centers: self.enabled && self.centers,
            quadrants: self.enabled && self.quadrants,
            tangent_from: anchor.filter(|_| self.enabled && self.tangents),
        }
    }
}

pub(super) struct RoomRepair {
    id: Id,
    context: PlanContext,
    drawing: Id,
    providers: Vec<(String, Id)>,
}

#[derive(Default)]
pub(super) struct PlanWorkspace {
    navigation: navigation::Navigation,
    demolition: Option<demolition::Draft>,
    demolition_claimed: bool,
    facade: Option<facades::Draft>,
    facade_pointer_claimed: bool,
    elevation: elevations::State,
    area_selection: selection::State,
    overlap_selection: overlap_selection::State,
    selection_filters: selection_filters::SelectionFilters,
    selection_filter_session: Option<Id>,
    temporary: temporary::State,
    crop: crop::State,
    callouts: callouts::State,
    section_callouts: section_callouts::State,
    room_tag_draft: Option<room_tags::Draft>,
    opening_tag_draft: Option<opening_tags::Draft>,
    opening_tag_batch: Option<opening_tag_batch::Batch>,
    opening_renumber: Option<opening_renumber::Batch>,
    opening_tag_pointer_claimed: bool,
    detail_line_draft: Option<detail_lines::Draft>,
    text_notes: text_notes::State,
    drafting_view: Option<drafting_views::Draft>,
    pub(super) plan_duplicate: Option<plan_duplication::Draft>,
    pub(super) hidden_openings: Option<hidden_openings::Draft>,
    detail_line_pointer_claimed: bool,
    room_separation_line_draft: Option<room_separation_lines::Draft>,
    room_separation_line_pointer_claimed: bool,
    room_tag_pointer_claimed: bool,
    endpoint_drag: Option<EndpointDrag>,
    junction_drag: Option<junctions::JunctionDrag>,
    transform: Option<transforms::Draft>,
    transform_claimed: bool,
    wall_set_move: Option<wall_set_move::Draft>,
    group_name: String,
    wall_level_copy: Option<wall_level_copy::Draft>,
    pub(super) clipboard_canvas: Option<egui::Id>,
    pub(super) idle_split_input: bool,
    pub(super) opening_shortcut_allowed: bool,
    pub(super) opening_shortcut_initial_focus: Option<egui::Id>,
    clipboard_paste_seen: bool,
    // Fresh wall and dimension IDs from this capture are excluded only from clipboard source comparison.
    clipboard_placements: BTreeSet<Id>,
    assembly_clipboard: Option<std::rc::Rc<wall_set_move::Draft>>,
    wall_set_move_claimed: bool,
    opening_move: Option<crate::opening_tools::OpeningMove>,
    opening_move_claimed: bool,
    opening_flip: Option<crate::opening_tools::OpeningFlip>,
    opening_flip_claimed: bool,
    opening_spacing: Option<crate::opening_tools::spacing::Draft>,
    opening_spacing_claimed: bool,
    opening_rehost: Option<crate::opening_tools::OpeningRehost>,
    opening_rehost_claimed: bool,
    opening_align: Option<opening_align::Draft>,
    opening_align_claimed: bool,
    opening_pose: Option<opening_pose::Draft>,
    opening_pose_claimed: bool,
    opening_array: Option<opening_array::Draft>,
    opening_array_claimed: bool,
    opening_type_assignment: Option<opening_type_assignment::Draft>,
    opening_type_assignment_claimed: bool,
    opening_batch_edit: Option<opening_batch_edit::Draft>,
    opening_batch_edit_claimed: bool,
    // Retain ownership after cancellation until button-up, so the same press
    // cannot turn into a pan or selection. This is not a live wall draft.
    endpoint_pointer_claimed: bool,
    section_placement: Option<SectionPlacementDraft>,
    section_dimension: Option<section_dimensions::Draft>,
    section_dimension_claimed: bool,
    section_pointer_claimed: bool,
    #[cfg(feature = "external-plugins")]
    providers: providers::Providers,
    pub(super) canvas_rect: Option<egui::Rect>,
    pub active: Option<Id>,
    pub active_sheet: Option<Id>,
    pub split: bool,
    pub(super) room_placement_active: bool,
    pub(super) room_repair: Option<RoomRepair>,
    room_repair_claimed: bool,
    dimension_draft: Option<DimensionDraft>,
    dimension_repair_claimed: bool,
    dimension_pointer_claimed: bool,
    opening_placement: Option<OpeningPlacementDraft>,
    opening_width_claimed: bool,
    floor_sketch: Option<FloorSketchDraft>,
    curtain_draft: Option<curtains::Draft>,
    pub(super) curtain_properties: Option<curtain_properties::Draft>,
    curtain_pointer_claimed: bool,
    floor_hole_sketch: Option<FloorHoleSketchDraft>,
    pub(super) floor_properties: Option<floor_properties::Draft>,
    floor_visibility_cache: Option<(Id, Id, bool)>,
    column_placement: Option<columns::Placement>,
    column_move: Option<column_move::Draft>,
    column_move_claimed: bool,
    column_edit: Option<columns::Edit>,
    column_pointer_claimed: bool,
    casework_placement: Option<casework::Placement>,
    casework_edit: Option<casework::Edit>,
    casework_pointer_claimed: bool,
    stair_placement: Option<stairs::Placement>,
    ramp_placement: Option<ramps::Placement>,
    roof_draft: Option<roofs::Draft>,
    ceiling_draft: Option<ceilings::Draft>,
    roof_pointer_claimed: bool,
    stair_edit: Option<stairs::Edit>,
    ramp_edit: Option<ramps::Edit>,
    railing_edit: Option<railings::Edit>,
    stair_pointer_claimed: bool,
    ramp_pointer_claimed: bool,
    floor_vertex_drag: Option<FloorVertexDrag>,
    toolbar_height: f32,
    session: Option<Id>,
    cameras: BTreeMap<Id, PlanCamera>,
    desired: Option<PlanContext>,
    drawing_link_stamp: Option<Id>,
    pending: Option<(JoinHandle<Result<PlanDrawing>>, bool)>,
    reference_ticket: Option<Id>,
    pub(super) drawing: Option<PlanDrawing>,
    error: Option<String>,
    attempted: bool,
    snaps: SnapOptions,
    pdf_path: String,
    pending_pdf: Option<PendingSheetPdf>,
    sheet_sources: sheet_sources::State,
    sheet_index: sheet_index::State,
    sheet_draft: Option<sheet_layout::Draft>,
    issues: drawing_issues::State,
}

#[derive(Clone)]
struct DimensionAnchorDraft {
    reference: DimensionReference,
    point: Point2,
}

struct SectionPlacementDraft {
    #[cfg(test)]
    numeric_rects: BTreeMap<&'static str, egui::Rect>,
    settings: Option<os_model::SectionViewSettings>,
    editing: Option<Id>,
    context: PlanContext,
    session: Id,
    revision: u64,
    provider_signature: Vec<(String, Id)>,
    first: Option<Point2>,
    bottom_elevation: f64,
    top_elevation: f64,
}

struct DimensionDraft {
    displayed_drawing_identity: Option<Id>,
    session: Id,
    revision: u64,
    wall_activation: Option<Id>,
    repair: Option<DimensionRepair>,
    layout: os_model::DimensionLayout,
    additional: Vec<DimensionAnchorDraft>,
    placing: bool,
    provider_signature: Vec<(String, Id)>,
    drawing_identity: Option<Id>,
    context: PlanContext,
    first: Option<DimensionAnchorDraft>,
    second: Option<DimensionAnchorDraft>,
}

struct DimensionRepair {
    id: Id,
    anchor: usize,
    original: DimensionParams,
    session: Id,
    revision: u64,
    wall_activation: Option<Id>,
    displayed_drawing: Id,
}

// Only absent or releveled anchors permit an intermediate repair. Geometry is
// validated in full as soon as every reference can be resolved on the plan level.
fn dimension_unavailable_anchors(
    parameters: &DimensionParams,
    model: &os_model::Model,
) -> Vec<usize> {
    let level = model
        .views
        .get(&parameters.view)
        .and_then(|view| view.parameters.level);
    parameters
        .references()
        .enumerate()
        .filter_map(|(index, reference)| {
            level
                .is_none_or(|level| {
                    matches!(
                        reference.resolve(model, level),
                        Err(os_model::DimensionDiagnostic::MissingWall
                            | os_model::DimensionDiagnostic::MissingOpening
                            | os_model::DimensionDiagnostic::MissingOpeningHost
                            | os_model::DimensionDiagnostic::WrongLevel)
                    )
                })
                .then_some(index + 1)
        })
        .collect()
}

#[derive(Clone)]
struct OpeningPlacementDraft {
    context: PlanContext,
    activation: Option<Id>,
    provider_signature: Vec<(String, Id)>,
    session: Id,
    revision: u64,
    kind: OpeningKind,
    type_id: Option<Id>,
    source: Option<Id>,
    tag_on_placement: bool,
    number_on_placement: bool,
    draw_width: bool,
    width_drag: Option<OpeningWidthDrag>,
    orientation: placement_orientation::Intent,
    exact_width: placement_width::Intent,
    exact_position: Option<placement_position::ExactPosition>,
    width_snaps: SnapOptions,
    snap: placement_snap::Intent,
}

#[derive(Clone)]
struct OpeningWidthDrag {
    host: Id,
    start: f64,
    end: Option<f64>,
    drawing: Id,
    camera: PlanCamera,
    canvas: egui::Rect,
}

struct FloorSketchDraft {
    context: PlanContext,
    session: Id,
    revision: u64,
    provider_signature: Vec<(String, Id)>,
    name: String,
    material: Option<Id>,
    points: Vec<Point2>,
    thickness: String,
    top_offset: String,
}

#[derive(Clone)]
struct FloorHoleSketchDraft {
    id: Id,
    context: PlanContext,
    session: Id,
    revision: u64,
    provider_signature: Vec<(String, Id)>,
    drawing_identity: Id,
    original: os_model::FloorParams,
    points: Vec<Point2>,
}

impl FloorHoleSketchDraft {
    fn current(
        &self,
        editor: &Editor,
        active: Option<Id>,
        selected: Option<Id>,
        drawing: Option<&PlanDrawing>,
    ) -> bool {
        let visible_floor = drawing.is_some_and(|drawing| {
            drawing.identity() == self.drawing_identity
                && drawing
                    .floors(self.context)
                    .ok()
                    .is_some_and(|floors| floors.iter().any(|floor| floor.entity == self.id))
        });
        active == Some(self.context.view_id)
            && selected == Some(self.id)
            && editor.native_plan_context(self.context.view_id).ok() == Some(self.context)
            && editor.document.session_id() == self.session
            && editor.document.revision() == self.revision
            && plan_provider_signature(editor) == self.provider_signature
            && editor
                .document
                .model()
                .floors
                .get(&self.id)
                .is_some_and(|floor| floor.parameters == self.original)
            && visible_floor
    }
}

struct FloorVertexDrag {
    id: Id,
    ring_index: usize,
    vertex_index: usize,
    origin: egui::Pos2,
    moved: bool,
    original: os_model::FloorParams,
    context: PlanContext,
    session: Id,
    revision: u64,
    provider_signature: Vec<(String, Id)>,
    drawing_identity: Id,
}

impl FloorVertexDrag {
    fn current(
        &self,
        editor: &Editor,
        active: Option<Id>,
        selected: Option<Id>,
        drawing: Option<&PlanDrawing>,
    ) -> bool {
        let visible_vertex = drawing.is_some_and(|drawing| {
            drawing.identity() == self.drawing_identity
                && drawing.floors(self.context).ok().is_some_and(|floors| {
                    floors.iter().any(|floor| {
                        let ring = if self.ring_index == 0 {
                            Some(floor.boundary.as_slice())
                        } else {
                            floor.holes.get(self.ring_index - 1).map(Vec::as_slice)
                        };
                        floor.entity == self.id
                            && ring
                                .and_then(|ring| ring.get(self.vertex_index))
                                .is_some_and(|point| point_in_plan_crop(self.context, *point))
                    })
                })
        });
        active == Some(self.context.view_id)
            && selected == Some(self.id)
            && editor.native_plan_context(self.context.view_id).ok() == Some(self.context)
            && editor.document.session_id() == self.session
            && editor.document.revision() == self.revision
            && plan_provider_signature(editor) == self.provider_signature
            && editor
                .document
                .model()
                .floors
                .get(&self.id)
                .is_some_and(|floor| floor.parameters == self.original)
            && visible_vertex
    }
}

#[cfg(feature = "external-plugins")]
pub(super) fn plan_provider_signature(editor: &Editor) -> Vec<(String, Id)> {
    editor
        .host
        .manifests()
        .filter_map(|manifest| {
            editor
                .host
                .activation_id(&manifest.id)
                .map(|activation| (manifest.id.clone(), activation))
        })
        .collect()
}

#[cfg(not(feature = "external-plugins"))]
pub(super) fn plan_provider_signature(_editor: &Editor) -> Vec<(String, Id)> {
    Vec::new()
}

struct OpeningPlacementPreview {
    host: Id,
    lifecycle: Option<os_model::ElementLifecycle>,
    clearance: Option<os_model::OpeningClearance>,
    parameters: OpeningParams,
    resolved: ResolvedOpening,
    message: Option<String>,
}

fn floor_snap_target(
    drawing: &PlanDrawing,
    context: PlanContext,
    camera: PlanCamera,
    viewport: [f64; 2],
    pointer: Point2,
    snaps: SnapOptions,
) -> Result<Point2> {
    floor_snap_target_excluding(drawing, context, camera, viewport, pointer, snaps, None)
}

fn trim_extend_reference_wall(
    drawing: &PlanDrawing,
    context: PlanContext,
    pointer: Point2,
    source: Id,
    model: &os_model::Model,
) -> Result<Id> {
    os_core::ensure(
        pointer.is_finite() && point_in_plan_crop(context, pointer),
        "Choose a boundary wall inside the plan crop",
    )?;
    let source_wall = model
        .walls
        .get(&source)
        .ok_or_else(|| Error::Invalid("The edited wall no longer exists".into()))?;
    drawing
        .items(context)?
        .iter()
        .rev()
        .find(|item| {
            item.entity != source
                && item.footprint.contains(pointer)
                && model.walls.get(&item.entity).is_some_and(|wall| {
                    wall.header.type_id == os_walls::WALL_TYPE
                        && wall.parameters.path.is_straight()
                        && wall.parameters.level == source_wall.parameters.level
                })
        })
        .map(|item| item.entity)
        .ok_or_else(|| {
            Error::Invalid(
                "Choose a visible straight wall on the same level as the boundary".into(),
            )
        })
}

fn floor_snap_target_excluding(
    drawing: &PlanDrawing,
    context: PlanContext,
    camera: PlanCamera,
    viewport: [f64; 2],
    pointer: Point2,
    snaps: SnapOptions,
    exclude_entity: Option<Id>,
) -> Result<Point2> {
    let unsnapped = camera.unproject(pointer, viewport)?;
    if !snaps.enabled {
        return Ok(unsnapped);
    }
    let query = snaps.point_query(camera, viewport, pointer, None, exclude_entity);
    Ok(drawing
        .snap(context, query)?
        .candidate(context, query)?
        .map_or(unsnapped, |candidate| candidate.point))
}

fn floor_vertex_candidate(
    draft: &FloorVertexDrag,
    drawing: &PlanDrawing,
    camera: PlanCamera,
    rect: egui::Rect,
    pointer: egui::Pos2,
    snaps: SnapOptions,
) -> Result<(os_model::FloorParams, PlanFloorItem)> {
    let local = Point2::new(
        f64::from(pointer.x - rect.left()),
        f64::from(pointer.y - rect.top()),
    );
    let target = floor_snap_target_excluding(
        drawing,
        draft.context,
        camera,
        [f64::from(rect.width()), f64::from(rect.height())],
        local,
        snaps,
        Some(draft.id),
    )?;
    os_core::ensure(
        point_in_plan_crop(draft.context, target),
        "Floor vertex is outside the plan crop",
    )?;
    let world = draft.context.basis.plane_to_world(target)?;
    let mut parameters = draft.original.clone();
    let ring = if draft.ring_index == 0 {
        &mut parameters.boundary
    } else {
        parameters
            .holes
            .get_mut(draft.ring_index - 1)
            .ok_or_else(|| Error::Invalid("floor opening no longer exists".into()))?
    };
    let vertex = ring
        .get_mut(draft.vertex_index)
        .ok_or_else(|| Error::Invalid("floor vertex no longer exists".into()))?;
    *vertex = world;
    parameters.validate()?;
    let boundary = parameters
        .boundary
        .iter()
        .map(|point| draft.context.basis.world_to_plane(*point))
        .collect::<Result<Vec<_>>>()?;
    let holes = parameters
        .holes
        .iter()
        .map(|ring| {
            ring.iter()
                .map(|point| draft.context.basis.world_to_plane(*point))
                .collect::<Result<Vec<_>>>()
        })
        .collect::<Result<Vec<_>>>()?;
    let triangulation = os_geometry::floor_holes::triangulate_floor_rings(&boundary, &holes)?;
    let item = PlanFloorItem {
        entity: draft.id,
        role: os_geometry::plan::PlanRole::Projected,
        area_m2: triangulation.net_area,
        boundary,
        holes,
        vertices: triangulation.vertices,
        triangles: triangulation.triangles,
    };
    Ok((parameters, item))
}

fn floor_hole_candidate(
    draft: &FloorHoleSketchDraft,
    drawing: &PlanDrawing,
) -> Result<(os_model::FloorParams, PlanFloorItem)> {
    let mut parameters = draft.original.clone();
    let hole = draft
        .points
        .iter()
        .map(|point| draft.context.basis.plane_to_world(*point))
        .collect::<Result<Vec<_>>>()?;
    parameters.holes.push(hole);
    parameters.validate()?;
    let boundary = parameters
        .boundary
        .iter()
        .map(|point| draft.context.basis.world_to_plane(*point))
        .collect::<Result<Vec<_>>>()?;
    let holes = parameters
        .holes
        .iter()
        .map(|ring| {
            ring.iter()
                .map(|point| draft.context.basis.world_to_plane(*point))
                .collect::<Result<Vec<_>>>()
        })
        .collect::<Result<Vec<_>>>()?;
    let triangulation = os_geometry::floor_holes::triangulate_floor_rings(&boundary, &holes)?;
    let item = PlanFloorItem {
        entity: draft.id,
        role: os_geometry::plan::PlanRole::Projected,
        area_m2: triangulation.net_area,
        boundary,
        holes,
        vertices: triangulation.vertices,
        triangles: triangulation.triangles,
    };
    // The drawing identity check keeps the draft tied to its original visible
    // slab; no derived scene or model state is modified here.
    drawing.floors(draft.context)?;
    Ok((parameters, item))
}

fn section_elevation_bounds(model: &os_model::Model, marker_level: Id) -> Result<(f64, f64)> {
    let marker = model
        .levels
        .get(&marker_level)
        .ok_or_else(|| Error::Invalid("section marker level is missing".into()))?;
    let building = marker.parameters.building;
    let levels: Vec<_> = model
        .levels
        .values()
        .filter(|level| level.parameters.building == building)
        .collect();
    os_core::ensure(!levels.is_empty(), "section building has no levels")?;

    let mut bottom = f64::INFINITY;
    let mut top = f64::NEG_INFINITY;
    for level in levels {
        let elevation = level.parameters.elevation;
        bottom = bottom.min(elevation);
        // Keep a useful default range even in an empty starter building.
        top = top.max(elevation + 3.0);
    }
    for wall in model.walls.values() {
        let Some(level) = model.levels.get(&wall.parameters.level) else {
            continue;
        };
        if level.parameters.building == building {
            bottom = bottom.min(level.parameters.elevation);
            top = top.max(level.parameters.elevation + wall.parameters.height);
        }
    }
    for floor in model.floors.values() {
        let Some(level) = model.levels.get(&floor.parameters.level) else {
            continue;
        };
        if level.parameters.building == building {
            let floor_top = level.parameters.elevation + floor.parameters.top_offset;
            bottom = bottom.min(floor_top - floor.parameters.thickness);
            top = top.max(floor_top);
        }
    }

    let bounds = (
        bottom - SECTION_VIEW_PADDING_M,
        top + SECTION_VIEW_PADDING_M,
    );
    os_model::SectionViewSettings::new(
        Point2::new(0.0, 0.0),
        Point2::new(1.0, 0.0),
        bounds.0,
        bounds.1,
    )
    .validate()?;
    Ok(bounds)
}

pub(super) fn opening_host_hit(
    model: &Model,
    drawing: &PlanDrawing,
    context: PlanContext,
    camera: PlanCamera,
    viewport: [f64; 2],
    pointer: Point2,
) -> Result<Option<(Id, f64)>> {
    if !context.show_walls {
        return Ok(None);
    }
    let point = camera.unproject(pointer, viewport)?;
    if !point_in_plan_crop(context, point) {
        return Ok(None);
    }
    let view = model
        .views
        .get(&context.view_id)
        .ok_or_else(|| Error::Invalid("opening plan no longer exists".into()))?;
    let level = view
        .parameters
        .level
        .ok_or_else(|| Error::Invalid("opening placement requires a floor plan".into()))?;
    let visible: std::collections::BTreeSet<_> = drawing
        .items(context)?
        .iter()
        .map(|item| item.entity)
        .collect();
    let world_point = context.basis.plane_to_world(point)?;

    let local_hit = drawing.pick_screen(context, camera, viewport, pointer, 7.0)?;
    let picked_host = local_hit.and_then(|id| {
        model.walls.contains_key(&id).then_some(id).or_else(|| {
            model
                .openings
                .get(&id)
                .map(|opening| opening.parameters.host)
        })
    });
    let host_candidate = if let Some(host) = picked_host {
        model.walls.get(&host).and_then(|wall| {
            if wall.parameters.level != level
                || !visible.contains(&host)
                || model.group_instance_for_member(host).is_some()
            {
                return None;
            }
            let path = wall.parameters.path;
            let station = path.project(world_point);
            let projected = context.basis.world_to_plane(path.point(station)).ok()?;
            let distance_pixels = point.distance(projected) * camera.pixels_per_metre;
            (distance_pixels <= wall.parameters.thickness * camera.pixels_per_metre * 0.5 + 8.0)
                .then_some((host, station, distance_pixels))
        })
    } else if local_hit.is_some() {
        // A dimension, room, grid or provider line has precedence over a wall
        // that might happen to lie underneath it.
        None
    } else {
        model
            .walls
            .iter()
            .filter(|(id, wall)| {
                wall.parameters.level == level
                    && visible.contains(id)
                    && model.group_instance_for_member(**id).is_none()
            })
            .filter_map(|(id, wall)| {
                let path = wall.parameters.path;
                let station = path.project(world_point);
                let projected = context.basis.world_to_plane(path.point(station)).ok()?;
                let distance_pixels = point.distance(projected) * camera.pixels_per_metre;
                (distance_pixels <= wall.parameters.thickness * camera.pixels_per_metre * 0.5 + 8.0)
                    .then_some((*id, station, distance_pixels))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
    };
    let Some((host, station, _)) = host_candidate else {
        return Ok(None);
    };
    Ok(Some((host, station)))
}

fn placement_opening_lifecycle(
    model: &Model,
    view: Id,
    host: Id,
) -> Result<Option<os_model::ElementLifecycle>> {
    use os_model::PhaseStatus;
    let settings = model
        .views
        .get(&view)
        .and_then(|v| v.parameters.plan)
        .ok_or_else(|| Error::Invalid("Opening placement requires a floor plan".into()))?;
    let latest = model
        .latest_phase()
        .ok_or_else(|| Error::Invalid("project has no phases".into()))?;
    let target = settings.target_phase.unwrap_or(latest);
    if target == latest {
        return Ok(None);
    }
    os_core::ensure(
        matches!(
            model.phase_status(host, target)?,
            PhaseStatus::Existing | PhaseStatus::New
        ),
        "Choose a wall that exists and is not being demolished in the target phase",
    )?;
    // Creation in the project's first phase is classified as Existing.
    let status = if model.phases[&target].parameters.order == 0 {
        PhaseStatus::Existing
    } else {
        PhaseStatus::New
    };
    os_core::ensure(
        settings.phase_filter.includes(status),
        "The plan phase filter hides this opening; change the filter to Show All",
    )?;
    let host = model
        .element_lifecycle(host)
        .ok_or_else(|| Error::Invalid("Host wall lifecycle is unavailable".into()))?;
    Ok(Some(os_model::ElementLifecycle {
        created_in: target,
        demolished_in: host.demolished_in,
    }))
}

fn effective_placement_lifecycle(
    model: &Model,
    explicit: Option<os_model::ElementLifecycle>,
) -> Result<os_model::ElementLifecycle> {
    explicit
        .or_else(|| {
            model
                .latest_phase()
                .map(|created_in| os_model::ElementLifecycle {
                    created_in,
                    demolished_in: None,
                })
        })
        .ok_or_else(|| Error::Invalid("Opening creation phase is unavailable".into()))
}

// The host mask validates the bounded phase catalog without cloning a candidate
// model on pointer movement. Opening lifetimes use the same exclusive demolition
// boundary and Temporary singleton as Model::physical_phase_mask.
fn placement_physical_mask(
    model: &Model,
    host: Id,
    lifecycle: os_model::ElementLifecycle,
) -> Result<u64> {
    let host_mask = model.physical_phase_mask(host)?;
    let order = |id: Id| {
        model
            .phases
            .get(&id)
            .map(|phase| phase.parameters.order)
            .ok_or_else(|| Error::Invalid("phase reference is missing".into()))
    };
    let start = order(lifecycle.created_in)?;
    let host_lifecycle = model
        .element_lifecycle(host)
        .ok_or_else(|| Error::Invalid("Host wall lifecycle is unavailable".into()))?;
    os_core::ensure(
        start >= order(host_lifecycle.created_in)?,
        "hosted opening cannot be created before its wall",
    )?;
    let end = lifecycle.demolished_in.map(order).transpose()?;
    if let Some(host_end) = host_lifecycle.demolished_in.map(order).transpose()? {
        os_core::ensure(
            start <= host_end,
            "hosted opening cannot be created after its wall is demolished",
        )?;
        os_core::ensure(
            end.is_some_and(|end| end <= host_end),
            "hosted opening must be demolished no later than its wall",
        )?;
    }
    let mask = if let Some(end) = end {
        os_core::ensure(
            start <= end,
            "element cannot be demolished before it is created",
        )?;
        if start == end {
            1u64 << start
        } else {
            (u64::MAX << start) & ((1u64 << end) - 1)
        }
    } else {
        u64::MAX << start
    };
    Ok(mask & host_mask)
}

fn opening_placement_preview(
    model: &Model,
    drawing: &PlanDrawing,
    context: PlanContext,
    camera: PlanCamera,
    viewport: [f64; 2],
    pointer: Point2,
    draft: &OpeningPlacementDraft,
) -> Result<Option<OpeningPlacementPreview>> {
    let hit = draft.placement_station(model, drawing, context, camera, viewport, pointer)?;
    let Some((host, station)) = hit else {
        return Ok(None);
    };
    if model.group_instance_for_member(host).is_some() {
        return Ok(None);
    }
    let wall = &model.walls[&host].parameters;
    let mut parameters = draft.base_parameters(model, host)?;
    if !draft.draw_width {
        draft.exact_width.apply(&mut parameters)?;
    }
    let width = model.resolve_opening(&parameters)?.width;
    let mut clearance = None;
    parameters.offset = if let Some(position) = &draft.exact_position {
        let exact = position.clearance()?;
        clearance = position.locked.then_some(exact);
        exact.offset(wall.length(), width)?
    } else if !draft.draw_width && draft.snap.keep_centered() {
        clearance = Some(os_model::OpeningClearance::EQUAL);
        os_model::OpeningClearance::EQUAL.offset(wall.length(), width)?
    } else {
        station - width * 0.5
    };
    if draft.draw_width {
        let Some(drag) = &draft.width_drag else {
            return Ok(None);
        };
        let Some(end) = drag.end else { return Ok(None) };
        if host != drag.host {
            return Ok(None);
        }
        let width = (end - drag.start).abs();
        os_core::ensure(width >= 0.001, "Draw a nonzero opening width")?;
        parameters.offset = drag.start.min(end);
        match &mut parameters.definition {
            OpeningDefinition::Legacy { width: value, .. } => *value = width,
            OpeningDefinition::Typed { .. } => parameters.width_override = Some(width),
        }
    }
    parameters = draft.orientation.apply(model, parameters)?;
    let resolved = model.resolve_opening(&parameters)?;
    let mut lifecycle = None;
    let message = resolved
        .validate_host(wall)
        .and_then(|()| {
            lifecycle = placement_opening_lifecycle(model, context.view_id, host)?;
            if draft.exact_position.is_some() {
                let center = wall.path.point(parameters.offset + resolved.width * 0.5);
                os_core::ensure(
                    point_in_plan_crop(context, context.basis.world_to_plane(center)?),
                    "Exact opening position is outside the plan crop",
                )?;
            }
            let phases = placement_physical_mask(
                model,
                host,
                effective_placement_lifecycle(model, lifecycle)?,
            )?;
            for opening in model
                .openings
                .values()
                .filter(|opening| opening.parameters.host == host)
            {
                let existing = model.resolve_opening(&opening.parameters)?;
                if parameters.offset + resolved.width + 0.001 <= existing.offset
                    || existing.offset + existing.width + 0.001 <= parameters.offset
                {
                    continue;
                }
                os_core::ensure(
                    phases & model.physical_phase_mask(opening.id())? == 0,
                    "openings require at least 1 mm separation along host",
                )?;
            }
            Ok(())
        })
        .err()
        .map(|error| error.to_string());
    Ok(Some(OpeningPlacementPreview {
        host,
        lifecycle,
        clearance,
        parameters,
        resolved,
        message,
    }))
}

fn opening_width_station(
    model: &Model,
    drawing: &PlanDrawing,
    context: PlanContext,
    query: os_render::snapping::SnapQuery,
) -> Result<Option<(Id, f64)>> {
    let Some((host, station)) = opening_host_hit(
        model,
        drawing,
        context,
        query.camera,
        query.viewport,
        query.pointer,
    )?
    else {
        return Ok(None);
    };
    let wall = &model.walls[&host].parameters;
    let projected = context
        .basis
        .world_to_plane(os_geometry::openings::world(wall, station, 0.0))?;
    let point = crate::opening_tools::opening_axis_snap(
        model, host, None, context, drawing, query, projected,
    )?;
    let world = context.basis.plane_to_world(point)?;
    let station = wall.path.project(world);
    let point = context
        .basis
        .world_to_plane(os_geometry::openings::world(wall, station, 0.0))?;
    Ok(point_in_plan_crop(context, point).then_some((host, station)))
}
fn native_plan_job(
    editor: &Editor,
    view: Id,
    mask: Option<std::sync::Arc<temporary::Mask>>,
) -> Result<JoinHandle<Result<PlanDrawing>>> {
    let snapshot = editor.native_view_snapshot(view)?;
    std::thread::Builder::new()
        .name("native-plan".into())
        .spawn(move || {
            let mut drawing = snapshot.derive()?;
            if let Some(mask) = mask {
                mask.apply(&mut drawing)?;
            }
            Ok(drawing)
        })
        .map_err(|e| Error::Invalid(format!("cannot start plan worker: {e}")))
}

impl PlanWorkspace {
    pub(super) fn sheet_pdf_pending(&self) -> bool {
        self.pending_pdf.is_some()
    }
    pub(super) fn ready(&self) -> bool {
        self.drawing.is_some() && self.pending.is_none() && !self.sheet_sources.busy()
    }
    fn can_arm_callout(&self, context: PlanContext) -> bool {
        self.active == Some(context.view_id)
            && self.active_sheet.is_none()
            && self
                .drawing
                .as_ref()
                .is_some_and(|drawing| drawing.items(context).is_ok())
    }
    #[cfg(test)]
    pub(super) fn test_screen_point(&self, view: Id, point: Point2) -> Option<egui::Pos2> {
        let rect = self.canvas_rect?;
        let camera = self.cameras.get(&view).copied().unwrap_or_default();
        let screen = camera
            .project(point, [f64::from(rect.width()), f64::from(rect.height())])
            .ok()?;
        Some(rect.min + egui::vec2(screen.x as f32, screen.y as f32))
    }
    fn poll(&mut self, editor: &Editor) {
        if self
            .sheet_draft
            .as_ref()
            .is_some_and(|draft| !draft.current(editor, self.active_sheet))
        {
            self.sheet_draft = None;
            self.pending_pdf = None;
        }
        let session = editor.document.session_id();
        if self.session != Some(session) {
            self.session = Some(session);
            self.sheet_index = Default::default();
            self.active = None;
            self.active_sheet = None;
            self.cameras.clear();
        }
        if self.selection_filter_session != Some(session) {
            self.selection_filter_session = Some(session);
            self.temporary = Default::default();
            #[cfg(feature = "external-plugins")]
            self.providers.set_temporary(None);
            self.selection_filters = Default::default();
            self.area_selection.cancel();
            self.overlap_selection.cancel();
        }
        if self
            .active_sheet
            .is_some_and(|id| !editor.document.model().sheets.contains_key(&id))
        {
            self.active_sheet = None;
        }
        if self
            .active
            .is_some_and(|id| !editor.document.model().views.contains_key(&id))
        {
            self.active = None;
        }
        self.sheet_sources.poll(
            editor,
            self.active_sheet,
            self.active,
            self.sheet_draft.as_ref().map(|d| &d.parameters),
            &self
                .sheet_draft
                .as_ref()
                .map(sheet_layout::Draft::peer_sheets)
                .unwrap_or_default(),
        );
        let requested = self.active.map(|id| editor.native_view_context(id));
        let current = requested.as_ref().and_then(|r| r.as_ref().ok()).copied();
        let drawing_link_stamp = current.and_then(|c| editor.drawing_link_stamp(c.view_id));
        // The first viewport can reuse the active view. Always request a
        // clean drawing when switching to paper, even for the same view ID.
        let display_changed = self
            .temporary
            .refresh(editor, current.filter(|_| self.active_sheet.is_none()));
        #[cfg(feature = "external-plugins")]
        if display_changed {
            self.providers.set_temporary(self.temporary.mask.clone());
        }
        if display_changed
            || self.desired != current
            || self.drawing_link_stamp != drawing_link_stamp
        {
            self.desired = current;
            self.drawing_link_stamp = drawing_link_stamp;
            self.drawing = None;
            self.error = None;
            self.attempted = false;
            if let Some((_, valid)) = &mut self.pending {
                *valid = false;
            }
        }
        if let Some(Err(error)) = requested {
            self.error = Some(error.to_string());
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|(job, _)| job.is_finished())
        {
            let (job, valid) = self.pending.take().expect("finished job");
            let result = job
                .join()
                .unwrap_or_else(|_| Err(Error::Invalid("plan worker failed".into())));
            let ticket = self.reference_ticket.take();
            if valid && let Some(ticket) = ticket {
                self.finish_reference(editor, ticket, result);
            } else if valid {
                match result {
                    Ok(drawing) => self.drawing = Some(drawing),
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
        }
        if self.pending.is_none()
            && !self.attempted
            && let Some(context) = self.desired
        {
            self.attempted = true;
            match native_plan_job(editor, context.view_id, self.temporary.mask.clone()) {
                Ok(job) => self.pending = Some((job, true)),
                Err(error) => self.error = Some(error.to_string()),
            }
        } else if self.pending.is_none() && self.drawing.is_some() {
            self.queue_reference(editor);
        }
    }
}

impl DesktopApp {
    fn create_blank_sheet(&mut self) {
        let result = (|| {
            let number = next_sheet_number(self.editor.document.model())?;
            let sheet = Sheet::new("core.sheet", SheetParams::new(number, "Untitled Sheet"));
            let id = sheet.id();
            self.editor
                .command("Create blank sheet", Command::AddSheet(sheet))?;
            Ok(id)
        })();
        match result {
            Ok(id) => {
                self.open_sheet(id);
                self.report(Ok(()), "Created a blank A3 sheet.");
            }
            Err(error) => self.report(Err(error), ""),
        }
    }

    pub(super) fn create_sheet_from_active_view(&mut self) {
        let result = (|| {
            let view_id = self.plans.active.ok_or_else(|| {
                Error::Invalid(
                    "Open a Plan, Section or Elevation view before creating a sheet".into(),
                )
            })?;
            let context = self.editor.native_view_context(view_id)?;
            let model = self.editor.document.model();
            let view = model
                .views
                .get(&view_id)
                .ok_or_else(|| Error::Invalid("source drawing view is missing".into()))?;
            let view_name = view.parameters.name.clone();
            os_core::ensure(
                matches!(
                    view.parameters.kind,
                    os_model::ViewKind::Plan
                        | os_model::ViewKind::Section
                        | os_model::ViewKind::Elevation
                        | os_model::ViewKind::Facade
                        | os_model::ViewKind::Drafting
                ) && view.parameters.validate_edit().is_ok(),
                "sheet source must be a configured drawing view",
            )?;
            let number = next_sheet_number(model)?;
            let center = if view.parameters.kind != os_model::ViewKind::Plan {
                let crop = context
                    .crop
                    .ok_or_else(|| Error::Invalid("section view has no drawing bounds".into()))?;
                Point2::new(
                    (crop.min.x + crop.max.x) * 0.5,
                    (crop.min.y + crop.max.y) * 0.5,
                )
            } else {
                self.plans
                    .cameras
                    .get(&view_id)
                    .copied()
                    .unwrap_or_default()
                    .center
            };
            let mut parameters = SheetParams::new(
                number,
                if view_name.len() <= 248 {
                    format!("{view_name} - Sheet")
                } else {
                    "View Sheet".into()
                },
            );
            parameters.viewports.push(SheetViewport {
                id: Id::new(),
                view: view_id,
                model_center_m: center,
                paper_center_mm: SHEET_VIEWPORT_CENTER_MM,
                width_mm: SHEET_VIEWPORT_SIZE_MM.x,
                height_mm: SHEET_VIEWPORT_SIZE_MM.y,
                scale_denominator: context.scale_denominator,
                detail_number: "1".into(),
                title_override: None,
            });
            let sheet = Sheet::new("core.sheet", parameters);
            let id = sheet.id();
            self.editor
                .command("Create sheet", Command::AddSheet(sheet))?;
            Ok(id)
        })();
        match result {
            Ok(id) => {
                self.plans.active_sheet = Some(id);
                self.report(Ok(()), "Created A3 sheet with one linked view viewport.");
            }
            Err(error) => self.report(Err(error), ""),
        }
    }

    fn open_sheet(&mut self, id: Id) {
        let source_view = self
            .editor
            .document
            .model()
            .sheets
            .get(&id)
            .and_then(|sheet| {
                sheet
                    .parameters
                    .viewports
                    .iter()
                    .find(|v| {
                        self.editor
                            .document
                            .model()
                            .views
                            .get(&v.view)
                            .is_some_and(|v| v.parameters.kind == os_model::ViewKind::Plan)
                    })
                    .or_else(|| sheet.parameters.viewports.first())
            })
            .map(|viewport| viewport.view);
        self.focus_plan(source_view);
        self.plans.active_sheet = Some(id);
    }

    pub(super) fn sheet_page(&self) -> Result<SheetPage> {
        let sheet_id = self
            .plans
            .active_sheet
            .ok_or_else(|| Error::Invalid("no sheet is open".into()))?;
        let model = self.editor.document.model();
        let sheet = model
            .sheets
            .get(&sheet_id)
            .ok_or_else(|| Error::Invalid("sheet is missing".into()))?;
        self.sheet_page_for(&sheet.parameters)
    }

    fn sheet_page_for(&self, parameters: &SheetParams) -> Result<SheetPage> {
        self.sheet_page_checked(parameters, false, &mut Vec::new())
    }

    fn sheet_page_checked(
        &self,
        parameters: &SheetParams,
        strict: bool,
        warnings: &mut Vec<String>,
    ) -> Result<SheetPage> {
        let segments = sheet_layout::Segments::new(
            self.editor
                .document
                .model()
                .sheets
                .values()
                .map(|s| &s.parameters),
        );
        self.sheet_page_with_segments(parameters, strict, warnings, &segments)
    }

    fn sheet_page_with_segments(
        &self,
        parameters: &SheetParams,
        strict: bool,
        warnings: &mut Vec<String>,
        segments: &sheet_layout::Segments,
    ) -> Result<SheetPage> {
        let model = self.editor.document.model();
        parameters.validate(model)?;
        let mut views = Vec::new();
        let mut linked_plans = Vec::new();
        let titles: Vec<_> = parameters
            .viewports
            .iter()
            .map(|v| {
                let name = v
                    .title_override
                    .as_deref()
                    .or_else(|| model.views.get(&v.view).map(|v| v.parameters.name.as_str()))
                    .unwrap_or("Missing view");
                format!("{} - {}", v.detail_number, name)
            })
            .collect();
        for viewport in &parameters.viewports {
            let context = self.editor.native_view_context(viewport.view)?;
            let native_drawing = if self.plans.active == Some(viewport.view) {
                os_core::ensure(
                    self.plans.desired == Some(context)
                        && self.plans.drawing_link_stamp
                            == self.editor.drawing_link_stamp(viewport.view),
                    "source view is refreshing; wait for current graphics",
                )?;
                if let Some(error) = &self.plans.error {
                    return Err(Error::Invalid(error.clone()));
                }
                self.plans.drawing.as_ref().ok_or_else(|| {
                    Error::Invalid("source view graphics are still generating".into())
                })?
            } else {
                self.plans.sheet_sources.drawing(
                    &self.editor,
                    self.plans.active_sheet,
                    self.plans.active,
                    context,
                )?
            };
            #[cfg(feature = "external-plugins")]
            let is_plan = model
                .views
                .get(&viewport.view)
                .is_some_and(|view| view.parameters.kind == os_model::ViewKind::Plan);
            #[cfg(feature = "external-plugins")]
            let drawing = {
                if is_plan && self.plans.active == Some(viewport.view) {
                    os_core::ensure(
                        self.plans.providers.current(&self.editor, viewport.view),
                        "plan providers changed; wait for current graphics",
                    )?;
                    os_core::ensure(
                        !self.plans.providers.busy(),
                        "plan provider graphics are still generating",
                    )?;
                    os_core::ensure(
                        self.plans.providers.error.is_none()
                            && self.plans.providers.diagnostics.is_empty(),
                        "plan provider graphics are incomplete; resolve provider diagnostics before export",
                    )?;
                    self.plans
                        .providers
                        .drawing(&self.editor, viewport.view)
                        .unwrap_or(native_drawing)
                } else {
                    native_drawing
                }
            };
            #[cfg(not(feature = "external-plugins"))]
            let drawing = native_drawing;
            if strict && let Some(message) = drawing.room_boundary_diagnostic(context)? {
                warnings.push(format!(
                    "{} / {}: {}",
                    parameters.number, viewport.view, message
                ));
            }
            let linked_plan = self.project_link_drawing(context)?;
            if let Some(message) = linked_plan
                .as_ref()
                .and_then(|layer| layer.diagnostics.first())
            {
                let kind = if native_drawing.is_section_drawing() {
                    "section"
                } else {
                    "plan"
                };
                return Err(Error::Invalid(format!(
                    "{} / {}: linked {kind} graphics are incomplete. {message}",
                    parameters.number, viewport.view
                )));
            }
            linked_plans.push(linked_plan);
            views.push((
                titles[views.len()].as_str(),
                PaperViewport {
                    center_mm: viewport.paper_center_mm,
                    width_mm: viewport.width_mm,
                    height_mm: viewport.height_mm,
                    model_center_m: viewport.model_center_m,
                    scale_denominator: viewport.scale_denominator,
                },
                context,
                drawing,
            ));
        }
        let page_size = parameters.paper_size.dimensions_mm();
        let references: Vec<_> = linked_plans
            .iter()
            .map(|layer| {
                layer
                    .as_ref()
                    .map_or(&[][..], |layer| layer.lines.as_slice())
            })
            .collect();
        let mut page = os_render::sheet::compose_sheet_views_with_references(
            PaperSheetInfo {
                width_mm: page_size.x,
                height_mm: page_size.y,
                number: &parameters.number,
                name: &parameters.name,
            },
            &views,
            &references,
            strict,
        )?;
        for placement in &parameters.schedule_placements {
            let table =
                crate::opening_schedule::paper_table_for_editor(&self.editor, placement.schedule)?;
            page = segments
                .page(&table, placement)?
                .append(
                    page,
                    os_render::sheet::PaperRect {
                        min_mm: placement.paper_rect_mm.min_mm,
                        max_mm: placement.paper_rect_mm.max_mm,
                    },
                )
                .map_err(|e| Error::Invalid(format!("Schedule '{}': {e}", table.heading)))?;
        }
        page.to_pdf()?;
        Ok(page)
    }

    #[cfg(test)]
    fn place_sheet_schedule(&mut self, sheet: Id, schedule: Option<Id>) {
        let result = (|| {
            let mut parameters = self
                .editor
                .document
                .model()
                .sheets
                .get(&sheet)
                .ok_or_else(|| Error::Invalid("sheet is missing".into()))?
                .parameters
                .clone();
            os_core::ensure(self.plans.active_sheet == Some(sheet), "sheet changed")?;
            os_core::ensure(
                parameters.viewports.len() == 1 || schedule.is_none(),
                "Schedule placement on a combined Plan/Section sheet is not supported; no layout was changed",
            )?;
            if let Some(schedule) = schedule {
                os_core::ensure(
                    parameters.schedule_placements.is_empty(),
                    "remove the existing table first",
                )?;
                let viewport = &mut parameters.viewports[0];
                viewport.paper_center_mm = Point2::new(210.0, 80.0);
                viewport.width_mm = 384.0;
                viewport.height_mm = 124.0;
                parameters
                    .schedule_placements
                    .push(os_model::SheetSchedulePlacement {
                        id: Id::new(),
                        schedule,
                        segment: None,
                        paper_rect_mm: os_model::SheetPaperRect {
                            min_mm: Point2::new(18.0, 154.0),
                            max_mm: Point2::new(402.0, 238.0),
                        },
                    });
                // Fit-check current rows and current drawing before any model/history mutation.
                self.sheet_page_for(&parameters)?;
            } else {
                parameters.schedule_placements.clear();
            }
            self.editor.command(
                "Place schedule on sheet",
                Command::UpdateSheet {
                    id: sheet,
                    parameters,
                },
            )
        })();
        self.report(result, "Sheet table placement updated.");
    }

    #[cfg(test)]
    fn apply_sheet_layout(&mut self, id: Id, scale_denominator: f64, center_mm: Point2) {
        self.apply_sheet_viewport_layout(id, 0, scale_denominator, center_mm);
    }

    #[cfg(test)]
    fn apply_sheet_viewport_layout(
        &mut self,
        id: Id,
        index: usize,
        scale_denominator: f64,
        center_mm: Point2,
    ) {
        let result = (|| {
            let mut parameters = self
                .editor
                .document
                .model()
                .sheets
                .get(&id)
                .ok_or_else(|| Error::Invalid("sheet is missing".into()))?
                .parameters
                .clone();
            let viewport = parameters
                .viewports
                .get_mut(index)
                .ok_or_else(|| Error::Invalid("viewport is missing".into()))?;
            viewport.scale_denominator = scale_denominator;
            viewport.paper_center_mm = center_mm;
            self.sheet_page_for(&parameters)?;
            self.editor.command(
                "Place view viewport",
                Command::UpdateSheet { id, parameters },
            )
        })();
        self.report(result, "Sheet viewport layout updated.");
    }

    #[cfg(test)]
    fn add_sheet_section(&mut self, sheet: Id, section: Id) {
        let result = (|| {
            let model = self.editor.document.model();
            let mut parameters = model
                .sheets
                .get(&sheet)
                .ok_or_else(|| Error::Invalid("sheet is missing".into()))?
                .parameters
                .clone();
            os_core::ensure(
                parameters.viewports.len() == 1
                    && model.views[&parameters.viewports[0].view].parameters.kind
                        == os_model::ViewKind::Plan,
                "Add Section requires a Plan-only sheet",
            )?;
            os_core::ensure(
                parameters.schedule_placements.is_empty(),
                "Remove the schedule table before adding a Section; no layout was changed",
            )?;
            os_core::ensure(
                model
                    .views
                    .get(&section)
                    .is_some_and(|v| v.parameters.kind == os_model::ViewKind::Section),
                "source must be a configured Section",
            )?;
            let context = self.editor.native_view_context(section)?;
            let crop = context
                .crop
                .ok_or_else(|| Error::Invalid("Section bounds are missing".into()))?;
            let plan = &mut parameters.viewports[0];
            plan.paper_center_mm = Point2::new(110.0, 128.0);
            plan.width_mm = 184.0;
            plan.height_mm = 220.0;
            let detail_number = next_sheet_detail_number(&parameters.viewports);
            parameters.viewports.push(SheetViewport {
                id: Id::new(),
                view: section,
                model_center_m: Point2::new(
                    (crop.min.x + crop.max.x) / 2.0,
                    (crop.min.y + crop.max.y) / 2.0,
                ),
                paper_center_mm: Point2::new(310.0, 128.0),
                width_mm: 184.0,
                height_mm: 220.0,
                scale_denominator: context
                    .scale_denominator
                    .max((crop.max.x - crop.min.x) * 1000.0 / 184.0)
                    .max((crop.max.y - crop.min.y) * 1000.0 / 220.0),
                detail_number,
                title_override: None,
            });
            parameters.validate(model)?;
            self.editor.command(
                "Add linked Section to sheet",
                Command::UpdateSheet {
                    id: sheet,
                    parameters,
                },
            )
        })();
        self.report(
            result,
            "Added linked Section with independent paper placement.",
        );
    }

    fn prepare_sheet_pdf(&mut self, page: &SheetPage) {
        let result = (|| {
            os_core::ensure(
                !self
                    .plans
                    .sheet_draft
                    .as_ref()
                    .is_some_and(sheet_layout::Draft::dirty),
                "Apply or reset the layout draft before export",
            )?;
            os_core::ensure(
                self.sheet_page()? == *page,
                "sheet preview changed; prepare current graphics",
            )?;
            let path = sheet_pdf_path(&self.plans.pdf_path)?;
            let bytes = page.to_pdf()?;
            Ok(PendingSheetPdf {
                sheet: self.plans.active_sheet,
                replace: path.exists(),
                path,
                bytes,
                session: self.editor.document.session_id(),
                revision: self.editor.document.revision(),
                provider_signature: plan_provider_signature(&self.editor),
            })
        })();
        match result {
            Ok(pending) => self.plans.pending_pdf = Some(pending),
            Err(error) => self.report(Err(error), ""),
        }
    }

    pub(super) fn sheet_pdf_confirmation(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.plans.pending_pdf.take() else {
            return;
        };
        if pending.session != self.editor.document.session_id()
            || pending.provider_signature != plan_provider_signature(&self.editor)
            || self
                .plans
                .sheet_draft
                .as_ref()
                .is_some_and(sheet_layout::Draft::dirty)
            || pending.revision != self.editor.document.revision()
            || pending.sheet != self.plans.active_sheet
            || !self
                .sheet_page()
                .and_then(|page| page.to_pdf())
                .is_ok_and(|bytes| bytes == pending.bytes)
        {
            self.report(
                Err(Error::Invalid(
                    "PDF export cancelled: document changed; prepare a current preview.".into(),
                )),
                "",
            );
            return;
        }
        let mut accept = false;
        let mut cancel = false;
        egui::Modal::new(egui::Id::new("confirm_sheet_pdf_export")).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.heading("Export one-page vector PDF?");
            ui.label(pending.path.display().to_string());
            ui.label("The file contains the current committed view graphics at the sheet scale.");
            ui.label("PDF text uses built-in Helvetica/WinAnsi; fonts are not embedded.");
            ui.label("This does not save the native project or change its dirty state.");
            if pending.replace {
                ui.colored_label(theme::ERROR, "The existing PDF will be replaced.");
            }
            ui.horizontal(|ui| {
                cancel = ui.button("Cancel").clicked();
                accept = ui
                    .button(if pending.replace {
                        "Replace PDF"
                    } else {
                        "Export PDF"
                    })
                    .clicked();
            });
        });
        if accept {
            if !pending.replace && pending.path.exists() {
                self.plans.pending_pdf = Some(PendingSheetPdf {
                    replace: true,
                    ..pending
                });
            } else {
                let result = write_sheet_pdf(&pending.path, &pending.bytes, pending.replace);
                self.report(
                    result,
                    &format!("Exported vector sheet to {}.", pending.path.display()),
                );
            }
        } else if !cancel {
            self.plans.pending_pdf = Some(pending);
        }
    }

    pub(super) fn cancel_plan_wall(&mut self) {
        self.plans.column_move = None;
        self.plans.curtain_draft = None;
        self.plans.wall_set_move = None;
        self.plans.wall_level_copy = None;
        self.plans.opening_array = None;
        self.plans.transform = None;
        self.plans.roof_draft = None;
        self.plans.stair_placement = None;
        self.plans.ramp_placement = None;
        self.plans.ramp_edit = None;
        self.plans.column_placement = None;
        self.plans.casework_placement = None;
        self.plans.endpoint_drag = None;
        self.plans.junction_drag = None;
        self.wall_gesture = None;
    }

    pub(super) fn begin_dimension(&mut self, view: Id, layout: os_model::DimensionLayout) {
        let result = self.editor.native_plan_context(view);
        match result {
            Ok(context) => {
                let drawing_identity = self
                    .plans
                    .drawing
                    .as_ref()
                    .filter(|drawing| drawing.items(context).is_ok())
                    .map(PlanDrawing::identity);
                self.cancel_plan_wall();
                self.cancel_opening_placement();
                self.plans.floor_sketch = None;
                self.plans.floor_hole_sketch = None;
                self.plans.room_placement_active = false;
                self.plans.dimension_draft = Some(DimensionDraft {
                    displayed_drawing_identity: self
                        .dimension_repair_drawing()
                        .map(PlanDrawing::identity),
                    session: self.editor.document.session_id(),
                    revision: self.editor.document.revision(),
                    wall_activation: self.editor.host.activation_id(os_walls::PLUGIN_ID),
                    repair: None,
                    layout,
                    additional: Vec::new(),
                    placing: false,
                    provider_signature: plan_provider_signature(&self.editor),
                    drawing_identity,
                    context,
                    first: None,
                    second: None,
                });
                let guidance = match layout {
                    os_model::DimensionLayout::SectionHorizontal
                    | os_model::DimensionLayout::SectionVertical => {
                        "Use the section dimension tools"
                    }
                    os_model::DimensionLayout::ElevationHorizontal
                    | os_model::DimensionLayout::ElevationVertical => {
                        "Use the elevation dimension tools"
                    }
                    os_model::DimensionLayout::ArcLength => {
                        "Arc length · choose a circular wall, then place the offset arc. Backspace chooses another wall; Escape cancels."
                    }
                    os_model::DimensionLayout::Aligned => {
                        "Aligned dimension · select two wall endpoints or opening jambs, then place the line offset. Escape cancels."
                    }
                    os_model::DimensionLayout::Chain | os_model::DimensionLayout::Baseline => {
                        "Dimension · select wall endpoints or opening jambs in order. Finish anchors, then place offset. Backspace removes an anchor; Escape cancels."
                    }
                    os_model::DimensionLayout::Angular => {
                        "Angular dimension · select two nonparallel walls near the ends that set the rays, then click inside the angle to set its radius. Backspace removes an anchor; Escape cancels."
                    }
                };
                self.report(Ok(()), guidance);
            }
            Err(error) => self.report(Err(error), ""),
        }
    }

    pub(super) fn cancel_aligned_dimension(&mut self) {
        self.plans.detail_line_draft = None;
        self.plans.room_separation_line_draft = None;
        self.plans.dimension_draft = None;
        self.plans.opening_tag_batch = None;
        self.plans.opening_renumber = None;
        self.plans.room_tag_draft = None;
        self.plans.opening_tag_draft = None;
    }

    pub(super) fn begin_dimension_repair(&mut self, anchor: usize) {
        if self
            .selected
            .and_then(|id| self.editor.document.model().dimensions.get(&id))
            .is_some_and(|d| d.parameters.layout.is_section())
        {
            self.begin_section_dimension_repair(anchor);
            return;
        }
        if self
            .selected
            .and_then(|id| self.editor.document.model().dimensions.get(&id))
            .is_some_and(|d| d.parameters.layout.is_elevation())
        {
            self.begin_elevation_dimension_repair(anchor);
            return;
        }
        let result = (|| {
            let id = self
                .selected
                .ok_or_else(|| Error::Invalid("Select a dimension".into()))?;
            let original = self
                .editor
                .document
                .model()
                .dimensions
                .get(&id)
                .ok_or_else(|| Error::Invalid("Select a dimension".into()))?
                .parameters
                .clone();
            os_core::ensure(
                self.plans.active == Some(original.view) && self.plans.active_sheet.is_none(),
                "Open the dimension's owning floor plan",
            )?;
            os_core::ensure(
                anchor < original.references().count(),
                "Missing anchor index",
            )?;
            let context = self.editor.native_plan_context(original.view)?;
            let drawing = self
                .plans
                .drawing
                .as_ref()
                .ok_or_else(|| Error::Invalid("Wait for the plan drawing".into()))?;
            drawing.items(context)?;
            let drawing_identity = Some(drawing.identity());
            let displayed_drawing = self.dimension_repair_drawing().unwrap().identity();
            self.cancel_aligned_dimension();
            self.cancel_plan_wall();
            self.cancel_opening_placement();
            self.plans.floor_sketch = None;
            self.plans.floor_hole_sketch = None;
            self.plans.room_placement_active = false;
            self.plans.crop.mode = None;
            self.plans.section_placement = None;
            self.plans.opening_move = None;
            self.plans.opening_flip = None;
            self.plans.opening_rehost = None;
            self.plans.dimension_draft = Some(DimensionDraft {
                displayed_drawing_identity: Some(displayed_drawing),
                session: self.editor.document.session_id(),
                revision: self.editor.document.revision(),
                wall_activation: self.editor.host.activation_id(os_walls::PLUGIN_ID),
                layout: original.layout,
                repair: Some(DimensionRepair {
                    id,
                    anchor,
                    original,
                    session: self.editor.document.session_id(),
                    revision: self.editor.document.revision(),
                    wall_activation: self.editor.host.activation_id(os_walls::PLUGIN_ID),
                    displayed_drawing,
                }),
                additional: Vec::new(),
                placing: false,
                provider_signature: plan_provider_signature(&self.editor),
                drawing_identity,
                context,
                first: None,
                second: None,
            });
            Ok(())
        })();
        self.report(result, "Replace reference: hover a wall endpoint (Angular: wall body), inspect the preview, then click. Escape cancels.");
    }

    fn dimension_repair_current(&self, draft: &DimensionDraft) -> bool {
        draft.repair.as_ref().is_some_and(|repair| {
            self.selected == Some(repair.id)
                && self.selected_ids.len() == 1
                && self.selected_ids.contains(&repair.id)
                && self.editor.host.activation_id(os_walls::PLUGIN_ID) == repair.wall_activation
                && !self.editor.plugin_work_pending()
                && self.dimension_repair_drawing().is_some_and(|d| {
                    d.identity() == repair.displayed_drawing && d.items(draft.context).is_ok()
                })
                && self.plans.active == Some(draft.context.view_id)
                && self.plans.active_sheet.is_none()
                && repair.session == self.editor.document.session_id()
                && repair.revision == self.editor.document.revision()
                && self.editor.native_plan_context(draft.context.view_id).ok()
                    == Some(draft.context)
                && draft.provider_signature == plan_provider_signature(&self.editor)
                && self
                    .editor
                    .document
                    .model()
                    .dimensions
                    .get(&repair.id)
                    .is_some_and(|d| d.parameters == repair.original)
                && self.plans.drawing.as_ref().is_some_and(|d| {
                    Some(d.identity()) == draft.drawing_identity && d.items(draft.context).is_ok()
                })
        })
    }

    fn dimension_repair_drawing(&self) -> Option<&PlanDrawing> {
        let drawing = self.plans.drawing.as_ref()?;
        #[cfg(feature = "external-plugins")]
        let drawing = self
            .plans
            .providers
            .drawing(&self.editor, self.plans.active?)
            .unwrap_or(drawing);
        Some(drawing)
    }

    fn dimension_repair_candidate(
        &self,
        drawing: &PlanDrawing,
        context: PlanContext,
        camera: PlanCamera,
        rect: egui::Rect,
        pointer: egui::Pos2,
    ) -> Result<(Id, DimensionParams)> {
        let draft = self
            .plans
            .dimension_draft
            .as_ref()
            .ok_or_else(|| Error::Invalid("Reference replacement is not active".into()))?;
        os_core::ensure(
            self.dimension_repair_current(draft),
            "Reference replacement is stale",
        )?;
        let repair = draft.repair.as_ref().unwrap();
        os_core::ensure(
            context == draft.context && drawing.identity() == repair.displayed_drawing,
            "Reference replacement drawing changed",
        )?;
        let mut reference = self
            .dimension_anchor_at(drawing, context, camera, rect, pointer)?
            .reference;
        let mut parameters = repair.original.clone();
        if draft.layout == os_model::DimensionLayout::ArcLength {
            os_core::ensure(
                parameters.first.entity() != reference.entity(),
                "Choose a different curve",
            )?;
            parameters.first = DimensionReference::WallEndpoint {
                wall: reference.entity(),
                endpoint: DimensionEndpoint::Start,
            };
            parameters.second = DimensionReference::WallEndpoint {
                wall: reference.entity(),
                endpoint: DimensionEndpoint::End,
            };
            parameters.validate_creation(self.editor.document.model())?;
            return Ok((repair.id, parameters));
        }
        let target = match repair.anchor {
            0 => &mut parameters.first,
            1 => &mut parameters.second,
            index => &mut parameters.additional[index - 2],
        };
        if draft.layout == os_model::DimensionLayout::Angular {
            reference = DimensionReference::WallEndpoint {
                wall: reference.entity(),
                endpoint: target.wall_endpoint().unwrap().1,
            };
        }
        os_core::ensure(*target != reference, "Choose a different reference")?;
        *target = reference;
        parameters.validate()?;
        let unavailable = dimension_unavailable_anchors(&parameters, self.editor.document.model());
        // The hit-tested replacement is visible and on the owning plan level;
        // any remaining unavailable references are unchanged original anchors.
        if unavailable.is_empty() {
            parameters.validate_creation(self.editor.document.model())?;
        }
        Ok((repair.id, parameters))
    }

    pub(super) fn begin_opening_rehost(&mut self) {
        let result = self
            .plans
            .drawing
            .as_ref()
            .ok_or_else(|| Error::Invalid("Wait for the plan drawing".into()))
            .and_then(|drawing| {
                crate::opening_tools::OpeningRehost::begin(
                    &self.editor,
                    self.plans.active,
                    self.selected,
                    drawing,
                )
            });
        match result {
            Ok(draft) => {
                self.cancel_plan_wall();
                self.cancel_opening_placement();
                self.cancel_aligned_dimension();
                self.plans.crop.mode = None;
                self.plans.column_placement = None;
                self.plans.casework_placement = None;
                self.plans.floor_sketch = None;
                self.plans.floor_hole_sketch = None;
                self.plans.section_placement = None;
                self.plans.room_placement_active = false;
                self.plans.opening_move = None;
                self.opening_draft = None;
                self.plans.opening_rehost = Some(draft);
                self.report(
                    Ok(()),
                    "Rehost: choose a different visible wall. Escape cancels.",
                );
            }
            Err(error) => self.report(Err(error), ""),
        }
    }

    pub(super) fn begin_opening_placement(&mut self, kind: OpeningKind) {
        self.plans.opening_align = None;
        if !self.plan_shows_opening_kind(kind) {
            self.report(
                Err(Error::Invalid(
                    "This opening category is hidden in the plan".into(),
                )),
                "",
            );
            return;
        }
        self.plans.opening_rehost = None;
        let Some(view) = self.plans.active else {
            self.report(Err(Error::Invalid("Open a floor plan first".into())), "");
            return;
        };
        match self.editor.native_plan_context(view) {
            Ok(context) => {
                self.cancel_plan_wall();
                self.cancel_aligned_dimension();
                self.plans.floor_sketch = None;
                self.plans.floor_hole_sketch = None;
                self.plans.room_placement_active = false;
                self.opening_draft = None;
                let model = self.editor.document.model();
                let type_id = self
                    .preferred_type(kind)
                    .filter(|id| {
                        model
                            .opening_types
                            .get(id)
                            .is_some_and(|t| t.parameters.kind == kind)
                    })
                    .or_else(|| {
                        model
                            .opening_types
                            .iter()
                            .find(|(_, ty)| ty.parameters.kind == kind)
                            .map(|(id, _)| *id)
                    });
                self.plans.opening_placement = Some(OpeningPlacementDraft {
                    context,
                    activation: self.editor.host.activation_id(os_walls::PLUGIN_ID),
                    provider_signature: plan_provider_signature(&self.editor),
                    session: self.editor.document.session_id(),
                    revision: self.editor.document.revision(),
                    kind,
                    type_id,
                    source: None,
                    tag_on_placement: false,
                    number_on_placement: false,
                    draw_width: false,
                    width_drag: None,
                    orientation: Default::default(),
                    exact_width: Default::default(),
                    exact_position: None,
                    width_snaps: self.plans.snaps,
                    snap: Default::default(),
                });
                self.report(
                    Ok(()),
                    match kind {
                        OpeningKind::Door => {
                            "Place door · hover over a visible wall, click to place, Escape to exit."
                        }
                        OpeningKind::Window => "Place window · hover over a visible wall, click to place, Escape to exit.",
                    },
                );
            }
            Err(error) => self.report(Err(error), ""),
        }
    }

    pub(super) fn begin_opening_copy(&mut self, source_id: Id) {
        let result = (|| {
            let model = self.editor.document.model();
            let source = model
                .openings
                .get(&source_id)
                .ok_or_else(|| Error::Invalid("Select a door or window to copy".into()))?;
            let resolved = model.resolve_opening(&source.parameters)?;
            let view = self
                .plans
                .active
                .ok_or_else(|| Error::Invalid("Open a floor plan to copy an opening".into()))?;
            let context = self.editor.native_plan_context(view)?;
            let level = model.views[&view]
                .parameters
                .level
                .ok_or_else(|| Error::Invalid("The active plan has no level".into()))?;
            os_core::ensure(
                model.walls[&source.parameters.host].parameters.level == level,
                "Select an opening visible on this floor plan",
            )?;
            os_core::ensure(
                self.plans.drawing.as_ref().is_some_and(|drawing| {
                    drawing
                        .provider_lines(context)
                        .ok()
                        .is_some_and(|lines| lines.iter().any(|line| line.entity == source_id))
                }),
                "Select an opening visible in the active plan",
            )?;
            Ok((resolved.kind, source.parameters.type_id()))
        })();
        match result {
            Ok((kind, type_id)) => {
                self.begin_opening_placement(kind);
                if let Some(draft) = self.plans.opening_placement.as_mut() {
                    draft.type_id = type_id;
                    draft.source = Some(source_id);
                    self.report(
                        Ok(()),
                        match kind {
                            OpeningKind::Door => "Copy door · hover a visible wall, click to place, Escape to exit.",
                            OpeningKind::Window => "Copy window · hover a visible wall, click to place, Escape to exit.",
                        },
                    );
                }
            }
            Err(error) => self.report(Err(error), ""),
        }
    }

    pub(super) fn cancel_opening_placement(&mut self) {
        self.plans.opening_pose = None;
        self.plans.opening_batch_edit = None;
        self.plans.opening_type_assignment = None;
        self.plans.opening_align = None;
        self.plans.opening_array = None;
        self.plans.opening_rehost = None;
        self.plans.opening_placement = None;
    }

    pub(super) fn cancel_opening_controls(&mut self) {
        self.plans.opening_pose = None;
        self.plans.opening_move = None;
        self.plans.opening_flip = None;
        self.plans.opening_spacing = None;
    }

    fn begin_section_placement(&mut self, view: Id) {
        let result = (|| {
            let context = self.editor.native_plan_context(view)?;
            let marker_level = self
                .editor
                .document
                .model()
                .views
                .get(&view)
                .and_then(|view| view.parameters.level)
                .ok_or_else(|| Error::Invalid("floor plan has no marker level".into()))?;
            let (bottom_elevation, top_elevation) =
                section_elevation_bounds(self.editor.document.model(), marker_level)?;
            Ok((context, bottom_elevation, top_elevation))
        })();
        match result {
            Ok((context, bottom_elevation, top_elevation)) => {
                self.cancel_plan_wall();
                self.cancel_aligned_dimension();
                self.cancel_opening_placement();
                self.plans.crop.cancel();
                self.plans.floor_sketch = None;
                self.plans.floor_hole_sketch = None;
                self.plans.room_placement_active = false;
                self.plans.section_placement = Some(SectionPlacementDraft {
                    #[cfg(test)]
                    numeric_rects: BTreeMap::new(),
                    settings: None,
                    editing: None,
                    context,
                    session: self.editor.document.session_id(),
                    revision: self.editor.document.revision(),
                    provider_signature: plan_provider_signature(&self.editor),
                    first: None,
                    bottom_elevation,
                    top_elevation,
                });
                self.status = "Section marker · click two points in plan · Escape cancels".into();
                self.status_error = false;
            }
            Err(error) => self.report(Err(error), ""),
        }
    }

    fn commit_section_placement(&mut self, start: Point2, end: Point2) -> Result<Id> {
        let draft = self
            .plans
            .section_placement
            .as_ref()
            .ok_or_else(|| Error::Invalid("section placement is no longer active".into()))?;
        let marker_level = self
            .editor
            .document
            .model()
            .views
            .get(&draft.context.view_id)
            .and_then(|view| view.parameters.level)
            .ok_or_else(|| Error::Invalid("floor plan marker level is missing".into()))?;
        let settings = draft
            .settings
            .unwrap_or_else(|| draft.marker_settings(self.editor.document.model(), start, end));
        settings.validate()?;
        os_core::ensure(
            self.plans.active == Some(draft.context.view_id)
                && self.editor.document.session_id() == draft.session
                && self.editor.document.revision() == draft.revision
                && self.editor.native_view_context(draft.context.view_id)? == draft.context
                && plan_provider_signature(&self.editor) == draft.provider_signature,
            "section draft is stale",
        )?;
        if let Some(id) = draft.editing {
            let mut parameters = self.editor.document.model().views[&id].parameters.clone();
            parameters.section = Some(settings);
            self.editor.command(
                "Update section settings",
                Command::UpdateView { id, parameters },
            )?;
            return Ok(id);
        }
        let model = self.editor.document.model();
        let suffix = (1..=9_999)
            .map(|number| format!("Section {number}"))
            .find(|name| {
                !model
                    .views
                    .values()
                    .any(|view| view.parameters.name.eq_ignore_ascii_case(name))
            })
            .ok_or_else(|| Error::Invalid("no available section view name".into()))?;
        self.editor
            .create_section_view(&suffix, marker_level, settings)
    }

    fn begin_floor_sketch(&mut self, view: Id) {
        match self.editor.native_plan_context(view) {
            Ok(context) => {
                self.cancel_plan_wall();
                self.cancel_aligned_dimension();
                self.cancel_opening_placement();
                self.plans.room_placement_active = false;
                self.plans.floor_sketch = Some(FloorSketchDraft {
                    context,
                    session: self.editor.document.session_id(),
                    revision: self.editor.document.revision(),
                    provider_signature: plan_provider_signature(&self.editor),
                    name: format!("Floor {}", self.editor.document.model().floors.len() + 1),
                    material: None,
                    points: Vec::new(),
                    thickness: "0.2".into(),
                    top_offset: "0".into(),
                });
                self.plans.floor_hole_sketch = None;
                self.status = "Floor boundary · click vertices, then Finish floor or close to the first point. Escape cancels.".into();
                self.status_error = false;
            }
            Err(error) => self.report(Err(error), ""),
        }
    }

    pub(crate) fn begin_floor_from_selected_room(&mut self, view: Id) {
        let result = (|| {
            os_core::ensure(
                self.plans.active == Some(view) && self.plans.active_sheet.is_none(),
                "Open the room's active plan first",
            )?;
            let room_id = self
                .selected
                .ok_or_else(|| Error::Invalid("Select a resolved room first".into()))?;
            let model = self.editor.document.model();
            let room = model
                .rooms
                .get(&room_id)
                .ok_or_else(|| Error::Invalid("Selected element is not a room".into()))?;
            let context = self.editor.native_plan_context(view)?;
            let level = model.views[&view]
                .parameters
                .level
                .ok_or_else(|| Error::Invalid("Floor needs an associated level".into()))?;
            os_core::ensure(
                room.parameters.level == level,
                "Selected room belongs to a different level",
            )?;
            let graphic = self
                .plans
                .drawing
                .as_ref()
                .ok_or_else(|| Error::Invalid("Wait for the plan drawing to finish".into()))?
                .rooms(context)?
                .iter()
                .find(|graphic| graphic.entity == room_id)
                .ok_or_else(|| {
                    Error::Invalid("Selected room is not visible in this plan".into())
                })?;
            os_core::ensure(
                graphic.diagnostic.is_none() && graphic.boundary.len() >= 3,
                graphic
                    .diagnostic
                    .clone()
                    .unwrap_or_else(|| "Selected room has no resolved boundary".into()),
            )?;
            let boundary = graphic
                .boundary
                .iter()
                .map(|point| context.basis.plane_to_world(*point))
                .collect::<Result<Vec<_>>>()?;
            let parameters = os_model::FloorParams {
                name: format!("Floor · {}", room.parameters.name),
                level,
                material: room.parameters.floor_material,
                boundary: boundary.clone(),
                holes: Vec::new(),
                thickness: 0.2,
                top_offset: 0.0,
            };
            parameters.validate()?;
            let elevation = model.levels[&level].parameters.elevation;
            os_geometry::floors::extrude_floor(
                &parameters.boundary,
                elevation + parameters.top_offset,
                parameters.thickness,
            )?;
            Ok((boundary, parameters.name, parameters.material))
        })();

        match result {
            Ok((boundary, name, material)) => {
                self.begin_floor_sketch(view);
                if let Some(draft) = self.plans.floor_sketch.as_mut() {
                    draft.points = boundary;
                    draft.name = name;
                    draft.material = material;
                    self.report(
                        Ok(()),
                        "Room boundary copied into a floor draft. Review it, then finish the floor.",
                    );
                }
            }
            Err(error) => self.report(Err(error), ""),
        }
    }

    pub(super) fn begin_floor_hole_sketch(&mut self, view: Id, id: Id) {
        let result = (|| {
            let context = self.editor.native_plan_context(view)?;
            os_core::ensure(
                self.plans.active == Some(view) && self.selected == Some(id),
                "select the floor in its active plan first",
            )?;
            let floor = self
                .editor
                .document
                .model()
                .floors
                .get(&id)
                .ok_or_else(|| Error::Invalid("selected floor no longer exists".into()))?;
            floor.parameters.validate()?;
            let drawing = self
                .plans
                .drawing
                .as_ref()
                .ok_or_else(|| Error::Invalid("floor plan is still updating".into()))?;
            os_core::ensure(
                drawing
                    .floors(context)?
                    .iter()
                    .any(|item| item.entity == id),
                "selected floor is not visible in this plan",
            )?;
            Ok((context, floor.parameters.clone(), drawing.identity()))
        })();
        match result {
            Ok((context, original, drawing_identity)) => {
                self.cancel_plan_wall();
                self.cancel_aligned_dimension();
                self.cancel_opening_placement();
                self.plans.room_placement_active = false;
                self.plans.floor_sketch = None;
                self.plans.floor_hole_sketch = Some(FloorHoleSketchDraft {
                    id,
                    context,
                    session: self.editor.document.session_id(),
                    revision: self.editor.document.revision(),
                    provider_signature: plan_provider_signature(&self.editor),
                    drawing_identity,
                    original,
                    points: Vec::new(),
                });
                self.status = "Slab opening · click inner boundary points, then finish or close the loop. Escape cancels.".into();
                self.status_error = false;
            }
            Err(error) => self.report(Err(error), ""),
        }
    }

    fn finish_floor_hole_sketch(&mut self) {
        let result = (|| {
            let draft = self
                .plans
                .floor_hole_sketch
                .as_ref()
                .ok_or_else(|| Error::Invalid("slab opening sketch is not active".into()))?;
            os_core::ensure(
                draft.current(
                    &self.editor,
                    self.plans.active,
                    self.selected,
                    self.plans.drawing.as_ref(),
                ),
                "slab opening sketch context is stale",
            )?;
            os_core::ensure(draft.points.len() >= 3, "opening needs at least 3 vertices")?;
            let drawing = self
                .plans
                .drawing
                .as_ref()
                .ok_or_else(|| Error::Invalid("floor plan is still updating".into()))?;
            let (parameters, _) = floor_hole_candidate(draft, drawing)?;
            self.editor.command(
                "Create slab opening",
                Command::UpdateFloor {
                    id: draft.id,
                    parameters,
                },
            )?;
            Ok(())
        })();
        if result.is_ok() {
            self.plans.floor_hole_sketch = None;
        }
        self.report(result, "Slab opening created.");
    }

    pub(super) fn remove_floor_hole(&mut self, id: Id, ring_index: usize) {
        let result = (|| {
            let mut parameters = self
                .editor
                .document
                .model()
                .floors
                .get(&id)
                .ok_or_else(|| Error::Invalid("floor no longer exists".into()))?
                .parameters
                .clone();
            os_core::ensure(
                ring_index < parameters.holes.len(),
                "slab opening no longer exists",
            )?;
            parameters.holes.remove(ring_index);
            self.editor.command(
                "Remove slab opening",
                Command::UpdateFloor { id, parameters },
            )
        })();
        self.report(result, "Slab opening removed.");
    }

    fn finish_floor_sketch(&mut self) {
        let result = (|| {
            let draft = self
                .plans
                .floor_sketch
                .as_ref()
                .ok_or_else(|| Error::Invalid("floor sketch is not active".into()))?;
            let context = draft.context;
            os_core::ensure(
                self.plans.active == Some(context.view_id)
                    && self.editor.native_plan_context(context.view_id)? == context
                    && self.editor.document.session_id() == draft.session
                    && self.editor.document.revision() == draft.revision,
                "floor sketch context is stale",
            )?;
            let view = self
                .editor
                .document
                .model()
                .views
                .get(&context.view_id)
                .ok_or_else(|| Error::Invalid("floor plan no longer exists".into()))?;
            let level = view
                .parameters
                .level
                .ok_or_else(|| Error::Invalid("floor needs a plan level".into()))?;
            let parameters = os_model::FloorParams {
                name: draft.name.trim().to_owned(),
                level,
                material: draft.material,
                boundary: draft.points.clone(),
                holes: Vec::new(),
                thickness: draft.thickness.trim().parse().map_err(|_| {
                    Error::Invalid("floor thickness must be a number in metres".into())
                })?,
                top_offset: draft.top_offset.trim().parse().map_err(|_| {
                    Error::Invalid("floor top offset must be a number in metres".into())
                })?,
            };
            parameters.validate()?;
            let floor = os_model::Floor::new("core.floor", parameters);
            let id = floor.id();
            self.editor
                .command("Create floor", Command::AddFloor(floor))?;
            self.plans.floor_sketch = None;
            self.plans.floor_hole_sketch = None;
            self.plans.ceiling_draft = None;
            self.plans.ramp_placement = None;
            self.plans.ramp_edit = None;
            self.select(Some(id));
            Ok(id)
        })();
        self.report(result.map(|_| ()), "Floor created.");
    }

    fn commit_opening_placement(&mut self, preview: OpeningPlacementPreview) -> Result<Id> {
        let draft = self
            .plans
            .opening_placement
            .as_ref()
            .ok_or_else(|| Error::Invalid("opening placement tool is not active".into()))?;
        let context = draft.context;
        let selected_type = draft.type_id;
        let source = draft.source;
        os_core::ensure(
            self.plans.active == Some(context.view_id)
                && self.editor.native_plan_context(context.view_id)? == context
                && self.editor.host.activation_id(os_walls::PLUGIN_ID) == draft.activation
                && draft.provider_signature == plan_provider_signature(&self.editor)
                && self.editor.document.session_id() == draft.session
                && self.editor.document.revision() == draft.revision,
            "opening placement context is stale",
        )?;
        os_core::ensure(
            self.editor
                .document
                .model()
                .group_instance_for_member(preview.host)
                .is_none(),
            "Grouped walls cannot host new doors or windows; ungroup the assembly first",
        )?;
        if let Some(message) = preview.message {
            return Err(Error::Invalid(message));
        }
        let kind = preview.resolved.kind;
        let placed_width = preview.resolved.width;
        let resolved_type = preview.resolved.type_id;
        let mut parameters = preview.parameters;
        let mut commands = Vec::new();
        let type_id = if source.is_some() {
            selected_type
        } else if let Some(type_id) = selected_type {
            Some(type_id)
        } else {
            let resolved = preview.resolved;
            let opening_type = OpeningType::new(
                "core.opening_type",
                OpeningTypeParams {
                    window_operation: Default::default(),
                    family: Default::default(),
                    name: match resolved.kind {
                        OpeningKind::Door => "Basic Door 900 × 2100".into(),
                        OpeningKind::Window => "Basic Window 1200 × 1200".into(),
                    },
                    kind: resolved.kind,
                    width: if kind == OpeningKind::Door { 0.9 } else { 1.2 },
                    height: resolved.height,
                    sill: resolved.sill,
                    pane_position: resolved.pane_position,
                },
            );
            let id = opening_type.id();
            commands.push(Command::AddOpeningType(opening_type));
            Some(id)
        };
        if source.is_none() {
            if draft.draw_width || draft.exact_width.is_exact() {
                parameters.width_override = Some(placed_width);
            }
            parameters.definition = OpeningDefinition::Typed {
                type_id: type_id.expect("new placements always have a reusable type"),
            };
        } else {
            os_core::ensure(
                resolved_type == type_id,
                "copied opening type changed during placement",
            )?;
        }
        let opening = Opening::new("core.opening", parameters);
        let id = opening.id();
        commands.push(Command::AddOpening(opening));
        let mut candidate = self.editor.document.model().clone();
        for command in &commands {
            match command {
                Command::AddOpeningType(ty) => {
                    candidate.opening_types.insert(ty.id(), ty.clone());
                }
                Command::AddOpening(opening) => {
                    candidate.openings.insert(opening.id(), opening.clone());
                }
                _ => unreachable!("placement only adds its opening and optional type"),
            }
        }
        let lifecycle = effective_placement_lifecycle(&candidate, preview.lifecycle)?;
        candidate.element_lifecycles.insert(id, lifecycle);
        if preview.lifecycle.is_some() {
            commands.push(Command::SetElementLifecycle {
                element: id,
                lifecycle,
            });
        }
        if let Some(lock) = preview.clearance {
            candidate.opening_clearances.insert(id, lock);
            commands.push(Command::SetOpeningClearance {
                id,
                clearance: Some(lock),
            });
        }
        if draft.number_on_placement {
            os_core::ensure(
                self.can_tag_all_openings(),
                "Open a native floor plan to number openings",
            )?;
            let mark = candidate.next_opening_mark(kind)?;
            candidate.opening_marks.insert(id, mark.clone());
            commands.push(Command::SetOpeningMark {
                id,
                mark: Some(mark),
            });
        }
        if draft.tag_on_placement {
            let tag = self
                .placement_opening_tag(&candidate, context, id)
                .map_err(|error| {
                    Error::Invalid(format!(
                        "{error}. Reposition the opening or turn off Tag on placement."
                    ))
                })?;
            candidate.opening_tags.insert(tag.id(), tag.clone());
            commands.push(Command::AddOpeningTag(tag));
        }
        candidate.validate()?;
        crate::opening_tools::validate_host_mesh(&candidate, preview.host)?;
        crate::opening_tools::panel_mesh(&candidate, id)?;
        self.editor.document.execute(
            if source.is_some() {
                "Copy door or window"
            } else {
                "Place door or window"
            },
            commands,
        )?;
        self.editor.regenerate()?;
        self.remember_type(kind, type_id);
        self.select(Some(id));
        if let Some(draft) = self.plans.opening_placement.as_mut() {
            draft.context = self.editor.native_plan_context(context.view_id)?;
            draft.provider_signature = plan_provider_signature(&self.editor);
            draft.session = self.editor.document.session_id();
            draft.revision = self.editor.document.revision();
            draft.snap = Default::default();
            if draft.source.is_none() {
                draft.type_id = type_id;
            }
        }
        Ok(id)
    }

    fn commit_aligned_dimension(&mut self, placement: Point2) -> Result<Id> {
        let draft = self
            .plans
            .dimension_draft
            .as_ref()
            .ok_or_else(|| Error::Invalid("aligned dimension tool is not active".into()))?;
        let context = draft.context;
        os_core::ensure(
            self.dimension_current(draft)
                && self.plans.active == Some(context.view_id)
                && self.editor.native_plan_context(context.view_id)? == context
                && draft.provider_signature == plan_provider_signature(&self.editor)
                && self.plans.drawing.as_ref().is_some_and(|drawing| {
                    drawing.items(context).is_ok()
                        && draft
                            .drawing_identity
                            .is_none_or(|identity| drawing.identity() == identity)
                }),
            "dimension draft is stale",
        )?;
        let first = draft
            .first
            .as_ref()
            .ok_or_else(|| Error::Invalid("first dimension endpoint is missing".into()))?;
        if draft.layout == os_model::DimensionLayout::ArcLength {
            let parameters =
                Self::arc_length_parameters(draft, self.editor.document.model(), placement)?;
            let dimension = os_model::Dimension::new("core.dimension", parameters);
            let id = dimension.id();
            self.editor
                .command("Add arc length dimension", Command::AddDimension(dimension))?;
            self.cancel_aligned_dimension();
            self.select(Some(id));
            return Ok(id);
        }
        let second = draft
            .second
            .as_ref()
            .ok_or_else(|| Error::Invalid("second dimension endpoint is missing".into()))?;
        if draft.layout == os_model::DimensionLayout::Angular {
            let parameters =
                Self::angular_parameters(draft, self.editor.document.model(), placement)?;
            let dimension = os_model::Dimension::new("core.dimension", parameters);
            let id = dimension.id();
            self.editor
                .command("Add angular dimension", Command::AddDimension(dimension))?;
            self.cancel_aligned_dimension();
            self.select(Some(id));
            return Ok(id);
        }
        let dx = second.point.x - first.point.x;
        let dy = second.point.y - first.point.y;
        let length = dx.hypot(dy);
        os_core::ensure(
            length.is_finite() && length > 1e-6,
            "dimension endpoints must be distinct",
        )?;
        os_core::ensure(
            point_in_annotation_crop(context, placement),
            "dimension line placement is outside the plan crop",
        )?;
        let normal = Point2::new(-dy / length, dx / length);
        let offset_m =
            (placement.x - first.point.x) * normal.x + (placement.y - first.point.y) * normal.y;
        os_core::ensure(offset_m.is_finite(), "dimension offset is not finite")?;
        let parameters = DimensionParams {
            layout: draft.layout,
            additional: draft.additional.iter().map(|a| a.reference).collect(),
            baseline_spacing_m: 0.25,
            view: context.view_id,
            first: first.reference,
            second: second.reference,
            offset_m,
            orphan_hint: context.basis.plane_to_world(placement)?,
        };
        let dimension = os_model::Dimension::new("core.dimension", parameters);
        let id = dimension.id();
        self.editor
            .command("Add dimension", Command::AddDimension(dimension))?;
        self.cancel_aligned_dimension();
        self.select(Some(id));
        Ok(id)
    }

    fn angular_parameters(
        draft: &DimensionDraft,
        model: &os_model::Model,
        placement: Point2,
    ) -> Result<DimensionParams> {
        os_core::ensure(
            point_in_annotation_crop(draft.context, placement),
            "angular placement outside crop",
        )?;
        let mut params = DimensionParams {
            layout: os_model::DimensionLayout::Angular,
            additional: Vec::new(),
            baseline_spacing_m: 0.25,
            view: draft.context.view_id,
            first: draft
                .first
                .as_ref()
                .ok_or_else(|| Error::Invalid("first wall missing".into()))?
                .reference,
            second: draft
                .second
                .as_ref()
                .ok_or_else(|| Error::Invalid("second wall missing".into()))?
                .reference,
            offset_m: 1.0,
            orphan_hint: draft.context.basis.plane_to_world(placement)?,
        };
        params.place_angular(model, params.orphan_hint)?;
        Ok(params)
    }

    fn dimension_anchor_at(
        &self,
        drawing: &PlanDrawing,
        context: PlanContext,
        camera: PlanCamera,
        rect: egui::Rect,
        pointer: egui::Pos2,
    ) -> Result<DimensionAnchorDraft> {
        if self
            .plans
            .dimension_draft
            .as_ref()
            .is_some_and(|d| d.layout == os_model::DimensionLayout::ArcLength)
        {
            return self.arc_length_anchor_at(drawing, context, camera, rect, pointer);
        }
        let view = self
            .editor
            .document
            .model()
            .views
            .get(&context.view_id)
            .ok_or_else(|| Error::Invalid("dimension plan no longer exists".into()))?;
        let level = view
            .parameters
            .level
            .ok_or_else(|| Error::Invalid("dimension plan has no level".into()))?;
        let mut visible: std::collections::BTreeSet<_> = drawing
            .items(context)?
            .iter()
            .map(|item| item.entity)
            .collect();
        visible.extend(
            drawing
                .provider_lines(context)?
                .iter()
                .filter(|line| {
                    drawing.is_native_line(line.entity)
                        && line.role != os_geometry::plan::PlanRole::Overhead
                })
                .map(|line| line.entity),
        );
        let local = Point2::new(
            f64::from(pointer.x - rect.left()),
            f64::from(pointer.y - rect.top()),
        );
        if self
            .plans
            .dimension_draft
            .as_ref()
            .is_some_and(|d| d.layout == os_model::DimensionLayout::Angular)
        {
            let plane =
                camera.unproject(local, [f64::from(rect.width()), f64::from(rect.height())])?;
            os_core::ensure(point_in_plan_crop(context, plane), "wall pick outside crop")?;
            let wall = drawing
                .items(context)?
                .iter()
                .rev()
                .find(|item| {
                    item.footprint.contains(plane)
                        && self
                            .editor
                            .document
                            .model()
                            .walls
                            .get(&item.entity)
                            .is_some_and(|w| {
                                w.parameters.level == level && w.parameters.path.is_straight()
                            })
                })
                .ok_or_else(|| Error::Invalid("Choose a visible native wall body".into()))?;
            return Ok(DimensionAnchorDraft {
                reference: DimensionReference::WallEndpoint {
                    wall: wall.entity,
                    endpoint: DimensionEndpoint::End,
                },
                point: plane,
            });
        }
        let mut candidates = Vec::new();
        for (id, wall) in &self.editor.document.model().walls {
            if wall.parameters.level != level
                || !visible.contains(id)
                || !wall.parameters.path.is_straight()
            {
                continue;
            }
            for (endpoint, world) in [
                (DimensionEndpoint::Start, wall.parameters.start()),
                (DimensionEndpoint::End, wall.parameters.end()),
            ] {
                let point = context.basis.world_to_plane(world)?;
                if !point_in_plan_crop(context, point) {
                    continue;
                }
                let screen =
                    camera.project(point, [f64::from(rect.width()), f64::from(rect.height())])?;
                let distance = local.distance(screen);
                if distance <= 12.0 {
                    candidates.push((
                        distance,
                        *id,
                        endpoint == DimensionEndpoint::End,
                        0u8,
                        DimensionReference::WallEndpoint {
                            wall: *id,
                            endpoint,
                        },
                        point,
                    ));
                }
            }
        }
        for id in self.editor.document.model().openings.keys() {
            if !visible.contains(id) {
                continue;
            }
            for jamb in [os_model::DimensionJamb::Start, os_model::DimensionJamb::End] {
                let reference = DimensionReference::OpeningJamb { opening: *id, jamb };
                let Ok(world) = reference.resolve(self.editor.document.model(), level) else {
                    continue;
                };
                let point = context.basis.world_to_plane(world)?;
                if !point_in_plan_crop(context, point) {
                    continue;
                }
                let screen =
                    camera.project(point, [f64::from(rect.width()), f64::from(rect.height())])?;
                let distance = local.distance(screen);
                if distance <= 12.0 {
                    candidates.push((
                        distance,
                        *id,
                        jamb == os_model::DimensionJamb::End,
                        1u8,
                        reference,
                        point,
                    ));
                }
            }
        }
        // Endpoint/jamb acquisition retains priority over continuous wall faces.
        if candidates.is_empty() {
            let viewport = [f64::from(rect.width()), f64::from(rect.height())];
            let plane = camera.unproject(local, viewport)?;
            os_core::ensure(point_in_plan_crop(context, plane), "face pick outside crop")?;
            let world = context.basis.plane_to_world(plane)?;
            // Respect foreground symbols and geometry at the actual pointer.
            let foreground = drawing.pick_screen(context, camera, viewport, local, 0.01)?;
            let base = self.editor.document.model().levels[&level]
                .parameters
                .elevation;
            for (id, wall) in &self.editor.document.model().walls {
                if !wall.parameters.path.is_straight()
                    || wall.parameters.level != level
                    || !visible.contains(id)
                    || foreground.is_some_and(|hit| hit != *id)
                {
                    continue;
                }
                let start = wall.parameters.start();
                let end = wall.parameters.end();
                let length = start.distance(end);
                if !length.is_finite() || length <= 1e-6 {
                    continue;
                }
                let station_m = ((world.x - start.x) * (end.x - start.x)
                    + (world.y - start.y) * (end.y - start.y))
                    / length;
                if !(0.0..=length).contains(&station_m) {
                    continue;
                }
                use os_geometry::plan::{PlanRole, vertical_span_role};
                let needs_cut_face =
                    vertical_span_role(base, base + wall.parameters.height, context.range)?
                        == Some(PlanRole::Cut);
                for side in [
                    os_model::DimensionWallSide::Left,
                    os_model::DimensionWallSide::Right,
                ] {
                    let reference = DimensionReference::WallFace {
                        wall: *id,
                        side,
                        station_m,
                    };
                    let Ok(world) = reference.resolve(self.editor.document.model(), level) else {
                        continue;
                    };
                    let point = context.basis.world_to_plane(world)?;
                    // When the plan cuts this wall, a projected sill or
                    // overhead header cannot fill an opening for dimension picking.
                    if !point_in_plan_crop(context, point)
                        || !drawing.items(context)?.iter().any(|item| {
                            item.entity == *id
                                && (!needs_cut_face || item.footprint.role == PlanRole::Cut)
                                && item.footprint.contains(point)
                        })
                    {
                        continue;
                    }
                    let distance = local.distance(camera.project(point, viewport)?);
                    if distance <= 12.0 {
                        candidates.push((
                            distance,
                            *id,
                            side == os_model::DimensionWallSide::Right,
                            2u8,
                            reference,
                            point,
                        ));
                    }
                }
            }
        }
        let (_, _, _, _, reference, point) = candidates
            .into_iter()
            .min_by(|a, b| {
                a.0.total_cmp(&b.0)
                    .then_with(|| a.1.cmp(&b.1))
                    .then_with(|| a.2.cmp(&b.2))
                    .then_with(|| a.3.cmp(&b.3))
            })
            .ok_or_else(|| {
                Error::Invalid(
                    "Choose a visible wall endpoint, opening jamb, or wall face within 12 px"
                        .into(),
                )
            })?;
        Ok(DimensionAnchorDraft { reference, point })
    }

    pub(super) fn finish_endpoint_input(&mut self, ctx: &egui::Context) {
        self.validate_column_move(ctx);
        if self.plans.column_move.is_none()
            && !ctx.input(|i| i.pointer.primary_down() || i.pointer.primary_released())
        {
            self.plans.column_move_claimed = false;
        }
        self.validate_wall_set_move(ctx);
        if self.plans.wall_set_move.is_none() && !ctx.input(|i| i.pointer.primary_down()) {
            self.plans.wall_set_move_claimed = false;
        }
        if !ctx.input(|i| i.pointer.primary_down()) {
            self.plans.opening_type_assignment_claimed = false;
            self.plans.opening_batch_edit_claimed = false;
        }
        self.validate_opening_align(ctx);
        if !ctx.input(|i| i.pointer.primary_down()) {
            self.plans.opening_align_claimed = false;
        }
        if !ctx.input(|i| i.pointer.primary_down() || i.pointer.primary_released()) {
            self.plans.opening_width_claimed = false;
        }
        let spacing_drawing = self.plans.drawing.as_ref();
        #[cfg(feature = "external-plugins")]
        let spacing_drawing = self
            .plans
            .active
            .and_then(|view| self.plans.providers.drawing(&self.editor, view))
            .or(spacing_drawing);
        if self.selected_ids.len() != 1
            || !self
                .selected
                .is_some_and(|id| self.selected_ids.contains(&id))
            || self.plans.active_sheet.is_some()
            || ctx.input(|i| {
                i.key_pressed(egui::Key::Escape)
                    || i.events
                        .iter()
                        .any(|e| matches!(e, egui::Event::PointerGone))
            })
            || self.plans.opening_spacing.as_ref().is_some_and(|d| {
                !d.current(
                    &self.editor,
                    self.plans.active,
                    self.selected,
                    spacing_drawing,
                )
            })
        {
            self.plans.opening_spacing = None;
        }
        if !ctx.input(|i| i.pointer.primary_down()) {
            self.plans.opening_spacing_claimed = false;
        }
        if self.plans.dimension_draft.as_ref().is_some_and(|d| {
            !self.dimension_current(d)
                || ctx.input(|i| {
                    i.key_pressed(egui::Key::Escape)
                        || i.events
                            .iter()
                            .any(|e| matches!(e, egui::Event::PointerGone))
                })
        }) {
            self.cancel_aligned_dimension();
        }
        if !ctx.input(|i| i.pointer.primary_down()) {
            self.plans.dimension_repair_claimed = false;
            self.plans.dimension_pointer_claimed = false;
        }
        self.validate_opening_array(ctx);
        if !ctx.input(|i| i.pointer.primary_down()) {
            self.plans.opening_array_claimed = false;
        }
        self.validate_wall_transform(ctx);
        if self.plans.transform.is_none() && !ctx.input(|i| i.pointer.primary_down()) {
            self.plans.transform_claimed = false;
        }
        if self.plans.junction_drag.as_ref().is_some_and(|draft| {
            !draft.current(
                &self.editor,
                self.plans.active,
                self.selected,
                self.plans.drawing.as_ref(),
            )
        }) || ctx.input(|i| {
            i.key_pressed(egui::Key::Escape)
                || i.events
                    .iter()
                    .any(|e| matches!(e, egui::Event::PointerGone))
        }) {
            self.plans.junction_drag = None;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape))
            || self.plans.active_sheet.is_some()
            || self.plans.opening_flip.as_ref().is_some_and(|d| {
                !d.current(
                    &self.editor,
                    self.plans.active,
                    self.selected,
                    self.plans.drawing.as_ref(),
                )
            })
        {
            self.plans.opening_flip = None;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape))
            || ctx.input(|i| {
                !i.focused
                    || i.events
                        .iter()
                        .any(|e| matches!(e, egui::Event::PointerGone))
            })
            || (self.plans.opening_rehost_claimed
                && ctx.input(|i| !i.pointer.primary_down() && !i.pointer.primary_released()))
            || self.plans.active_sheet.is_some()
            || self.plans.opening_rehost.as_ref().is_some_and(|d| {
                !d.current(
                    &self.editor,
                    self.plans.active,
                    self.selected,
                    self.plans.drawing.as_ref(),
                )
            })
        {
            self.plans.opening_rehost = None;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape))
            || self.plans.active_sheet.is_some()
            || self.plans.opening_move.as_ref().is_some_and(|d| {
                !d.current(
                    &self.editor,
                    self.plans.active,
                    self.selected,
                    self.plans.drawing.as_ref(),
                )
            })
        {
            self.plans.opening_move = None;
        }
        if !ctx.input(|i| i.pointer.primary_down()) {
            self.plans.opening_flip = None;
            self.plans.room_repair_claimed = false;
            self.plans.opening_flip_claimed = false;
            self.plans.opening_rehost_claimed = false;
            self.plans.opening_move = None;
            self.plans.opening_move_claimed = false;
            self.plans.floor_vertex_drag = None;
            self.plans.junction_drag = None;
            self.plans.crop.claimed = false;
            self.plans.room_tag_pointer_claimed = false;
            self.plans.opening_tag_pointer_claimed = false;
            self.plans.detail_line_pointer_claimed = false;
            self.plans.room_separation_line_pointer_claimed = false;
            if self.plans.endpoint_drag.is_some() {
                self.cancel_plan_wall();
            }
            self.plans.endpoint_pointer_claimed = false;
        }
    }

    fn begin_plan_wall(&mut self, view: Id) {
        self.plans.transform = None;
        self.plans.column_placement = None;
        self.plans.casework_placement = None;
        self.cancel_aligned_dimension();
        self.cancel_opening_placement();
        self.plans.room_placement_active = false;
        #[cfg(feature = "external-plugins")]
        if self.editor.plugin_work_pending() {
            self.report(
                Err(Error::Invalid(
                    "Finish or cancel pending plugin work before starting a wall".into(),
                )),
                "",
            );
            return;
        }
        #[cfg(feature = "external-plugins")]
        let installed = self
            .editor
            .host
            .worker_supported(os_plugin_api::wall::OWNER);
        #[cfg(feature = "external-plugins")]
        let result = if installed {
            crate::plan_gesture::WallGesture::begin_installed(
                &self.editor,
                view,
                self.draft.clone(),
            )
        } else {
            crate::plan_gesture::WallGesture::begin(&self.editor, view, self.draft.clone())
        };
        #[cfg(not(feature = "external-plugins"))]
        let result =
            crate::plan_gesture::WallGesture::begin(&self.editor, view, self.draft.clone());
        match result {
            Ok(mut gesture) => {
                gesture.new_wall_room_bounding = self.new_wall_room_bounding;
                self.wall_gesture = Some(gesture);
            }
            Err(error) => self.report(Err(error), ""),
        }
    }

    fn begin_plan_arc(&mut self, view: Id) {
        #[cfg(feature = "external-plugins")]
        if self.editor.plugin_work_pending()
            || self
                .editor
                .host
                .worker_supported(os_plugin_api::wall::OWNER)
        {
            self.report(Err(Error::Unsupported("Finish pending plugin work and use the bundled Wall provider for arcs; installed Wall workers currently accept straight paths only".into())), "");
            return;
        }
        if !self
            .editor
            .host
            .manifests()
            .any(|m| m.id == os_walls::PLUGIN_ID && m.entrypoint == "builtin:os-walls")
        {
            self.report(Err(Error::Unsupported("Arc authoring requires the bundled native Wall provider; installed API-2 wall commands cannot carry an analytic circular path".into())), "");
            return;
        }
        self.cancel_plan_wall();
        self.cancel_aligned_dimension();
        self.cancel_opening_placement();
        self.plans.room_placement_active = false;
        let mut parameters = self.draft.clone();
        parameters.path = os_model::WallPath::Straight {
            start: Point2::new(0.0, 0.0),
            end: Point2::new(1.0, 0.0),
        };
        let result = crate::plan_gesture::WallGesture::begin(&self.editor, view, parameters);
        match result {
            Ok(mut gesture) => {
                gesture.arc = true;
                gesture.new_wall_room_bounding = self.new_wall_room_bounding;
                self.wall_gesture = Some(gesture);
            }
            Err(error) => self.report(Err(error), ""),
        }
    }

    fn begin_plan_wall_edit(&mut self, view: Id, id: Id, mode: crate::plan_gesture::WallEdit) {
        self.plans.transform = None;
        self.cancel_aligned_dimension();
        self.cancel_opening_placement();
        self.plans.room_placement_active = false;
        if mode == crate::plan_gesture::WallEdit::Move
            && self
                .editor
                .document
                .model()
                .walls
                .get(&id)
                .is_some_and(|wall| !wall.parameters.path.is_straight())
        {
            if self.plans.active == Some(view)
                && self.selected == Some(id)
                && self.selected_ids.len() == 1
                && self.selected_ids.contains(&id)
            {
                self.begin_wall_set_move();
            } else {
                self.report(
                    Err(Error::Invalid(
                        "Select one curved wall or use Move walls for a selection".into(),
                    )),
                    "",
                );
            }
            return;
        }
        if matches!(
            mode,
            crate::plan_gesture::WallEdit::TrimStart | crate::plan_gesture::WallEdit::TrimEnd
        ) && (self.selected != Some(id) || self.selected_ids.len() != 1)
        {
            self.report(
                Err(Error::Invalid(
                    "Select exactly one wall for Trim/Extend".into(),
                )),
                "",
            );
            return;
        }
        #[cfg(feature = "external-plugins")]
        if self.editor.plugin_work_pending() {
            self.report(
                Err(Error::Invalid(
                    "Finish or cancel pending plugin work before editing a wall".into(),
                )),
                "",
            );
            return;
        }
        #[cfg(feature = "external-plugins")]
        let result = if self
            .editor
            .host
            .worker_supported(os_plugin_api::wall::OWNER)
        {
            crate::plan_gesture::WallGesture::begin_edit_installed(&self.editor, view, id, mode)
        } else {
            crate::plan_gesture::WallGesture::begin_edit(&self.editor, view, id, mode)
        };
        #[cfg(not(feature = "external-plugins"))]
        let result = crate::plan_gesture::WallGesture::begin_edit(&self.editor, view, id, mode);
        match result {
            Ok(gesture) => self.wall_gesture = Some(gesture),
            Err(error) => self.report(Err(error), ""),
        }
    }

    fn commit_plan_wall(&mut self, point: Point2) {
        let Some(gesture) = &self.wall_gesture else {
            return;
        };
        let trim_extend = gesture.is_trim_extend();
        let rectangle = gesture.rectangle;
        let previous_ids = (gesture.arc || rectangle).then(|| {
            self.editor
                .document
                .model()
                .walls
                .keys()
                .copied()
                .collect::<std::collections::BTreeSet<_>>()
        });
        #[cfg(feature = "external-plugins")]
        if gesture.is_installed() {
            let prepared = gesture.installed_command(&self.editor, self.plans.active, point);
            let result = prepared.and_then(|(draft, context, view)| {
                self.submit_installed_wall(draft, context, view)
            });
            self.report(
                result,
                if trim_extend {
                    "Trim/extend command pending… Escape or Cancel plugin command revokes it."
                } else {
                    "Wall command pending… Escape or Cancel plugin command revokes it."
                },
            );
            return;
        }
        let result = gesture.commit(&mut self.editor, self.plans.active, point);
        if result.is_ok() {
            self.cancel_plan_wall();
            if rectangle {
                let old = previous_ids.as_ref().expect("rectangle source identities");
                self.select_area(
                    self.editor
                        .document
                        .model()
                        .walls
                        .keys()
                        .filter(|id| !old.contains(id))
                        .copied()
                        .collect(),
                );
                self.report(Ok(()), "Four joined walls created.");
                return;
            }
            let selected = previous_ids
                .as_ref()
                .and_then(|old| {
                    self.editor
                        .document
                        .model()
                        .walls
                        .keys()
                        .find(|id| !old.contains(id))
                        .copied()
                })
                .or(self.selected);
            self.select(selected);
        }
        self.report(
            result,
            if trim_extend {
                "Wall trimmed/extended to the boundary."
            } else {
                "Wall gesture applied."
            },
        );
    }
    pub(super) fn begin_room_repair(&mut self) {
        let result = (|| -> Result<RoomRepair> {
            let view = self
                .plans
                .active
                .ok_or_else(|| Error::Invalid("Open the room's floor plan".into()))?;
            let id = self
                .selected
                .ok_or_else(|| Error::Invalid("Select a room".into()))?;
            let model = self.editor.document.model();
            let room = model
                .rooms
                .get(&id)
                .ok_or_else(|| Error::Invalid("Select a room".into()))?;
            os_core::ensure(
                self.selected_ids.len() == 1
                    && self.plans.active_sheet.is_none()
                    && !self.editor.plugin_work_pending()
                    && model.is_native_floor_plan(view)
                    && model.views[&view].parameters.level == Some(room.parameters.level),
                "Select one room on its floor plan",
            )?;
            let context = self.editor.native_plan_context(view)?;
            let drawing = self
                .plans
                .drawing
                .as_ref()
                .ok_or_else(|| Error::Invalid("Wait for the floor plan drawing".into()))?;
            os_core::ensure(
                drawing
                    .rooms(context)?
                    .iter()
                    .any(|item| item.entity == id && item.diagnostic.is_some()),
                "Select a room with an unresolved boundary in this plan phase",
            )?;
            Ok(RoomRepair {
                id,
                context,
                drawing: drawing.identity(),
                providers: plan_provider_signature(&self.editor),
            })
        })();
        match result {
            Ok(draft) => {
                self.cancel_wall_set_interactions();
                self.plans.room_placement_active = true;
                self.plans.room_repair = Some(draft);
                self.report(Ok(()), "Click the room's new enclosure. Escape cancels.");
            }
            Err(error) => self.report(Err(error), ""),
        }
    }

    pub(super) fn focus_plan(&mut self, id: Option<Id>) {
        if id
            .and_then(|id| self.editor.document.model().views.get(&id))
            .is_some_and(|v| v.parameters.kind == os_model::ViewKind::Drafting)
        {
            self.plans.split = false;
            self.select(None);
        }
        if self.plans.active_sheet.is_some_and(|sheet_id| {
            self.editor
                .document
                .model()
                .sheets
                .get(&sheet_id)
                .and_then(|sheet| sheet.parameters.viewports.first())
                .is_none_or(|viewport| Some(viewport.view) != id)
        }) {
            self.plans.active_sheet = None;
        }
        if self.plans.active != id {
            self.standalone_phase_roster = None;
            self.plans.demolition = None;
            self.plans.section_dimension = None;
            self.plans.facade = None;
            self.plans.elevation.cancel();
            self.plans.area_selection.cancel();
            self.plans.overlap_selection.cancel();
            self.cancel_plan_wall();
            self.plans.room_placement_active = false;
            self.plans.room_repair = None;
            self.cancel_aligned_dimension();
            self.cancel_opening_placement();
            self.plans.section_placement = None;
            self.plans.floor_sketch = None;
            self.plans.floor_hole_sketch = None;
            self.plans.ceiling_draft = None;
        }
        self.plans.active = id;
        if let Some(level) = id
            .and_then(|id| self.editor.document.model().views.get(&id))
            .and_then(|v| v.parameters.level)
        {
            self.set_active_level(level);
        }
    }
    pub(super) fn plan_shows_opening_kind(&self, kind: OpeningKind) -> bool {
        self.plans
            .active
            .and_then(|id| self.editor.document.model().views.get(&id))
            .and_then(|view| view.parameters.plan)
            .is_some_and(|plan| plan.visibility.shows_opening(kind))
    }

    pub(super) fn discard_hidden_opening_interaction(&mut self) {
        let Some(settings) = self
            .plans
            .active
            .and_then(|id| self.editor.document.model().views.get(&id))
            .and_then(|view| view.parameters.plan)
        else {
            return;
        };
        let hidden_instances = self
            .plans
            .active
            .and_then(|view| self.editor.document.model().plan_hidden_openings.get(&view));
        if settings.visibility.doors && settings.visibility.windows && hidden_instances.is_none() {
            return;
        }
        let model = self.editor.document.model();
        let hidden: std::collections::BTreeSet<_> = model
            .openings
            .values()
            .filter(|opening| {
                model
                    .resolve_opening(&opening.parameters)
                    .is_ok_and(|opening| !settings.visibility.shows_opening(opening.kind))
                    || hidden_instances.is_some_and(|ids| ids.contains(&opening.id()))
            })
            .map(|opening| opening.id())
            .collect();
        let affected = |id: &Id| {
            hidden.contains(id)
                || model
                    .opening_tags
                    .get(id)
                    .is_some_and(|tag| hidden.contains(&tag.parameters.opening))
                || model.dimensions.get(id).is_some_and(|dimension| {
                    dimension
                        .parameters
                        .references()
                        .any(|reference| hidden.contains(&reference.entity()))
                })
        };
        let from_model_pane = self.plans.split
            && self.plans.active_sheet.is_none()
            && self.plans.active.is_some_and(|view| {
                self.model_visibility.picked_from_split
                    == Some((view, self.editor.document.revision()))
            });
        if !self.project_opening_selection
            && !from_model_pane
            && (self.selected.as_ref().is_some_and(affected)
                || self.selected_ids.iter().any(affected))
        {
            self.select(None);
            self.cancel_opening_placement();
            self.cancel_opening_controls();
        }
        if self
            .plans
            .opening_placement
            .as_ref()
            .is_some_and(|draft| !settings.visibility.shows_opening(draft.kind))
        {
            self.cancel_opening_placement();
        }
    }
    pub(super) fn plan_workspace(&mut self, ctx: &egui::Context) {
        self.validate_demolition(ctx);
        self.validate_opening_pose(ctx);
        self.drafting_view_window(ctx);
        self.note_window(ctx);
        self.validate_section_callouts(ctx);
        self.section_callout_window(ctx);
        self.validate_callouts(ctx);
        self.callout_window(ctx);
        self.validate_section_dimension(ctx);
        self.validate_elevation_interaction(ctx);
        self.validate_facade(ctx);
        self.validate_section_editor(ctx);
        self.opening_type_assignment_dialog(ctx);
        self.opening_batch_edit_dialog(ctx);
        self.opening_tag_batch_dialog(ctx);
        self.opening_renumber_dialog(ctx);
        self.opening_array_dialog(ctx);
        self.validate_roof_interaction(ctx);
        self.validate_ceiling_interaction(ctx);
        self.validate_stair_interaction(ctx);
        self.validate_ramp_interaction(ctx);
        self.plans.poll(&self.editor);
        self.finish_search_review(ctx);
        self.validate_curtain(ctx);
        if self.plans.drawing.is_none() {
            self.plans.crop.cancel();
        }
        self.plans.crop.validate(
            &self.editor,
            self.plans.active,
            None,
            ctx.input(|i| i.key_pressed(egui::Key::Escape)) || self.plan_draft.is_some(),
        );
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::CANVAS))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .selectable_label(self.plans.active.is_none() && self.plans.active_sheet.is_none(), "3D")
                        .clicked()
                    {
                        self.activate_model_tab();
                    }
                    let views: Vec<_> = self
                        .editor
                        .document
                        .model()
                        .views
                        .values()
                        .map(|v| {
                            let name = match v.parameters.kind {
                                os_model::ViewKind::Plan => v.parameters.name.clone(),
                                os_model::ViewKind::Section => {
                                    format!("Section · {}", v.parameters.name)
                                }
                                os_model::ViewKind::Elevation => format!("Elevation · {}", v.parameters.name),
                                os_model::ViewKind::Facade => format!("Facade · {}", v.parameters.name),
                                os_model::ViewKind::Drafting => format!("Drafting · {}", v.parameters.name),
                                os_model::ViewKind::Perspective => format!("3D · {}", v.parameters.name),
                            };
                            (v.id(), name)
                        })
                        .collect();
                    let active = self.plans.active.or_else(|| self.standalone_view_id().filter(|_| self.plans.active_sheet.is_none()));
                    egui::ComboBox::from_id_salt("named_plan_picker")
                        .selected_text(
                            views
                                .iter()
                                .find(|(id, _)| Some(*id) == active)
                                .map_or("Choose view", |(_, name)| name.as_str()),
                        )
                        .show_ui(ui, |ui| {
                            for (id, name) in views {
                                if ui
                                    .push_id(id, |ui| ui.selectable_label(active == Some(id), name)).inner
                                    .clicked()
                                {
                                    self.activate_view_tab(id);
                                    ui.close();
                                }
                            }
                            ui.separator();
                            let can_place_facade = self.plans.active
                                .and_then(|id| self.editor.document.model().views.get(&id))
                                .is_some_and(|view| view.parameters.kind == os_model::ViewKind::Plan);
                            if ui.add_enabled(can_place_facade, egui::Button::new("Place facade")).clicked() {
                                ui.close();
                                self.begin_facade();
                            }
                            if ui
                                .button("New reflected ceiling plan")
                                .on_hover_text(
                                    "Create a saved upward-looking ceiling projection on the active level.",
                                )
                                .clicked()
                            {
                                ui.close();
                                let name = format!(
                                    "Reflected ceiling plan {}",
                                    self.editor.document.model().views.len()
                                );
                                match self.editor.create_reflected_ceiling_plan(
                                    &name,
                                    self.active_level,
                                ) {
                                    Ok(id) => {
                                        self.focus_plan(Some(id));
                                        self.report(Ok(()), "Reflected ceiling plan created.");
                                    }
                                    Err(error) => self.report(Err(error), ""),
                                }
                            }
                        });
                    if ui.button("New drafting view").clicked() {
                        match self.editor.create_drafting_view(&format!("Drafting {}",self.editor.document.model().views.len())) {
                            Ok(id)=>self.focus_plan(Some(id)),Err(error)=>self.report(Err(error),""),
                        }
                    }
                    if ui
                        .button("New floor plan")
                        .on_hover_text("Create a named plan on the active level.")
                        .clicked()
                    {
                        let name =
                            format!("Floor plan {}", self.editor.document.model().views.len());
                        match self.editor.create_floor_plan(&name, self.active_level) {
                            Ok(id) => {
                                self.focus_plan(Some(id));
                                self.report(Ok(()), "Floor plan created.");
                            }
                            Err(error) => self.report(Err(error), ""),
                        }
                    }
                    let can_place_section = self
                        .plans
                        .active
                        .and_then(|id| self.editor.document.model().views.get(&id))
                        .is_some_and(|view| view.parameters.kind == os_model::ViewKind::Plan);
                    if ui
                        .add_enabled(
                            can_place_section,
                            egui::Button::new("Place section"),
                        )
                        .on_hover_text(
                            "Click two points in a floor plan to create a linked building section.",
                        )
                        .clicked()
                        && let Some(view) = self.plans.active
                    {
                        self.begin_section_placement(view);
                    }
                    self.demolition_button(ui);
                    self.sheet_menu(ui);
                    let drafting=self.active_drafting_view().is_some();
                    if drafting {self.plans.split=false;}
                    ui.add_enabled(!drafting,egui::Checkbox::new(&mut self.plans.split, "Split 2D / 3D"));
                    if let Some(units) = crate::plan_units::menu(ui,&self.editor) {
                        let result=self.editor.document.set_project_length_display(units)
                            .and_then(|()|self.editor.regenerate());
                        crate::plan_units::sync(ui.ctx(),&self.editor.document);
                        self.report(result,"Project units updated. Save the project to keep them.");
                    }
                    self.callout_button(ui);
                    self.plan_duplicate_controls(ui);
                    self.hidden_opening_controls(ui);
                    self.temporary_controls(ui);
                    let crop_enabled = self.plans.active.and_then(|id| self.editor.document.model().views.get(&id))
                        .is_some_and(|view| view.parameters.kind == os_model::ViewKind::Plan
                            && view.parameters.plan.is_some_and(|settings| settings.crop.is_some()));
                    if ui.add_enabled(crop_enabled, egui::Button::new("Edit Crop").selected(self.plans.crop.mode.is_some())).clicked() {
                        self.toggle_crop_edit();
                    }
                    let annotation_enabled = self.plans.active.and_then(|id| self.editor.document.model().views.get(&id))
                        .and_then(|v| v.parameters.plan).is_some_and(|s| s.annotation_crop.is_some());
                    if ui.add_enabled(annotation_enabled, egui::Button::new("Edit Annotation Crop")
                        .selected(self.plans.crop.mode.is_some() && self.plans.crop.annotation)).clicked() {
                        self.toggle_annotation_crop_edit();
                    }
                    if ui
                        .add_enabled(
                            self.plans.active.and_then(|id| self.editor.document.model().views.get(&id))
                                .is_some_and(|view| view.parameters.kind == os_model::ViewKind::Plan),
                            egui::Button::new("Plan settings"),
                        )
                        .clicked()
                        && let Some(id) = self.plans.active
                    {
                        match crate::plan_settings::PlanDraft::begin(&self.editor, id) {
                            Ok(draft) => self.plan_draft = Some(draft),
                            Err(error) => self.report(Err(error), ""),
                        }
                    }
                });
                // UI view changes invalidate work before either drawing or picking.
                if self.plan_draft.is_some() { self.cancel_plan_wall(); }
                let toolbar = ui.horizontal_wrapped(|ui| {
                    if self.plans.active_sheet.is_some() {
                        ui.label("Paper preview - edit scale and viewport placement below.");
                    } else if self.plans.active
                        .and_then(|id| self.editor.document.model().views.get(&id))
                        .is_some_and(|view| view.parameters.kind == os_model::ViewKind::Plan)
                    {
                    if let Some(draft) = &mut self.plans.wall_set_move {
                        if !draft.radial || draft.gesture.start.is_none() {
                            draft.gesture.coordinate_controls_for_pick(ui, draft.radial);
                        }
                        if let Some(mut count) = draft.array_count() {
                            let was_radial = draft.radial;
                            ui.selectable_value(&mut draft.radial, false, "Linear");
                            ui.selectable_value(&mut draft.radial, true, "Radial");
                            if was_radial != draft.radial {
                                draft.gesture.reset_coordinate_base();
                            }
                            let max_count = draft.max_array_count();
                            ui.label(format!("Total instances (2–{max_count}, including source)"));
                            if ui
                                .add(egui::DragValue::new(&mut count).range(2..=max_count))
                                .changed()
                            {
                                // The immutable source fixes both budgets for this draft.
                                draft.set_array_count(count).expect("bounded array count");
                            }
                        }
                        if let Some(summary) = draft.dependency_summary() {
                            ui.label(summary);
                        }
                        if draft.radial {
                            ui.label("Angular step (°, signed)");
                            ui.add(egui::TextEdit::singleline(&mut draft.radial_degrees).desired_width(65.0));
                        } else if !draft.gesture.uses_coordinates() {
                            ui.label("Distance (m)");
                            ui.add(egui::TextEdit::singleline(&mut draft.gesture.length).desired_width(65.0));
                            ui.label("Angle (°)");
                            ui.add(egui::TextEdit::singleline(&mut draft.gesture.angle_degrees).desired_width(55.0));
                        }
                        if ui
                            .button(if draft.copied_group().is_some() {
                                "Cancel duplicate group"
                            } else if draft.array_count().is_some() {
                                "Cancel array walls"
                            } else if draft.is_copy() {
                                "Cancel copy walls"
                            } else {
                                "Cancel move walls"
                            })
                            .clicked()
                        {
                            self.plans.wall_set_move = None;
                        }
                    }
                    if let Some(gesture) = self.wall_gesture.as_mut() {
                        if !gesture.is_trim_extend()
                            && gesture.edit_mode() != Some(WallEdit::OffsetCopy)
                            && self.plans.endpoint_drag.is_none()
                        {
                            gesture.coordinate_controls(ui);
                        }
                        let mut finish_chain = None;
                        if gesture.can_draw_wall_run() && gesture.chain.is_none() && ui.toggle_value(&mut gesture.rectangle,"Rectangle")
                            .on_hover_text("Pick opposite corners for four joined walls along the plan axes. Use ΔXY for exact spans.")
                            .changed()
                        {
                            gesture.length.clear();
                            gesture.angle_degrees.clear();
                        }
                        if gesture.can_draw_wall_run() && !gesture.rectangle {
                            if ui.add_enabled(gesture.chain_sides().is_empty(),egui::Button::selectable(gesture.chain.is_some(),"Chain"))
                                .on_hover_text("Pick a run of right-angle walls. Finish keeps an open run. Close connects to the first corner.").clicked() {
                                gesture.chain = gesture.chain.is_none().then(Default::default);
                                gesture.length.clear();
                                gesture.angle_degrees.clear();
                            }
                            if gesture.chain.is_some() {
                                let count = gesture.chain_sides().len();
                                ui.label(format!("{count} walls"));
                                if ui.add_enabled(count>0, egui::Button::new("Undo side")).clicked()
                                    && let Err(error) = gesture.undo_chain_side() {
                                    self.status = error.to_string();
                                    self.status_error = true;
                                }
                                if ui.add_enabled(count>0,egui::Button::new("Finish chain")).clicked() {
                                    finish_chain=Some(false);
                                }
                                if ui.add_enabled(count>=3 && count%2==1 && !gesture.chain_closed(),egui::Button::new("Close chain")).on_hover_text("Join back to the start with one perpendicular wall").clicked() {
                                    finish_chain=Some(true);
                                }
                            }
                        }
                        if !gesture.is_trim_extend() && !gesture.arc && !gesture.rectangle && gesture.chain.is_none() && !gesture.uses_coordinates() {
                            let offset = gesture.edit_mode()
                                == Some(crate::plan_gesture::WallEdit::OffsetCopy);
                            // Keep each label with its input ahead of contextual commands
                            // so toolbar wrapping cannot separate them.
                            ui.horizontal(|ui| {
                                let label = ui.label(if offset {
                                    "Offset (m)"
                                } else if gesture.edit_mode()
                                    == Some(crate::plan_gesture::WallEdit::Move)
                                {
                                    "Distance (m)"
                                } else {
                                    "Length (m)"
                                });
                                let field = egui::TextEdit::singleline(&mut gesture.length)
                                    .desired_width(70.0)
                                    .char_limit(64);
                                let field = if offset {
                                    field.id(egui::Id::new("wall_offset_distance"))
                                } else {
                                    field
                                };
                                ui.add(field).labelled_by(label.id).on_hover_text(crate::length_input::HELP);
                            });
                            if !offset {
                                ui.horizontal(|ui| {
                                    ui.label("Angle (deg)");
                                    ui.add(
                                        egui::TextEdit::singleline(&mut gesture.angle_degrees)
                                            .desired_width(70.0)
                                            .char_limit(64),
                                    );
                                });
                            }
                        }
                        ui.label(gesture.prompt());
                        if let Some(close)=finish_chain {
                            match gesture.finish_chain(&mut self.editor,self.plans.active,close) {
                                Ok(ids) => {
                                    self.cancel_plan_wall();
                                    self.select_area(ids.into_iter().collect());
                                    self.report(Ok(()),"Wall chain created.");
                                }
                                Err(error)=>self.report(Err(error),""),
                            }
                        } else if ui.button("Cancel wall").clicked() {
                            self.cancel_plan_wall();
                        }
                    }
                    if let Some(draft) = self.plans.transform.as_mut()
                        && draft.mode == transforms::Mode::Split
                    {
                        ui.horizontal(|ui| {
                            let label = ui.label("Split station (m)");
                            ui.add(
                                egui::TextEdit::singleline(&mut draft.exact_length)
                                    .id(egui::Id::new("wall_split_station"))
                                    .desired_width(70.0)
                                    .char_limit(64),
                            )
                            .labelled_by(label.id)
                            .on_hover_text("Distance along the wall from its start. Clear to use the pointer.");
                        });
                    }
                    if let Some(draft) = self.plans.transform.as_mut()
                        && draft.mode == transforms::Mode::Fillet
                    {
                        ui.horizontal(|ui| {
                            let label = ui.label("Radius (m)");
                            ui.add(egui::TextEdit::singleline(&mut draft.exact_length)
                                .id(egui::Id::new("wall_fillet_radius"))
                                .desired_width(70.0).char_limit(64))
                                .labelled_by(label.id);
                        });
                    }
                    if let Some(batch) = self.plans.transform.as_ref().filter(|d| d.mode.is_wall_batch()) {
                        let count = batch.multiple_count();
                        if ui.add_enabled(count > 0, egui::Button::new(format!("Apply ({count})"))).clicked() {
                            self.apply_wall_batch();
                        }
                    }
                    let mut selection_filters_changed = false;
                    let mut transform_mode = None;
                    let mut cancel_transform = false;
                    let transform = &mut self.plans.transform;
                    let selection_filters = &mut self.plans.selection_filters;
                    ui.menu_button(if self.plans.snaps.enabled { "Snaps" } else { "Snaps off" }, |ui| {
                        let snaps = &mut self.plans.snaps;
                        ui.checkbox(&mut snaps.enabled, "Enable snapping");
                        if let Some(gesture) = self.wall_gesture.as_mut() {
                            gesture.next_snap_menu(ui);
                        }
                        ui.separator();
                        ui.checkbox(&mut snaps.endpoints, "Endpoints");
                        ui.checkbox(&mut snaps.intersections, "Intersections");
                        ui.checkbox(&mut snaps.perpendicular, "Perpendicular from anchor");
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut snaps.tangents, "Tangents").on_hover_text("From the active anchor to a circular wall");
                            ui.checkbox(&mut snaps.centers, "Centers");
                            ui.checkbox(&mut snaps.quadrants, "Quadrants").on_hover_text("Arc extremes along the plan axes");
                        });
                        ui.checkbox(&mut snaps.midpoints, "Midpoints");
                        ui.checkbox(&mut snaps.nearest, "Nearest lines and grid axes");
                        ui.checkbox(&mut snaps.axis_extensions, "Line axis extensions");
                        ui.label("Priority: endpoint, intersection, perpendicular, tangent,");
                        ui.label("midpoint, center, quadrant, grid axis, nearest, extension.");
                        ui.label("Exact input overrides snapping. Session preferences only.");
                        ui.separator();
                        selection_filters_changed = selection_filters.show(ui);
                        if ui.button("Match Opening Type").clicked() {
                            transform_mode = Some(transforms::Mode::MatchOpeningType);
                            ui.close();
                        }
                        ui.menu_button("Wall transforms", |ui| {
                            if ui.button("Fillet").clicked() {
                                transform_mode = Some(transforms::Mode::Fillet);
                                ui.close();
                            }
                            if ui.button("Match Wall Type").clicked() {
                                transform_mode = Some(transforms::Mode::MatchWallType);
                                ui.close();
                            }
                            if ui.button("Trim/Extend and Join").clicked() {
                                transform_mode = Some(transforms::Mode::TrimAndJoin);
                                ui.close();
                            }
                            if ui.button("Trim/Extend Multiple").clicked() {
                                transform_mode = Some(transforms::Mode::TrimMultiple);
                                ui.close();
                            }
                            if ui.button("Trim/Extend to Corner").clicked() {
                                transform_mode = Some(transforms::Mode::Corner);
                                ui.close();
                            }
                            if ui.button("Split wall").clicked() {
                                transform_mode = Some(transforms::Mode::Split);
                                ui.close();
                            }
                            if ui.button("Align wall").clicked() {
                                transform_mode = Some(transforms::Mode::Align);
                                ui.close();
                            }
                            if ui.button("Rotate wall").clicked() {
                                transform_mode = Some(transforms::Mode::Rotate);
                                ui.close();
                            }
                            if ui.button("Mirror wall").clicked() {
                                transform_mode = Some(transforms::Mode::Mirror);
                                ui.close();
                            }
                            if let Some(draft) = transform {
                                if draft.mode == transforms::Mode::Rotate {
                                    ui.label("Relative angle (degrees, positive counterclockwise)");
                                    ui.text_edit_singleline(&mut draft.degrees);
                                    ui.label("Release on the canvas to apply.");
                                }
                                cancel_transform = ui.button("Cancel transform").clicked();
                            }
                        });
                    });
                    // During duplication the active controls replace group actions.
                    // Extra rows would invalidate the captured canvas rectangle.
                    if self.plans.wall_set_move.as_ref().is_none_or(|d| d.copied_group().is_none()) {
                        self.group_toolbar(ui);
                    }
                    if column_move::Draft::available(self)
                        && ui
                            .button("Move column")
                            .on_hover_text(
                                "Choose a snapped base point, then destination. One column; one undo step.",
                            )
                            .clicked()
                    {
                        self.begin_column_move();
                    }
                    let wall_selection = !self.selected_ids.is_empty() && self.selected_ids.iter().all(|id| self.editor.document.model().walls.contains_key(id));
                    if wall_selection && self.selected_group().is_none() && self.selected_ids.len() > 1
                        && ui.button("Move walls").on_hover_text("Move 2–64 selected native walls together. Two clicks; one undo step.").clicked()
                    {
                        self.begin_wall_set_move();
                    }
                    if wall_selection && ui.button("Copy walls").on_hover_text("Copy 1–64 native walls on this level, with all hosted openings, internal joins and this plan's opening tags. Choose base point then destination.").clicked() {
                        self.begin_wall_set_copy();
                    }
                    self.assembly_clipboard_toolbar(ui, wall_selection);
                    if wall_selection && ui.button("Copy to level…").on_hover_text("Copy the selected wall assembly, with hosted doors and windows, to another floor plan at the same XY.").clicked() {
                        self.begin_wall_level_copy();
                    }
                    if wall_selection && ui.button("Move to level\u{2026}").clicked() {self.begin_wall_level_move();}
                    if wall_selection
                        && ui
                            .button("Array walls")
                            .on_hover_text("Repeat a native wall assembly with linear spacing or a radial angular step. Count includes the source.")
                            .clicked()
                    {
                        self.begin_wall_assembly_array();
                    }
                    if let Some(mode) = transform_mode { self.begin_wall_transform(mode); }
                    if cancel_transform { self.plans.transform = None; }
                    if selection_filters_changed {
                        self.plans.area_selection.cancel();
                        self.plans.overlap_selection.cancel();
                    }
                    if let Some(draft) = self.plans.section_placement.as_ref() {
                        ui.label(if draft.settings.is_some() {
                            "Review section settings"
                        } else if draft.first.is_some() {
                            "Section marker · click the second point"
                        } else {
                            "Section marker · click the first point"
                        });
                        if ui.button("Cancel section").clicked() {
                            self.plans.section_placement = None;
                            self.status = "Section placement canceled.".into();
                            self.status_error = false;
                        }
                    } else if self.plans.ramp_placement.is_some() {
                        ui.label("Ramp · click lower edge, then upper edge · Escape cancels");
                        if ui.button("Finish ramp tool").clicked() {
                            self.plans.ramp_placement = None;
                        }
                    } else if self.plans.stair_placement.is_some() {
                        ui.label("Stair · click start, then upper arrival · Escape cancels");
                        if ui.button("Finish stairs").clicked() { self.plans.stair_placement = None; }
                    } else if self.plans.column_placement.is_some() {
                        ui.label("Column · click center · Escape cancels");
                        if ui.button("Cancel column").clicked() { self.plans.column_placement = None; }
                    } else if self.plans.casework_placement.is_some() {
                        ui.label("Casework · click to place · Escape cancels");
                        if ui.button("Cancel casework").clicked() { self.plans.casework_placement = None; }
                    } else if let Some(draft) = self.plans.floor_hole_sketch.as_mut() {
                        let point_count = draft.points.len();
                        ui.label(format!("Slab opening · {point_count} vertices · metres"));
                        let finish = ui
                            .add_enabled(point_count >= 3, egui::Button::new("Finish opening"))
                            .clicked();
                        let remove_last = ui
                            .add_enabled(point_count > 0, egui::Button::new("Remove last point"))
                            .clicked();
                        let cancel = ui.button("Cancel opening").clicked();
                        if finish {
                            self.finish_floor_hole_sketch();
                        } else if remove_last {
                            self.plans
                                .floor_hole_sketch
                                .as_mut()
                                .expect("checked slab opening sketch")
                                .points
                                .pop();
                        } else if cancel {
                            self.plans.floor_hole_sketch = None;
                            self.status = "Slab opening sketch canceled.".into();
                            self.status_error = false;
                        }
                    } else if let Some(draft) = self.plans.floor_sketch.as_mut() {
                        ui.label(format!("Floor boundary · {} vertices · metres", draft.points.len()));
                        ui.label("Name");
                        ui.add(egui::TextEdit::singleline(&mut draft.name).desired_width(100.0).char_limit(256));
                        ui.label("Thickness");
                        ui.add(egui::TextEdit::singleline(&mut draft.thickness).desired_width(56.0).char_limit(32));
                        ui.label("Top offset");
                        ui.add(egui::TextEdit::singleline(&mut draft.top_offset).desired_width(56.0).char_limit(32));
                        let can_finish = draft.points.len() >= 3;
                        if ui.add_enabled(can_finish, egui::Button::new("Finish floor")).clicked() {
                            self.finish_floor_sketch();
                        }
                        if ui.button("Cancel floor").clicked() {
                            self.plans.floor_sketch = None;
                            self.status = "Floor sketch canceled.".into();
                            self.status_error = false;
                        }
                    } else if let Some(draft) = self.plans.ceiling_draft.as_mut()
                        && draft.sketching()
                    {
                        ui.label(format!("Ceiling {:?} loop · {} vertices", draft.phase, draft.points.len()));
                        let finish = ui.add_enabled(draft.points.len() >= 3, egui::Button::new("Finish ceiling loop")).clicked();
                        let undo = ui.add_enabled(!draft.points.is_empty(), egui::Button::new("Undo ceiling point")).clicked();
                        let cancel = ui.button("Cancel ceiling").clicked();
                        if finish {
                            self.finish_ceiling_loop();
                        } else if undo {
                            if let Some(draft) = self.plans.ceiling_draft.as_mut() {
                                draft.points.pop();
                            }
                        } else if cancel {
                            self.plans.ceiling_draft = None;
                        }
                    } else if self.wall_gesture.is_none() {
                        if self.plans.dimension_draft.is_some() {
                            let draft = self.plans.dimension_draft.as_mut().unwrap();
                            if let Some(repair) = &draft.repair {
                                ui.label(format!("Replace anchor {} · hover to preview, click to apply", repair.anchor + 1));
                            } else {
                            ui.label(format!("{:?} · {} anchors · {}", draft.layout,
                                usize::from(draft.first.is_some()) + usize::from(draft.second.is_some()) + draft.additional.len(),
                                if draft.placing { "Place offset" } else { "Select ordered endpoints" }));
                            if matches!(draft.layout, os_model::DimensionLayout::Chain | os_model::DimensionLayout::Baseline) && !draft.placing
                                && ui.add_enabled(!draft.additional.is_empty(), egui::Button::new("Finish anchors")).clicked() {
                                draft.placing = true;
                            }
                            }
                            if ui.button("Cancel dimension").clicked() {
                                self.cancel_aligned_dimension();
                            }
                        } else {
                        if let Some(view) = self.plans.active
                            && ui.button("Place column").clicked() {
                            self.begin_column(view);
                        }
                        if let Some(view) = self.plans.active {
                            ui.menu_button("Place", |ui| {
                                if ui.button("Casework").on_hover_text("Place a snapped casework instance with an editable shared type.").clicked() {
                                    self.begin_casework(view);
                                    ui.close();
                                }
                            });
                        }
                        if let Some(view) = self.plans.active
                            && ui.button("Draw stair").clicked() {
                            self.begin_stair(view);
                        }
                        if let Some(view) = self.plans.active
                            && ui.button("Draw ramp").on_hover_text("Place a straight slab between this level and a higher level in the same building.").clicked() {
                            self.begin_ramp(view);
                        }
                        if ui.add_enabled(self.plans.active.is_some(),egui::Button::new("New grid")).clicked() {
                            self.begin_grid_form(None);
                        }
                        if let Some(view) = self.plans.active
                            && ui.button("Draw floor").on_hover_text("Sketch a straight-edged floor boundary in this plan. Click vertices, then finish.").clicked() {
                            self.begin_floor_sketch(view);
                        }
                        if let Some(view) = self.plans.active
                            && self.editor.document.model().views.get(&view)
                                .and_then(|view| view.parameters.plan)
                                .is_some_and(|settings| settings.view_type == os_model::PlanViewType::ReflectedCeilingPlan)
                            && ui.button("Draw ceiling").on_hover_text("Sketch a horizontal ceiling boundary in this reflected ceiling plan. Click vertices, then finish.").clicked() {
                            self.begin_ceiling(view);
                        }
                        if let Some(view) = self.plans.active
                            && self.editor.document.model().views.get(&view)
                                .and_then(|view| view.parameters.plan)
                                .is_some_and(|settings| settings.view_type == os_model::PlanViewType::ReflectedCeilingPlan)
                        {
                            let selected_room = self.selected.is_some_and(|id| {
                                self.editor.document.model().rooms.contains_key(&id)
                            });
                            if ui.add_enabled(selected_room, egui::Button::new("Ceiling from room"))
                                .on_hover_text("Create an editable ceiling draft from the selected resolved room boundary.")
                                .clicked()
                            {
                                self.begin_ceiling_from_selected_room(view);
                            }
                        }
                        if ui.add_enabled(self.plans.active.is_some(),egui::Button::new("Draw wall in plan")).on_hover_text("Two clicks. Uses Properties height/thickness. Installed Wall gestures submit bounded commands; edit the source in its level plan.").clicked()
                            && let Some(view)=self.plans.active {
                            self.begin_plan_wall(view);
                        }
                        use crate::plan_gesture::WallEdit;
                        if ui.add_enabled(self.plans.active.is_some(),egui::Button::new("Draw arc wall")).on_hover_text("Click start, a point on the curve, then end. Edit radius, center and sweep in Properties.").clicked() && let Some(view)=self.plans.active { self.begin_plan_arc(view); }
                        if let (Some(view),Some(id))=(self.plans.active,self.selected)
                            && self.editor.document.model().walls.contains_key(&id) {
                            ui.menu_button("Wall elevation", |ui| {
                                for (label, side) in [("View left side", os_model::ElevationSide::Left), ("View right side", os_model::ElevationSide::Right)] {
                                    if ui.button(label).clicked() {
                                        self.open_wall_elevation(id, side);
                                        ui.close();
                                    }
                                }
                            });
                            for (label,mode) in [("Move wall",WallEdit::Move),("Resize start",WallEdit::ResizeStart),("Resize end",WallEdit::ResizeEnd),("Trim/Extend start",WallEdit::TrimStart),("Trim/Extend end",WallEdit::TrimEnd),("Offset wall",WallEdit::OffsetCopy)] {
                                if ui.button(label).clicked() {
                                    self.begin_plan_wall_edit(view,id,mode);
                                }
                            }
                        }
                        if let Some(view) = self.plans.active {
                            let room_matches_view = self
                                .selected
                                .and_then(|id| self.editor.document.model().rooms.get(&id))
                                .is_some_and(|room| {
                                    self.editor
                                        .document
                                        .model()
                                        .views
                                        .get(&view)
                                        .is_some_and(|view| {
                                            view.parameters.level == Some(room.parameters.level)
                                        })
                                });
                            if room_matches_view
                                && ui
                                    .small_button("Floor from room")
                                    .on_hover_text("Copy the selected resolved room outline and floor material into an editable floor draft. The floor is an independent snapshot.")
                                    .clicked()
                            {
                                self.begin_floor_from_selected_room(view);
                            }
                        }
                        }
                    }
                    } else if self.active_drafting_view().is_some() {
                        self.drafting_view_toolbar(ui);
                    } else if self.active_elevation().is_some() {
                        self.elevation_toolbar(ui);
                    } else if self.active_facade().is_some() {
                        ui.label("World-oriented facade · straight walls/openings, slabs and single-plane roofs.");
                    } else {
                        ui.label("Section view · native wall and slab cut contours · drag to pan, scroll to zoom, click a source to select.");
                    }
                });
                let toolbar_height = toolbar.response.rect.height();
                self.plans.toolbar_height = self
                    .plans
                    .toolbar_height
                    .max(toolbar_height)
                    .max(52.0);
                if self.active_elevation().is_some() {
                    self.elevation_settings_panel(ui);
                }
                ui.add_space(self.plans.toolbar_height - toolbar_height);
                if self.wall_gesture.as_ref().is_some_and(|g| !g.current(&self.editor,self.plans.active)) { self.cancel_plan_wall(); }
                self.plans.poll(&self.editor);
                #[cfg(feature = "external-plugins")]
                {
                    let provider_view = self.plans.active.filter(|id| {
                        self.editor
                            .document
                            .model()
                            .views
                            .get(id)
                            .is_some_and(|view| view.parameters.kind == os_model::ViewKind::Plan)
                    });
                    self.plans.providers.poll(&mut self.editor, provider_view);
                    self.plans.sheet_sources.poll_providers(&mut self.editor);
                }
                if self.plans.facade.is_some() || self.active_facade().is_some() { self.facade_toolbar(ui); }
                self.section_settings_toolbar(ui);
                self.section_callout_button(ui);
                self.section_dimension_toolbar(ui);
                if self.plans.active_sheet.is_some() {
                    self.sheet_workspace(ui);
                } else if self.plans.active.is_some() {
                    if self.plans.split {
                        ui.columns(2, |columns| {
                            self.plan_canvas(&mut columns[0], ctx);
                            self.model_view(&mut columns[1], ctx);
                        });
                    } else {
                        self.plan_canvas(ui, ctx);
                    }
                } else {
                    self.model_view(ui, ctx);
                }
            });
        self.temporary_shortcuts(ctx);
        self.sheet_index_ui(ctx);
        if !ctx.input(|i| i.pointer.primary_down()) {
            self.plans.demolition_claimed = false;
            self.plans.section_dimension_claimed = false;
            self.plans.crop.claimed = false;
            self.plans.curtain_pointer_claimed = false;
            self.plans.column_pointer_claimed = false;
            self.plans.casework_pointer_claimed = false;
            self.plans.stair_pointer_claimed = false;
            self.plans.ramp_pointer_claimed = false;
            self.plans.roof_pointer_claimed = false;
        }
        if ctx.input(|i| i.pointer.primary_released()) {
            self.plans.opening_pose_claimed = false;
        }
        if self.plans.pending.is_some() || self.plans.sheet_sources.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
        #[cfg(feature = "external-plugins")]
        if self.plans.providers.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
    }

    fn plan_canvas(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let units = crate::plan_units::get(ctx);
        if let Some(drawing) = &mut self.plans.drawing {
            drawing.set_screen_units(units);
        }
        #[cfg(feature = "external-plugins")]
        self.plans.providers.set_screen_units(units);
        self.validate_demolition(ctx);
        let demolition_input = self.plans.demolition.is_some() || self.plans.demolition_claimed;
        let stale_room_repair = self.plans.room_repair.as_ref().is_some_and(|draft| {
            !self.plans.room_placement_active
                || self.plans.active != Some(draft.context.view_id)
                || self.plans.active_sheet.is_some()
                || self.selected != Some(draft.id)
                || self.selected_ids.len() != 1
                || self.editor.plugin_work_pending()
                || self.editor.native_plan_context(draft.context.view_id).ok()
                    != Some(draft.context)
                || plan_provider_signature(&self.editor) != draft.providers
                || self
                    .plans
                    .drawing
                    .as_ref()
                    .is_none_or(|drawing| drawing.identity() != draft.drawing)
                || ctx.input(|i| {
                    !i.focused
                        || i.events
                            .iter()
                            .any(|event| matches!(event, egui::Event::PointerGone))
                })
        });
        if stale_room_repair {
            self.plans.room_repair = None;
            self.plans.room_placement_active = false;
        }
        if self.plans.section_pointer_claimed && self.plans.section_placement.is_none() {
            return;
        }
        if self.plans.facade_pointer_claimed && self.plans.facade.is_none() {
            return;
        }
        if self.plans.facade.is_some() && self.active_facade().is_none() {
            self.facade_plan_canvas(ui, ctx);
            return;
        }
        if self.active_elevation().is_some() || self.active_facade().is_some() {
            self.elevation_canvas(ui, ctx);
            return;
        }
        self.validate_curtain(ctx);
        let dimension_active = self.plans.dimension_draft.is_some();
        if dimension_active && ctx.input(|i| i.pointer.primary_down()) {
            self.plans.dimension_pointer_claimed = true;
        }
        let stale_dimension_input = self.plans.dimension_draft.as_ref().is_some_and(|d| {
            !self.dimension_current(d)
                || ctx.input(|i| {
                    i.events
                        .iter()
                        .any(|e| matches!(e, egui::Event::PointerGone))
                })
        });
        if stale_dimension_input {
            self.cancel_aligned_dimension();
        }
        let repair_active = self
            .plans
            .dimension_draft
            .as_ref()
            .is_some_and(|d| d.repair.is_some());
        if repair_active && ctx.input(|i| i.pointer.primary_down()) {
            self.plans.dimension_repair_claimed = true;
        }
        let stale_repair = repair_active
            && self.plans.dimension_draft.as_ref().is_some_and(|d| {
                !self.dimension_repair_current(d)
                    || ctx.input(|i| {
                        i.events
                            .iter()
                            .any(|e| matches!(e, egui::Event::PointerGone))
                    })
            });
        if stale_repair {
            self.cancel_aligned_dimension();
            self.report(
                Ok(()),
                "Reference replacement canceled because its context changed.",
            );
        }
        let assignment_input = self.plans.opening_type_assignment.is_some()
            || self.plans.opening_type_assignment_claimed
            || self.plans.opening_batch_edit.is_some()
            || self.plans.opening_batch_edit_claimed;
        self.validate_opening_batch_edit(ctx);
        self.validate_opening_type_assignment(ctx);
        self.validate_opening_array(ctx);
        let array_input = self.plans.opening_array.is_some() || self.plans.opening_array_claimed;
        self.validate_wall_transform(ctx);
        self.validate_wall_set_move(ctx);
        self.validate_column_move(ctx);
        let column_move_input = self.plans.column_move.is_some() || self.plans.column_move_claimed;
        let wall_set_move_input = self.plans.wall_set_move.is_some()
            || self.plans.wall_set_move_claimed
            || self.plans.wall_level_copy.is_some();
        let transform_input = self.plans.transform.is_some()
            || self.plans.transform_claimed
            || wall_set_move_input
            || column_move_input;
        if transform_input {
            self.plans.endpoint_pointer_claimed = true;
        }
        self.validate_area_selection(ctx);
        let escape_pressed = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let pointer_gone = ctx.input(|i| {
            i.events
                .iter()
                .any(|event| matches!(event, egui::Event::PointerGone))
        });
        if self.plans.opening_pose.is_none() && ctx.input(|i| i.pointer.primary_pressed()) {
            self.plans.opening_pose_claimed = false;
        }
        let pose_input = self.plans.opening_pose.is_some() || self.plans.opening_pose_claimed;
        self.validate_opening_pose(ctx);
        let align_input = self.plans.opening_align.is_some() || self.plans.opening_align_claimed;
        self.validate_opening_align(ctx);
        let other_opening_input = assignment_input || pose_input || align_input || array_input;
        let rehost_input = other_opening_input
            || self.plans.opening_rehost.is_some()
            || self.plans.opening_rehost_claimed;
        let stale_rehost = self.plans.opening_rehost.as_ref().is_some_and(|d| {
            !d.current(
                &self.editor,
                self.plans.active,
                self.selected,
                self.plans.drawing.as_ref(),
            )
        });
        if escape_pressed || stale_rehost || pointer_gone || ctx.input(|i| !i.focused) {
            self.plans.opening_rehost = None;
        }
        let stale_move = self.plans.opening_move.as_ref().is_some_and(|d| {
            !d.current(
                &self.editor,
                self.plans.active,
                self.selected,
                self.plans.drawing.as_ref(),
            )
        });
        if escape_pressed || stale_move {
            self.plans.opening_move = None;
        }
        let stale_column = self
            .plans
            .column_placement
            .as_ref()
            .is_some_and(|d| d.stale(&self.editor, self.plans.active));
        let stale_casework = self
            .plans
            .casework_placement
            .as_ref()
            .is_some_and(|d| d.stale(&self.editor, self.plans.active));
        if stale_column || escape_pressed {
            self.plans.column_placement = None;
        }
        if stale_casework || escape_pressed {
            self.plans.casework_placement = None;
        }
        if stale_column {
            self.status =
                "Column placement canceled because its plan, document, or providers changed."
                    .into();
        }
        if stale_casework {
            self.status =
                "Casework placement canceled because its plan, document, or providers changed."
                    .into();
        }
        if !ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::Delete)) {
            self.delete_column();
            self.delete_casework();
            self.delete_railing();
            if self.plans.ramp_placement.is_none() {
                self.delete_ramp();
            }
            if self.plans.stair_placement.is_none() {
                self.delete_stair();
            }
        }
        let stale_wall = self
            .wall_gesture
            .as_ref()
            .is_some_and(|g| !g.current(&self.editor, self.plans.active));
        let stale_junction = self.plans.junction_drag.as_ref().is_some_and(|draft| {
            !draft.current(
                &self.editor,
                self.plans.active,
                self.selected,
                self.plans.drawing.as_ref(),
            )
        });
        if stale_junction || pointer_gone {
            self.plans.junction_drag = None;
        }
        let stale_opening = self.plans.opening_placement.as_ref().is_some_and(|draft| {
            self.plans.active != Some(draft.context.view_id)
                || ((draft.width_drag.is_some() || draft.snap.anchored()) && pointer_gone)
                || self.editor.native_plan_context(draft.context.view_id).ok()
                    != Some(draft.context)
                || self.editor.host.activation_id(os_walls::PLUGIN_ID) != draft.activation
                || plan_provider_signature(&self.editor) != draft.provider_signature
                || self.editor.document.session_id() != draft.session
                || self.editor.document.revision() != draft.revision
                || draft.type_id.is_some_and(|type_id| {
                    self.editor
                        .document
                        .model()
                        .opening_types
                        .get(&type_id)
                        .is_none_or(|ty| ty.parameters.kind != draft.kind)
                })
                || draft.source.is_some_and(|source| {
                    !self.editor.document.model().openings.contains_key(&source)
                })
        });
        let stale_floor = self.plans.floor_sketch.as_ref().is_some_and(|draft| {
            self.plans.active != Some(draft.context.view_id)
                || self.editor.native_plan_context(draft.context.view_id).ok()
                    != Some(draft.context)
                || self.editor.document.session_id() != draft.session
                || self.editor.document.revision() != draft.revision
                || plan_provider_signature(&self.editor) != draft.provider_signature
        });
        let stale_floor_hole = self.plans.floor_hole_sketch.as_ref().is_some_and(|draft| {
            !draft.current(
                &self.editor,
                self.plans.active,
                self.selected,
                self.plans.drawing.as_ref(),
            )
        });
        let cancel_floor_hole = escape_pressed || pointer_gone || stale_floor_hole;
        if cancel_floor_hole {
            self.plans.floor_hole_sketch = None;
        }
        let stale_floor_vertex = self.plans.floor_vertex_drag.as_ref().is_some_and(|draft| {
            !draft.current(
                &self.editor,
                self.plans.active,
                self.selected,
                self.plans.drawing.as_ref(),
            )
        });
        let cancel_floor_vertex = escape_pressed || pointer_gone || stale_floor_vertex;
        if cancel_floor_vertex {
            self.plans.floor_vertex_drag = None;
        }
        let stale_section = self.plans.section_placement.as_ref().is_some_and(|draft| {
            self.plans.active != Some(draft.context.view_id)
                || self.editor.native_view_context(draft.context.view_id).ok()
                    != Some(draft.context)
                || self.editor.document.session_id() != draft.session
                || self.editor.document.revision() != draft.revision
                || plan_provider_signature(&self.editor) != draft.provider_signature
        });
        let stale_opening_tag = self
            .plans
            .opening_tag_draft
            .as_ref()
            .is_some_and(|d| d.stale(&self.editor, self.plans.active));
        if stale_opening_tag {
            self.plans.opening_tag_draft = None;
        }
        let stale_tag = self
            .plans
            .room_tag_draft
            .as_ref()
            .is_some_and(|d| d.stale(&self.editor, self.plans.active));
        if stale_tag {
            self.plans.room_tag_draft = None;
            self.plans.opening_tag_draft = None;
        }
        let stale_detail = self
            .plans
            .detail_line_draft
            .as_ref()
            .is_some_and(|d| d.stale(&self.editor, self.plans.active));
        if stale_detail {
            self.plans.detail_line_draft = None;
        }
        let stale_separator = self
            .plans
            .room_separation_line_draft
            .as_ref()
            .is_some_and(|d| d.stale(&self.editor, self.plans.active));
        if stale_separator {
            self.plans.room_separation_line_draft = None;
        }
        let cancelled = demolition_input
            || stale_dimension_input
            || (self.plans.dimension_pointer_claimed && !dimension_active)
            || stale_repair
            || (self.plans.dimension_repair_claimed && !repair_active)
            || transform_input
            || stale_rehost
            || stale_junction
            || stale_separator
            || stale_move
            || stale_column
            || stale_casework
            || escape_pressed
            || stale_detail
            || stale_wall
            || stale_opening
            || stale_floor
            || cancel_floor_hole
            || cancel_floor_vertex
            || stale_section
            || stale_tag
            || stale_opening_tag
            || stale_room_repair
            || (self.plans.room_repair_claimed && self.plans.room_repair.is_none());
        if escape_pressed {
            let had_tool = self.wall_gesture.is_some()
                || self.plans.junction_drag.is_some()
                || self.plans.room_separation_line_draft.is_some()
                || self.plans.detail_line_draft.is_some()
                || self.plans.room_tag_draft.is_some()
                || self.plans.opening_tag_draft.is_some()
                || self.plans.room_placement_active
                || self.plans.dimension_draft.is_some()
                || self.plans.opening_placement.is_some()
                || self.plans.section_placement.is_some()
                || self.plans.floor_sketch.is_some()
                || self.plans.floor_hole_sketch.is_some()
                || cancel_floor_vertex;
            self.cancel_plan_wall();
            // Cancel the draft but retain pointer ownership until release.
            self.plans.detail_line_draft = None;
            self.plans.room_placement_active = false;
            self.plans.room_repair = None;
            self.cancel_aligned_dimension();
            self.cancel_opening_placement();
            self.plans.section_placement = None;
            self.plans.floor_sketch = None;
            self.plans.floor_hole_sketch = None;
            self.plans.floor_vertex_drag = None;
            if had_tool {
                self.status = "Plan tool canceled.".into();
                self.status_error = false;
            }
        } else if stale_wall {
            self.cancel_plan_wall();
        }
        if stale_opening {
            self.cancel_opening_placement();
            self.status =
                "Door/window placement canceled because its plan or provider changed.".into();
            self.status_error = true;
        }
        if stale_floor {
            self.plans.floor_sketch = None;
            self.status = "Floor sketch canceled because its plan or document changed.".into();
            self.status_error = true;
        }
        if stale_floor_hole {
            self.status = "Slab opening canceled because its plan, document, selection, or providers changed.".into();
            self.status_error = true;
        }
        if stale_floor_vertex {
            self.status = "Floor vertex edit canceled because its plan or document changed.".into();
            self.status_error = true;
        }
        if stale_section {
            self.plans.section_placement = None;
            self.status = "Section placement canceled because its plan or document changed.".into();
            self.status_error = true;
        }
        if ctx.input(|input| input.key_pressed(egui::Key::Backspace))
            && !ctx.wants_keyboard_input()
            && let Some(draft) = self.plans.dimension_draft.as_mut()
            && draft.repair.is_none()
        {
            draft.placing = false;
            if draft.layout == os_model::DimensionLayout::ArcLength {
                draft.first = None;
                draft.second = None;
            } else if draft.additional.pop().is_none() && draft.second.take().is_none() {
                draft.first = None;
            }
        }
        let stale_dimension = self.plans.dimension_draft.as_ref().is_some_and(|draft| {
            if plan_provider_signature(&self.editor) != draft.provider_signature {
                return true;
            }
            let drawing_changed = draft
                .drawing_identity
                .zip(
                    self.plans
                        .drawing
                        .as_ref()
                        .filter(|drawing| drawing.items(draft.context).is_ok())
                        .map(PlanDrawing::identity),
                )
                .is_some_and(|(expected, current)| expected != current);
            drawing_changed
                || self.plans.active != Some(draft.context.view_id)
                || self.editor.native_plan_context(draft.context.view_id).ok()
                    != Some(draft.context)
        });
        if stale_dimension {
            self.cancel_aligned_dimension();
            self.status = "Aligned dimension canceled because its plan context changed.".into();
            self.status_error = true;
        } else if let (Some(draft), Some(drawing)) = (
            self.plans.dimension_draft.as_mut(),
            self.plans.drawing.as_ref(),
        ) && draft.drawing_identity.is_none()
            && drawing.items(draft.context).is_ok()
        {
            draft.drawing_identity = Some(drawing.identity());
        }
        let Some(id) = self.plans.active else {
            return;
        };
        let allow_placement_tag = self.can_tag_all_openings();
        let linked_plan = self
            .plans
            .desired
            .filter(|_| self.plans.drawing.is_some() && !self.plans.temporary.isolated())
            .map(|context| self.project_link_drawing(context))
            .transpose()
            .map(Option::flatten);
        let camera = self.plans.cameras.entry(id).or_default();
        let fit = ui
            .horizontal_wrapped(|ui| {
                let fit = ui
                    .button(if self.editor.document.model().views[&id].parameters.kind
                        == os_model::ViewKind::Section
                    {
                        "Fit section"
                    } else {
                        "Fit plan"
                    })
                    .clicked();
                if let Some(draft) = self.plans.curtain_draft.as_mut() {
                    ui.label("Curtain · height / base offset (m)");
                    ui.add(egui::DragValue::new(&mut draft.height).speed(0.1).range(0.1..=1000.0));
                    ui.add(egui::DragValue::new(&mut draft.base_offset).speed(0.1).range(-1000.0..=1000.0));
                    ui.label("20 mm glazing · 50 × 100 mm frame · click start/end · Esc cancels");
                }
                if let Some(draft) = self.plans.opening_placement.as_mut() {
                    draft.width_snaps = self.plans.snaps;
                    ui.add_enabled_ui(!self.plans.opening_width_claimed && draft.width_drag.is_none(), |ui| {
                        if allow_placement_tag {
                            ui.checkbox(&mut draft.tag_on_placement, "Tag on placement");
                            ui.checkbox(&mut draft.number_on_placement, "Number on placement");
                        }
                        draft.width_controls(ui, self.editor.document.model());
                        draft.position_controls(ui);
                        if draft.exact_position.is_some() || draft.draw_width {
                            draft.snap = Default::default();
                        } else {
                            draft.snap.menu(ui);
                        }
                        draft.orientation_controls(ui, self.editor.document.model());
                    });
                }
                if let Some(draft) = self.plans.opening_align.as_mut() {
                    ui.add_enabled_ui(!self.plans.opening_align_claimed, |ui| draft.controls(ui, &self.editor));
                }
                if let Some(draft) = self.plans.opening_rehost.as_mut() {
                    ui.add_enabled_ui(!self.plans.opening_rehost_claimed, |ui| {
                        placement_position::position_controls(
                            ui,
                            &mut draft.exact_position,
                            "opening_rehost_clearance",
                            false,
                        );
                    });
                }
                ui.label(if self.plans.opening_align.is_some() {
                    "Esc cancels"
                } else if self.plans.crop.mode.is_some() && self.plans.crop.annotation {
                    "Annotation crop: drag a boundary handle · release applies one edit · Escape exits"
                } else if self.plans.crop.mode.is_some() {
                    "Crop: boundary-only preview; geometry updates on release · Escape exits"
                } else if self.plans.floor_hole_sketch.is_some() {
                    "Slab opening: click inner boundary vertices · close near first point or finish · Escape cancels"
                } else if self.plans.floor_sketch.is_some() {
                    "Floor: click boundary vertices · close near the first point or finish · Escape cancels"
                } else if self.plans.room_separation_line_draft.is_some() {
                    "Room Separator · click start and end · Escape exits"
                } else if self.plans.room_tag_draft.is_some() {
                    "Room Tag · choose room, then position · Escape cancels"
                } else if self.plans.opening_tag_draft.is_some() {
                    "Opening Tag · click to place, drag a tag to move · Escape cancels"
                } else if self.plans.room_repair.is_some() {
                    "Repair room boundary · click the new enclosure · Escape cancels"
                } else if self.plans.room_placement_active {
                    "Room: click inside an enclosed space · Escape to exit"
                } else if let Some(draft) = &self.plans.opening_placement {
                    if draft.draw_width {
                        "Drag between jambs on one wall · Escape exits"
                    } else { match (draft.kind, draft.source.is_some()) {
                        (OpeningKind::Door, false) => {
                            "Door: hover a visible wall · click to place · Escape exits"
                        }
                        (OpeningKind::Window, false) => {
                            "Window: hover a visible wall · click to place · Escape exits"
                        }
                        (OpeningKind::Door, true) => {
                            "Copy door: hover a visible wall · click to place · Escape exits"
                        }
                        (OpeningKind::Window, true) => {
                            "Copy window: hover a visible wall · click to place · Escape exits"
                        }
                    } }
                } else if self.plans.dimension_draft.is_some() {
                    "Dimension: two wall endpoints, then line position · Escape to cancel"
                } else {
                    "Shift-drag selects area · drag pans · scroll zooms"
                })
                .on_hover_text(
                    "Click the plan to focus it, hover an overlap, then press Tab / Shift+Tab to cycle candidates. Click to select; Escape or pointer movement cancels. Door/window symbols can be selected separately from their host wall.",
                );
                fit
            })
            .inner;
        if let Some(error) = &self.plans.error {
            ui.colored_label(theme::ERROR, error);
        }
        let Some(context) = self.plans.desired else {
            return;
        };
        #[cfg(feature = "external-plugins")]
        {
            if self.plans.providers.busy() {
                ui.label("Generating plugin plan graphics…");
            }
            if let Some(error) = &self.plans.providers.error {
                ui.colored_label(theme::ERROR, error);
            }
            let diagnostics = &self.plans.providers.diagnostics;
            if !diagnostics.is_empty() {
                ui.collapsing(
                    format!("Plan provider diagnostics ({})", diagnostics.len()),
                    |ui| {
                        egui::ScrollArea::vertical().max_height(100.0).show_rows(
                            ui,
                            18.0,
                            diagnostics.len(),
                            |ui, range| {
                                for (id, error) in
                                    diagnostics.iter().skip(range.start).take(range.len())
                                {
                                    ui.label(format!("{id}: {error}"));
                                }
                            },
                        );
                    },
                );
            }
        }
        let Some(drawing) = &self.plans.drawing else {
            if self.plans.error.is_none() {
                ui.label("Generating plan…");
            }
            return;
        };
        #[cfg(feature = "external-plugins")]
        let drawing = if self.editor.document.model().views[&id].parameters.kind
            == os_model::ViewKind::Plan
        {
            self.plans
                .providers
                .drawing(&self.editor, id)
                .unwrap_or(drawing)
        } else {
            drawing
        };
        if self.editor.native_view_context(id).ok() != Some(context) {
            return;
        }
        // Only the paint stream sees this complete disposable assembly drawing.
        // The live drawing identity remains the input/staleness authority.
        let assembly_preview = self.plans.transform.as_ref().and_then(|draft| {
            let rect = self.plans.canvas_rect?;
            let pointer = ctx
                .input(|i| i.pointer.interact_pos())
                .filter(|p| rect.contains(*p))?;
            let point = draft
                .target(
                    drawing,
                    *camera,
                    [rect.width() as f64, rect.height() as f64],
                    Point2::new(
                        (pointer.x - rect.left()) as f64,
                        (pointer.y - rect.top()) as f64,
                    ),
                    self.plans.snaps,
                )
                .ok()?;
            let mut preview = draft.assembly_preview(point).ok()?;
            if let Some(mask) = &self.plans.temporary.mask {
                mask.apply(&mut preview).ok()?;
            }
            Some(preview)
        });
        let batch_preview = self
            .plans
            .transform
            .as_ref()
            .and_then(|draft| draft.batch_preview());
        let drawing = batch_preview
            .as_deref()
            .or(assembly_preview.as_ref())
            .unwrap_or(drawing);
        let Ok(items) = drawing.items(context) else {
            return;
        };
        let Ok(grids) = drawing.grids(context) else {
            return;
        };
        let Ok(provider_lines) = drawing.provider_lines(context) else {
            return;
        };
        let Ok(rooms) = drawing.rooms(context) else {
            return;
        };
        let Ok(room_faces) = drawing.room_faces(context) else {
            return;
        };
        let Ok(dimensions) = drawing.dimensions(context) else {
            return;
        };
        let Ok(angular_dimensions) = drawing.angular_dimensions(context) else {
            return;
        };
        let Ok(floors) = drawing.floors(context) else {
            return;
        };
        let Ok(ceilings) = drawing.ceilings(context) else {
            return;
        };
        let Ok(columns) = drawing.columns(context) else {
            return;
        };
        let Ok(casework) = drawing.casework(context) else {
            return;
        };
        let linked_plan = match linked_plan {
            Ok(layer) => layer,
            Err(error) => {
                ui.colored_label(theme::ERROR, error.to_string());
                None
            }
        };
        if let Some(layer) = linked_plan.as_ref()
            && !layer.diagnostics.is_empty()
        {
            ui.collapsing(
                format!(
                    "Linked {} diagnostics ({})",
                    if drawing.is_section_drawing() {
                        "section"
                    } else {
                        "plan"
                    },
                    layer.diagnostics.len()
                ),
                |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(100.0)
                        .show(ui, |ui| {
                            for message in &layer.diagnostics {
                                ui.label(message);
                            }
                        });
                },
            );
        }
        let reference_lines = linked_plan
            .as_ref()
            .map_or(&[][..], |layer| layer.lines.as_slice());
        let Ok(underlay) = drawing.underlay(context) else {
            return;
        };
        let room_boundary_diagnostic = drawing.room_boundary_diagnostic(context).ok().flatten();
        if let Some(message) = room_boundary_diagnostic {
            ui.colored_label(theme::ERROR, message);
        }
        let unavailable = drawing.unavailable(context).map_or(0, |ids| ids.len());
        if unavailable > 0 {
            ui.colored_label(
                theme::ERROR,
                format!("Incomplete plan: {unavailable} plugin elements unavailable."),
            );
        }
        let sense = egui::Sense::click_and_drag().union(egui::Sense::focusable_noninteractive());
        let (response, painter) = ui
            .push_id(("native_plan_canvas", id), |ui| {
                ui.allocate_painter(ui.available_size(), sense)
            })
            .inner;
        let rect = response.rect;
        if (self.plans.room_repair.is_some() || stale_room_repair)
            && response.contains_pointer()
            && ctx.input(|i| i.pointer.primary_pressed())
        {
            self.plans.room_repair_claimed = true;
        }
        self.plans.canvas_rect = Some(rect);
        if rect.width() < 1.0 || rect.height() < 1.0 {
            return;
        }
        let size = [f64::from(rect.width()), f64::from(rect.height())];
        if self.plans.opening_align.is_some()
            && response.contains_pointer()
            && ctx.input(|i| i.pointer.primary_pressed())
        {
            self.plans.opening_align_claimed = true;
        }
        if !other_opening_input
            && rehost_input
            && response.contains_pointer()
            && ctx.input(|i| i.pointer.primary_pressed())
        {
            self.plans.opening_rehost_claimed = true;
        }
        if self.plans.section_dimension.is_some()
            && response.contains_pointer()
            && ctx.input(|i| i.pointer.primary_pressed())
        {
            self.plans.section_dimension_claimed = true;
        }
        if fit && !self.plans.crop.claimed {
            let mut dimension_fit_points = Vec::new();
            for arc in drawing.arc_length_dimensions(context).unwrap_or_default() {
                if let Ok(segments) = arc.segments(context) {
                    for (a, b) in segments {
                        dimension_fit_points.extend([a, b]);
                    }
                }
            }
            for angle in angular_dimensions {
                if let Ok(segments) = angle.segments(context) {
                    for (a, b) in segments {
                        dimension_fit_points.extend([a, b]);
                    }
                }
            }
            for dimension in dimensions.iter().flat_map(PlanDimensionItem::graphics) {
                if dimension.value_m.is_some() {
                    for (start, end) in dimension.lines() {
                        if let Some((start, end)) = clip_plan_segment(start, end, context.crop) {
                            dimension_fit_points.extend([start, end]);
                        }
                    }
                    let midpoint = Point2::new(
                        (dimension.line_start.x + dimension.line_end.x) * 0.5,
                        (dimension.line_start.y + dimension.line_end.y) * 0.5,
                    );
                    if point_in_plan_crop(context, midpoint) {
                        dimension_fit_points.push(midpoint);
                    }
                } else if point_in_plan_crop(context, dimension.orphan_hint) {
                    dimension_fit_points.push(dimension.orphan_hint);
                }
            }
            let points: Vec<_> = items
                .iter()
                .chain(columns.iter())
                .chain(casework.iter())
                .flat_map(|item| item.footprint.vertices().iter().copied())
                .chain(grids.iter().flat_map(|grid| [grid.start, grid.end]))
                .chain(underlay.iter().flat_map(|line| [line.start, line.end]))
                .chain(
                    reference_lines
                        .iter()
                        .flat_map(|line| [line.start, line.end]),
                )
                .chain(
                    provider_lines
                        .iter()
                        .flat_map(|line| [line.start, line.end]),
                )
                .chain(
                    drawing
                        .room_separation_lines(context)
                        .unwrap_or_default()
                        .iter()
                        .flat_map(|line| [line.start, line.end]),
                )
                .chain(rooms.iter().flat_map(|room| room.boundary.iter().copied()))
                .chain(
                    floors
                        .iter()
                        .flat_map(|floor| floor.boundary.iter().copied()),
                )
                .chain(
                    ceilings
                        .iter()
                        .flat_map(|ceiling| ceiling.boundary.iter().copied()),
                )
                .chain(dimension_fit_points)
                .chain(
                    room_faces
                        .iter()
                        .flat_map(|face| face.boundary.iter().copied()),
                )
                .collect();
            if !points.is_empty() {
                let min = points
                    .iter()
                    .fold(Point2::new(f64::INFINITY, f64::INFINITY), |p, q| {
                        Point2::new(p.x.min(q.x), p.y.min(q.y))
                    });
                let max = points
                    .iter()
                    .fold(Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY), |p, q| {
                        Point2::new(p.x.max(q.x), p.y.max(q.y))
                    });
                let candidate = PlanCamera {
                    center: Point2::new(
                        min.x + (max.x - min.x) * 0.5,
                        min.y + (max.y - min.y) * 0.5,
                    ),
                    pixels_per_metre: (0.85
                        * (size[0] / (max.x - min.x).max(0.001))
                            .min(size[1] / (max.y - min.y).max(0.001)))
                    .clamp(0.001, 10000.0),
                };
                if candidate.project(candidate.center, size).is_ok() {
                    *camera = candidate;
                }
            } else {
                *camera = PlanCamera::default();
            }
        }
        self.plans.crop.validate(
            &self.editor,
            self.plans.active,
            Some(drawing.identity()),
            false,
        );
        self.plans.crop.frame_if_needed(context, camera, size);
        if self.plans.column_placement.is_some()
            && response.contains_pointer()
            && ctx.input(|i| i.pointer.primary_pressed())
        {
            self.plans.column_pointer_claimed = true;
        }
        if self.plans.casework_placement.is_some()
            && response.contains_pointer()
            && ctx.input(|i| i.pointer.primary_pressed())
        {
            self.plans.casework_pointer_claimed = true;
        }
        if self.plans.stair_placement.is_some()
            && response.contains_pointer()
            && ctx.input(|i| i.pointer.primary_pressed())
        {
            self.plans.stair_pointer_claimed = true;
        }
        if self.plans.ramp_placement.is_some()
            && response.contains_pointer()
            && ctx.input(|i| i.pointer.primary_pressed())
        {
            self.plans.ramp_pointer_claimed = true;
        }
        let stair_input = self.plans.stair_placement.is_some() || self.plans.stair_pointer_claimed;
        let ramp_input = self.plans.ramp_placement.is_some() || self.plans.ramp_pointer_claimed;
        if self
            .plans
            .roof_draft
            .as_ref()
            .is_some_and(roofs::Draft::sketching)
            && response.contains_pointer()
            && ctx.input(|i| i.pointer.primary_pressed())
        {
            self.plans.roof_pointer_claimed = true;
        }
        let roof_input = self
            .plans
            .roof_draft
            .as_ref()
            .is_some_and(roofs::Draft::sketching)
            || self.plans.roof_pointer_claimed;
        let ceiling_sketching = self
            .plans
            .ceiling_draft
            .as_ref()
            .is_some_and(ceilings::Draft::sketching);
        // Both native placement tools take precedence over handles, tags and pan.
        let curtain_input =
            self.plans.curtain_draft.is_some() || self.plans.curtain_pointer_claimed;
        let placement_input = demolition_input
            || self.plans.section_callouts.draft.is_some()
            || self.plans.section_callouts.claimed
            || self.plans.callouts.draft.is_some()
            || self.plans.callouts.claimed
            || curtain_input
            || assignment_input
            || array_input
            || transform_input
            || self.plans.column_placement.is_some()
            || self.plans.column_pointer_claimed
            || self.plans.casework_placement.is_some()
            || self.plans.casework_pointer_claimed
            || stair_input
            || ramp_input
            || roof_input
            || ceiling_sketching;
        let note_action = text_notes::input(
            &self.editor,
            &mut self.plans.text_notes,
            drawing,
            context,
            *camera,
            &response,
            ctx,
            self.plans.snaps,
            self.plans.crop.mode.is_none()
                && !placement_input
                && !rehost_input
                && self.plans.detail_line_draft.is_none()
                && self.plans.section_dimension.is_none()
                && self.wall_gesture.is_none()
                && self.plans.dimension_draft.is_none()
                && self.plans.section_placement.is_none(),
        );
        let note_input = self.plans.text_notes.draft.is_some()
            || self.plans.text_notes.claimed
            || note_action.is_some();
        let placement_input = placement_input || note_input;
        let crop_action = if placement_input || rehost_input {
            None
        } else {
            self.plans.crop.input(
                &self.editor,
                context,
                drawing.identity(),
                *camera,
                &response,
                ctx,
            )
        };
        let crop_input = self.plans.crop.claimed;
        let detail_action = detail_lines::input(
            &self.editor,
            &mut self.plans.detail_line_draft,
            &mut self.plans.detail_line_pointer_claimed,
            drawing,
            context,
            *camera,
            &response,
            ctx,
            self.selected,
            self.plans.snaps,
            !rehost_input
                && !crop_input
                && self.plans.room_separation_line_draft.is_none()
                && !self.plans.room_separation_line_pointer_claimed
                && !cancelled
                && self.wall_gesture.is_none()
                && self.grid_draft.is_none()
                && self.opening_draft.is_none()
                && self.plan_draft.is_none()
                && !self.plans.room_placement_active
                && self.plans.room_tag_draft.is_none()
                && self.plans.opening_tag_draft.is_none()
                && self.plans.opening_placement.is_none()
                && self.plans.dimension_draft.is_none()
                && self.plans.floor_sketch.is_none()
                && self.plans.floor_hole_sketch.is_none()
                && !placement_input
                && self.plans.section_placement.is_none(),
        );
        let detail_input = self.plans.detail_line_draft.is_some()
            || self.plans.detail_line_pointer_claimed
            || detail_action.is_some();
        let opening_tag_action = opening_tags::input(
            &self.editor,
            &mut self.plans.opening_tag_draft,
            &mut self.plans.opening_tag_pointer_claimed,
            drawing,
            context,
            *camera,
            &response,
            ctx,
            self.plans.room_tag_draft.is_none()
                && !self.plans.room_tag_pointer_claimed
                && !rehost_input
                && !crop_input
                && self.plans.room_separation_line_draft.is_none()
                && !self.plans.room_separation_line_pointer_claimed
                && !detail_input
                && !cancelled
                && self.wall_gesture.is_none()
                && self.grid_draft.is_none()
                && self.opening_draft.is_none()
                && self.plan_draft.is_none()
                && !self.plans.room_placement_active
                && self.plans.opening_placement.is_none()
                && self.plans.dimension_draft.is_none()
                && self.plans.floor_sketch.is_none()
                && self.plans.floor_hole_sketch.is_none()
                && !placement_input
                && self.plans.section_placement.is_none(),
        );
        let room_tag_action = room_tags::input(
            &self.editor,
            &mut self.plans.room_tag_draft,
            &mut self.plans.room_tag_pointer_claimed,
            drawing,
            context,
            *camera,
            &response,
            ctx,
            opening_tag_action.is_none()
                && !self.plans.opening_tag_pointer_claimed
                && self.plans.opening_tag_draft.is_none()
                && !rehost_input
                && !crop_input
                && self.plans.room_separation_line_draft.is_none()
                && !self.plans.room_separation_line_pointer_claimed
                && !detail_input
                && !cancelled
                && self.wall_gesture.is_none()
                && self.grid_draft.is_none()
                && self.opening_draft.is_none()
                && self.plan_draft.is_none()
                && !self.plans.room_placement_active
                && self.plans.opening_placement.is_none()
                && self.plans.dimension_draft.is_none()
                && self.plans.floor_sketch.is_none()
                && self.plans.floor_hole_sketch.is_none()
                && !placement_input
                && self.plans.section_placement.is_none(),
        );
        let separator_action = room_separation_lines::input(
            &self.editor,
            &mut self.plans.room_separation_line_draft,
            &mut self.plans.room_separation_line_pointer_claimed,
            drawing,
            context,
            *camera,
            &response,
            ctx,
            self.selected,
            self.plans.snaps,
            !rehost_input
                && !crop_input
                && !detail_input
                && !self.plans.room_tag_pointer_claimed
                && room_tag_action.is_none()
                && opening_tag_action.is_none()
                && !self.plans.opening_tag_pointer_claimed
                && !cancelled
                && self.wall_gesture.is_none()
                && self.grid_draft.is_none()
                && self.opening_draft.is_none()
                && self.plan_draft.is_none()
                && !self.plans.room_placement_active
                && self.plans.room_tag_draft.is_none()
                && self.plans.opening_tag_draft.is_none()
                && self.plans.opening_placement.is_none()
                && self.plans.dimension_draft.is_none()
                && self.plans.floor_sketch.is_none()
                && self.plans.floor_hole_sketch.is_none()
                && !placement_input
                && self.plans.section_placement.is_none(),
        );
        let separator_input = self.plans.room_separation_line_draft.is_some()
            || self.plans.room_separation_line_pointer_claimed
            || separator_action.is_some();
        let tag_input = separator_input
            || crop_input
            || detail_input
            || self.plans.room_tag_draft.is_some()
            || self.plans.opening_tag_draft.is_some()
            || self.plans.room_tag_pointer_claimed
            || room_tag_action.is_some()
            || opening_tag_action.is_some()
            || self.plans.opening_tag_pointer_claimed;
        let visible_floor_item = self
            .selected
            .filter(|id| !self.editor.document.model().is_pinned(*id))
            .and_then(|selected| floors.iter().find(|floor| floor.entity == selected));
        let floor_handles = visible_floor_item.map_or_else(Vec::new, |floor| {
            floor_vertex_handles(floor, context, *camera, rect)
        });
        let show_floor_handles = self.plans.floor_vertex_drag.is_some()
            || (!tag_input
                && !rehost_input
                && self.wall_gesture.is_none()
                && self.grid_draft.is_none()
                && self.opening_draft.is_none()
                && self.plan_draft.is_none()
                && self.plans.opening_placement.is_none()
                && self.plans.dimension_draft.is_none()
                && self.plans.floor_sketch.is_none()
                && self.plans.floor_hole_sketch.is_none()
                && !placement_input
                && self.plans.section_placement.is_none());
        let hovered_floor_vertex = if !tag_input
            && self.plans.floor_vertex_drag.is_none()
            && response.contains_pointer()
        {
            response
                .hover_pos()
                .and_then(|pointer| hit_floor_vertex(&floor_handles, pointer))
                .map(|(ring_index, vertex_index, _)| (ring_index, vertex_index))
        } else {
            None
        };
        let new_floor_vertex = if !rehost_input
            && !cancelled
            && !tag_input
            && !self.plans.endpoint_pointer_claimed
            && self.wall_gesture.is_none()
            && self.grid_draft.is_none()
            && self.opening_draft.is_none()
            && self.plan_draft.is_none()
            && self.plans.opening_placement.is_none()
            && self.plans.dimension_draft.is_none()
            && self.plans.floor_sketch.is_none()
            && self.plans.floor_hole_sketch.is_none()
            && !ceiling_sketching
            && !placement_input
            && self.plans.section_placement.is_none()
            && response.contains_pointer()
            && ctx.input(|i| i.pointer.primary_pressed())
        {
            ctx.input(|i| i.pointer.press_origin())
                .filter(|position| rect.contains(*position))
                .and_then(|position| {
                    let (ring_index, vertex_index, _) = hit_floor_vertex(&floor_handles, position)?;
                    let id = self.selected?;
                    let floor = self.editor.document.model().floors.get(&id)?;
                    Some((
                        id,
                        ring_index,
                        vertex_index,
                        position,
                        floor.parameters.clone(),
                    ))
                })
        } else {
            None
        };
        if let Some((id, ring_index, vertex_index, origin, original)) = new_floor_vertex {
            self.plans.floor_vertex_drag = Some(FloorVertexDrag {
                id,
                ring_index,
                vertex_index,
                origin,
                moved: false,
                original,
                context,
                session: self.editor.document.session_id(),
                revision: self.editor.document.revision(),
                provider_signature: plan_provider_signature(&self.editor),
                drawing_identity: self
                    .plans
                    .drawing
                    .as_ref()
                    .expect("checked native plan drawing")
                    .identity(),
            });
            self.plans.endpoint_pointer_claimed = true;
        }
        let visible_wall = self
            .selected
            .filter(|id| !self.editor.document.model().is_pinned(*id))
            .filter(|id| items.iter().any(|item| item.entity == *id))
            .and_then(|id| self.editor.document.model().walls.get(&id));
        let handles = visible_wall.map_or_else(Vec::new, |wall| {
            endpoint_handles(&wall.parameters, context, *camera, rect)
        });
        let station_handles = visible_wall.map_or_else(Vec::new, |wall| {
            junctions::station_handles(
                self.editor.document.model(),
                wall.id(),
                context,
                *camera,
                rect,
            )
        });
        let active_handle = self
            .plans
            .endpoint_drag
            .as_ref()
            .map(|drag| drag.mode)
            .or_else(|| {
                self.plans
                    .junction_drag
                    .as_ref()
                    .and_then(|drag| drag.grip.endpoint())
            });
        let show_handles = active_handle.is_some()
            || self.plans.junction_drag.is_some()
            || (!tag_input
                && self.wall_gesture.is_none()
                && self.grid_draft.is_none()
                && self.opening_draft.is_none()
                && self.plan_draft.is_none()
                && self.plans.opening_placement.is_none()
                && self.plans.dimension_draft.is_none()
                && self.plans.floor_sketch.is_none()
                && self.plans.floor_hole_sketch.is_none()
                && !placement_input
                && self.plans.section_placement.is_none());
        let hovered_handle =
            if show_handles && self.wall_gesture.is_none() && response.contains_pointer() {
                response
                    .hover_pos()
                    .and_then(|pointer| hit_endpoint(&handles, pointer))
            } else {
                None
            };
        let hovered_station = if show_handles
            && self.wall_gesture.is_none()
            && response.contains_pointer()
            && hovered_handle.is_none()
        {
            response
                .hover_pos()
                .and_then(|pointer| junctions::hit_station(&station_handles, pointer))
        } else {
            None
        };
        let new_handle = if !rehost_input
            && !cancelled
            && !tag_input
            && !self.plans.endpoint_pointer_claimed
            && self.wall_gesture.is_none()
            && self.grid_draft.is_none()
            && self.opening_draft.is_none()
            && self.plan_draft.is_none()
            && self.plans.opening_placement.is_none()
            && self.plans.dimension_draft.is_none()
            && self.plans.floor_sketch.is_none()
            && self.plans.floor_hole_sketch.is_none()
            && !placement_input
            && self.plans.section_placement.is_none()
            && response.contains_pointer()
            && ctx.input(|i| i.pointer.primary_pressed())
        {
            ctx.input(|i| i.pointer.press_origin())
                .filter(|pos| rect.contains(*pos))
                .and_then(|pos| {
                    hit_endpoint(&handles, pos)
                        .map(junctions::Grip::Endpoint)
                        .or_else(|| junctions::hit_station(&station_handles, pos))
                        .map(|grip| (grip, pos))
                })
        } else {
            None
        };
        if new_handle.is_some() {
            self.plans.endpoint_pointer_claimed = true;
        }
        let floor_vertex_preview = self.plans.floor_vertex_drag.as_mut().and_then(|draft| {
            let pointer = ctx.input(|i| i.pointer.interact_pos())?;
            draft.moved |= pointer.distance(draft.origin)
                > ctx.options(|options| options.input_options.max_click_dist);
            if !draft.moved || !rect.contains(pointer) {
                return None;
            }
            Some((
                draft.id,
                floor_vertex_candidate(draft, drawing, *camera, rect, pointer, self.plans.snaps),
            ))
        });
        let pose_frame = opening_pose::input(
            &mut self.plans.opening_pose,
            &mut self.plans.opening_pose_claimed,
            &self.editor,
            drawing,
            *camera,
            rect,
            ctx,
            ui,
        );
        let allow_opening_move = !cancelled
            && !rehost_input
            && !tag_input
            && !placement_input
            && self.plans.crop.mode.is_none()
            && !self.plans.endpoint_pointer_claimed
            && self.wall_gesture.is_none()
            && self.grid_draft.is_none()
            && self.opening_draft.is_none()
            && self.plan_draft.is_none()
            && !self.plans.room_placement_active
            && self.plans.opening_placement.is_none()
            && self.plans.dimension_draft.is_none()
            && self.plans.floor_sketch.is_none()
            && self.plans.floor_hole_sketch.is_none()
            && self.plans.section_placement.is_none();
        let (flip_controls, opening_flip_release) = crate::opening_tools::flip_input(
            &self.editor,
            &mut self.plans.opening_flip,
            &mut self.plans.opening_flip_claimed,
            drawing,
            context,
            *camera,
            rect,
            ui,
            self.selected,
            allow_opening_move
                && self.selected_ids.len() == 1
                && self
                    .selected
                    .is_some_and(|id| self.selected_ids.contains(&id))
                && !self.plans.opening_move_claimed,
        );
        let opening_move_release = crate::opening_tools::move_input(
            &self.editor,
            &mut self.plans.opening_move,
            &mut self.plans.opening_move_claimed,
            drawing,
            context,
            *camera,
            &response,
            ctx,
            self.selected,
            allow_opening_move && !self.plans.opening_flip_claimed,
            os_render::snapping::SnapQuery {
                camera: *camera,
                viewport: size,
                pointer: Point2::new(0.0, 0.0),
                radius_pixels: 10.0,
                endpoints: self.plans.snaps.enabled && self.plans.snaps.endpoints,
                midpoints: self.plans.snaps.enabled && self.plans.snaps.midpoints,
                intersections: self.plans.snaps.enabled && self.plans.snaps.intersections,
                perpendicular_from: None,
                nearest: self.plans.snaps.enabled && self.plans.snaps.nearest,
                axis_extensions: false,
                exclude_entity: self.selected,
            },
        );
        let (spacing_controls, spacing_input) = crate::opening_tools::spacing::input(
            &self.editor,
            &mut self.plans.opening_spacing,
            &mut self.plans.opening_spacing_claimed,
            drawing,
            context,
            *camera,
            rect,
            ui,
            self.selected,
            allow_opening_move
                && self.selected_ids.len() == 1
                && self
                    .selected
                    .is_some_and(|id| self.selected_ids.contains(&id))
                && !self.plans.opening_move_claimed
                && !self.plans.opening_flip_claimed
                && !detail_input
                && !separator_input
                && self.plans.junction_drag.is_none(),
        );
        // Own the complete press, including invalid acquisition and cancellation.
        // Release always recomputes the candidate from this frame's pointer.
        let width_pointer = ctx
            .input(|i| i.pointer.interact_pos())
            .filter(|p| rect.contains(*p));
        if let Some(draft) = self.plans.opening_placement.as_mut()
            && draft.draw_width
        {
            if draft.width_drag.as_ref().is_some_and(|drag| {
                drag.drawing != drawing.identity() || drag.camera != *camera || drag.canvas != rect
            }) || cancelled
                || pointer_gone
            {
                draft.width_drag = None;
            }
            let query = width_pointer.map(|p| {
                self.plans.snaps.station_query(
                    *camera,
                    size,
                    Point2::new(f64::from(p.x - rect.left()), f64::from(p.y - rect.top())),
                )
            });
            let hit = query.and_then(|q| {
                opening_width_station(self.editor.document.model(), drawing, context, q)
                    .ok()
                    .flatten()
            });
            if !cancelled
                && !pointer_gone
                && !self.plans.opening_width_claimed
                && response.contains_pointer()
                && ctx.input(|i| i.pointer.primary_pressed())
            {
                self.plans.opening_width_claimed = true;
                draft.width_drag = hit.map(|(host, station)| OpeningWidthDrag {
                    host,
                    start: station,
                    end: None,
                    drawing: drawing.identity(),
                    camera: *camera,
                    canvas: rect,
                });
            }
            if let Some(drag) = draft.width_drag.as_mut() {
                drag.end = hit
                    .filter(|(host, _)| *host == drag.host)
                    .map(|(_, station)| station);
            }
        }
        let shortcut_allowed = self.plans.opening_shortcut_allowed
            && self
                .plans
                .opening_shortcut_initial_focus
                .is_none_or(|id| id == response.id)
            && !cancelled
            && !pointer_gone
            && response.hovered()
            && ctx.memory(|m| {
                m.top_modal_layer().is_none() && m.focused().is_none_or(|id| id == response.id)
            })
            && !egui::Popup::is_any_open(ctx);
        if let Some(draft) = self.plans.opening_placement.as_mut() {
            draft.snap.keyboard(
                ctx,
                shortcut_allowed
                    && draft.exact_position.is_none()
                    && !draft.draw_width
                    && ctx.input(|i| {
                        i.focused
                            && !i.pointer.any_down()
                            && !i.pointer.any_released()
                            && !i.pointer.any_pressed()
                            && i.raw_scroll_delta == egui::Vec2::ZERO
                    }),
            );
        }
        let first_reference = self
            .plans
            .opening_placement
            .as_ref()
            .filter(|d| d.snap.awaiting_first() && !cancelled && response.hovered())
            .zip(width_pointer)
            .map(|(draft, p)| {
                draft.reference(
                    self.editor.document.model(),
                    drawing,
                    *camera,
                    size,
                    Point2::new(f64::from(p.x - rect.left()), f64::from(p.y - rect.top())),
                )
            })
            .unwrap_or(Ok(None));
        let preview_at_pointer = |draft: &OpeningPlacementDraft, p: egui::Pos2| {
            opening_placement_preview(
                self.editor.document.model(),
                drawing,
                context,
                *camera,
                size,
                Point2::new(f64::from(p.x - rect.left()), f64::from(p.y - rect.top())),
                draft,
            )
        };
        let mut placement_result = self
            .plans
            .opening_placement
            .as_ref()
            .filter(|d| !cancelled && (d.draw_width || response.hovered()))
            .zip(width_pointer)
            .map(|(draft, p)| preview_at_pointer(draft, p))
            .unwrap_or(Ok(None));
        if shortcut_allowed
            && matches!(&placement_result, Ok(Some(p)) if p.resolved.kind == OpeningKind::Door && p.message.is_none())
            && let (Some(draft), Some(pointer)) =
                (self.plans.opening_placement.as_mut(), width_pointer)
            && placement_orientation::take_swing_shortcut(ctx)
        {
            draft
                .orientation
                .toggle(crate::opening_tools::DoorFlip::Swing);
            placement_result = preview_at_pointer(draft, pointer);
            ctx.request_repaint();
        }
        let (width_preview, mut placement_error) = match placement_result {
            Ok(preview) => (preview, None),
            Err(error) => (None, Some(error.to_string())),
        };
        if let Err(error) = &first_reference {
            placement_error = Some(error.to_string());
        }
        let width_drawing = width_preview
            .as_ref()
            .filter(|_| {
                self.plans.opening_placement.as_ref().is_some_and(|d| {
                    d.draw_width
                        || d.exact_width.is_exact()
                        || d.exact_position.is_some()
                        || d.snap.centered()
                })
            })
            .filter(|p| p.message.is_none())
            .and_then(|p| {
                let mut model = self.editor.document.model().clone();
                let opening = Opening::new("core.opening", p.parameters.clone());
                let id = opening.id();
                model.openings.insert(id, opening);
                if let Some(lifecycle) = p.lifecycle {
                    model.element_lifecycles.insert(id, lifecycle);
                }
                if let Some(lock) = p.clearance {
                    model.opening_clearances.insert(id, lock);
                }
                match model.validate().and_then(|()| {
                    crate::opening_tools::opening_edit_preview(&model, id, &[p.host], context)
                }) {
                    Ok(drawing) => Some((id, p.host, drawing)),
                    Err(error) => {
                        placement_error = Some(error.to_string());
                        None
                    }
                }
            });
        let opening_move_input = self.plans.opening_width_claimed
            || self.plans.opening_move_claimed
            || self.plans.opening_flip_claimed
            || rehost_input
            || spacing_input;
        let idle_selection = !cancelled
            && !opening_move_input
            && !tag_input
            && !crop_input
            && self.plans.crop.mode.is_none()
            && !detail_input
            && !separator_input
            && !self.plans.endpoint_pointer_claimed
            && self.wall_gesture.is_none()
            && self.grid_draft.is_none()
            && self.opening_draft.is_none()
            && self.plan_draft.is_none()
            && !self.plans.room_placement_active
            && self.plans.opening_placement.is_none()
            && self.plans.dimension_draft.is_none()
            && self.plans.floor_sketch.is_none()
            && self.plans.floor_hole_sketch.is_none()
            && !ceiling_sketching
            && !placement_input
            && self.plans.section_placement.is_none();
        let area_result = self.plans.area_selection.input(
            &self.editor,
            drawing,
            context,
            *camera,
            &response,
            ctx,
            idle_selection,
            self.plans
                .drawing
                .as_ref()
                .expect("checked native drawing")
                .identity(),
            &self.plans.selection_filters,
        );
        let cycle_handled = self
            .plans
            .overlap_selection
            .update(overlap_selection::Frame {
                editor: &self.editor,
                drawing,
                context,
                camera: *camera,
                response: &response,
                ctx,
                filters: &self.plans.selection_filters,
                eligible: idle_selection && !self.plans.area_selection.claimed,
            });
        if idle_selection
            && !cycle_handled
            && !self.plans.area_selection.claimed
            && self.plans.endpoint_drag.is_none()
            && self.plans.junction_drag.is_none()
            && self.plans.floor_vertex_drag.is_none()
            && self.plans.section_dimension.is_none()
            && self.plans.room_repair.is_none()
            && !repair_active
            && !dimension_active
            && self.plans.facade.is_none()
            && self.plans.roof_draft.is_none()
            && self.plans.column_edit.is_none()
            && self.plans.casework_edit.is_none()
            && self.plans.stair_edit.is_none()
            && self.plans.ramp_edit.is_none()
            && self.plans.railing_edit.is_none()
            && self.plans.ceiling_draft.is_none()
            && self.plans.opening_tag_batch.is_none()
            && self.plans.opening_renumber.is_none()
            && !ctx.input(|i| i.pointer.any_down())
        {
            self.plans.idle_split_input = self.plans.transform.is_none()
                && self.plans.wall_set_move.is_none()
                && self.plans.wall_level_copy.is_none()
                && self.plans.demolition.is_none();
            if response.hovered() || response.has_focus() {
                self.plans.clipboard_canvas = Some(response.id);
            }
        }
        if cycle_handled {
            ctx.request_repaint();
        }
        let rehost_pointer = ctx
            .input(|i| i.pointer.interact_pos())
            .filter(|pos| response.contains_pointer() && rect.contains(*pos))
            .map(|pos| {
                Point2::new(
                    f64::from(pos.x - rect.left()),
                    f64::from(pos.y - rect.top()),
                )
            });
        let rehost_preview = self
            .plans
            .opening_rehost
            .as_ref()
            .zip(rehost_pointer)
            .map(|(draft, point)| draft.candidate(&self.editor, drawing, *camera, size, point));
        let align_preview = self
            .plans
            .opening_align
            .as_ref()
            .zip(rehost_pointer)
            .map(|(draft, point)| draft.candidate(&self.editor, drawing, *camera, size, point));
        let opening_move_preview = self
            .plans
            .opening_move
            .as_ref()
            .map(|d| d.preview(&self.editor));
        let opening_move_error = opening_move_preview
            .as_ref()
            .and_then(|p| p.as_ref().err())
            .map(ToString::to_string);
        let replacement = self
            .plans
            .opening_rehost
            .as_ref()
            .zip(rehost_preview.as_ref().and_then(|p| p.as_ref().ok()))
            .map(|(d, (parameters, preview))| (d.id, d.host(), parameters.host, preview))
            .or_else(|| {
                self.plans
                    .opening_align
                    .as_ref()
                    .zip(align_preview.as_ref().and_then(|p| p.as_ref().ok()))
                    .map(|(d, p)| (d.id(), d.host(), d.host(), &p.drawing))
            })
            .or_else(|| {
                self.plans
                    .opening_move
                    .as_ref()
                    .zip(opening_move_preview.as_ref().and_then(|p| p.as_ref().ok()))
                    .map(|(d, preview)| (d.id, d.host(), d.host(), preview))
            })
            .or_else(|| {
                width_drawing
                    .as_ref()
                    .map(|(id, host, drawing)| (*id, *host, *host, drawing))
            });
        // Replace the edited symbol, visible constrained neighbors and host cells.
        // Cached drawing, picking, model, history and the 3D scene stay untouched.
        let preview_items;
        let mut preview_lines;
        let (items, provider_lines) = if let Some((opening, old_host, new_host, preview)) =
            replacement
            && let (Ok(replacement_items), Ok(replacement_lines)) =
                (preview.items(context), preview.provider_lines(context))
        {
            let visible_hosts: std::collections::BTreeSet<_> =
                items.iter().map(|i| i.entity).collect();
            let mut replaced = std::collections::BTreeSet::from([old_host, new_host]);
            replaced.extend(replacement_items.iter().map(|i| i.entity));
            preview_items = items
                .iter()
                .filter(|i| !replaced.contains(&i.entity))
                .cloned()
                .chain(
                    replacement_items
                        .iter()
                        .filter(|i| visible_hosts.contains(&i.entity))
                        .cloned(),
                )
                .collect::<Vec<_>>();
            let mut visible = std::collections::BTreeSet::from([opening]);
            preview_lines = provider_lines
                .iter()
                .filter(|l| {
                    if preview.is_native_line(l.entity) {
                        visible.insert(l.entity);
                        false
                    } else {
                        l.entity != opening
                    }
                })
                .cloned()
                .collect::<Vec<_>>();
            preview_lines.extend(
                replacement_lines
                    .iter()
                    .filter(|l| visible.contains(&l.entity))
                    .cloned(),
            );
            (preview_items.as_slice(), preview_lines.as_slice())
        } else {
            (items, provider_lines)
        };
        let assignment_items;
        let assignment_lines;
        let (items, provider_lines) = if let Some(draft) = &self.plans.opening_type_assignment
            && !draft.picking_source
            && let Ok(preview) = &draft.preview
            && let Some(preview) = &preview.plan
            && let (Ok(replacements), Ok(lines)) = (
                preview.drawing.items(context),
                preview.drawing.provider_lines(context),
            ) {
            assignment_items = items
                .iter()
                .filter(|i| !preview.hosts.contains(&i.entity))
                .cloned()
                .chain(replacements.iter().cloned())
                .collect::<Vec<_>>();
            assignment_lines = provider_lines
                .iter()
                .filter(|l| !preview.symbols.contains(&l.entity))
                .cloned()
                .chain(lines.iter().cloned())
                .collect::<Vec<_>>();
            (assignment_items.as_slice(), assignment_lines.as_slice())
        } else {
            (items, provider_lines)
        };
        let batch_items;
        let batch_lines;
        let (items, provider_lines) = if let Some(draft) = &self.plans.opening_batch_edit
            && let Ok(preview) = &draft.preview
            && let Some(preview) = &preview.plan
            && let (Ok(replacements), Ok(lines)) = (
                preview.drawing.items(context),
                preview.drawing.provider_lines(context),
            ) {
            batch_items = items
                .iter()
                .filter(|i| !preview.hosts.contains(&i.entity))
                .cloned()
                .chain(replacements.iter().cloned())
                .collect::<Vec<_>>();
            batch_lines = provider_lines
                .iter()
                .filter(|l| !preview.symbols.contains(&l.entity))
                .cloned()
                .chain(lines.iter().cloned())
                .collect::<Vec<_>>();
            (batch_items.as_slice(), batch_lines.as_slice())
        } else {
            (items, provider_lines)
        };
        let pose_lines;
        let provider_lines = if let Some((id, lines)) = &pose_frame.lines {
            pose_lines = provider_lines
                .iter()
                .filter(|l| l.entity != *id)
                .cloned()
                .chain(lines.iter().cloned())
                .collect::<Vec<_>>();
            pose_lines.as_slice()
        } else {
            provider_lines
        };
        if response.dragged()
            && !transform_input
            && !self.plans.room_repair_claimed
            && self.plans.section_dimension.is_none()
            && !self.plans.section_dimension_claimed
            && !self.plans.dimension_pointer_claimed
            && self.wall_gesture.is_none()
            && !self.plans.area_selection.claimed
            && !opening_move_input
            && !tag_input
            && !self.plans.endpoint_pointer_claimed
            && !self.plans.room_placement_active
            && self.plans.opening_placement.is_none()
            && self.plans.dimension_draft.is_none()
            && self.plans.floor_sketch.is_none()
            && self.plans.floor_hole_sketch.is_none()
            && !placement_input
            && self.plans.section_placement.is_none()
        {
            let delta = ctx.input(|i| i.pointer.delta());
            let _ = camera.pan(Point2::new(f64::from(delta.x), f64::from(delta.y)), size);
        }
        if !demolition_input
            && !crop_input
            && !self.plans.area_selection.claimed
            && !opening_move_input
            && !detail_input
            && !separator_input
            && !self.plans.endpoint_pointer_claimed
            && response.hovered()
            && let Some(pointer) = response.hover_pos()
        {
            let scroll = ctx.input(|i| i.smooth_scroll_delta.y);
            let _ = camera.zoom_at(
                Point2::new(
                    f64::from(pointer.x - rect.left()),
                    f64::from(pointer.y - rect.top()),
                ),
                (f64::from(scroll) * 0.002).exp(),
                size,
            );
        }
        painter.rect_filled(rect, 0.0, theme::CANVAS);
        let paint_reference = |line: &os_render::sheet::PlanReferenceLine| -> Result<()> {
            let (Ok(start), Ok(end)) = (
                camera.project(line.start, size),
                camera.project(line.end, size),
            ) else {
                return Ok(());
            };
            // Bound dash generation to the visible canvas, including in uncropped plans.
            let screen_crop = line.is_dashed().then_some(os_geometry::plan::PlanCrop {
                min: Point2::new(0.0, 0.0),
                max: Point2::new(size[0], size[1]),
            });
            let Some((start, end)) = clip_plan_segment(start, end, screen_crop) else {
                return Ok(());
            };
            let project = |p: Point2| rect.min + egui::vec2(p.x as f32, p.y as f32);
            let weight = if line.role == os_geometry::plan::PlanRole::Cut {
                1.0
            } else {
                0.75
            };
            let color = [122, 132, 145];
            let stroke = egui::Stroke::new(
                weight,
                egui::Color32::from_rgb(color[0], color[1], color[2]),
            );
            let appearance = line.is_dashed().then_some(os_render::plan::PlanStroke {
                color,
                weight_mm: 0.18,
                dashed: true,
            });
            paint_plan_line(
                &painter,
                project(start),
                project(end),
                appearance,
                stroke,
                ((camera.pixels_per_metre * context.scale_denominator / 1000.0) as f32).max(0.5),
                &mut 0.0,
            )
        };
        let Ok(section_references) = drawing.section_reference_lines(context) else {
            return;
        };
        for line in reference_lines.iter().chain(
            section_references
                .iter()
                .filter(|line| line.role == os_geometry::plan::PlanRole::Projected),
        ) {
            if let Err(error) = paint_reference(line) {
                ui.colored_label(theme::ERROR, error.to_string());
                return;
            }
        }
        if drawing.is_section_drawing() {
            for line in provider_lines
                .iter()
                .filter(|l| l.role != os_geometry::plan::PlanRole::Cut)
            {
                let (Ok(a), Ok(b)) = (
                    camera.project(line.start, size),
                    camera.project(line.end, size),
                ) else {
                    continue;
                };
                let appearance = drawing.line_appearance(context, line).ok().flatten();
                let selected = self.selected == Some(line.entity);
                let stroke = if selected {
                    egui::Stroke::new(1.5, theme::ACCENT)
                } else {
                    egui::Stroke::new(1.0, theme::TEXT)
                };
                let _ = paint_plan_line(
                    &painter,
                    rect.min + egui::vec2(a.x as f32, a.y as f32),
                    rect.min + egui::vec2(b.x as f32, b.y as f32),
                    (!selected).then_some(appearance).flatten(),
                    stroke,
                    (camera.pixels_per_metre * context.scale_denominator / 1000.0) as f32,
                    &mut 0.0,
                );
            }
        }
        match section_fills::mesh(drawing, context, *camera, rect) {
            Ok(mesh) if !mesh.is_empty() => {
                painter.add(egui::Shape::mesh(mesh));
            }
            Ok(_) => {}
            Err(error) => {
                ui.colored_label(theme::ERROR, error.to_string());
                return;
            }
        }
        match section_fills::hatches(drawing, context, *camera, rect) {
            Ok(shapes) => painter.extend(shapes),
            Err(error) => {
                ui.colored_label(theme::ERROR, error.to_string());
                return;
            }
        }
        for line in section_references
            .iter()
            .filter(|line| line.role == os_geometry::plan::PlanRole::Cut)
        {
            if let Err(error) = paint_reference(line) {
                ui.colored_label(theme::ERROR, error.to_string());
                return;
            }
        }
        if self.selected_ids.len() > 1 {
            painter.text(
                rect.left_top() + egui::vec2(8.0, 8.0),
                egui::Align2::LEFT_TOP,
                format!("{} selected", self.selected_ids.len()),
                egui::FontId::proportional(12.0),
                theme::ACCENT,
            );
        }
        // Architectural datum lines are a background layer, not thin wall solids.
        for grid in grids {
            let screen = |p: Point2| -> Result<egui::Pos2> {
                let p = camera.project(p, size)?;
                os_core::ensure(
                    p.x.abs() < 1e8 && p.y.abs() < 1e8,
                    "grid exceeds screen range",
                )?;
                Ok(egui::pos2(
                    rect.left() + p.x as f32,
                    rect.top() + p.y as f32,
                ))
            };
            let (Ok(a), Ok(b)) = (screen(grid.start), screen(grid.end)) else {
                ui.colored_label(
                    theme::ERROR,
                    "Grid cannot be displayed at this navigation scale.",
                );
                return;
            };
            let color = if self.selected == Some(grid.entity) {
                theme::ACCENT
            } else {
                theme::MUTED
            };
            painter.line_segment([a, b], egui::Stroke::new(1.0_f32, color));
            painter.text(
                a + egui::vec2(4.0, -4.0),
                egui::Align2::LEFT_BOTTOM,
                &grid.name,
                egui::FontId::proportional(12.0),
                color,
            );
        }
        for line in provider_lines {
            if drawing.is_native_line(line.entity) {
                continue;
            }
            let screen = |point| -> Result<egui::Pos2> {
                let p = camera.project(point, size)?;
                os_core::ensure(
                    p.x.abs() < 1e8 && p.y.abs() < 1e8,
                    "provider line exceeds screen range",
                )?;
                Ok(egui::pos2(
                    rect.left() + p.x as f32,
                    rect.top() + p.y as f32,
                ))
            };
            let (Ok(a), Ok(b)) = (screen(line.start), screen(line.end)) else {
                ui.colored_label(
                    theme::ERROR,
                    "Provider graphics cannot be displayed at this navigation scale.",
                );
                return;
            };
            let color = if self
                .selected_ids
                .contains(&groups::owner(self.editor.document.model(), line.entity))
            {
                theme::ACCENT
            } else {
                drawing
                    .line_surface(line.entity, line.feature)
                    .color_in(self.editor.document.model())
                    .map(|[r, g, b]| egui::Color32::from_rgb(r, g, b))
                    .unwrap_or(theme::TEXT)
            };
            let width = if line.role == os_geometry::plan::PlanRole::Cut {
                2.0_f32
            } else {
                1.0_f32
            };
            painter.line_segment([a, b], egui::Stroke::new(width, color));
        }
        for floor in floors {
            let preview_floor = floor_vertex_preview
                .as_ref()
                .filter(|(id, _)| *id == floor.entity)
                .and_then(|(_, preview)| preview.as_ref().ok())
                .map(|(_, item)| item)
                .unwrap_or(floor);
            if let Err(error) = paint_floor_graphic(
                &painter,
                context,
                *camera,
                rect,
                preview_floor,
                self.selected_ids.contains(&floor.entity),
                drawing
                    .appearance(context, floor.entity, floor.role)
                    .ok()
                    .flatten(),
            ) {
                ui.colored_label(theme::ERROR, error.to_string());
            }
        }
        for ceiling in ceilings {
            if let Err(error) = paint_floor_graphic(
                &painter,
                context,
                *camera,
                rect,
                ceiling,
                self.selected_ids.contains(&ceiling.entity),
                drawing
                    .appearance(context, ceiling.entity, ceiling.role)
                    .ok()
                    .flatten(),
            ) {
                ui.colored_label(theme::ERROR, error.to_string());
            }
        }
        for room in rooms {
            if let Err(error) = room_materials::paint(
                &painter,
                self.editor.document.model(),
                room,
                context,
                *camera,
                rect,
            ) {
                ui.colored_label(theme::ERROR, error.to_string());
            }
        }
        for line in underlay {
            if let Err(error) = paint_reference(line) {
                ui.colored_label(theme::ERROR, error.to_string());
                return;
            }
        }
        for item in columns.iter().chain(casework.iter()).chain(items.iter()) {
            let points: Result<Vec<_>> = item
                .footprint
                .vertices()
                .iter()
                .map(|p| {
                    camera.project(*p, size).and_then(|p| {
                        os_core::ensure(
                            p.x.abs() < f64::from(f32::MAX) / 2.0
                                && p.y.abs() < f64::from(f32::MAX) / 2.0,
                            "plan exceeds screen coordinate range",
                        )?;
                        Ok(egui::pos2(
                            rect.left() + p.x as f32,
                            rect.top() + p.y as f32,
                        ))
                    })
                })
                .collect();
            let Ok(points) = points else {
                ui.colored_label(
                    theme::ERROR,
                    "Plan cannot be displayed at this navigation scale.",
                );
                return;
            };
            let selected = self
                .selected_ids
                .contains(&groups::owner(self.editor.document.model(), item.entity));
            let fill = if item.footprint.role == os_geometry::plan::PlanRole::Overhead {
                egui::Color32::TRANSPARENT
            } else if selected {
                theme::SELECTED
            } else {
                item.surface
                    .color_in(self.editor.document.model())
                    .map(|[r, g, b]| egui::Color32::from_rgb(r, g, b))
                    .unwrap_or(theme::SURFACE)
            };
            let color = if selected { theme::ACCENT } else { theme::TEXT };
            let width = if item.footprint.role == os_geometry::plan::PlanRole::Cut {
                2.0_f32
            } else {
                1.0_f32
            };
            let appearance = drawing
                .appearance(context, item.entity, item.footprint.role)
                .ok()
                .flatten()
                .map(|mut style| {
                    if selected {
                        let [red, green, blue, _] = theme::ACCENT.to_array();
                        style.color = [red, green, blue];
                    }
                    style
                });
            let styled_outline = appearance.is_some() || !item.hidden_edges.is_empty();
            painter.add(egui::Shape::convex_polygon(
                points.clone(),
                fill,
                if !styled_outline {
                    egui::Stroke::new(width, color)
                } else {
                    egui::Stroke::NONE
                },
            ));
            if styled_outline {
                let mut phase_mm = 0.0;
                let px_per_paper_mm =
                    (camera.pixels_per_metre * context.scale_denominator / 1000.0) as f32;
                for (a, b) in item.outline() {
                    let (Ok(a), Ok(b)) = (camera.project(a, size), camera.project(b, size)) else {
                        continue;
                    };
                    let a = rect.min + egui::vec2(a.x as f32, a.y as f32);
                    let b = rect.min + egui::vec2(b.x as f32, b.y as f32);
                    if let Err(error) = paint_plan_line(
                        &painter,
                        a,
                        b,
                        appearance,
                        egui::Stroke::new(width, color),
                        px_per_paper_mm,
                        &mut phase_mm,
                    ) {
                        ui.colored_label(theme::ERROR, error.to_string());
                        break;
                    }
                }
            }
        }
        if self.plans.room_placement_active {
            for face in room_faces {
                if let Err(error) = paint_room_outline(
                    &painter,
                    &face.boundary,
                    context,
                    *camera,
                    rect,
                    egui::Stroke::new(1.0, theme::ACCENT.gamma_multiply(0.55)),
                    None,
                ) {
                    ui.colored_label(theme::ERROR, error.to_string());
                }
            }
        }
        let mut labels = None;
        let room_proposals = self
            .plans
            .opening_tag_batch
            .as_ref()
            .map_or(&[][..], |batch| batch.room_graphics.as_slice());
        let tags_by_room: std::collections::BTreeMap<_, _> = drawing
            .room_tags(context)
            .unwrap_or_default()
            .iter()
            .chain(room_proposals)
            .map(|tag| (tag.room, tag))
            .collect();
        for room in rooms {
            let color = if self.selected_ids.contains(&room.entity) {
                theme::ACCENT
            } else if room.diagnostic.is_some() {
                theme::ERROR
            } else {
                theme::MUTED
            };
            if room.boundary.len() >= 3 {
                if let Err(error) = paint_room_outline(
                    &painter,
                    &room.boundary,
                    context,
                    *camera,
                    rect,
                    egui::Stroke::new(
                        if self.selected_ids.contains(&room.entity) {
                            2.0
                        } else {
                            1.25
                        },
                        color,
                    ),
                    if self.selected_ids.contains(&room.entity) {
                        None
                    } else {
                        drawing
                            .appearance(
                                context,
                                room.entity,
                                os_geometry::plan::PlanRole::Projected,
                            )
                            .ok()
                            .flatten()
                    },
                ) {
                    ui.colored_label(theme::ERROR, error.to_string());
                }
                if point_in_plan_crop(context, room.seed)
                    && let Ok(seed) = camera.project(room.seed, size)
                {
                    let position =
                        egui::pos2(rect.left() + seed.x as f32, rect.top() + seed.y as f32);
                    if rect.contains(position) {
                        let text = if let Some(tag) = tags_by_room.get(&room.entity) {
                            if tag.shows_area
                                && tag
                                    .bounds(context, *camera, size)
                                    .ok()
                                    .flatten()
                                    .is_some_and(|[min, max]| {
                                        max.x >= 0.
                                            && max.y >= 0.
                                            && min.x <= size[0]
                                            && min.y <= size[1]
                                    })
                            {
                                continue;
                            }
                            units.area(room.area_m2)
                        } else {
                            format!(
                                "{} · {}\n{}",
                                room.number,
                                room.name,
                                units.area(room.area_m2)
                            )
                        };
                        let label =
                            painter.layout_no_wrap(text, egui::FontId::proportional(11.), color);
                        let original = egui::Rect::from_center_size(position, label.size());
                        let bounds = labels
                            .get_or_insert_with(|| {
                                room_labels::Labels::new(
                                    drawing,
                                    context,
                                    *camera,
                                    rect,
                                    flip_controls.iter().map(|(_, response)| response.rect),
                                )
                            })
                            .place(original, &room.boundary, *camera, rect, context);
                        painter.galley(bounds.min, label, color);
                    }
                }
            } else if point_in_plan_crop(context, room.seed)
                && let Ok(seed) = camera.project(room.seed, size)
            {
                let position = egui::pos2(rect.left() + seed.x as f32, rect.top() + seed.y as f32);
                if rect.contains(position) {
                    painter.text(
                        position,
                        egui::Align2::CENTER_CENTER,
                        if tags_by_room.contains_key(&room.entity) {
                            room.diagnostic
                                .as_deref()
                                .unwrap_or("Room boundary unavailable")
                                .to_owned()
                        } else {
                            format!(
                                "{} · {}\n{}",
                                room.number,
                                room.name,
                                room.diagnostic
                                    .as_deref()
                                    .unwrap_or("Room boundary unavailable")
                            )
                        },
                        egui::FontId::proportional(11.0),
                        color,
                    );
                }
            }
        }
        for line in provider_lines
            .iter()
            .filter(|line| drawing.is_native_line(line.entity))
            .filter(|line| {
                !drawing.is_section_drawing() || line.role == os_geometry::plan::PlanRole::Cut
            })
        {
            let (Ok(a), Ok(b)) = (
                camera.project(line.start, size),
                camera.project(line.end, size),
            ) else {
                continue;
            };
            if [a.x, a.y, b.x, b.y].iter().any(|n| n.abs() >= 1e8) {
                continue;
            }
            let group_selected = self
                .selected_ids
                .contains(&groups::owner(self.editor.document.model(), line.entity));
            let color = if group_selected {
                theme::ACCENT
            } else {
                theme::TEXT
            };
            let a = egui::pos2(rect.left() + a.x as f32, rect.top() + a.y as f32);
            let b = egui::pos2(rect.left() + b.x as f32, rect.top() + b.y as f32);
            let appearance = drawing.line_appearance(context, line).ok().flatten();
            let px_per_paper_mm =
                (camera.pixels_per_metre * context.scale_denominator / 1000.0) as f32;
            let mut phase_mm = 0.0;
            if let Err(error) = paint_plan_line(
                &painter,
                a,
                b,
                (!group_selected).then_some(appearance).flatten(),
                egui::Stroke::new(1.5, color),
                px_per_paper_mm,
                &mut phase_mm,
            ) {
                ui.colored_label(theme::ERROR, error.to_string());
            }
        }
        if context.annotation_crop.is_some()
            && let Ok(graphics) = drawing.native_annotation_graphics(context, camera.center)
        {
            let note_edit = self
                .plans
                .text_notes
                .draft
                .as_ref()
                .and_then(|d| d.editing_id());
            let tag_edit = self
                .plans
                .opening_tag_draft
                .as_ref()
                .and_then(|d| d.editing_id());
            let marks: Vec<_> = graphics
                .into_iter()
                .filter(|g| {
                    Some(g.entity) != note_edit
                        && Some(g.entity) != tag_edit
                        && self
                            .plans
                            .opening_tag_batch
                            .as_ref()
                            .is_none_or(|batch| !batch.replaced.contains(&g.entity))
                })
                .flat_map(|g| g.marks)
                .collect();
            let _ = paint_native_annotation_marks(&painter, rect, context, *camera, &marks);
        }
        for dimension in dimensions
            .iter()
            .filter(|_| context.annotation_crop.is_none())
        {
            if let Err(error) = paint_dimension_graphic(
                &painter,
                context,
                *camera,
                rect,
                size,
                dimension,
                self.selected == Some(dimension.entity),
            ) {
                ui.colored_label(theme::ERROR, error.to_string());
            }
        }
        for graphic in angular_dimensions
            .iter()
            .filter(|_| context.annotation_crop.is_none())
        {
            if let Err(error) = paint_angular_graphic(
                &painter,
                context,
                *camera,
                rect,
                graphic,
                self.selected == Some(graphic.entity),
            ) {
                ui.colored_label(theme::ERROR, error.to_string());
            }
        }
        for graphic in drawing
            .arc_length_dimensions(context)
            .unwrap_or_default()
            .iter()
            .filter(|_| context.annotation_crop.is_none())
        {
            let _ = arc_dimensions::paint(
                &painter,
                context,
                *camera,
                rect,
                graphic,
                self.selected == Some(graphic.entity),
            );
        }
        if let Some(draft) = &self.plans.dimension_draft {
            let anchors: Vec<_> = draft
                .first
                .iter()
                .chain(draft.second.iter())
                .chain(draft.additional.iter())
                .collect();
            for (index, anchor) in anchors.iter().enumerate() {
                if let Ok(screen) = camera.project(anchor.point, size) {
                    let pos = rect.min + egui::vec2(screen.x as f32, screen.y as f32);
                    painter.circle_filled(pos, 5.0, theme::ACCENT);
                    painter.text(
                        pos + egui::vec2(8.0, -8.0),
                        egui::Align2::LEFT_BOTTOM,
                        format!("{}", index + 1),
                        egui::FontId::proportional(12.0),
                        theme::TEXT,
                    );
                }
            }
            if anchors.len() >= 2
                && let Some(pointer) = response.hover_pos()
            {
                let screen = Point2::new(
                    f64::from(pointer.x - rect.left()),
                    f64::from(pointer.y - rect.top()),
                );
                if draft.layout == os_model::DimensionLayout::ArcLength {
                    if let Ok(params) = camera.unproject(screen, size).and_then(|placement| {
                        Self::arc_length_parameters(draft, self.editor.document.model(), placement)
                    }) && let Ok(graphic) = crate::plan::arc_length_graphic(
                        context,
                        Id::new(),
                        params.orphan_hint,
                        params.resolve_arc_length(self.editor.document.model()),
                    ) {
                        let _ =
                            arc_dimensions::paint(&painter, context, *camera, rect, &graphic, true);
                    }
                } else if draft.layout == os_model::DimensionLayout::Angular {
                    if let Ok(params) = camera.unproject(screen, size).and_then(|placement| {
                        Self::angular_parameters(draft, self.editor.document.model(), placement)
                    }) && let Ok(graphic) = crate::plan::angular_graphic(
                        context,
                        Id::new(),
                        params.orphan_hint,
                        params.resolve_angular(self.editor.document.model()),
                    ) {
                        let _ =
                            paint_angular_graphic(&painter, context, *camera, rect, &graphic, true);
                    }
                } else if let Ok(placement) = camera.unproject(screen, size) {
                    let length = anchors[0].point.distance(anchors[1].point);
                    let normal = Point2::new(
                        (anchors[0].point.y - anchors[1].point.y) / length,
                        (anchors[1].point.x - anchors[0].point.x) / length,
                    );
                    let offset = (placement.x - anchors[0].point.x) * normal.x
                        + (placement.y - anchors[0].point.y) * normal.y;
                    for i in 1..anchors.len() {
                        let first = if draft.layout == os_model::DimensionLayout::Chain {
                            anchors[i - 1]
                        } else {
                            anchors[0]
                        };
                        let spacing = if draft.layout == os_model::DimensionLayout::Baseline {
                            (if offset < 0.0 { -1.0 } else { 1.0 }) * (i - 1) as f64 * 0.25
                        } else {
                            0.0
                        };
                        let placement = Point2::new(
                            placement.x + normal.x * spacing,
                            placement.y + normal.y * spacing,
                        );
                        if let Some(mut preview) =
                            preview_dimension(first.point, anchors[i].point, placement, Id::new())
                        {
                            preview.shared_start_witness =
                                draft.layout == os_model::DimensionLayout::Chain && i > 1;
                            if let Err(error) = paint_dimension_graphic(
                                &painter, context, *camera, rect, size, &preview, true,
                            ) {
                                ui.colored_label(theme::ERROR, error.to_string());
                            }
                        }
                    }
                }
            }
        }
        if self.editor.document.model().views[&context.view_id]
            .parameters
            .kind
            != os_model::ViewKind::Drafting
            && items.is_empty()
            && grids.is_empty()
            && drawing
                .room_separation_lines(context)
                .is_ok_and(|lines| lines.is_empty())
            && provider_lines.is_empty()
            && floors.is_empty()
            && ceilings.is_empty()
            && columns.is_empty()
            && rooms.is_empty()
            && dimensions.is_empty()
            && angular_dimensions.is_empty()
            && drawing
                .arc_length_dimensions(context)
                .unwrap_or_default()
                .is_empty()
            && drawing.opening_tags(context).is_ok_and(|tags| {
                tags.iter()
                    .all(|tag| tag.bounds(context, *camera, size).ok().flatten().is_none())
            })
        {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "No visible plan geometry with these settings",
                egui::FontId::proportional(13.0),
                theme::MUTED,
            );
        }
        if show_handles {
            let stroke_width = |mode: WallEdit| {
                if active_handle == Some(mode) || hovered_handle == Some(mode) {
                    2.0
                } else {
                    1.0
                }
            };
            if let Some(wall) = visible_wall {
                for (mode, pos) in endpoint_handles(&wall.parameters, context, *camera, rect) {
                    match junctions::visible_availability(
                        &self.editor,
                        drawing,
                        context,
                        wall.id(),
                        mode,
                    ) {
                        Ok(true) => {
                            junctions::paint_grip(&painter, pos, theme::ACCENT, stroke_width(mode));
                            continue;
                        }
                        Err(error) => {
                            junctions::paint_grip(&painter, pos, theme::MUTED, stroke_width(mode));
                            if hovered_handle == Some(mode) {
                                painter.text(
                                    pos + egui::vec2(12.0, -12.0),
                                    egui::Align2::LEFT_BOTTOM,
                                    error.to_string(),
                                    egui::FontId::proportional(12.0),
                                    theme::MUTED,
                                );
                            }
                            continue;
                        }
                        Ok(false) => {}
                    }
                    painter.circle_filled(pos, ENDPOINT_RADIUS, theme::ACCENT);
                    painter.circle_stroke(
                        pos,
                        ENDPOINT_RADIUS,
                        egui::Stroke::new(stroke_width(mode), theme::ACCENT),
                    );
                }
                for (grip, pos) in &station_handles {
                    let available = junctions::visible_availability(
                        &self.editor,
                        drawing,
                        context,
                        wall.id(),
                        *grip,
                    );
                    let color = if available.is_ok() {
                        theme::ACCENT
                    } else {
                        theme::MUTED
                    };
                    let active = self
                        .plans
                        .junction_drag
                        .as_ref()
                        .is_some_and(|drag| drag.grip == *grip);
                    let hovered = hovered_station == Some(*grip);
                    junctions::paint_grip(
                        &painter,
                        *pos,
                        color,
                        if active || hovered { 2.0 } else { 1.0 },
                    );
                    if hovered && let Err(error) = available {
                        painter.text(
                            *pos + egui::vec2(12.0, -12.0),
                            egui::Align2::LEFT_BOTTOM,
                            error.to_string(),
                            egui::FontId::proportional(12.0),
                            theme::MUTED,
                        );
                    }
                }
            }
        }
        if show_floor_handles && let Some(floor) = visible_floor_item {
            let preview_floor = floor_vertex_preview
                .as_ref()
                .filter(|(id, _)| *id == floor.entity)
                .and_then(|(_, preview)| preview.as_ref().ok())
                .map(|(_, item)| item)
                .unwrap_or(floor);
            let active_vertex = self
                .plans
                .floor_vertex_drag
                .as_ref()
                .filter(|draft| draft.id == floor.entity)
                .map(|draft| (draft.ring_index, draft.vertex_index));
            for (ring_index, vertex_index, position) in
                floor_vertex_handles(preview_floor, context, *camera, rect)
            {
                let handle = (ring_index, vertex_index);
                let hovered =
                    hovered_floor_vertex == Some(handle) && self.plans.floor_vertex_drag.is_none();
                let color = if active_vertex == Some(handle) || hovered {
                    theme::ACCENT
                } else {
                    theme::TEXT
                };
                painter.circle_filled(position, FLOOR_VERTEX_RADIUS, theme::CANVAS);
                painter.circle_stroke(
                    position,
                    FLOOR_VERTEX_RADIUS,
                    egui::Stroke::new(1.75, color),
                );
                painter.circle_filled(position, 2.0, color);
            }
            if let Some((id, Err(error))) = &floor_vertex_preview
                && *id == floor.entity
                && let Some(draft) = self
                    .plans
                    .floor_vertex_drag
                    .as_ref()
                    .filter(|draft| draft.id == floor.entity)
                && let Some(origin) = (if draft.ring_index == 0 {
                    Some(floor.boundary.as_slice())
                } else {
                    floor.holes.get(draft.ring_index - 1).map(Vec::as_slice)
                })
                .and_then(|ring| ring.get(draft.vertex_index))
                .and_then(|point| camera.project(*point, size).ok())
            {
                let origin = rect.min + egui::vec2(origin.x as f32, origin.y as f32);
                if let Some(pointer) = ctx
                    .input(|input| input.pointer.interact_pos())
                    .filter(|pointer| rect.contains(*pointer))
                {
                    painter.line_segment([origin, pointer], egui::Stroke::new(2.0, theme::ERROR));
                    painter.circle_filled(pointer, 3.0, theme::ERROR);
                }
                painter.text(
                    rect.left_top() + egui::vec2(10.0, 10.0),
                    egui::Align2::LEFT_TOP,
                    error.to_string(),
                    egui::FontId::proportional(12.0),
                    theme::ERROR,
                );
            }
        }
        room_tags::paint(
            &painter,
            drawing.room_tags(context).unwrap_or_default(),
            room_proposals,
            self.plans.room_tag_draft.as_ref(),
            &self.editor,
            context,
            *camera,
            rect,
            self.selected,
            response.hover_pos(),
        );

        opening_tags::paint(
            &painter,
            drawing.opening_tags(context).unwrap_or_default(),
            self.plans.opening_tag_batch.as_ref(),
            self.plans.opening_tag_draft.as_ref(),
            &self.editor,
            context,
            *camera,
            rect,
            self.selected,
            response.hover_pos(),
        );
        callouts::paint(&painter, drawing, context, *camera, rect);
        text_notes::paint(
            &painter,
            drawing,
            &self.plans.text_notes,
            context,
            *camera,
            rect,
        );
        let camera = *camera;
        if demolition_input {
            if let Some(draft) = self.plans.demolition.as_mut() {
                let outcome = draft.input(
                    &self.editor,
                    drawing,
                    camera,
                    &response,
                    ctx,
                    &mut self.plans.demolition_claimed,
                );
                if let Some(result) = outcome {
                    self.finish_demolition(result);
                }
            }
            return;
        }
        if !pose_input && self.opening_pose_available() {
            let button = egui::Rect::from_min_size(
                rect.right_top() + egui::vec2(-166., 8.),
                egui::vec2(158., 24.),
            );
            // Interact and paint only: never expand the canvas parent's min_rect.
            let action = ui.interact(
                button,
                ui.id().with("opening_pose_action"),
                egui::Sense::click(),
            );
            action.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Adjust opening pose")
            });
            let visuals = ui.style().interact(&action);
            painter.rect(
                button,
                3.,
                visuals.bg_fill,
                visuals.bg_stroke,
                egui::StrokeKind::Inside,
            );
            painter.text(
                button.center(),
                egui::Align2::CENTER_CENTER,
                "Adjust opening pose",
                egui::FontId::proportional(12.),
                visuals.text_color(),
            );
            if action.clicked() {
                self.begin_opening_pose();
                return;
            }
        }
        if pose_input {
            self.finish_opening_pose(pose_frame, &painter, rect);
            self.finish_endpoint_input(ctx);
            return;
        }
        if note_input {
            detail_lines::paint(
                &painter,
                drawing,
                self.plans.detail_line_draft.as_ref(),
                &self.editor,
                context,
                camera,
                rect,
                self.selected,
            );
            if let Some(action) = note_action {
                self.finish_note_action(action);
            }
            return;
        }
        if self.plans.callouts.draft.is_some() || self.plans.callouts.claimed {
            self.callout_input(&response, &painter, camera, ctx);
            return;
        }
        if self.plans.section_callouts.draft.is_some() || self.plans.section_callouts.claimed {
            self.section_callout_input(&response, &painter, camera, ctx);
            return;
        }
        if self.plans.section_dimension.is_some() {
            self.section_dimension_input(&response, &painter, camera);
            return;
        }
        if self.plans.section_dimension_claimed {
            return;
        }
        if self
            .plans
            .dimension_draft
            .as_ref()
            .is_some_and(|d| !d.placing || d.repair.is_some())
            && let Some(pointer) = response.hover_pos()
            && let Ok(anchor) = self.dimension_anchor_at(drawing, context, camera, rect, pointer)
            && let Ok(screen) = camera.project(anchor.point, size)
        {
            let screen = rect.min + egui::vec2(screen.x as f32, screen.y as f32);
            painter.circle_stroke(screen, 7.0, egui::Stroke::new(2.0, theme::ACCENT));
            let label = match anchor.reference {
                DimensionReference::SectionWall { feature, .. } => {
                    format!("Wall {feature:?} (section)")
                }
                DimensionReference::SectionOpening { feature, .. } => {
                    format!("Opening {feature:?} (section)")
                }
                DimensionReference::ElevationWall { feature, .. } => format!("Wall {feature:?}"),
                DimensionReference::ElevationOpening { feature, .. } => {
                    format!("Opening {feature:?}")
                }
                DimensionReference::WallFace {
                    side, station_m, ..
                } => format!("Wall {side:?} face at {}", units.length(station_m)),
                DimensionReference::WallEndpoint { endpoint, .. } => format!("Wall {endpoint:?}"),
                DimensionReference::OpeningJamb { jamb, .. } => format!("Opening {jamb:?} jamb"),
            };
            painter.text(
                screen + egui::vec2(10.0, -10.0),
                egui::Align2::LEFT_BOTTOM,
                label,
                egui::FontId::proportional(12.0),
                theme::ACCENT,
            );
        }
        if self
            .plans
            .dimension_draft
            .as_ref()
            .is_some_and(|d| d.repair.is_some())
            && let Some(pointer) = response.hover_pos()
        {
            match self.dimension_repair_candidate(drawing, context, camera, rect, pointer) {
                Ok((id, parameters)) => {
                    let model = self.editor.document.model();
                    let unavailable = dimension_unavailable_anchors(&parameters, model);
                    if !unavailable.is_empty() {
                        if let Ok(anchor) =
                            self.dimension_anchor_at(drawing, context, camera, rect, pointer)
                            && let Ok(screen) = camera.project(anchor.point, size)
                        {
                            painter.circle_stroke(
                                rect.min + egui::vec2(screen.x as f32, screen.y as f32),
                                7.0,
                                egui::Stroke::new(2.0, theme::ACCENT),
                            );
                        }
                        let indices = unavailable
                            .iter()
                            .map(usize::to_string)
                            .collect::<Vec<_>>()
                            .join(", ");
                        painter.text(
                            rect.left_bottom() + egui::vec2(10.0, -10.0),
                            egui::Align2::LEFT_BOTTOM,
                            format!("Click to replace anchor · still unresolved: {indices}"),
                            egui::FontId::proportional(12.0),
                            theme::ACCENT,
                        );
                    } else if parameters.layout == os_model::DimensionLayout::ArcLength {
                        if let Ok(graphic) = crate::plan::arc_length_graphic(
                            context,
                            id,
                            parameters.orphan_hint,
                            parameters.resolve_arc_length(model),
                        ) {
                            let _ = arc_dimensions::paint(
                                &painter, context, camera, rect, &graphic, true,
                            );
                        }
                    } else if parameters.layout == os_model::DimensionLayout::Angular {
                        if let Ok(graphic) = crate::plan::angular_graphic(
                            context,
                            id,
                            parameters.orphan_hint,
                            parameters.resolve_angular(model),
                        ) {
                            let _ = paint_angular_graphic(
                                &painter, context, camera, rect, &graphic, true,
                            );
                        }
                    } else if let Ok(points) = parameters.resolve_points(model) {
                        let points: Result<Vec<_>> = points
                            .into_iter()
                            .map(|p| context.basis.world_to_plane(p))
                            .collect();
                        if let Ok(points) = points {
                            let length = points[0].distance(points[1]);
                            let normal = Point2::new(
                                (points[0].y - points[1].y) / length,
                                (points[1].x - points[0].x) / length,
                            );
                            for i in 1..points.len() {
                                let from = if parameters.layout == os_model::DimensionLayout::Chain
                                {
                                    i - 1
                                } else {
                                    0
                                };
                                let spacing =
                                    if parameters.layout == os_model::DimensionLayout::Baseline {
                                        (if parameters.offset_m < 0.0 { -1.0 } else { 1.0 })
                                            * (i - 1) as f64
                                            * parameters.baseline_spacing_m
                                    } else {
                                        0.0
                                    };
                                let offset = parameters.offset_m + spacing;
                                let placement = Point2::new(
                                    points[from].x + normal.x * offset,
                                    points[from].y + normal.y * offset,
                                );
                                if let Some(mut graphic) =
                                    preview_dimension(points[from], points[i], placement, id)
                                {
                                    graphic.shared_start_witness = parameters.layout
                                        == os_model::DimensionLayout::Chain
                                        && i > 1;
                                    let _ = paint_dimension_graphic(
                                        &painter, context, camera, rect, size, &graphic, true,
                                    );
                                }
                            }
                        }
                    }
                }
                Err(error) => {
                    painter.text(
                        rect.left_bottom() + egui::vec2(10.0, -10.0),
                        egui::Align2::LEFT_BOTTOM,
                        error.to_string(),
                        egui::FontId::proportional(12.0),
                        theme::ERROR,
                    );
                }
            }
        }
        let roof_target = self.plans.roof_draft.as_ref().and_then(|d| {
            response
                .hover_pos()
                .filter(|p| rect.contains(*p))
                .map(|pointer| {
                    floor_snap_target_excluding(
                        drawing,
                        context,
                        camera,
                        size,
                        Point2::new(
                            f64::from(pointer.x - rect.left()),
                            f64::from(pointer.y - rect.top()),
                        ),
                        self.plans.snaps,
                        Some(d.id),
                    )
                    .and_then(|point| context.basis.plane_to_world(point))
                })
        });
        if let Some(d) = &self.plans.roof_draft {
            let target = roof_target.as_ref().and_then(|r| r.as_ref().ok()).copied();
            if let Ok(preview) = roofs::preview(d, &self.editor, target) {
                stairs::paint(&painter, &preview, context, camera, rect);
            }
            roofs::paint_sketch(&painter, d, target, camera, rect);
        }
        let curtain_target = self.plans.curtain_draft.as_ref().and_then(|_| {
            response
                .hover_pos()
                .filter(|pointer| rect.contains(*pointer))
                .map(|pointer| {
                    curtains::target(drawing, context, camera, rect, pointer, self.plans.snaps)
                })
        });
        if let (Some(draft), Some(Ok(target))) = (&self.plans.curtain_draft, &curtain_target) {
            curtains::paint(draft, *target, &painter, camera, rect);
        }
        let stair_target = self.plans.stair_placement.as_ref().and_then(|draft| {
            response
                .hover_pos()
                .filter(|p| rect.contains(*p))
                .map(|pointer| {
                    stairs::target(
                        draft,
                        drawing,
                        context,
                        camera,
                        rect,
                        pointer,
                        self.plans.snaps,
                    )
                })
        });
        if let (Some(draft), Some(Ok(target))) = (&mut self.plans.stair_placement, &stair_target) {
            draft.parameters.end = *target;
            match stairs::preview(&self.editor, draft, *target) {
                Ok(Some(preview)) => stairs::paint(&painter, &preview, context, camera, rect),
                Ok(None) => {}
                Err(error) => {
                    painter.text(
                        rect.left_bottom() + egui::vec2(8.0, -8.0),
                        egui::Align2::LEFT_BOTTOM,
                        error.to_string(),
                        egui::FontId::proportional(12.0),
                        theme::ERROR,
                    );
                }
            }
            if let Ok(p) = context
                .basis
                .world_to_plane(*target)
                .and_then(|point| camera.project(point, size))
                && p.x.abs() < 1e8
                && p.y.abs() < 1e8
            {
                painter.circle_stroke(
                    rect.min + egui::vec2(p.x as f32, p.y as f32),
                    5.0,
                    egui::Stroke::new(1.5, theme::ACCENT),
                );
            }
        }
        let ramp_target = self.plans.ramp_placement.as_ref().and_then(|draft| {
            response
                .hover_pos()
                .filter(|pointer| rect.contains(*pointer))
                .map(|pointer| {
                    ramps::target(
                        draft,
                        drawing,
                        context,
                        camera,
                        rect,
                        pointer,
                        self.plans.snaps,
                    )
                })
        });
        if let (Some(draft), Some(Ok(target))) = (&self.plans.ramp_placement, &ramp_target) {
            match ramps::preview(&self.editor, draft, *target) {
                Ok(Some(preview)) => ramps::paint(&painter, &preview, context, camera, rect),
                Ok(None) => {}
                Err(error) => {
                    painter.text(
                        rect.left_bottom() + egui::vec2(8.0, -8.0),
                        egui::Align2::LEFT_BOTTOM,
                        error.to_string(),
                        egui::FontId::proportional(12.0),
                        theme::ERROR,
                    );
                }
            }
        }
        let column_preview = self.plans.column_placement.as_ref().and_then(|draft| {
            response
                .hover_pos()
                .filter(|p| rect.contains(*p))
                .map(|pointer| {
                    columns::preview(
                        &self.editor,
                        draft,
                        drawing,
                        context,
                        camera,
                        rect,
                        pointer,
                        self.plans.snaps,
                    )
                })
        });
        if let Some(Ok((_, footprint))) = &column_preview {
            columns::paint(&painter, footprint, camera, rect);
        }
        let casework_preview = self.plans.casework_placement.as_ref().and_then(|draft| {
            response
                .hover_pos()
                .filter(|p| rect.contains(*p))
                .map(|pointer| {
                    casework::preview(
                        &self.editor,
                        draft,
                        drawing,
                        context,
                        camera,
                        rect,
                        pointer,
                        self.plans.snaps,
                    )
                })
        });
        if let Some(Ok((_, _, footprint))) = &casework_preview {
            casework::paint(&painter, footprint, camera, rect);
        }
        if let Some(draft) = &self.plans.floor_hole_sketch
            && visible_floor_item.is_some_and(|floor| floor.entity == draft.id)
        {
            let mut points = draft.points.clone();
            if response.hovered()
                && let Some(pointer) = response.hover_pos()
            {
                let local = Point2::new(
                    f64::from(pointer.x - rect.left()),
                    f64::from(pointer.y - rect.top()),
                );
                if let Ok(target) = floor_snap_target_excluding(
                    drawing,
                    context,
                    camera,
                    size,
                    local,
                    self.plans.snaps,
                    Some(draft.id),
                ) {
                    let closes = points.len() >= 3
                        && points
                            .first()
                            .and_then(|first| camera.project(*first, size).ok())
                            .is_some_and(|first| {
                                first.distance(local) <= f64::from(ENDPOINT_HIT_RADIUS)
                            });
                    if !closes
                        && points
                            .last()
                            .is_none_or(|last| last.distance(target) > 1e-6)
                    {
                        points.push(target);
                    }
                }
            }
            let mut preview_draft = draft.clone();
            preview_draft.points = points.clone();
            if points.len() >= 3
                && let Ok((_, candidate)) = floor_hole_candidate(&preview_draft, drawing)
                && let Ok(mask) = os_geometry::floors::triangulate_floor(&points)
            {
                let screen = points
                    .iter()
                    .map(|point| camera.project(*point, size))
                    .collect::<Result<Vec<_>>>();
                if let Ok(screen) = screen {
                    for [a, b, c] in mask {
                        painter.add(egui::Shape::convex_polygon(
                            [a, b, c]
                                .map(|index| {
                                    let point = screen[index as usize];
                                    rect.min + egui::vec2(point.x as f32, point.y as f32)
                                })
                                .to_vec(),
                            theme::CANVAS,
                            egui::Stroke::NONE,
                        ));
                    }
                }
                if let Err(error) =
                    paint_floor_graphic(&painter, context, camera, rect, &candidate, true, None)
                {
                    ui.colored_label(theme::ERROR, error.to_string());
                }
            } else {
                let mut preview = draft.points.clone();
                if let Some(point) = points.last().copied()
                    && preview
                        .last()
                        .is_none_or(|last| last.distance(point) > 1e-6)
                {
                    preview.push(point);
                }
                for segment in preview.windows(2) {
                    if let (Ok(a), Ok(b)) = (
                        camera.project(segment[0], size),
                        camera.project(segment[1], size),
                    ) {
                        painter.line_segment(
                            [
                                rect.min + egui::vec2(a.x as f32, a.y as f32),
                                rect.min + egui::vec2(b.x as f32, b.y as f32),
                            ],
                            egui::Stroke::new(2.0, theme::ERROR),
                        );
                    }
                }
            }
        }
        if let Some(draft) = &self.plans.ceiling_draft {
            if draft.phase == ceilings::Phase::Ready
                && let Ok(preview) = ceilings::plan_item(draft.id, &draft.parameters, context)
                && let Err(error) =
                    paint_floor_graphic(&painter, context, camera, rect, &preview, true, None)
            {
                ui.colored_label(theme::ERROR, error.to_string());
            }
            if draft.sketching() {
                let mut points = draft
                    .points
                    .iter()
                    .map(|point| context.basis.world_to_plane(*point))
                    .collect::<Result<Vec<_>>>();
                if response.hovered()
                    && let Some(pointer) = response.hover_pos()
                {
                    let local = Point2::new(
                        f64::from(pointer.x - rect.left()),
                        f64::from(pointer.y - rect.top()),
                    );
                    let target = floor_snap_target_excluding(
                        drawing,
                        context,
                        camera,
                        size,
                        local,
                        self.plans.snaps,
                        Some(draft.id),
                    )
                    .ok()
                    .filter(|point| point_in_plan_crop(context, *point));
                    if let (Some(target), Ok(points)) = (target, &mut points) {
                        let closes = points.len() >= 3
                            && points
                                .first()
                                .and_then(|first| camera.project(*first, size).ok())
                                .is_some_and(|first| {
                                    first.distance(local) <= f64::from(ENDPOINT_HIT_RADIUS)
                                });
                        if closes {
                            if let Some(first) = points.first().copied() {
                                points.push(first);
                            }
                        } else if points
                            .last()
                            .is_none_or(|last| last.distance(target) > 1e-6)
                        {
                            points.push(target);
                        }
                    }
                }
                if let Ok(points) = points {
                    for segment in points.windows(2) {
                        if let (Ok(a), Ok(b)) = (
                            camera.project(segment[0], size),
                            camera.project(segment[1], size),
                        ) {
                            painter.line_segment(
                                [
                                    rect.min + egui::vec2(a.x as f32, a.y as f32),
                                    rect.min + egui::vec2(b.x as f32, b.y as f32),
                                ],
                                egui::Stroke::new(2.0, theme::ACCENT),
                            );
                        }
                    }
                }
            }
        }
        if let Some(draft) = &self.plans.floor_sketch {
            let mut boundary = draft
                .points
                .iter()
                .map(|point| context.basis.world_to_plane(*point))
                .collect::<Result<Vec<_>>>();
            let mut pointer_target = None;
            let mut pointer_screen = None;
            if response.hovered()
                && let Some(pointer) = response.hover_pos()
            {
                let local = Point2::new(
                    f64::from(pointer.x - rect.left()),
                    f64::from(pointer.y - rect.top()),
                );
                pointer_screen = Some(local);
                pointer_target =
                    floor_snap_target(drawing, context, camera, size, local, self.plans.snaps)
                        .ok()
                        .filter(|point| point_in_plan_crop(context, *point));
            }
            if let Ok(points) = &mut boundary {
                if let Some(target) = pointer_target {
                    let closes = points.len() >= 3
                        && points
                            .first()
                            .and_then(|first| camera.project(*first, size).ok())
                            .zip(pointer_screen)
                            .is_some_and(|(first, pointer)| {
                                first.distance(pointer) <= f64::from(ENDPOINT_HIT_RADIUS)
                            });
                    if !closes
                        && points
                            .last()
                            .is_none_or(|last| last.distance(target) > 1e-6)
                    {
                        points.push(target);
                    }
                }
                if points.len() >= 3
                    && let Ok(triangles) = os_geometry::floors::triangulate_floor(points)
                {
                    let vertices = points.clone();
                    let preview = PlanFloorItem {
                        entity: Id::new(),
                        role: os_geometry::plan::PlanRole::Projected,
                        area_m2: os_geometry::floors::signed_area(points).abs(),
                        boundary: points.clone(),
                        holes: vec![],
                        vertices,
                        triangles,
                    };
                    if let Err(error) =
                        paint_floor_graphic(&painter, context, camera, rect, &preview, true, None)
                    {
                        ui.colored_label(theme::ERROR, error.to_string());
                    }
                } else {
                    for segment in points.windows(2) {
                        if let (Ok(a), Ok(b)) = (
                            camera.project(segment[0], size),
                            camera.project(segment[1], size),
                        ) {
                            painter.line_segment(
                                [
                                    rect.min + egui::vec2(a.x as f32, a.y as f32),
                                    rect.min + egui::vec2(b.x as f32, b.y as f32),
                                ],
                                egui::Stroke::new(2.0, theme::ERROR),
                            );
                        }
                    }
                }
            }
        }
        let opening_preview = width_preview;
        if let Some(error) = &placement_error {
            painter.text(
                rect.left_top() + egui::vec2(8.0, 28.0),
                egui::Align2::LEFT_TOP,
                format!("Cannot place: {error}"),
                egui::FontId::proportional(12.0),
                theme::ERROR,
            );
        }
        if let Some(preview) = &opening_preview {
            let model = self.editor.document.model();
            if let Some(wall) = model.walls.get(&preview.host)
                && let Some(level) = model.levels.get(&wall.parameters.level)
            {
                match crate::opening_tools::plan_symbol(
                    Id::new(),
                    &preview.resolved,
                    &wall.parameters,
                    level.parameters.elevation,
                    context,
                ) {
                    Ok(lines) => {
                        let color = if preview.message.is_some() {
                            theme::ERROR
                        } else {
                            theme::ACCENT
                        };
                        if preview.message.is_none() && placement_error.is_none() {
                            let rows = crate::opening_tools::spacing::preview_dimensions(
                                &self.editor,
                                &preview.resolved,
                                &lines,
                                drawing,
                                context,
                                camera,
                                rect,
                            );
                            crate::opening_tools::spacing::paint_rows(&painter, &rows);
                        }
                        for line in lines {
                            if let (Ok(a), Ok(b)) = (
                                camera.project(line.start, size),
                                camera.project(line.end, size),
                            ) && [a.x, a.y, b.x, b.y].iter().all(|coordinate| {
                                coordinate.is_finite()
                                    && coordinate.abs() < f64::from(f32::MAX) / 2.0
                            }) {
                                painter.line_segment(
                                    [
                                        rect.min + egui::vec2(a.x as f32, a.y as f32),
                                        rect.min + egui::vec2(b.x as f32, b.y as f32),
                                    ],
                                    egui::Stroke::new(2.0, color),
                                );
                            }
                        }
                        let text = preview.message.as_deref().map_or_else(
                            || {
                                format!(
                                    "{:?} · {} wide · offset {}{}",
                                    preview.resolved.kind,
                                    if units == os_render::plan::LengthDisplay::Metres {
                                        format!("{:.2} m", preview.resolved.width)
                                    } else {
                                        units.length(preview.resolved.width)
                                    },
                                    units.length(preview.parameters.offset),
                                    if preview.clearance == Some(os_model::OpeningClearance::EQUAL)
                                    {
                                        " · EQ locked"
                                    } else if preview.clearance.is_some() {
                                        " · clearance locked"
                                    } else {
                                        ""
                                    }
                                )
                            },
                            |message| format!("Cannot place: {message}"),
                        );
                        painter.text(
                            rect.left_top() + egui::vec2(8.0, 8.0),
                            egui::Align2::LEFT_TOP,
                            text,
                            egui::FontId::proportional(12.0),
                            color,
                        );
                    }
                    Err(error) => {
                        ui.colored_label(theme::ERROR, error.to_string());
                    }
                }
            }
        }
        if let Some(draft) = &self.plans.opening_placement {
            draft.snap.paint(
                &painter,
                self.editor.document.model(),
                context,
                (camera, rect),
                first_reference.as_ref().ok().copied().flatten(),
                opening_preview.as_ref(),
            );
        }
        let section_preview_target = self
            .plans
            .section_placement
            .as_ref()
            .filter(|_| !cancelled && response.hovered())
            .and_then(|_| {
                let pointer = response.hover_pos()?;
                let local = Point2::new(
                    f64::from(pointer.x - rect.left()),
                    f64::from(pointer.y - rect.top()),
                );
                floor_snap_target(drawing, context, camera, size, local, self.plans.snaps)
                    .ok()
                    .filter(|point| point_in_plan_crop(context, *point))
                    .and_then(|point| context.basis.plane_to_world(point).ok())
            });
        if let Some(draft) = &self.plans.section_placement {
            let screen = |world: Point2| -> Result<egui::Pos2> {
                let plane = context.basis.world_to_plane(world)?;
                let point = camera.project(plane, size)?;
                os_core::ensure(
                    point.x.is_finite()
                        && point.y.is_finite()
                        && point.x.abs() < f64::from(f32::MAX) / 2.0
                        && point.y.abs() < f64::from(f32::MAX) / 2.0,
                    "section marker preview exceeds screen range",
                )?;
                Ok(rect.min + egui::vec2(point.x as f32, point.y as f32))
            };
            if let Some(settings) = draft.settings.filter(|s| s.validate().is_ok()) {
                let corners = if draft.editing.is_some() {
                    [
                        Point2::new(settings.min_station, settings.bottom_elevation),
                        Point2::new(settings.max_station, settings.bottom_elevation),
                        Point2::new(settings.max_station, settings.top_elevation),
                        Point2::new(settings.min_station, settings.top_elevation),
                    ]
                } else {
                    [
                        settings.world_point(settings.min_station, 0.),
                        settings.world_point(settings.max_station, 0.),
                        settings.world_point(settings.max_station, settings.far_depth),
                        settings.world_point(settings.min_station, settings.far_depth),
                    ]
                };
                for i in 0..4 {
                    if let (Ok(a), Ok(b)) = (screen(corners[i]), screen(corners[(i + 1) % 4])) {
                        painter.line_segment([a, b], egui::Stroke::new(1.5, theme::ACCENT));
                    }
                }
                if draft.editing.is_none() {
                    let mid = (settings.min_station + settings.max_station) * 0.5;
                    if let (Ok(a), Ok(b)) = (
                        screen(settings.world_point(mid, 0.)),
                        screen(settings.world_point(mid, settings.far_depth.min(1.))),
                    ) {
                        painter.arrow(a, b - a, egui::Stroke::new(2., theme::ACCENT));
                    }
                }
            } else if let Some(first) = draft.first {
                if let Ok(start) = screen(first) {
                    painter.circle_filled(start, 3.5, theme::ACCENT);
                    if let Some(end) = section_preview_target.and_then(|point| screen(point).ok()) {
                        let delta = end - start;
                        let length = delta.length();
                        if length > 8.0 {
                            painter
                                .line_segment([start, end], egui::Stroke::new(2.0, theme::ACCENT));
                            let direction = delta / length;
                            let perpendicular = egui::vec2(-direction.y, direction.x);
                            let base = end - direction * 12.0;
                            painter.line_segment(
                                [end, base + perpendicular * 5.0],
                                egui::Stroke::new(2.0, theme::ACCENT),
                            );
                            painter.line_segment(
                                [end, base - perpendicular * 5.0],
                                egui::Stroke::new(2.0, theme::ACCENT),
                            );
                        } else {
                            painter
                                .line_segment([start, end], egui::Stroke::new(2.0, theme::ERROR));
                        }
                    }
                }
            } else if let Some(target) = section_preview_target.and_then(|point| screen(point).ok())
            {
                painter.circle_stroke(target, 5.0, egui::Stroke::new(1.5, theme::ACCENT));
            }
        }
        self.plans
            .crop
            .paint(&self.editor, context, camera, &response, ctx, &painter);
        detail_lines::paint(
            &painter,
            drawing,
            self.plans.detail_line_draft.as_ref(),
            &self.editor,
            context,
            camera,
            rect,
            self.selected,
        );
        room_separation_lines::paint(
            &painter,
            drawing,
            self.plans.room_separation_line_draft.as_ref(),
            &self.editor,
            context,
            camera,
            rect,
            self.selected,
        );
        if allow_opening_move
            && self.plans.opening_move.is_none()
            && self.selected_ids.len() == 1
            && let Some(id) = self.selected
            && let Some(guide) =
                opening_align::locked_guide(self.editor.document.model(), drawing, context, id)
        {
            opening_align::paint(&guide, true, &painter, camera, rect);
        }
        crate::opening_tools::paint_move_grip(
            &self.editor,
            self.plans.opening_move.as_ref(),
            self.selected,
            drawing,
            context,
            camera,
            &response,
            &painter,
            allow_opening_move,
            opening_move_error.as_deref(),
        );
        crate::opening_tools::paint_flip_controls(ui, &painter, flip_controls);
        let spacing_commit = crate::opening_tools::spacing::paint(
            ui,
            &painter,
            &spacing_controls,
            &mut self.plans.opening_spacing,
        );
        self.plans.temporary.paint(&painter, rect);
        self.plans.area_selection.paint(&painter);
        self.plans.overlap_selection.paint(
            &painter,
            drawing,
            context,
            camera,
            self.editor.document.model(),
        );
        if transform_input {
            if column_move_input {
                self.column_move_frame(ctx, &response, &painter, camera);
            } else if wall_set_move_input {
                self.wall_set_move_frame(ctx, &response, &painter, camera);
            } else {
                self.wall_transform_frame(ctx, &response, &painter, camera);
            }
            self.finish_endpoint_input(ctx);
            return;
        }
        if self.plans.area_selection.claimed {
            if let Some(ids) = area_result {
                self.select_area(ids);
                ctx.request_repaint();
            }
            return;
        }
        if self.plans.floor_vertex_drag.is_some() {
            if ctx.input(|input| input.pointer.primary_released()) {
                let draft = self
                    .plans
                    .floor_vertex_drag
                    .take()
                    .expect("checked floor vertex drag");
                if draft.moved {
                    let result = (|| {
                        os_core::ensure(
                            draft.current(
                                &self.editor,
                                self.plans.active,
                                self.selected,
                                self.plans.drawing.as_ref(),
                            ),
                            "floor vertex edit context is stale",
                        )?;
                        let pointer = ctx
                            .input(|input| input.pointer.interact_pos())
                            .filter(|pointer| rect.contains(*pointer))
                            .ok_or_else(|| {
                                Error::Invalid(
                                    "Release the floor vertex inside the plan canvas".into(),
                                )
                            })?;
                        let (parameters, _) = floor_vertex_candidate(
                            &draft,
                            drawing,
                            camera,
                            rect,
                            pointer,
                            self.plans.snaps,
                        )?;
                        if parameters == draft.original {
                            return Ok(());
                        }
                        self.editor.command(
                            "Move floor boundary vertex",
                            Command::UpdateFloor {
                                id: draft.id,
                                parameters,
                            },
                        )
                    })();
                    self.report(result, "Floor boundary vertex moved.");
                }
                ctx.request_repaint();
            }
            self.finish_endpoint_input(ctx);
            return;
        }
        if assignment_input {
            if let Some(draft) = self.plans.opening_type_assignment.as_mut()
                && draft.picking_source
            {
                painter.text(
                    rect.left_top() + egui::vec2(12., 12.),
                    egui::Align2::LEFT_TOP,
                    draft.source_pick_prompt(),
                    egui::FontId::proportional(12.),
                    theme::ACCENT,
                );
                if response.contains_pointer() {
                    ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                }
                if !cancelled
                    && response.clicked()
                    && let Some(point) = rehost_pointer
                {
                    let result = draft.pick_source_type(&self.editor, drawing, camera, size, point);
                    self.report(result, "Source type selected. Review and apply the change.");
                    ctx.request_repaint();
                }
            }
            self.finish_endpoint_input(ctx);
            return;
        }
        if array_input {
            if let Some(draft) = &self.plans.opening_array {
                opening_array::paint(draft, self.editor.document.model(), &painter, camera, rect);
            }
            self.finish_endpoint_input(ctx);
            return;
        }
        if self.plans.opening_width_claimed {
            if ctx.input(|i| i.pointer.primary_released()) {
                let result = opening_preview
                    .ok_or_else(|| {
                        Error::Invalid("Draw a valid width on the same visible wall".into())
                    })
                    .and_then(|preview| self.commit_opening_placement(preview));
                if let Some(draft) = self.plans.opening_placement.as_mut() {
                    draft.width_drag = None;
                }
                if !cancelled {
                    self.report(
                        result.map(|_| ()),
                        "Opening placed · drag another width or Escape to finish.",
                    );
                }
            }
            self.finish_endpoint_input(ctx);
            return;
        }
        if self.plans.opening_flip_claimed {
            if opening_flip_release && let Some(draft) = self.plans.opening_flip.take() {
                let result = draft.commit(
                    &mut self.editor,
                    self.plans.active,
                    self.selected,
                    self.plans.drawing.as_ref(),
                );
                self.report(result, "Door handing updated.");
                ctx.request_repaint();
            }
            self.finish_endpoint_input(ctx);
            return;
        }
        if align_input {
            if let Some(draft) = &self.plans.opening_align {
                draft.paint_reference(&painter, camera, rect);
            }
            let error = align_preview.as_ref().and_then(|p| p.as_ref().err());
            if let Some(Ok(preview)) = &align_preview {
                opening_align::paint(
                    &preview.guide,
                    preview.lock.is_some(),
                    &painter,
                    camera,
                    rect,
                );
            }
            painter.text(
                rect.left_top() + egui::vec2(12., 12.),
                egui::Align2::LEFT_TOP,
                error.map_or_else(
                    || {
                        if self
                            .plans
                            .opening_align
                            .as_ref()
                            .is_some_and(|draft| draft.locked)
                        {
                            "Pick the reference to keep alignment locked".into()
                        } else {
                            "Pick a reference to align once · Escape cancels".into()
                        }
                    },
                    |e| format!("Cannot align: {e}"),
                ),
                egui::FontId::proportional(12.),
                if error.is_some() {
                    theme::ERROR
                } else {
                    theme::ACCENT
                },
            );
            if self.plans.opening_align_claimed
                && ctx.input(|i| i.pointer.primary_released())
                && rehost_pointer.is_none()
            {
                self.plans.opening_align = None;
            } else if !cancelled
                && response.clicked()
                && let Some(draft) = self.plans.opening_align.as_ref()
                && let Some(point) = rehost_pointer
            {
                let result = draft
                    .candidate(&self.editor, drawing, camera, size, point)
                    .and_then(|preview| {
                        let id = draft.id();
                        if let Some(lock) = preview.lock {
                            if self.editor.document.model().opening_clearances.get(&id)
                                == Some(&lock)
                            {
                                return Ok(());
                            }
                            return self.editor.command(
                                "Lock opening alignment",
                                Command::SetOpeningClearance {
                                    id,
                                    clearance: Some(lock),
                                },
                            );
                        }
                        if preview.parameters
                            == self.editor.document.model().openings[&id].parameters
                        {
                            return Ok(());
                        }
                        self.editor.command(
                            "Align opening",
                            Command::UpdateOpening {
                                id,
                                parameters: preview.parameters,
                            },
                        )
                    });
                if result.is_ok() {
                    self.plans.opening_align = None;
                }
                self.report(result, "Opening aligned.");
                ctx.request_repaint();
            }
            self.finish_endpoint_input(ctx);
            return;
        }
        if rehost_input {
            let error = rehost_preview.as_ref().and_then(|p| p.as_ref().err());
            painter.text(
                rect.left_top() + egui::vec2(12.0, 12.0),
                egui::Align2::LEFT_TOP,
                error.map_or_else(
                    || "Rehost: choose a new wall; click to place; Escape cancels".into(),
                    |e| format!("Cannot rehost: {e}"),
                ),
                egui::FontId::proportional(12.0),
                if error.is_some() {
                    theme::ERROR
                } else {
                    theme::ACCENT
                },
            );
            if self.plans.opening_rehost_claimed
                && ctx.input(|i| i.pointer.primary_released())
                && rehost_pointer.is_none()
            {
                self.plans.opening_rehost = None;
            } else if !cancelled
                && response.clicked()
                && let Some(draft) = self.plans.opening_rehost.as_ref()
                && let Some(point) = rehost_pointer
            {
                // Recompute at click: no last-valid hover candidate may be committed.
                let result = draft
                    .candidate(&self.editor, drawing, camera, size, point)
                    .and_then(|(parameters, _)| {
                        os_core::ensure(
                            draft.current(
                                &self.editor,
                                self.plans.active,
                                self.selected,
                                self.plans.drawing.as_ref(),
                            ),
                            "Opening rehost is stale",
                        )?;
                        self.editor.command(
                            "Rehost opening",
                            Command::UpdateOpening {
                                id: draft.id,
                                parameters,
                            },
                        )
                    });
                if result.is_ok() {
                    self.plans.opening_rehost = None;
                }
                self.report(result, "Opening rehosted.");
                ctx.request_repaint();
            }
            self.finish_endpoint_input(ctx);
            return;
        }
        if spacing_input {
            if spacing_commit && let Some(draft) = self.plans.opening_spacing.as_ref() {
                let result = draft.commit(
                    &mut self.editor,
                    self.plans.active,
                    self.selected,
                    Some(drawing),
                );
                match result {
                    Ok(()) => {
                        self.plans.opening_spacing = None;
                        self.status = "Opening spacing updated.".into();
                        self.status_error = false;
                    }
                    Err(error) => {
                        self.plans.opening_spacing.as_mut().unwrap().error =
                            Some(error.to_string());
                    }
                }
                ctx.request_repaint();
            }
            self.finish_endpoint_input(ctx);
            return;
        }
        if opening_move_input {
            if opening_move_release && let Some(draft) = self.plans.opening_move.take() {
                let result = draft.commit(
                    &mut self.editor,
                    self.plans.active,
                    self.selected,
                    self.plans.drawing.as_ref(),
                );
                self.report(result, "Opening move finished.");
                ctx.request_repaint();
            }
            self.finish_endpoint_input(ctx);
            return;
        }
        if curtain_input {
            if !cancelled && response.clicked() && self.plans.curtain_draft.is_some() {
                match curtain_target {
                    Some(Ok(target)) => {
                        let result = self.curtain_click(target);
                        self.report(result, "Curtain · endpoint accepted.");
                    }
                    Some(Err(error)) => self.report(Err(error), ""),
                    None => {}
                }
            }
            self.finish_endpoint_input(ctx);
            return;
        }
        if stair_input {
            if !cancelled && response.clicked() && self.plans.stair_placement.is_some() {
                match stair_target {
                    Some(Ok(target)) => self.stair_click(target),
                    Some(Err(error)) => self.report(Err(error), ""),
                    None => {}
                }
            }
            self.finish_endpoint_input(ctx);
            return;
        }
        if ramp_input {
            if !cancelled && response.clicked() && self.plans.ramp_placement.is_some() {
                match ramp_target {
                    Some(Ok(target)) => self.ramp_click(target),
                    Some(Err(error)) => self.report(Err(error), ""),
                    None => {}
                }
            }
            self.finish_endpoint_input(ctx);
            return;
        }
        if roof_input {
            if !cancelled && response.clicked() {
                match roof_target {
                    Some(Ok(target)) => self.roof_click(target),
                    Some(Err(error)) => self.report(Err(error), ""),
                    None => {}
                }
            }
            self.finish_endpoint_input(ctx);
            return;
        }
        if ceiling_sketching {
            if !cancelled
                && response.clicked()
                && let Some(pointer) = response.interact_pointer_pos()
            {
                let local = Point2::new(
                    f64::from(pointer.x - rect.left()),
                    f64::from(pointer.y - rect.top()),
                );
                let draft = self
                    .plans
                    .ceiling_draft
                    .as_ref()
                    .expect("checked ceiling sketch");
                let target = floor_snap_target_excluding(
                    drawing,
                    context,
                    camera,
                    size,
                    local,
                    self.plans.snaps,
                    Some(draft.id),
                )
                .and_then(|point| {
                    os_core::ensure(
                        point_in_plan_crop(context, point),
                        "Ceiling vertex is outside the plan crop",
                    )?;
                    Ok(point)
                });
                match target {
                    Ok(point) => {
                        let closes = draft.points.len() >= 3
                            && draft
                                .points
                                .first()
                                .and_then(|first| context.basis.world_to_plane(*first).ok())
                                .and_then(|first| camera.project(first, size).ok())
                                .is_some_and(|first| {
                                    first.distance(local) <= f64::from(ENDPOINT_HIT_RADIUS)
                                });
                        if closes {
                            self.finish_ceiling_loop();
                        } else {
                            self.ceiling_click(point);
                        }
                        ctx.request_repaint();
                    }
                    Err(error) => self.report(Err(error), ""),
                }
            }
            self.finish_endpoint_input(ctx);
            return;
        }
        if placement_input {
            if !cancelled && response.clicked() && self.plans.column_placement.is_some() {
                match column_preview {
                    Some(Ok((parameters, _))) => self.commit_column(parameters),
                    Some(Err(error)) => self.report(Err(error), ""),
                    None => {}
                }
            }
            if !cancelled && response.clicked() && self.plans.casework_placement.is_some() {
                match casework_preview {
                    Some(Ok((parameters, _, _))) => self.commit_casework(parameters),
                    Some(Err(error)) => self.report(Err(error), ""),
                    None => {}
                }
            }
            self.finish_endpoint_input(ctx);
            return;
        }
        if tag_input {
            if let Some(action) = separator_action {
                self.finish_room_separation_line_action(action);
            }
            if let Some(action) = detail_action {
                self.finish_detail_line_action(action);
            }
            if let Some(crop) = crop_action {
                let view = self.editor.document.model().views[&id].parameters.clone();
                let mut settings = view.plan.expect("plan crop");
                if self.plans.crop.annotation {
                    settings.annotation_crop = Some(crop);
                } else {
                    settings.crop = Some(crop);
                }
                let result = self.editor.update_floor_plan(
                    id,
                    &view.name,
                    view.level.expect("plan level"),
                    settings,
                );
                self.report(result, "Plan crop updated.");
            }
            if let Some(action) = opening_tag_action {
                self.finish_opening_tag_action(action);
            }
            if let Some(action) = room_tag_action {
                self.finish_room_tag_action(action);
            }
            self.finish_endpoint_input(ctx);
            return;
        }
        if let Some((grip, origin)) = new_handle {
            let selected = self.selected.expect("visible selected wall");
            match junctions::availability(&self.editor, selected, grip) {
                Ok(true) => {
                    match junctions::JunctionDrag::begin(
                        &self.editor,
                        self.plans.drawing.as_ref().expect("checked drawing"),
                        context,
                        selected,
                        grip,
                        origin,
                    ) {
                        Ok(draft) => self.plans.junction_drag = Some(draft),
                        Err(error) => self.report(Err(error), ""),
                    }
                }
                Ok(false) => {
                    if let junctions::Grip::Endpoint(mode) = grip {
                        self.begin_plan_wall_edit(id, selected, mode);
                    }
                }
                Err(error) => self.report(Err(error), ""),
            }
            if self.wall_gesture.is_some()
                && let junctions::Grip::Endpoint(mode) = grip
            {
                self.plans.endpoint_drag = Some(EndpointDrag {
                    mode,
                    origin,
                    moved: false,
                });
            }
        }
        let pointer = ctx.input(|i| i.pointer.interact_pos());
        if self.plans.junction_drag.is_some() {
            let valid_pointer =
                pointer.filter(|p| rect.contains(*p) && response.contains_pointer());
            if cancelled
                || valid_pointer.is_none()
                || ctx.input(|i| !i.pointer.primary_down() && !i.pointer.primary_released())
            {
                self.plans.junction_drag = None;
            } else if let Some(pointer) = valid_pointer {
                let draft = self.plans.junction_drag.as_mut().expect("active junction");
                draft.update(ctx, pointer);
                let release = draft.moved() && ctx.input(|i| i.pointer.primary_released());
                let preview = draft.preview(
                    self.plans.drawing.as_ref().expect("checked drawing"),
                    camera,
                    rect,
                    pointer,
                    self.plans.snaps,
                    &painter,
                );
                if let Err(error) = &preview {
                    painter.text(
                        rect.left_top() + egui::vec2(8.0, 8.0),
                        egui::Align2::LEFT_TOP,
                        error.to_string(),
                        egui::FontId::proportional(12.0),
                        theme::ERROR,
                    );
                }
                if release {
                    let (label, message) = draft.commit_messages();
                    let result = preview
                        .and_then(|commands| self.editor.document.execute(label, commands))
                        .and_then(|()| self.editor.regenerate());
                    self.plans.junction_drag = None;
                    if result.is_ok() {
                        self.select(self.selected);
                    }
                    self.report(result, message);
                }
            }
            self.finish_endpoint_input(ctx);
            return;
        }
        if let Some(drag) = &mut self.plans.endpoint_drag {
            // A stationary long press is still a click-without-drag.
            drag.moved |= pointer.is_some_and(|p| {
                p.distance(drag.origin) > ctx.options(|o| o.input_options.max_click_dist)
            });
        }
        let endpoint_release = self
            .plans
            .endpoint_drag
            .as_ref()
            .is_some_and(|drag| drag.moved)
            && ctx.input(|i| i.pointer.primary_released());
        let pointer = if self.plans.endpoint_drag.is_some() {
            pointer.filter(|p| rect.contains(*p) && response.contains_pointer())
        } else {
            response.hover_pos().filter(|_| response.hovered())
        };
        // Beginning an edit mutates UI state; reacquire the same checked drawing
        // for the shared snap/preview path after that borrow has ended.
        let drawing = self.plans.drawing.as_ref().expect("checked drawing");
        #[cfg(feature = "external-plugins")]
        let drawing = self
            .plans
            .providers
            .drawing(&self.editor, id)
            .unwrap_or(drawing);
        if let Some(gesture) = &self.wall_gesture
            && !cancelled
        {
            let project_chain = |point| {
                let p = camera
                    .project(context.basis.world_to_plane(point).ok()?, size)
                    .ok()?;
                (p.x.abs() < 1e8 && p.y.abs() < 1e8)
                    .then(|| rect.min + egui::vec2(p.x as f32, p.y as f32))
            };
            for side in gesture.chain_sides() {
                if let (Some(a), Some(b)) = (project_chain(side.start()), project_chain(side.end()))
                {
                    painter.line_segment([a, b], egui::Stroke::new(2., theme::ACCENT));
                    painter.circle_filled(a, 3., theme::ACCENT);
                    painter.circle_filled(b, 3., theme::ACCENT);
                }
            }
        }
        if let Some(gesture) = self.wall_gesture.as_mut()
            && !cancelled
            && !gesture.chain_closed()
            && !gesture.waiting_for_coordinates()
            && let Some(pointer) =
                pointer.or_else(|| gesture.uses_coordinates().then(|| rect.center()))
        {
            gesture.wall_snap_input(ctx, &painter, &response);
            let screen = Point2::new(
                f64::from(pointer.x - rect.left()),
                f64::from(pointer.y - rect.top()),
            );
            let query = gesture.next_snap.options(self.plans.snaps).point_query(
                camera,
                size,
                screen,
                gesture.start,
                gesture.snap_exclusion(),
            );
            let coordinate = gesture
                .uses_coordinates()
                .then(|| gesture.coordinate_point());
            let world = coordinate
                .as_ref()
                .and_then(|r| r.as_ref().ok())
                .map(|(_, w)| *w);
            let mut chain_guide = None;
            let target = if let Some(coordinate) = coordinate {
                coordinate.map(|(plane, _)| (plane, None))
            } else if gesture.is_trim_extend() {
                (|| {
                    let pointer_plane = camera.unproject(screen, size)?;
                    let source = gesture.source_id().ok_or_else(|| {
                        Error::Invalid("Trim/Extend has no selected source wall".into())
                    })?;
                    let model = self.editor.document.model();
                    let boundary =
                        trim_extend_reference_wall(drawing, context, pointer_plane, source, model)?;
                    let point = gesture.trim_extend_point(&model.walls[&boundary].parameters)?;
                    Ok((point, None))
                })()
            } else {
                let acquired = if gesture.has_exact_destination() {
                    Ok(None)
                } else {
                    drawing
                        .snap(context, query)
                        .and_then(|result| result.candidate(context, query))
                };
                acquired.and_then(|candidate| {
                    os_core::ensure(
                        candidate.is_some() || !gesture.next_snap.needs_target(),
                        "Move within 12 pixels of the requested snap or press SS to reset",
                    )?;
                    let point = if let Some(hit) = candidate {
                        hit.point
                    } else {
                        camera.unproject(screen, size)?
                    };
                    if gesture.chain.is_some() {
                        let target = gesture.chain_target(point)?;
                        let aligned = target.distance(point) <= 1e-9;
                        os_core::ensure(
                            aligned || !gesture.next_snap.needs_target(),
                            "Snap must lie on the chain axis",
                        )?;
                        // The first draft corner is absent from the document snap index.
                        // Align the last turn to it without overriding an explicit snap.
                        let sides = gesture.chain_sides();
                        if sides.len() >= 2
                            && gesture.next_snap == crate::plan_gesture::NextWallSnap::Session
                            && self.plans.snaps.enabled
                            && self.plans.snaps.endpoints
                            && (candidate.is_none() || !aligned)
                        {
                            let first = context.basis.world_to_plane(sides[0].start())?;
                            let turn = gesture.chain_target(first)?;
                            if camera
                                .project(turn, size)?
                                .distance(camera.project(target, size)?)
                                <= query.query.radius_pixels
                                && gesture.start.is_some_and(|p| p.distance(turn) > 1e-9)
                            {
                                chain_guide = Some(first);
                                return Ok((turn, None));
                            }
                        }
                        Ok((target, candidate.filter(|_| aligned)))
                    } else {
                        Ok((point, candidate))
                    }
                })
            };
            match target {
                Ok((point, candidate)) => {
                    let project = |point: Point2| -> Result<egui::Pos2> {
                        let p = camera.project(point, size)?;
                        os_core::ensure(
                            p.x.abs() < 1e8 && p.y.abs() < 1e8,
                            "Preview exceeds screen range",
                        )?;
                        Ok(egui::pos2(
                            rect.left() + p.x as f32,
                            rect.top() + p.y as f32,
                        ))
                    };
                    if let Some(first) = chain_guide
                        && let (Ok(a), Ok(b)) = (project(first), project(point))
                    {
                        painter.line_segment([a, b], egui::Stroke::new(1., theme::MUTED));
                        painter.circle_stroke(b, 5., egui::Stroke::new(1.5, theme::ACCENT));
                        painter.text(
                            b + egui::vec2(8., -8.),
                            egui::Align2::LEFT_BOTTOM,
                            "Align to start",
                            egui::FontId::proportional(12.),
                            theme::TEXT,
                        );
                    }
                    let exact = gesture.uses_coordinates()
                        || gesture.start.is_some()
                            && (!gesture.length.trim().is_empty()
                                || !gesture.angle_degrees.trim().is_empty());
                    if gesture.uses_coordinates()
                        && let Ok(pos) = project(point)
                    {
                        painter.circle_stroke(pos, 5., egui::Stroke::new(1.5, theme::ACCENT));
                    }
                    if !exact
                        && let Some(hit) = candidate
                        && let Ok(pos) = project(hit.point)
                    {
                        painter.circle_stroke(pos, 5.0, egui::Stroke::new(1.5_f32, theme::ACCENT));
                        painter.text(
                            pos + egui::vec2(9.0, -9.0),
                            egui::Align2::LEFT_BOTTOM,
                            format!("{:?}", hit.kind),
                            egui::FontId::proportional(12.0),
                            theme::TEXT,
                        );
                    }
                    let preview = if gesture.start.is_some()
                        && (!gesture.arc || gesture.arc_bulge.is_some())
                    {
                        Some(gesture.parameters(point).and_then(|parameters| {
                            let parameters = if gesture.chain.is_some() {
                                gesture.check_chain_side(parameters)?
                            } else {
                                parameters
                            };
                            let opening_lines = if matches!(
                                gesture.edit_mode(),
                                Some(
                                    crate::plan_gesture::WallEdit::ResizeStart
                                        | crate::plan_gesture::WallEdit::ResizeEnd
                                )
                            ) {
                                gesture.source_id().map_or(Ok(Vec::new()), |source| {
                                    crate::opening_tools::endpoint_resize_preview(
                                        self.editor.document.model(),
                                        source,
                                        &parameters,
                                        context,
                                    )
                                })?
                            } else {
                                Vec::new()
                            };
                            let spans = if gesture.rectangle {
                                let sides = gesture.rectangle_sides(&parameters)?;
                                Some((sides[0].length(), sides[1].length()))
                            } else {
                                None
                            };
                            Ok((parameters, opening_lines, spans))
                        }))
                    } else {
                        None
                    };
                    if let Some(Ok((parameters, opening_lines, spans))) = &preview {
                        if let (Ok(a), Ok(b)) = (
                            context
                                .basis
                                .world_to_plane(parameters.start())
                                .and_then(project),
                            context
                                .basis
                                .world_to_plane(parameters.end())
                                .and_then(project),
                        ) {
                            if let Some((width, height)) = spans {
                                let bounds = egui::Rect::from_two_pos(a, b);
                                painter.rect_stroke(
                                    bounds,
                                    0,
                                    egui::Stroke::new(2., theme::ACCENT),
                                    egui::StrokeKind::Middle,
                                );
                                painter.text(
                                    bounds.center(),
                                    egui::Align2::CENTER_CENTER,
                                    units.pair(*width, *height),
                                    egui::FontId::proportional(13.),
                                    theme::ACCENT,
                                );
                            } else if parameters.path.is_straight() {
                                painter.line_segment(
                                    [a, b],
                                    egui::Stroke::new(2.0_f32, theme::ACCENT),
                                );
                            } else if let Ok(count) =
                                parameters.path.display_segments(parameters.thickness / 2.0)
                            {
                                let points = (0..=count)
                                    .map(|i| {
                                        context
                                            .basis
                                            .world_to_plane(parameters.path.point(
                                                parameters.length() * i as f64 / count as f64,
                                            ))
                                            .and_then(project)
                                    })
                                    .collect::<Result<Vec<_>>>();
                                if let Ok(points) = points {
                                    painter.add(egui::Shape::line(
                                        points,
                                        egui::Stroke::new(2.0, theme::ACCENT),
                                    ));
                                }
                            }
                            for line in opening_lines {
                                if self
                                    .plans
                                    .temporary
                                    .mask
                                    .as_ref()
                                    .is_some_and(|m| !m.allows(line.entity))
                                {
                                    continue;
                                }
                                if let (Ok(a), Ok(b)) = (project(line.start), project(line.end))
                                    && a.distance(b) > 0.01
                                {
                                    painter.line_segment(
                                        [a, b],
                                        egui::Stroke::new(1.5_f32, theme::ACCENT),
                                    );
                                }
                            }
                            if spans.is_none()
                                && gesture.offset_measurement(parameters).is_none()
                                && gesture.edit_mode() != Some(crate::plan_gesture::WallEdit::Move)
                            {
                                painter.text(
                                    a.lerp(b, 0.5) + egui::vec2(0., 8.),
                                    egui::Align2::CENTER_TOP,
                                    units.length(parameters.length()),
                                    egui::FontId::proportional(12.),
                                    theme::ACCENT,
                                );
                            }
                            if let Some(distance) = gesture.offset_measurement(parameters) {
                                painter.text(
                                    a + egui::vec2(9.0, -9.0),
                                    egui::Align2::LEFT_BOTTOM,
                                    format!("Offset {}", units.signed(distance)),
                                    egui::FontId::proportional(12.0),
                                    theme::TEXT,
                                );
                            }
                            if exact {
                                painter.text(
                                    (if gesture.edit_mode()
                                        == Some(crate::plan_gesture::WallEdit::ResizeStart)
                                    {
                                        a
                                    } else {
                                        b
                                    }) + egui::vec2(9.0, -9.0),
                                    egui::Align2::LEFT_BOTTOM,
                                    "Exact input",
                                    egui::FontId::proportional(12.0),
                                    theme::TEXT,
                                );
                            }
                        }
                    } else if let Some(Err(error)) = &preview {
                        let waiting = !gesture.uses_coordinates()
                            && gesture.length.trim().is_empty()
                            && gesture.angle_degrees.trim().is_empty()
                            && gesture
                                .start
                                .is_some_and(|start| start.distance(point) <= 1e-9);
                        painter.text(
                            rect.left_top() + egui::vec2(8.0, 8.0),
                            egui::Align2::LEFT_TOP,
                            if waiting {
                                "Choose the other endpoint or enter exact dimensions".into()
                            } else {
                                error.to_string()
                            },
                            egui::FontId::proportional(12.0),
                            if waiting { theme::MUTED } else { theme::ERROR },
                        );
                    }
                    if endpoint_release
                        || gesture.coordinate_submit()
                        || (!self.plans.endpoint_pointer_claimed && response.clicked())
                    {
                        gesture.clear_next_snap();
                        if gesture.start.is_none() || (gesture.arc && gesture.arc_bulge.is_none()) {
                            gesture.accept_wall_anchor(point, world);
                        } else if gesture.chain.is_some() {
                            if let Some(Ok((side, _, _))) = preview
                                && let Err(error) = gesture.add_chain_side(side)
                            {
                                self.report(Err(error), "");
                            }
                        } else if !(gesture.uses_coordinates() || gesture.rectangle)
                            || !matches!(preview, Some(Err(_)))
                        {
                            self.commit_plan_wall(point);
                        }
                        ctx.request_repaint();
                    }
                }
                Err(error) => {
                    painter.text(
                        rect.left_top() + egui::vec2(8.0, 8.0),
                        egui::Align2::LEFT_TOP,
                        error.to_string(),
                        egui::FontId::proportional(12.0),
                        theme::ERROR,
                    );
                }
            }
        } else if self.plans.section_placement.is_some()
            && self.wall_gesture.is_none()
            && !self.plans.endpoint_pointer_claimed
            && !cancelled
            && response.clicked()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let local = Point2::new(
                f64::from(pointer.x - rect.left()),
                f64::from(pointer.y - rect.top()),
            );
            let target = floor_snap_target(drawing, context, camera, size, local, self.plans.snaps)
                .and_then(|point| {
                    os_core::ensure(
                        point_in_plan_crop(context, point),
                        "Section marker is outside the plan crop",
                    )?;
                    context.basis.plane_to_world(point)
                });
            match target {
                Ok(point) => {
                    let first = self
                        .plans
                        .section_placement
                        .as_ref()
                        .expect("checked section placement")
                        .first;
                    if let Some(first) = first {
                        let draft = self.plans.section_placement.as_mut().unwrap();
                        if draft.settings.is_none() {
                            let mut settings =
                                draft.marker_settings(self.editor.document.model(), first, point);
                            settings.mode = os_model::SectionDisplayMode::CutAndProjection;
                            match settings.validate() {
                                Ok(()) => {
                                    draft.settings = Some(settings);
                                    self.status = "Review section direction, depth, crop and scale; Apply section creates the view.".into();
                                }
                                Err(error) => self.report(Err(error), ""),
                            }
                        }
                    } else if self.plans.section_placement.as_mut().is_some_and(|draft| {
                        draft.first = Some(point);
                        true
                    }) {
                        self.status = "Section marker · click the second point".into();
                        self.status_error = false;
                    }
                    ctx.request_repaint();
                }
                Err(error) => self.report(Err(error), ""),
            }
        } else if self.plans.floor_hole_sketch.is_some()
            && self.wall_gesture.is_none()
            && !self.plans.endpoint_pointer_claimed
            && !cancelled
            && response.clicked()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let local = Point2::new(
                f64::from(pointer.x - rect.left()),
                f64::from(pointer.y - rect.top()),
            );
            let draft = self
                .plans
                .floor_hole_sketch
                .as_ref()
                .expect("checked slab opening sketch");
            let target = floor_snap_target_excluding(
                drawing,
                context,
                camera,
                size,
                local,
                self.plans.snaps,
                Some(draft.id),
            )
            .and_then(|point| {
                os_core::ensure(
                    point_in_plan_crop(context, point),
                    "Slab opening vertex is outside the plan crop",
                )?;
                Ok(point)
            });
            match target {
                Ok(point) => {
                    let closes = draft.points.len() >= 3
                        && draft
                            .points
                            .first()
                            .and_then(|first| camera.project(*first, size).ok())
                            .is_some_and(|first| {
                                first.distance(local) <= f64::from(ENDPOINT_HIT_RADIUS)
                            });
                    if closes {
                        self.finish_floor_hole_sketch();
                    } else if draft.points.len() >= 256
                        || draft.original.holes.len() >= 16
                        || draft.original.boundary.len()
                            + draft.original.holes.iter().map(Vec::len).sum::<usize>()
                            + draft.points.len()
                            >= 1024
                    {
                        self.report(
                            Err(Error::Invalid(
                                "slab openings are limited to 16 loops and 1024 total vertices"
                                    .into(),
                            )),
                            "",
                        );
                    } else {
                        let last = draft.points.last().copied();
                        match last.is_some_and(|last| last.distance(point) <= 1e-6) {
                            true => self.report(
                                Err(Error::Invalid(
                                    "slab opening vertices must be distinct".into(),
                                )),
                                "",
                            ),
                            false => {
                                self.plans
                                    .floor_hole_sketch
                                    .as_mut()
                                    .expect("checked slab opening sketch")
                                    .points
                                    .push(point);
                                self.status_error = false;
                            }
                        }
                    }
                    ctx.request_repaint();
                }
                Err(error) => self.report(Err(error), ""),
            }
        } else if self.plans.floor_sketch.is_some()
            && self.wall_gesture.is_none()
            && !self.plans.endpoint_pointer_claimed
            && !cancelled
            && response.clicked()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let local = Point2::new(
                f64::from(pointer.x - rect.left()),
                f64::from(pointer.y - rect.top()),
            );
            let draft = self
                .plans
                .floor_sketch
                .as_ref()
                .expect("checked floor sketch");
            let target = floor_snap_target(drawing, context, camera, size, local, self.plans.snaps)
                .and_then(|point| {
                    os_core::ensure(
                        point_in_plan_crop(context, point),
                        "Floor vertex is outside the plan crop",
                    )?;
                    Ok(point)
                });
            match target {
                Ok(point) => {
                    let closes = draft.points.len() >= 3
                        && draft
                            .points
                            .first()
                            .and_then(|first| context.basis.world_to_plane(*first).ok())
                            .and_then(|first| camera.project(first, size).ok())
                            .is_some_and(|first| {
                                first.distance(local) <= f64::from(ENDPOINT_HIT_RADIUS)
                            });
                    if closes {
                        self.finish_floor_sketch();
                    } else {
                        match context.basis.plane_to_world(point) {
                            Ok(world) => {
                                let draft = self.plans.floor_sketch.as_mut().unwrap();
                                if draft.points.len() >= 256 {
                                    self.report(
                                        Err(Error::Invalid(
                                            "floor boundary is limited to 256 vertices".into(),
                                        )),
                                        "",
                                    );
                                } else if draft
                                    .points
                                    .last()
                                    .is_some_and(|last| last.distance(world) <= 1e-6)
                                {
                                    self.report(
                                        Err(Error::Invalid(
                                            "floor boundary vertices must be distinct".into(),
                                        )),
                                        "",
                                    );
                                } else {
                                    draft.points.push(world);
                                }
                            }
                            Err(error) => self.report(Err(error), ""),
                        }
                    }
                    ctx.request_repaint();
                }
                Err(error) => self.report(Err(error), ""),
            }
        } else if self
            .plans
            .opening_placement
            .as_ref()
            .is_some_and(|d| !d.draw_width)
            && self.wall_gesture.is_none()
            && !self.plans.endpoint_pointer_claimed
            && !cancelled
            && response.clicked()
            // egui can synthesize a focused canvas click from Space.
            && ctx.input(|i| i.pointer.primary_released() || !i.raw.events.iter().any(|event|
                matches!(event, egui::Event::Key { key: egui::Key::Space, pressed: true, .. })
            ))
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let local = Point2::new(
                f64::from(pointer.x - rect.left()),
                f64::from(pointer.y - rect.top()),
            );
            let placement = self
                .plans
                .opening_placement
                .as_ref()
                .expect("checked opening placement")
                .clone();
            let first = placement.snap.awaiting_first();
            let result = if first {
                placement
                    .reference(self.editor.document.model(), drawing, camera, size, local)
                    .and_then(|r| {
                        r.ok_or_else(|| Error::Invalid("Pick a reference on a visible wall".into()))
                    })
                    .map(|r| {
                        self.plans
                            .opening_placement
                            .as_mut()
                            .expect("active placement")
                            .snap
                            .anchor(r)
                    })
            } else {
                opening_placement_preview(
                    self.editor.document.model(),
                    drawing,
                    context,
                    camera,
                    size,
                    local,
                    &placement,
                )
                .and_then(|p| {
                    p.ok_or_else(|| {
                        Error::Invalid("Hover over a visible wall to place the opening".into())
                    })
                })
                .and_then(|preview| self.commit_opening_placement(preview))
                .map(|_| ())
            };
            self.report(
                result,
                if first {
                    "Pick a second reference on the same wall."
                } else {
                    match (placement.kind, placement.source.is_some()) {
                        (OpeningKind::Door, false) => {
                            "Door placed · click another wall or Escape to finish."
                        }
                        (OpeningKind::Window, false) => {
                            "Window placed · click another wall or Escape to finish."
                        }
                        (OpeningKind::Door, true) => {
                            "Door copied · click another wall or Escape to finish."
                        }
                        (OpeningKind::Window, true) => {
                            "Window copied · click another wall or Escape to finish."
                        }
                    }
                },
            );
            ctx.request_repaint();
        } else if self
            .plans
            .dimension_draft
            .as_ref()
            .is_some_and(|d| d.repair.is_some())
            && !cancelled
            && response.clicked()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let result = self
                .dimension_repair_candidate(drawing, context, camera, rect, pointer)
                .and_then(|(id, parameters)| {
                    self.editor.command(
                        "Replace dimension reference",
                        Command::UpdateDimension { id, parameters },
                    )?;
                    self.cancel_aligned_dimension();
                    self.select(Some(id));
                    Ok(())
                });
            self.report(result, "Dimension reference replaced.");
            ctx.request_repaint();
        } else if self.plans.dimension_draft.is_some()
            && self.wall_gesture.is_none()
            && !self.plans.endpoint_pointer_claimed
            && !cancelled
            && response.clicked()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let needs_anchor = self
                .plans
                .dimension_draft
                .as_ref()
                .is_some_and(|draft| !draft.placing);
            if needs_anchor {
                match self.dimension_anchor_at(drawing, context, camera, rect, pointer) {
                    Ok(anchor) => {
                        let draft = self.plans.dimension_draft.as_mut().unwrap();
                        if draft.layout == os_model::DimensionLayout::ArcLength {
                            let wall =
                                &self.editor.document.model().walls[&anchor.reference.entity()];
                            draft.first = Some(DimensionAnchorDraft {
                                reference: DimensionReference::WallEndpoint {
                                    wall: wall.id(),
                                    endpoint: DimensionEndpoint::Start,
                                },
                                point: context
                                    .basis
                                    .world_to_plane(wall.parameters.start())
                                    .unwrap(),
                            });
                            draft.second = Some(DimensionAnchorDraft {
                                reference: DimensionReference::WallEndpoint {
                                    wall: wall.id(),
                                    endpoint: DimensionEndpoint::End,
                                },
                                point: context.basis.world_to_plane(wall.parameters.end()).unwrap(),
                            });
                            draft.placing = true;
                        } else if let Some(second) = &draft.second {
                            let first = draft.first.as_ref().unwrap();
                            let mut additional: Vec<_> =
                                draft.additional.iter().map(|a| a.reference).collect();
                            additional.push(anchor.reference);
                            let candidate = DimensionParams {
                                layout: draft.layout,
                                first: first.reference,
                                second: second.reference,
                                additional,
                                baseline_spacing_m: 0.25,
                                view: draft.context.view_id,
                                offset_m: 0.0,
                                orphan_hint: Point2::new(0.0, 0.0),
                            };
                            match candidate.validate_creation(self.editor.document.model()) {
                                Ok(()) => draft.additional.push(anchor),
                                Err(error) => self.report(Err(error), ""),
                            }
                        } else if let Some(first) = &draft.first {
                            if (draft.layout == os_model::DimensionLayout::Angular
                                && first.reference.entity() == anchor.reference.entity())
                                || first.reference == anchor.reference
                                || first.point.distance(anchor.point) <= 1e-6
                            {
                                self.report(
                                    Err(Error::Invalid(
                                        "Choose a distinct endpoint more than one micrometre away"
                                            .into(),
                                    )),
                                    "",
                                );
                            } else {
                                draft.second = Some(anchor);
                                draft.placing = matches!(
                                    draft.layout,
                                    os_model::DimensionLayout::Aligned
                                        | os_model::DimensionLayout::Angular
                                );
                            }
                        } else {
                            draft.first = Some(anchor);
                        }
                    }
                    Err(error) => self.report(Err(error), ""),
                }
            } else {
                let local = Point2::new(
                    f64::from(pointer.x - rect.left()),
                    f64::from(pointer.y - rect.top()),
                );
                match camera
                    .unproject(local, size)
                    .and_then(|placement| self.commit_aligned_dimension(placement))
                {
                    Ok(_) => self.report(Ok(()), "Dimension added."),
                    Err(error) => self.report(Err(error), ""),
                }
            }
            ctx.request_repaint();
        } else if self.plans.room_placement_active
            && self.wall_gesture.is_none()
            && !self.plans.endpoint_pointer_claimed
            && !cancelled
            && response.clicked()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let screen = Point2::new(
                f64::from(pointer.x - rect.left()),
                f64::from(pointer.y - rect.top()),
            );
            let placement = camera.unproject(screen, size).and_then(|plane| {
                os_core::ensure(
                    point_in_plan_crop(context, plane),
                    "Room placement is outside the plan crop",
                )?;
                let face = drawing.room_face_at(context, plane)?.ok_or_else(|| {
                    Error::Invalid("Click inside one enclosed space, away from its boundary".into())
                })?;
                Ok((
                    context.basis.plane_to_world(plane)?,
                    face.boundary_signature.clone(),
                ))
            });
            match placement {
                Ok((seed, signature)) => {
                    let model = self.editor.document.model();
                    let settings = model.views[&id]
                        .parameters
                        .plan
                        .expect("checked floor plan settings");
                    let level = model.views[&id]
                        .parameters
                        .level
                        .expect("checked floor plan level");
                    let phase = settings
                        .target_phase
                        .or_else(|| model.latest_phase())
                        .expect("validated plan phase");
                    if let Some(room) = self.plans.room_repair.as_ref().map(|draft| draft.id) {
                        let result = crate::room_tools::repair_boundary(
                            &mut self.editor,
                            room,
                            id,
                            phase,
                            seed,
                            signature,
                        );
                        if result.is_ok() {
                            self.plans.room_repair = None;
                            self.plans.room_placement_active = false;
                            self.select(Some(room));
                        }
                        self.report(result, "Room boundary repaired.");
                    } else if let Some(existing) =
                        crate::room_tools::room_in_face(model, level, phase, &signature, None)
                    {
                        self.select(Some(existing));
                        self.report(Ok(()), "This space already has a room.");
                    } else {
                        self.create_room_at(level, phase, seed, signature);
                    }
                }
                Err(error) => self.report(Err(error), ""),
            }
            ctx.request_repaint();
        } else if self.wall_gesture.is_none()
            && !self.plans.endpoint_pointer_claimed
            && !self.plans.room_placement_active
            && self.plans.opening_placement.is_none()
            && self.plans.floor_sketch.is_none()
            && self.plans.floor_hole_sketch.is_none()
            && !placement_input
            && !cancelled
            && response.clicked()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let point = Point2::new(
                f64::from(pointer.x - rect.left()),
                f64::from(pointer.y - rect.top()),
            );
            let cycled = self
                .plans
                .overlap_selection
                .take_for_click(overlap_selection::Click {
                    editor: &self.editor,
                    drawing,
                    context,
                    camera,
                    canvas: rect,
                    pointer,
                    filters: &self.plans.selection_filters,
                });
            let selected = cycled.or_else(|| {
                drawing
                    .hits_screen(context, camera, size, point, 6.0)
                    .ok()
                    .and_then(|hits| {
                        hits.into_iter().find(|id| {
                            self.plans
                                .selection_filters
                                .allows(self.editor.document.model(), *id)
                        })
                    })
            });
            if selected.is_some_and(|selected| {
                self.editor
                    .document
                    .model()
                    .views
                    .get(&selected)
                    .is_some_and(|view| view.parameters.kind == os_model::ViewKind::Section)
            }) {
                self.focus_plan(selected);
                self.select(None);
            } else {
                self.select(selected);
            }
            ctx.request_repaint();
        }
        self.finish_endpoint_input(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::mpsc,
        time::{Duration, Instant},
    };

    #[test]
    fn provider_only_canvas_renders_lines_without_empty_message() {
        let mut app = DesktopApp::new().unwrap();
        let level = *app.editor.document.model().levels.keys().next().unwrap();
        let view = app.editor.create_floor_plan("Plan", level).unwrap();
        let context = app.editor.native_plan_context(view).unwrap();
        let entity = Id::new();
        let line = os_render::plan::PlanLine {
            entity,
            feature: 1,
            start: Point2::new(-1.0, 0.0),
            end: Point2::new(1.0, 0.0),
            role: os_geometry::plan::PlanRole::Cut,
        };
        app.plans.active = Some(view);
        app.plans.desired = Some(context);
        app.plans.drawing = Some(
            PlanDrawing::from_prisms(context, &BTreeMap::new(), vec![entity])
                .unwrap()
                .with_provider_lines([(entity, vec![line])].into())
                .unwrap(),
        );
        let ctx = egui::Context::default();
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| app.plan_canvas(ui, ctx));
        });
        assert!(output.shapes.iter().any(|shape| matches!(
            &shape.shape, egui::Shape::LineSegment { stroke, .. }
            if stroke.width == 2.0 && stroke.color == theme::TEXT
        )));
        assert!(!output.shapes.iter().any(|shape| matches!(
            &shape.shape, egui::Shape::Text(text)
            if text.galley.job.text.starts_with("No visible")
        )));
        app.plans.drawing =
            Some(PlanDrawing::from_prisms(context, &BTreeMap::new(), vec![]).unwrap());
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| app.plan_canvas(ui, ctx));
        });
        assert!(output.shapes.iter().any(|shape| matches!(
            &shape.shape, egui::Shape::Text(text)
            if text.galley.job.text == "No visible plan geometry with these settings"
        )));
    }

    fn settle(workspace: &mut PlanWorkspace, editor: &Editor) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while workspace.pending.is_some() {
            assert!(Instant::now() < deadline, "plan worker did not settle");
            std::thread::yield_now();
            workspace.poll(editor);
        }
    }

    #[test]
    fn retired_view_work_drains_and_cannot_publish_when_view_returns() {
        let mut editor = Editor::new().unwrap();
        let level = *editor.document.model().levels.keys().next().unwrap();
        let view = editor.create_floor_plan("Plan", level).unwrap();
        let context = editor.native_plan_context(view).unwrap();
        let mut workspace = PlanWorkspace {
            session: Some(editor.document.session_id()),
            active: Some(view),
            desired: Some(context),
            attempted: true,
            ..Default::default()
        };
        let (tx, rx) = mpsc::channel();
        let snapshot = editor.plan_snapshot(view).unwrap();
        workspace.pending = Some((
            std::thread::spawn(move || {
                rx.recv().unwrap();
                snapshot.derive()
            }),
            true,
        ));
        workspace.active = None;
        workspace.poll(&editor);
        assert!(!workspace.pending.as_ref().unwrap().1);
        workspace.active = Some(view);
        workspace.poll(&editor);
        assert!(
            !workspace.pending.as_ref().unwrap().1,
            "reactivation revived retired work"
        );
        assert!(workspace.drawing.is_none());
        tx.send(()).unwrap();
        settle(&mut workspace, &editor);
        assert!(workspace.drawing.as_ref().unwrap().items(context).is_ok());
        editor
            .command("Rename", Command::RenameProject("Changed".into()))
            .unwrap();
        workspace.poll(&editor);
        assert!(workspace.drawing.is_none());
        settle(&mut workspace, &editor);
        assert!(workspace.drawing.as_ref().unwrap().items(context).is_err());
        editor.document = Document::new("Replacement").unwrap();
        workspace.poll(&editor);
        assert!(workspace.active.is_none());
        assert!(workspace.drawing.is_none());
        assert!(workspace.cameras.is_empty());
    }

    #[test]
    fn failed_worker_is_visible_and_not_retried_every_frame() {
        let mut editor = Editor::new().unwrap();
        let level = *editor.document.model().levels.keys().next().unwrap();
        let view = editor.create_floor_plan("Plan", level).unwrap();
        let context = editor.native_plan_context(view).unwrap();
        let mut workspace = PlanWorkspace {
            session: Some(editor.document.session_id()),
            active: Some(view),
            desired: Some(context),
            attempted: true,
            ..Default::default()
        };
        workspace.pending = Some((
            std::thread::spawn(|| Err(Error::Invalid("test failure".into()))),
            true,
        ));
        settle(&mut workspace, &editor);
        for _ in 0..5 {
            workspace.poll(&editor);
        }
        assert!(workspace.pending.is_none());
        assert!(workspace.drawing.is_none());
        assert!(workspace.error.as_ref().unwrap().contains("test failure"));
    }
}
