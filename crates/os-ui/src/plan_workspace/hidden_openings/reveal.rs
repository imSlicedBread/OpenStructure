//! Read-only, clipped plan symbols for the visibility review. No additions
//! to the active drawing, snap scene, document selection or paper sources.
use super::*;
use os_render::plan::{MAX_PLAN_ELEMENTS, PlanLine};

const PINK: egui::Color32 = egui::Color32::from_rgb(251, 67, 158);
const HOVER: egui::Color32 = egui::Color32::from_rgb(255, 209, 90);

#[derive(Default)]
pub(super) struct Reveal {
    next: usize,
    segments: usize,
    symbols: Vec<(usize, Vec<PlanLine>)>,
}

pub(super) enum Outcome {
    Stay,
    Inspect(usize),
    List,
    Close,
}

impl Reveal {
    // Limit work during any one egui pass, even for large lists of cropped
    // openings. Only publish a complete set of selectable symbols.
    fn advance(&mut self, app: &DesktopApp, view: Id, rows: &[(Id, String)]) -> Result<()> {
        if self.next == rows.len() {
            return Ok(());
        }
        let m = app.editor.document.model();
        let context = app.editor.native_plan_context(view)?;
        let settings = m.views[&view]
            .parameters
            .plan
            .ok_or_else(|| Error::Invalid("Missing plan settings".into()))?;
        let phase = settings
            .target_phase
            .or_else(|| m.latest_phase())
            .ok_or_else(|| Error::Invalid("Missing plan phase".into()))?;
        let filter = settings.phase_filter;
        let end = (self.next + 32).min(rows.len());
        while self.next < end {
            let row = self.next;
            self.next += 1;
            let id = rows[row].0;
            let p = &m.openings[&id].parameters;
            let own = m.phase_status(id, phase)?;
            if !filter.includes(own)
                || !crate::plan::plan_opening_host_visible(
                    filter,
                    own,
                    m.phase_status(p.host, phase)?,
                )
            {
                continue;
            }
            let opening = m.resolve_opening(p)?;
            let wall = m.resolve_wall(p.host)?.parameters;
            let elevation = m.levels[&wall.level].parameters.elevation;
            let lines = crate::opening_tools::plan_symbol(id, &opening, &wall, elevation, context)?;
            if !lines.is_empty() {
                self.segments += lines.len();
                ensure(
                    self.segments <= MAX_PLAN_ELEMENTS,
                    "Too many hidden strokes to reveal together. Use the list to inspect an opening.",
                )?;
                self.symbols.push((row, lines));
            }
        }
        Ok(())
    }

    pub(super) fn ui(
        &mut self,
        ctx: &egui::Context,
        app: &mut DesktopApp,
        view: Id,
        rows: &[(Id, String)],
    ) -> Result<Outcome> {
        self.advance(app, view, rows)?;
        let ready = self.next == rows.len();
        let count = self.symbols.len();
        let id = egui::Id::new("reveal_openings");
        let mut outcome = Outcome::Stay;
        let modal = egui::Modal::new(id)
            .area(
                egui::Modal::default_area(id).anchor(egui::Align2::CENTER_TOP, egui::vec2(0., 6.)),
            )
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong("Reveal hidden openings");
                    if ui.button("Review list").clicked() {
                        outcome = Outcome::List;
                    }
                    if ui.button("Exit reveal").clicked() {
                        outcome = Outcome::Close;
                    }
                });
                if !ready {
                    ctx.request_repaint();
                    ui.label(format!(
                        "Checking {} of {} openings…",
                        self.next,
                        rows.len()
                    ));
                } else if count == 0 {
                    ui.label("No hidden symbols in the current crop, range and phase.");
                } else {
                    ui.label(format!(
                        "{count} of {} missing openings highlighted. Pick one to inspect it.",
                        rows.len()
                    ));
                }
            });
        let Some(rect) = app.plans.canvas_rect.filter(|r| r.is_positive()) else {
            return Ok(outcome);
        };
        let painter = ctx
            .layer_painter(modal.response.layer_id)
            .with_clip_rect(rect);
        painter.rect_stroke(
            rect.shrink(1.5),
            0.,
            egui::Stroke::new(3., PINK),
            egui::StrokeKind::Inside,
        );
        if !ready || count == 0 {
            return Ok(outcome);
        }
        // The plan modal owns all events. Forward only deliberate navigation
        // to the same camera that will paint the background this frame.
        let response = modal.backdrop_response;
        let pointer = response
            .interact_pointer_pos()
            .or_else(|| response.hover_pos())
            .filter(|p| rect.contains(*p) && !modal.response.rect.contains(*p));
        let camera = app.plans.cameras.entry(view).or_default();
        let size = [f64::from(rect.width()), f64::from(rect.height())];
        if let Some(pos) = pointer {
            if response.dragged() {
                let delta = response.drag_delta();
                camera.pan(Point2::new(delta.x.into(), delta.y.into()), size)?;
            } else {
                let scroll = ctx.input(|i| i.smooth_scroll_delta.y);
                if scroll != 0. {
                    let local = pos - rect.min;
                    camera.zoom_at(
                        Point2::new(local.x.into(), local.y.into()),
                        (f64::from(scroll) * 0.002).exp(),
                        size,
                    )?;
                }
            }
        }
        let project = |pt| {
            let p = camera.project(pt, size).ok()?;
            (p.x.abs() < 1e8 && p.y.abs() < 1e8)
                .then(|| rect.min + egui::vec2(p.x as f32, p.y as f32))
        };
        let mut closest = None;
        let mut distance = 7.;
        let mut segments = Vec::with_capacity(self.segments);
        for (row, lines) in &self.symbols {
            for line in lines {
                let (Some(a), Some(b)) = (project(line.start), project(line.end)) else {
                    continue;
                };
                if !rect.intersects(egui::Rect::from_two_pos(a, b).expand(2.)) {
                    continue;
                }
                if let Some(p) = pointer {
                    let v = b - a;
                    let t = ((p - a).dot(v) / v.length_sq().max(f32::EPSILON)).clamp(0., 1.);
                    let d = (a + v * t).distance(p);
                    if d < distance {
                        closest = Some(*row);
                        distance = d;
                    }
                }
                segments.push((*row, [a, b]));
            }
        }
        for (row, segment) in segments {
            let hovered = Some(row) == closest;
            painter.line_segment(
                segment,
                if hovered {
                    egui::Stroke::new(3., HOVER)
                } else {
                    egui::Stroke::new(2.5, PINK)
                },
            );
        }
        if let Some(row) = closest {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            let picked = response.clicked();
            response.on_hover_text(&rows[row].1);
            if picked {
                outcome = Outcome::Inspect(row);
            }
        }
        Ok(outcome)
    }
}
