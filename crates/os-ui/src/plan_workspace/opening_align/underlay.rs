//! Transient reference plans share the native plan worker. Only the selected
//! floor's visible walls and opening symbols participate in drawing and picks.
use super::*;
use os_geometry::plan::{PlanFootprint, PlanRole};

pub(super) struct Choice {
    context: PlanContext,
    elevation: f64,
    label: String,
}

pub(super) fn choices(editor: &Editor, active: Id) -> Vec<Choice> {
    let model = editor.document.model();
    let mut plans: Vec<_> = model
        .views
        .values()
        .filter_map(|v| {
            let level = wall_level_copy::destination_level(model, active, v.id()).ok()?;
            let p = &model.levels[&level].parameters;
            Some(Choice {
                context: editor.native_plan_context(v.id()).ok()?,
                elevation: p.elevation,
                label: format!("{} · {} ({:+.2} m)", v.parameters.name, p.name, p.elevation),
            })
        })
        .collect();
    plans.sort_by(|a, b| {
        b.elevation
            .total_cmp(&a.elevation)
            .then(a.label.cmp(&b.label))
            .then(a.context.view_id.cmp(&b.context.view_id))
    });
    plans
}

pub(super) struct Reference {
    ticket: Id,
    pub context: PlanContext,
    geometry: Option<Result<Geometry>>,
}

impl Draft {
    pub(super) fn reference_menu(&mut self, ui: &mut egui::Ui, editor: &Editor) {
        if self.choices.is_empty() {
            return;
        }
        if self.target == Target::Grid {
            self.reference = None;
            ui.weak("Grids in active plan");
            return;
        }
        let selected = self.reference.as_ref().map(|r| r.context.view_id);
        let label = selected.map_or_else(
            || "From active plan".into(),
            |id| {
                let name = &editor.document.model().views[&id].parameters.name;
                let mut title: String = name.chars().take(22).collect();
                if title.len() < name.len() {
                    title.push('…');
                }
                format!("From {title}")
            },
        );
        let mut next = selected;
        ui.menu_button(label, |ui| {
            ui.set_max_width(320.);
            if ui
                .selectable_value(&mut next, None, "Active plan")
                .clicked()
            {
                ui.close();
            }
            ui.separator();
            egui::ScrollArea::vertical()
                .max_height(220.)
                .show(ui, |ui| {
                    for choice in &self.choices {
                        if ui
                            .selectable_value(
                                &mut next,
                                Some(choice.context.view_id),
                                &choice.label,
                            )
                            .clicked()
                        {
                            ui.close();
                        }
                    }
                });
        })
        .response
        .on_hover_text(
            selected
                .and_then(|id| self.choices.iter().find(|c| c.context.view_id == id))
                .map_or(
                    "Choose a reference plan on another level of this building",
                    |c| c.label.as_str(),
                ),
        );
        if next != selected {
            self.reference = self
                .choices
                .iter()
                .find(|c| Some(c.context.view_id) == next)
                .map(|choice| Reference {
                    ticket: Id::new(),
                    context: choice.context,
                    geometry: None,
                });
            ui.ctx().request_repaint();
        }
        if let Some(reference) = &self.reference {
            match &reference.geometry {
                None => {
                    ui.spinner();
                }
                Some(Err(e)) => {
                    ui.colored_label(theme::ERROR, e.to_string());
                }
                Some(Ok(g))
                    if !g
                        .lines
                        .iter()
                        .any(|l| l.opening == matches!(self.target, Target::Opening(_))) =>
                {
                    ui.weak(if self.target.is_wall() {
                        "No visible walls"
                    } else {
                        "No visible openings"
                    });
                }
                Some(Ok(_)) => {
                    ui.colored_label(SYMBOL, "Pick in teal");
                }
            }
        }
    }

    pub(in crate::plan_workspace) fn paint_reference(
        &self,
        painter: &egui::Painter,
        camera: PlanCamera,
        rect: egui::Rect,
    ) {
        let Some(Ok(g)) = self.reference.as_ref().and_then(|r| r.geometry.as_ref()) else {
            return;
        };
        let size = [f64::from(rect.width()), f64::from(rect.height())];
        let position = |p: Point2| rect.min + egui::vec2(p.x as f32, p.y as f32);
        let bounds = os_geometry::plan::PlanCrop {
            min: Point2::default(),
            max: Point2::new(size[0], size[1]),
        };
        for line in &g.lines {
            let [Ok(a), Ok(b)] = line.ends.map(|p| camera.project(p, size)) else {
                continue;
            };
            if let Some((a, b)) = clip_plan_segment(a, b, Some(bounds)) {
                let priority = line.opening == matches!(self.target, Target::Opening(_));
                let stroke = if priority {
                    egui::Stroke::new(1.8, SYMBOL)
                } else {
                    egui::Stroke::new(1., CONTEXT)
                };
                painter.line_segment([position(a), position(b)], stroke);
            }
        }
    }
}

