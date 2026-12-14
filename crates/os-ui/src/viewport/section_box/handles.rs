//! Section-face grips live in logical points. Capture on the initial
//! press so orbit never steals a drag, even after the pointer leaves a grip.
use super::*;
use egui::{Pos2, Rect, Vec2};

#[derive(Clone, Copy)]
struct Grip {
    face: usize,
    center: Pos2,
    outward: Vec2,
    pixels_per_metre: f32,
}

fn screen(camera: Camera, rect: Rect, p: Vec3) -> Pos2 {
    let q = camera.project(p, rect.width(), rect.height());
    rect.min + egui::vec2(screen_x(q.x, rect.width()), q.y)
}

fn grips(bounds: SectionBox, camera: Camera, rect: Rect) -> impl Iterator<Item = Grip> {
    (0..6).filter_map(move |face| {
        let axis = face / 2;
        let mut axis_point = [0.; 3];
        axis_point[axis] = if face & 1 == 0 { -1. } else { 1. };
        let direction =
            screen(camera, rect, bounds.world(axis_point)) - screen(camera, rect, bounds.center());
        let scale = direction.length();
        // There is no stable inverse when looking straight down an axis.
        if scale < 0.08 * camera.pixels_per_metre as f32 || scale < 0.001 {
            return None;
        }
        let outward = direction / scale;
        let center = screen(camera, rect, bounds.center())
            + direction * (bounds.size()[axis] * 0.5) as f32
            + outward * 13.;
        Some(Grip {
            face,
            center,
            outward,
            pixels_per_metre: scale,
        })
    })
}

fn hit(bounds: SectionBox, camera: Camera, rect: Rect, p: Pos2) -> Option<Grip> {
    grips(bounds, camera, rect)
        .filter(|g| g.center.distance(p) <= 10. && rect.contains(g.center))
        .min_by(|a, b| {
            a.center
                .distance_sq(p)
                .total_cmp(&b.center.distance_sq(p))
                .then_with(|| a.face.cmp(&b.face))
        })
}

#[derive(Default)]
pub(super) struct Pointer {
    drag: Option<Drag>,
    captured: bool,
}
struct Drag {
    origin: Pos2,
    grip: Grip,
    initial: SectionBox,
    camera: Camera,
    rect: Rect,
    key: SceneKey,
    invalid: bool,
}

impl Tool {
    pub(in crate::viewport) fn input(
        &mut self,
        view: &mut View,
        key: SceneKey,
        camera: Camera,
        rect: Rect,
        response: &egui::Response,
    ) -> (bool, SectionBox) {
        let ctx = &response.ctx;
        let (pressed, down, released, pos, origin, cancel) = ctx.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.pointer.interact_pos(),
                i.pointer.press_origin(),
                !i.focused || i.key_pressed(egui::Key::Escape),
            )
        });
        let modal = ctx.memory(|m| m.top_modal_layer().is_some()) || egui::Popup::is_any_open(ctx);
        let pointer = &mut self.pointer;
        if view.grips
            && !modal
            && !cancel
            && pressed
            && response.is_pointer_button_down_on()
            && let Some(p) = origin.or(pos)
            && rect.contains(p)
            && let Some(grip) = hit(view.bounds, camera, rect, p)
        {
            pointer.captured = true;
            pointer.drag = Some(Drag {
                origin: p,
                grip,
                initial: view.bounds,
                camera,
                rect,
                key,
                invalid: false,
            });
        }
        let captured = pointer.captured;
        let mut preview = view.bounds;
        if let Some(d) = &mut pointer.drag {
            if cancel
                || modal
                || !view.grips
                || d.camera != camera
                || d.key != key
                || d.rect != rect
                || d.initial != view.bounds
            {
                pointer.drag = None;
            } else if let Some(p) = pos.filter(|p| rect.contains(*p)) {
                let delta = (p - d.origin).dot(d.grip.outward) / d.grip.pixels_per_metre;
                let candidate = d.initial.offset(d.grip.face, f64::from(delta));
                d.invalid = candidate.is_err();
                if let Ok(next) = candidate {
                    preview = next;
                    if released && next != view.bounds {
                        view.follow = false;
                        view.bounds = next;
                    }
                }
            } else {
                d.invalid = true;
            }
        }
        if !down || released {
            pointer.drag = None;
            pointer.captured = false;
            preview = view.bounds;
        }
        (captured, preview)
    }

    pub(in crate::viewport) fn paint(
        &self,
        b: SectionBox,
        camera: Camera,
        painter: &egui::Painter,
        rect: Rect,
        response: &egui::Response,
    ) {
        let corners = b.corners().map(|p| screen(camera, rect, p));
        let color = theme::ACCENT;
        for i in 0..8 {
            for axis in [1, 2, 4] {
                if i & axis == 0 {
                    painter.line_segment(
                        [corners[i], corners[i | axis]],
                        egui::Stroke::new(1.25, color.gamma_multiply(0.62)),
                    );
                }
            }
        }
        let drag = self.pointer.drag.as_ref();
        let hovered = response.hover_pos().and_then(|p| hit(b, camera, rect, p));
        let active = drag.map(|d| d.grip).or(hovered);
        for g in grips(b, camera, rect) {
            let hot = active.is_some_and(|a| a.face == g.face);
            let radius = if hot { 8. } else { 6. };
            let ink = if hot && drag.is_some_and(|d| d.invalid) {
                theme::ERROR
            } else {
                color
            };
            painter.circle_filled(g.center, radius + 1.5, theme::SURFACE);
            painter.circle_filled(g.center, radius, ink);
            let side = g.outward.rot90() * 3.2;
            let rear = g.center - g.outward * 2.5;
            painter.add(egui::Shape::convex_polygon(
                vec![rear + side, rear - side, g.center + g.outward * 4.],
                theme::SURFACE,
                egui::Stroke::NONE,
            ));
        }
        if let Some(g) = active {
            response.ctx.set_cursor_icon(egui::CursorIcon::Grab);
            let message = if drag.is_some_and(|d| d.invalid) {
                "Outside view or too small".to_owned()
            } else {
                let name = ["Width", "Depth", "Height"][g.face / 2];
                format!("{name}  {:.1} mm", b.size()[g.face / 2] * 1000.)
            };
            let galley =
                painter.layout_no_wrap(message, egui::FontId::proportional(12.), theme::SURFACE);
            let p = rect.center_bottom() - egui::vec2(galley.size().x / 2., 26.);
            painter.rect_filled(
                Rect::from_min_size(p, galley.size()).expand2(egui::vec2(8., 4.)),
                3.,
                theme::TEXT,
            );
            painter.galley(p, galley, theme::SURFACE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grip_hit_is_ten_logical_points_and_parallel_axis_has_no_handle() {
        let b = SectionBox::new(Vec3::default(), [1., 2., 3.], 0.).unwrap();
        let cam = Camera {
            target: b.center(),
            pitch: 0.,
            yaw: 0.,
            ..Default::default()
        };
        let r = Rect::from_min_size(Pos2::ZERO, egui::vec2(500., 420.));
        let gs: Vec<_> = grips(b, cam, r).collect();
        assert_eq!(gs.len(), 4);
        assert!(gs.iter().all(|g| g.face / 2 != 1));
        for g in gs {
            assert_eq!(
                hit(b, cam, r, g.center + egui::vec2(6., 8.)).unwrap().face,
                g.face
            );
            assert!(hit(b, cam, r, g.center + egui::vec2(10.1, 0.)).is_none());
        }
    }
}
