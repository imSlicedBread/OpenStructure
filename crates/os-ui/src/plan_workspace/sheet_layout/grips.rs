//! Selected schedule controls live only on the sheet canvas.
use super::breaks::{Edit, Layout, Sequence};
use super::*;
use os_render::sheet::schedule_height_mm;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Grip {
    Break,
    Rows,
    Merge,
}

impl Grip {
    fn hint(self) -> &'static str {
        match self {
            Self::Break => "Click to split in half, or drag vertically to choose the break",
            Self::Rows => "Drag to change the number of rows before this break",
            Self::Merge => "Drag onto the preceding or following segment to merge",
        }
    }

    fn cursor(self) -> egui::CursorIcon {
        match self {
            Self::Break => egui::CursorIcon::PointingHand,
            Self::Rows => egui::CursorIcon::ResizeVertical,
            Self::Merge => egui::CursorIcon::Grab,
        }
    }

    fn paint(self, painter: &egui::Painter, at: egui::Pos2, hover: bool) {
        let white = egui::Color32::WHITE;
        let blue = if hover { theme::TEXT } else { theme::ACCENT };
        let stroke = egui::Stroke::new(1.5, white);
        if self == Self::Rows {
            painter.circle(at, if hover { 6. } else { 5. }, blue, stroke);
            return;
        }
        let side = if hover { 17. } else { 15. };
        let rect = egui::Rect::from_center_size(at, egui::Vec2::splat(side));
        painter.rect(rect, 3., blue, stroke, egui::StrokeKind::Outside);
        let point = |x, y| at + egui::vec2(x, y);
        match self {
            Self::Break => {
                painter.add(egui::Shape::line(
                    vec![
                        point(-4., -4.),
                        point(4., -4.),
                        point(-4., 4.),
                        point(4., 4.),
                    ],
                    stroke,
                ));
            }
            Self::Merge => {
                for dir in [egui::Vec2::X, egui::Vec2::Y, -egui::Vec2::X, -egui::Vec2::Y] {
                    let end = at + dir * 5.;
                    painter.line_segment([at, end], stroke);
                    let side = egui::vec2(-dir.y, dir.x) * 2.;
                    let base = end - dir * 2.;
                    painter.add(egui::Shape::line(
                        vec![base + side, end, base - side],
                        stroke,
                    ));
                }
            }
            Self::Rows => unreachable!(),
        }
    }
}

struct Controls {
    sequence: Sequence,
    id: Id,
    points: Vec<(Grip, egui::Pos2)>,
}

impl Controls {
    fn selected(draft: &Draft, editor: &Editor, paper: egui::Rect, scale: f32) -> Option<Self> {
        let p = draft
            .parameters
            .schedule_placements
            .iter()
            .find(|p| Some(p.id) == draft.selected)?;
        let sequence = Sequence::read(draft, editor, p).ok()?;
        let rect = p.paper_rect_mm;
        let top = paper_to_screen(rect.min_mm, paper, scale);
        let end = paper_to_screen(rect.max_mm, paper, scale);
        if !top.is_finite() || !end.is_finite() || end.x <= top.x || end.y <= top.y {
            return None;
        }
        let mut points = Vec::new();
        let bottom = (top.y + schedule_height_mm(sequence.rows()) as f32 * scale).min(end.y);
        if sequence.rows() >= 2 {
            points.push((Grip::Break, egui::pos2(end.x + 10., (top.y + bottom) / 2.)));
        }
        if sequence.index + 1 < sequence.ranges.len() {
            points.push((Grip::Rows, egui::pos2((top.x + end.x) / 2., bottom + 7.)));
        }
        if draft
            .parameters
            .schedule_placements
            .iter()
            .any(|other| sequence.adjacent(other))
        {
            points.push((Grip::Merge, top + egui::vec2(0., -10.)));
        }
        Some(Self {
            sequence,
            id: p.id,
            points,
        })
    }

    fn hit(&self, at: egui::Pos2) -> Option<Grip> {
        self.points
            .iter()
            .filter(|(_, p)| p.distance(at) <= 9.)
            .min_by(|(_, a), (_, b)| a.distance_sq(at).total_cmp(&b.distance_sq(at)))
            .map(|(kind, _)| *kind)
    }
}

pub(super) struct Drag {
    kind: Grip,
    before: Layout,
    controls: Controls,
    origin: egui::Pos2,
    scale: f32,
    targets: Vec<(Id, egui::Rect)>,
    last_edit: Option<Edit>,
}

impl Drag {
    fn action(&self, pointer: egui::Pos2) -> Result<Edit> {
        let sequence = &self.controls.sequence;
        let step = (schedule_height_mm(1) - schedule_height_mm(0)) as f32 * self.scale;
        let delta = ((pointer.y - self.origin.y) / step).round() as isize;
        match self.kind {
            Grip::Break => {
                let count = sequence.rows();
                Ok(Edit::Split(
                    count
                        .div_ceil(2)
                        .saturating_add_signed(delta)
                        .clamp(1, count - 1),
                ))
            }
            Grip::Rows => Ok(Edit::Rows(sequence.rows().saturating_add_signed(delta))),
            Grip::Merge => self
                .targets
                .iter()
                .find(|(_, rect)| rect.contains(pointer))
                .map(|(id, _)| Edit::MergeInto(*id))
                .ok_or_else(|| Error::Invalid(self.kind.hint().into())),
        }
    }

    fn update(&mut self, draft: &mut Draft, editor: &Editor, pointer: egui::Pos2) -> Result<()> {
        let action = self.action(pointer)?;
        if self.last_edit != Some(action) {
            self.controls
                .sequence
                .edit(editor, &self.before, action)?
                .stage(draft);
            self.last_edit = Some(action);
        }
        Ok(())
    }
}