// Keep the active drawing installed while the single native job slot is borrowed.
// A ticket also distinguishes an abandoned request from a later pick of the same view.
impl PlanWorkspace {
    pub(in crate::plan_workspace) fn queue_reference(&mut self, editor: &Editor) {
        let Some(draft) = self.opening_align.as_mut() else {
            return;
        };
        let Some(r) = draft.reference.as_mut() else {
            return;
        };
        if r.geometry.is_some()
            || self.desired != Some(draft.context)
            || editor.native_plan_context(r.context.view_id).ok() != Some(r.context)
        {
            return;
        }
        match native_plan_job(editor, r.context.view_id, None) {
            Ok(job) => {
                self.pending = Some((job, true));
                self.reference_ticket = Some(r.ticket);
            }
            Err(e) => r.geometry = Some(Err(e)),
        }
    }

    pub(in crate::plan_workspace) fn finish_reference(
        &mut self,
        editor: &Editor,
        ticket: Id,
        result: Result<PlanDrawing>,
    ) {
        let Some(draft) = self.opening_align.as_mut() else {
            return;
        };
        let Some(r) = draft.reference.as_mut() else {
            return;
        };
        if r.ticket == ticket
            && self.desired == Some(draft.context)
            && editor.native_plan_context(r.context.view_id).ok() == Some(r.context)
        {
            r.geometry = Some(result.and_then(|drawing| {
                Geometry::derive(editor.document.model(), draft.context, r.context, &drawing)
            }));
        }
    }
}

pub(in crate::plan_workspace) const SYMBOL: egui::Color32 = egui::Color32::from_rgb(0, 118, 113);
const CONTEXT: egui::Color32 = egui::Color32::from_rgb(114, 168, 166);

struct Line {
    id: Id,
    opening: bool,
    ends: [Point2; 2],
}
#[derive(Default)]
struct Geometry {
    lines: Vec<Line>,
    walls: Vec<(Id, PlanFootprint)>,
}

pub(super) fn convert(from: PlanContext, to: PlanContext, p: Point2) -> Result<Point2> {
    to.basis.world_to_plane(from.basis.plane_to_world(p)?)
}

impl Geometry {
    fn derive(
        model: &os_model::Model,
        active: PlanContext,
        source: PlanContext,
        drawing: &PlanDrawing,
    ) -> Result<Self> {
        let level = wall_level_copy::destination_level(model, active.view_id, source.view_id)?;
        let on_floor = |id| {
            model
                .walls
                .get(&id)
                .is_some_and(|w| w.parameters.level == level)
        };
        let mut g = Self::default();
        let mut add = |id, opening, a, b| -> Result<()> {
            let a = convert(source, active, a)?;
            let b = convert(source, active, b)?;
            if let Some((a, b)) = clip_plan_segment(a, b, active.crop)
                && a != b
            {
                g.lines.push(Line {
                    id,
                    opening,
                    ends: [a, b],
                });
            }
            Ok(())
        };
        for item in drawing.items(source)?.iter().filter(|i| on_floor(i.entity)) {
            for (a, b) in item.outline() {
                add(item.entity, false, a, b)?;
            }
            if item.footprint.role != PlanRole::Overhead {
                g.walls.push((item.entity, item.footprint.clone()));
            }
        }
        for line in drawing.provider_lines(source)? {
            if drawing.is_native_line(line.entity)
                && model
                    .openings
                    .get(&line.entity)
                    .is_some_and(|o| on_floor(o.parameters.host))
            {
                add(line.entity, true, line.start, line.end)?;
            }
        }
        // A crop can fall entirely inside a thick wall. Do not allow a
        // footprint to capture clicks if no reference stroke survives.
        let visible: BTreeSet<_> = g
            .lines
            .iter()
            .filter(|l| !l.opening)
            .map(|l| l.id)
            .collect();
        g.walls.retain(|(id, _)| visible.contains(id));
        Ok(g)
    }
}

impl Reference {
    pub(super) fn pick(
        &self,
        active: PlanContext,
        point: Point2,
        scale: f64,
        target: Target,
    ) -> Result<Id> {
        let g = match &self.geometry {
            Some(Ok(g)) => g,
            Some(Err(e)) => return Err(Error::Invalid(e.to_string())),
            None => return Err(Error::Invalid("Wait for the reference plan".into())),
        };
        let source_point = convert(active, self.context, point)?;
        ensure(
            point_in_plan_crop(active, point) && point_in_plan_crop(self.context, source_point),
            "Pick inside both plan crops",
        )?;
        let opening = matches!(target, Target::Opening(_));
        if !opening
            && let Some((id, _)) = g.walls.iter().rev().find(|(_, f)| f.contains(source_point))
        {
            return Ok(*id);
        }
        // Distances in the active plane keep the hit radius independent of both
        // plans' print scales, rotations and screen pixel density.
        g.lines
            .iter()
            .rev()
            .filter(|l| l.opening == opening)
            .filter_map(|l| {
                let [start, end] = l.ends;
                let path = WallPath::Straight { start, end };
                let d = path.point(path.project(point)).distance(point) * scale;
                (d <= 7.).then_some((d, l.id))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id)| id)
            .ok_or_else(|| {
                Error::Invalid(
                    if opening {
                        "Pick a teal door or window in the reference plan"
                    } else {
                        "Pick a teal wall in the reference plan"
                    }
                    .into(),
                )
            })
    }
}
