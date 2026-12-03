use super::{LAYOUT_AREA, Point2, SheetPaperRect, inside_layout, overlaps};

#[derive(Clone, Copy)]
struct AxisSnap {
    min: f64,
    max: f64,
    guide: f64,
    distance: f64,
}

fn nearest_snap(
    min: f64,
    max: f64,
    resize: bool,
    threshold: f64,
    guides: impl Iterator<Item = f64>,
) -> Option<AxisSnap> {
    let width = max - min;
    let mut best: Option<AxisSnap> = None;
    for guide in guides {
        let anchors = [min, (min + max) / 2.0, max];
        for (index, anchor) in anchors
            .into_iter()
            .enumerate()
            .skip(if resize { 2 } else { 0 })
        {
            let distance = (guide - anchor).abs();
            // Lower paper coordinate wins equal distances independently of peer order.
            // Within one guide, prefer the first anchor (min, center, max).
            if distance <= threshold
                && best.is_none_or(|b| (distance, guide) < (b.distance, b.guide))
            {
                let (min, max) = match index {
                    0 => (guide, guide + width),
                    1 => (guide - width / 2.0, guide + width / 2.0),
                    _ if resize => (min, guide),
                    _ => (guide - width, guide),
                };
                best = Some(AxisSnap {
                    min,
                    max,
                    guide,
                    distance,
                });
            }
        }
    }
    best
}

fn viewport_bounds(rect: SheetPaperRect) -> SheetPaperRect {
    let half_width = (rect.max_mm.x - rect.min_mm.x) / 2.0;
    let half_height = (rect.max_mm.y - rect.min_mm.y) / 2.0;
    let cx = (rect.min_mm.x + rect.max_mm.x) / 2.0;
    let cy = (rect.min_mm.y + rect.max_mm.y) / 2.0;
    SheetPaperRect {
        min_mm: Point2::new(cx - half_width, cy - half_height),
        max_mm: Point2::new(cx + half_width, cy + half_height),
    }
}

pub(super) fn snap_frame(
    raw: SheetPaperRect,
    resize: bool,
    scale: f32,
    others: &[SheetPaperRect],
    viewport: bool,
) -> (SheetPaperRect, [Option<f64>; 2]) {
    if !scale.is_finite() || scale <= 0.0 {
        return (raw, [None; 2]);
    }
    let axis_snap = |axis: fn(Point2) -> f64| {
        let margins = [axis(LAYOUT_AREA.min_mm), axis(LAYOUT_AREA.max_mm)];
        let peer_guides = others.iter().flat_map(|r| {
            let min = axis(r.min_mm);
            let max = axis(r.max_mm);
            [min, (min + max) / 2.0, max]
        });
        nearest_snap(
            axis(raw.min_mm),
            axis(raw.max_mm),
            resize,
            6.0 / f64::from(scale),
            margins.into_iter().chain(peer_guides),
        )
    };
    let x = axis_snap(|p| p.x);
    let y = axis_snap(|p| p.y);
    let clear =
        |bounds| inside_layout(bounds) && !others.iter().any(|other| overlaps(bounds, *other));
    let adjustments = |snap: Option<AxisSnap>| {
        let tolerance = snap.map_or(0.0, |snap| {
            snap.min.abs().max(snap.max.abs()).max(1.0) * f64::EPSILON
        });
        [0.0, -tolerance, tolerance]
            .into_iter()
            .take(if snap.is_some() { 3 } else { 1 })
    };
    let candidate = |x: Option<AxisSnap>, y: Option<AxisSnap>| {
        if x.is_none() && y.is_none() {
            return None;
        }
        let mut rect = raw;
        if let Some(x) = x {
            rect.min_mm.x = x.min;
            rect.max_mm.x = x.max;
        }
        if let Some(y) = y {
            rect.min_mm.y = y.min;
            rect.max_mm.y = y.max;
        }
        let minimum = if resize { 1.0 } else { 0.01 };
        let large_enough = |r: SheetPaperRect| {
            r.max_mm.x - r.min_mm.x >= minimum && r.max_mm.y - r.min_mm.y >= minimum
        };
        if !large_enough(rect) {
            return None;
        }
        let guides = [x.map(|s| s.guide), y.map(|s| s.guide)];
        if !viewport {
            return clear(rect).then_some((rect, guides));
        }
        // set_frame stores a viewport as center and size. Check the exact bounds
        // frames() will read back. Correct only roundoff at legal contacts.
        if clear(viewport_bounds(rect)) {
            return Some((rect, guides));
        }
        if !clear(rect) {
            return None;
        }
        for dx in adjustments(x) {
            for dy in adjustments(y) {
                let mut adjusted = rect;
                adjusted.max_mm.x += dx;
                adjusted.max_mm.y += dy;
                if !resize {
                    adjusted.min_mm.x += dx;
                    adjusted.min_mm.y += dy;
                }
                if large_enough(adjusted) && clear(viewport_bounds(adjusted)) {
                    return Some((adjusted, guides));
                }
            }
        }
        None
    };
    if let Some(result) = candidate(x, y) {
        return result;
    }
    if let (Some(x), Some(y)) = (x, y) {
        let axes = if x.distance <= y.distance {
            [(Some(x), None), (None, Some(y))]
        } else {
            [(None, Some(y)), (Some(x), None)]
        };
        for (x, y) in axes {
            if let Some(result) = candidate(x, y) {
                return result;
            }
        }
    }
    (raw, [None; 2])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f64, y: f64, right: f64, bottom: f64) -> SheetPaperRect {
        SheetPaperRect {
            min_mm: Point2::new(x, y),
            max_mm: Point2::new(right, bottom),
        }
    }

    #[test]
    fn move_snaps_to_margin_and_peer_center_with_screen_threshold() {
        let raw = rect(10., 51., 30., 71.);
        let peers = [rect(100., 40., 140., 80.)];
        assert_eq!(
            snap_frame(raw, false, 3., &peers, false),
            (rect(8., 50., 28., 70.), [Some(8.), Some(60.)])
        );
        assert_eq!(snap_frame(raw, false, 7., &peers, false), (raw, [None; 2]));
    }

    #[test]
    fn viewport_resize_aligns_an_edge_that_would_round_into_peer() {
        let raw = rect(20.1, 70., 30.1, 85.);
        let peers = [rect(30.3, 60., 55., 100.)];
        let (viewport, guides) = snap_frame(raw, true, 4., &peers, true);
        let right = viewport_bounds(viewport).max_mm.x;
        assert!(right <= 30.3 && 30.3 - right <= 1e-12);
        assert_eq!(guides, [Some(30.3), None]);
        assert_eq!(
            snap_frame(raw, true, 4., &peers, false),
            (rect(20.1, 70., 30.3, 85.), [Some(30.3), None])
        );
    }
}