impl Draft {
    pub(super) fn balance(&mut self, editor: &Editor) -> Result<()> {
        let placement = self
            .parameters
            .schedule_placements
            .iter()
            .find(|p| Some(p.id) == self.selected)
            .ok_or_else(|| Error::Invalid("Select a schedule segment".into()))?;
        let sequence = Sequence::read(self, editor, placement)?;
        os_core::ensure(sequence.manual(), "Schedule already balances its rows")?;
        sequence
            .edit(editor, &Layout::capture(self, placement.id), Edit::Balance)?
            .stage(self);
        Ok(())
    }

    pub(super) fn cancel_grip(&mut self) {
        if let Some(drag) = self.grip.take() {
            drag.before.stage(self);
            self.grip_notice = None;
        }
    }

    /// Give the grips first refusal so a press never starts a frame move too.
    pub(super) fn schedule_grips(
        &mut self,
        editor: &Editor,
        response: &egui::Response,
        painter: &egui::Painter,
        paper: egui::Rect,
        scale: f32,
        interrupted: bool,
    ) -> bool {
        let (press, pointer, down, released, escape) = response.ctx.input(|i| {
            (
                i.pointer
                    .primary_pressed()
                    .then(|| i.pointer.press_origin())
                    .flatten(),
                i.pointer.interact_pos(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.key_pressed(egui::Key::Escape),
            )
        });
        if press.is_some() {
            self.grip_notice = None;
        }
        if interrupted
            || escape
            || self.split.is_some()
            || self.align_batch.is_some()
            || self.renumber.is_some()
        {
            let captured = self.grip.is_some();
            self.cancel_grip();
            return captured;
        }
        if self.drag.is_some() {
            return false;
        }
        if self.grip.is_none() {
            let Some(controls) = Controls::selected(self, editor, paper, scale) else {
                return false;
            };
            let hovered = pointer
                .filter(|_| response.contains_pointer())
                .and_then(|at| controls.hit(at));
            for &(kind, at) in &controls.points {
                kind.paint(painter, at, hovered == Some(kind));
            }
            if let Some(kind) = hovered {
                response.ctx.set_cursor_icon(kind.cursor());
                response.clone().on_hover_text_at_pointer(kind.hint());
            }
            let Some(origin) = press.filter(|_| response.contains_pointer()) else {
                return false;
            };
            let Some(kind) = controls.hit(origin) else {
                return false;
            };
            let targets = self
                .parameters
                .schedule_placements
                .iter()
                .filter(|p| controls.sequence.adjacent(p))
                .map(|p| {
                    let r = p.paper_rect_mm;
                    (
                        p.id,
                        egui::Rect::from_min_max(
                            paper_to_screen(r.min_mm, paper, scale),
                            paper_to_screen(r.max_mm, paper, scale),
                        ),
                    )
                })
                .collect();
            self.grip = Some(Drag {
                kind,
                before: Layout::capture(self, controls.id),
                controls,
                origin,
                scale,
                targets,
                last_edit: None,
            });
        }
        let mut drag = self.grip.take().expect("captured schedule grip");
        response.ctx.set_cursor_icon(drag.kind.cursor());
        let Some(at) = pointer.filter(|_| down || released) else {
            drag.before.stage(self);
            return true;
        };
        let valid = response.rect.contains(at);
        if drag.kind == Grip::Merge {
            for &(_, rect) in &drag.targets {
                let stroke = if rect.contains(at) { 3. } else { 1.5 };
                painter.rect_stroke(
                    rect,
                    2.,
                    egui::Stroke::new(stroke, theme::ACCENT),
                    egui::StrokeKind::Inside,
                );
            }
        }
        if !valid || drag.kind == Grip::Merge && !drag.targets.iter().any(|(_, r)| r.contains(at)) {
            if drag.last_edit.take().is_some() {
                drag.before.clone().stage(self);
            }
            self.grip_notice = None;
        } else if let Err(error) = drag.update(self, editor, at) {
            drag.last_edit = None;
            drag.before.clone().stage(self);
            self.grip_notice = Some(error.to_string());
        } else {
            self.grip_notice = None;
        }
        if !released {
            drag.kind.paint(painter, at, true);
            let title = match drag.last_edit {
                Some(Edit::Split(n)) => {
                    format!("{} + {} rows", n, drag.controls.sequence.rows() - n)
                }
                Some(Edit::Rows(n)) => format!("{n} rows"),
                Some(Edit::MergeInto(_)) => "Merge segments".into(),
                _ => drag.kind.hint().to_owned(),
            };
            let title = self.grip_notice.as_deref().unwrap_or(&title);
            let text = painter.layout_no_wrap(
                title.into(),
                egui::FontId::proportional(12.),
                egui::Color32::WHITE,
            );
            let mut pos = at + egui::vec2(14., -25.);
            pos.x = pos
                .x
                .min(response.rect.right() - text.size().x - 8.)
                .max(response.rect.left() + 8.);
            pos.y = pos.y.max(response.rect.top() + 6.);
            let bg = if self.grip_notice.is_some() {
                theme::ERROR
            } else {
                theme::TEXT
            };
            painter.rect_filled(
                egui::Rect::from_min_size(pos, text.size()).expand(4.),
                4.,
                bg,
            );
            painter.galley(pos, text, egui::Color32::WHITE);
            self.grip = Some(drag);
        }
        response.ctx.request_repaint();
        true
    }
}
