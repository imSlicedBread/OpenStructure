//! Display-only room captions use the nearest available space around
//! authored tags. Never move a model seed, tag anchor or paper graphic.
use super::*;

pub(super) struct Labels {
    occupied: Vec<egui::Rect>,
    remaining: usize,
}

impl Labels {
    pub(super) fn new(
        drawing: &PlanDrawing,
        context: PlanContext,
        camera: PlanCamera,
        rect: egui::Rect,
        controls: impl Iterator<Item = egui::Rect>,
    ) -> Self {
        let size = [f64::from(rect.width()), f64::from(rect.height())];
        let mut occupied = Vec::new();
        let screen = |p: Point2| rect.min + egui::vec2(p.x as f32, p.y as f32);
        let mut reserve = |a, b| {
            let area = egui::Rect::from_two_pos(screen(a), screen(b));
            if area.intersects(rect) {
                occupied.push(area.expand(3.));
            }
        };
        for tag in drawing.room_tags(context).unwrap_or_default() {
            if let Ok(Some([a, b])) = tag.bounds(context, camera, size) {
                reserve(a, b);
            }
        }
        for tag in drawing.opening_tags(context).unwrap_or_default() {
            if let Ok(Some([a, b])) = tag.bounds(context, camera, size) {
                reserve(a, b);
            }
            for (a, b) in tag
                .leader_segments(context, camera, size)
                .unwrap_or_default()
                .into_iter()
                .flatten()
            {
                reserve(a, b);
            }
        }
        occupied.extend(controls.map(|control| control.expand(3.)));
        // Bound overlap checks even in dense plans. Keep the original
        // location when no suitable nearby spot exists.
        Self {
            occupied,
            remaining: 100_000,
        }
    }

    pub(super) fn place(
        &mut self,
        original: egui::Rect,
        boundary: &[Point2],
        camera: PlanCamera,
        canvas: egui::Rect,
        context: PlanContext,
    ) -> egui::Rect {
        let size = [f64::from(canvas.width()), f64::from(canvas.height())];
        self.find(original, boundary.len(), |candidate| {
            if !canvas.contains_rect(candidate)
                || !screen_rect_inside_plan_crop(context, camera, canvas, size, candidate)
                    .unwrap_or(false)
            {
                return false;
            }
            // The valid seed is inside its room. Require the entire rectangle
            // swept between the seed and caption to avoid every boundary edge,
            // including re-entrant corners of concave enclosures.
            let mut swept = candidate.expand(2.);
            swept.extend_with(original.center());
            let local = |p: egui::Pos2| {
                let v = p - canvas.min;
                camera.unproject(Point2::new(v.x.into(), v.y.into()), size)
            };
            let (Ok(min), Ok(max)) = (local(swept.left_bottom()), local(swept.right_top())) else {
                return false;
            };
            let region = os_geometry::plan::PlanCrop { min, max };
            !boundary
                .iter()
                .zip(boundary.iter().cycle().skip(1))
                .any(|(&a, &b)| clip_plan_segment(a, b, Some(region)).is_some())
        })
    }

    fn find(
        &mut self,
        original: egui::Rect,
        edges: usize,
        inside: impl Fn(egui::Rect) -> bool,
    ) -> egui::Rect {
        let cost = self
            .occupied
            .len()
            .saturating_mul(5)
            .saturating_add(edges.saturating_mul(4));
        if cost > self.remaining {
            return original;
        }
        self.remaining -= cost;
        let mut chosen = original;
        if let Some(area) = self
            .occupied
            .iter()
            .copied()
            .filter(|r| r.intersects(original))
            .reduce(|a, b| a.union(b))
        {
            let mut offsets = [
                egui::vec2(area.right() - original.left() + 1., 0.),
                egui::vec2(area.left() - original.right() - 1., 0.),
                egui::vec2(0., area.bottom() - original.top() + 1.),
                egui::vec2(0., area.top() - original.bottom() - 1.),
            ];
            offsets.sort_by(|a, b| a.length_sq().total_cmp(&b.length_sq()));
            for delta in offsets {
                if delta.length() > original.width().max(40.) {
                    break;
                }
                let candidate = original.translate(delta);
                if !self.occupied.iter().any(|r| r.intersects(candidate)) && inside(candidate) {
                    chosen = candidate;
                    break;
                }
            }
        }
        self.occupied.push(chosen.expand(2.));
        chosen
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Rect, pos2, vec2};

    #[test]
    fn automatic_room_label_moves_the_shortest_clear_distance_or_keeps_its_seed() {
        let tag = Rect::from_min_size(pos2(10., 10.), vec2(48., 24.));
        let original = Rect::from_min_size(pos2(49., 24.), vec2(62., 26.));
        let mut labels = Labels {
            occupied: vec![tag],
            remaining: 1000,
        };
        let moved = labels.find(original, 4, |_| true);
        assert_eq!(moved.min, pos2(59., 24.));
        assert!(!tag.intersects(moved));
        assert_eq!(moved.size(), original.size());
        assert_eq!(labels.find(original, 4, |_| false), original);
        let free = original.translate(vec2(200., 0.));
        assert_eq!(labels.find(free, 4, |_| panic!("unobstructed")), free);
        labels.remaining = 0;
        assert_eq!(labels.find(original, 4, |_| panic!("exhausted")), original);
    }
}
