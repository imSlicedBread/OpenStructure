//! One-time or locked alignment of a selected opening to a visible model reference.
use super::*;
use os_core::ensure;
use os_model::{
    AlignmentReference, AlignmentTarget as Target, OpeningAlignment, OpeningAnchor as Anchor,
    OpeningProjection, WallPath,
};

pub(super) mod underlay;

pub(super) struct Draft {
    choices: Vec<underlay::Choice>,
    reference: Option<underlay::Reference>,
    guard: crate::opening_tools::OpeningRehost,
    pub locked: bool,
    pub anchor: Anchor,
    pub target: Target,
    context: PlanContext,
}

pub(super) struct Preview {
    pub parameters: OpeningParams,
    pub lock: Option<os_model::OpeningClearance>,
    pub drawing: PlanDrawing,
    pub guide: Guide,
}

/// A curved guide follows the chosen axis or face. Both markers and strokes
/// are already in the view plane and clipped to the active model crop.
pub(super) struct Guide {
    pub markers: [Point2; 2],
    pub strokes: Vec<[Point2; 2]>,
}

impl Draft {
    fn begin(app: &DesktopApp) -> Result<Self> {
        ensure(
            app.plans.active_sheet.is_none()
                && app.selected_ids.len() == 1
                && app
                    .selected
                    .is_some_and(|id| app.selected_ids.contains(&id)),
            "Select one visible door or window in a floor plan",
        )?;
        let drawing = app
            .plans
            .drawing
            .as_ref()
            .ok_or_else(|| Error::Invalid("Wait for the plan drawing".into()))?;
        let guard = crate::opening_tools::OpeningRehost::begin(
            &app.editor,
            app.plans.active,
            app.selected,
            drawing,
        )?;
        Ok(Self {
            choices: underlay::choices(&app.editor, app.plans.active.unwrap()),
            reference: None,
            guard,
            locked: false,
            anchor: Anchor::Center,
            target: Target::Opening(Anchor::Center),
            context: app.editor.native_plan_context(app.plans.active.unwrap())?,
        })
    }

    pub fn controls(&mut self, ui: &mut egui::Ui, editor: &Editor) {
        use crate::opening_tools::{anchor_name, target_name};
        ui.menu_button(format!("Align {}", anchor_name(self.anchor)), |ui| {
            for anchor in [Anchor::Start, Anchor::Center, Anchor::End] {
                if ui
                    .selectable_value(&mut self.anchor, anchor, anchor_name(anchor))
                    .clicked()
                {
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text("Start and End follow the selected opening's wall direction");
        ui.menu_button(format!("To {}", target_name(self.target)), |ui| {
            for target in [
                Target::Opening(Anchor::Start),
                Target::Opening(Anchor::Center),
                Target::Opening(Anchor::End),
                Target::Grid,
                Target::WallAxis,
                Target::LeftFace,
                Target::RightFace,
            ] {
                if target == Target::Grid || target == Target::WallAxis {
                    ui.separator();
                }
                if ui
                    .selectable_value(&mut self.target, target, target_name(target))
                    .clicked()
                {
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text(
            "Jambs and left/right faces follow the reference wall's Start to End direction. A curved wall must cross the host once within its sweep.",
        );
        self.reference_menu(ui, editor);
        ui.checkbox(&mut self.locked, "Lock alignment")
            .on_hover_text("Follow future edits to this reference. Unlock in Edit opening.");
    }

    pub fn id(&self) -> Id {
        self.guard.id
    }
    pub fn host(&self) -> Id {
        self.guard.host()
    }

    fn current(&self, app: &DesktopApp) -> bool {
        app.plans.active_sheet.is_none()
            && app.selected_ids.len() == 1
            && app.selected_ids.contains(&self.id())
            && self.reference.as_ref().is_none_or(|r| {
                app.editor.native_plan_context(r.context.view_id).ok() == Some(r.context)
            })
            && self.guard.current(
                &app.editor,
                app.plans.active,
                app.selected,
                app.plans.drawing.as_ref(),
            )
    }

    pub fn candidate(
        &self,
        editor: &Editor,
        drawing: &PlanDrawing,
        camera: PlanCamera,
        viewport: [f64; 2],
        pointer: Point2,
    ) -> Result<Preview> {
        let model = editor.document.model();
        let point = camera.unproject(pointer, viewport)?;
        let reference = if let Some(source) = &self.reference {
            source.pick(self.context, point, camera.pixels_per_metre, self.target)?
        } else {
            let reference = match self.target {
                Target::Grid => drawing
                    .pick_grid_screen(self.context, camera, viewport, pointer, 7.)?
                    .ok_or_else(|| Error::Invalid("Choose a visible architectural grid".into()))?,
                Target::Opening(_) => drawing
                    .pick_screen(self.context, camera, viewport, pointer, 7.)?
                    .filter(|id| model.openings.contains_key(id))
                    .ok_or_else(|| {
                        Error::Invalid("Choose a visible reference door or window".into())
                    })?,
                _ => drawing
                    .pick_screen(self.context, camera, viewport, pointer, 7.)?
                    .filter(|id| model.walls.contains_key(id))
                    .ok_or_else(|| {
                        Error::Invalid("Choose a visible wall on the active level".into())
                    })?,
            };
            if self.target != Target::Grid {
                let wall = model
                    .openings
                    .get(&reference)
                    .map_or(reference, |o| o.parameters.host);
                ensure(
                    model.walls[&wall].parameters.level
                        == model.walls[&self.host()].parameters.level,
                    "Choose a reference on this level or select its floor plan first",
                )?;
            }
            reference
        };
        let rule = OpeningAlignment {
            anchor: self.anchor,
            reference,
            target: self.target,
        };
        let projection = model.opening_projection(self.id(), rule)?;
        let guide = guide_points(
            self.context,
            projection,
            Some(point),
            self.reference.as_ref().map(|r| r.context),
        )?;
        let offset = projection.offset;
        let lock = self.locked.then(|| rule.clearance());
        let mut candidate = model.clone();
        if let Some(lock) = lock {
            ensure(
                model
                    .opening_clearances
                    .get(&self.id())
                    .is_none_or(|old| *old == lock),
                "Release the existing opening lock in properties before locking alignment",
            )?;
            candidate.opening_clearances.insert(self.id(), lock);
        } else {
            let parameters = &mut candidate.openings.get_mut(&self.id()).unwrap().parameters;
            if (offset - parameters.offset).abs() > 1e-9 {
                parameters.offset = offset;
            }
        }
        candidate.settle_opening_clearances(model)?;
        let parameters = candidate.openings[&self.id()].parameters.clone();
        candidate.validate()?;
        crate::opening_tools::panel_mesh(&candidate, self.id())?;
        let drawing = crate::opening_tools::dependent_opening_preview(
            model,
            &candidate,
            self.id(),
            self.context,
        )?;
        Ok(Preview {
            parameters,
            lock,
            drawing,
            guide,
        })
    }
}

impl DesktopApp {
    pub(crate) fn begin_opening_align(&mut self) {
        match Draft::begin(self) {
            Ok(draft) => {
                self.cancel_plan_wall();
                self.cancel_opening_placement();
                self.cancel_opening_controls();
                self.cancel_aligned_dimension();
                self.plans.crop.mode = None;
                self.plans.column_placement = None;
                self.plans.casework_placement = None;
                self.plans.floor_sketch = None;
                self.plans.floor_hole_sketch = None;
                self.plans.ceiling_draft = None;
                self.plans.section_placement = None;
                self.plans.room_placement_active = false;
                self.plans.area_selection.cancel();
                self.opening_draft = None;
                self.plans.opening_align = Some(draft);
                self.report(
                    Ok(()),
                    "Choose the moving jamb or center, then pick the reference. Escape cancels.",
                );
            }
            Err(e) => self.report(Err(e), ""),
        }
    }

    pub(super) fn validate_opening_align(&mut self, ctx: &egui::Context) {
        if self
            .plans
            .opening_align
            .as_ref()
            .is_some_and(|d| !d.current(self))
            || ctx.input(|i| {
                i.key_pressed(egui::Key::Escape)
                    || i.events
                        .iter()
                        .any(|e| matches!(e, egui::Event::PointerGone))
            })
            || (self.plans.opening_align_claimed
                && ctx.input(|i| !i.pointer.primary_down() && !i.pointer.primary_released()))
        {
            self.plans.opening_align = None;
        }
    }
}

fn guide_points(
    context: PlanContext,
    projection: OpeningProjection,
    pointer: Option<Point2>,
    source: Option<PlanContext>,
) -> Result<Guide> {
    let plane = |point| context.basis.world_to_plane(point);
    // The follower belongs to the active view. Clip reference geometry in
    // both view planes, even when their crops are rotated relative to each other.
    let clip = |a, b| -> Result<Option<(Point2, Point2)>> {
        let (a, b) = if let Some(view) = source.filter(|s| s.crop.is_some()) {
            let Some((a, b)) = clip_plan_segment(
                underlay::convert(context, view, a)?,
                underlay::convert(context, view, b)?,
                view.crop,
            ) else {
                return Ok(None);
            };
            (
                underlay::convert(view, context, a)?,
                underlay::convert(view, context, b)?,
            )
        } else {
            (a, b)
        };
        os_render::plan::crop_dimension_segment(context, a, b)
    };
    let aligned = plane(projection.point)?;
    ensure(
        point_in_plan_crop(context, aligned),
        "Aligned point is outside the plan crop",
    )?;
    let outside = || Error::Invalid("Reference is outside the plan crop".into());
    let (a, b) = match projection.reference {
        AlignmentReference::Opening(p) => (plane(p)?, plane(p)?),
        AlignmentReference::Datum(path @ WallPath::CircularArc { .. }) => {
            let count = path.display_segments(0.)?;
            let mut strokes = Vec::with_capacity(count);
            let mut start = plane(path.start())?;
            for i in 1..=count {
                let end = plane(path.point(path.length() * i as f64 / count as f64))?;
                if let Some((a, b)) = clip(start, end)? {
                    strokes.push([a, b]);
                }
                start = end;
            }
            // Keep the picking marker on the analytic arc. If the face at the
            // pointer is cropped, use a visible end just as for a selected lock.
            let foot = pointer
                .map(|p| {
                    let world = context.basis.plane_to_world(p)?;
                    plane(path.point(path.project(world)))
                })
                .transpose()?;
            let marker = foot
                .filter(|&p| {
                    point_in_plan_crop(context, p)
                        && source.is_none_or(|s| {
                            underlay::convert(context, s, p).is_ok_and(|q| point_in_plan_crop(s, q))
                        })
                })
                .or_else(|| {
                    strokes
                        .iter()
                        .flatten()
                        .copied()
                        .max_by(|a, b| a.distance(aligned).total_cmp(&b.distance(aligned)))
                })
                .ok_or_else(outside)?;
            ensure(
                !strokes.is_empty(),
                "Reference arc is outside the plan crop",
            )?;
            return Ok(Guide {
                markers: [aligned, marker],
                strokes,
            });
        }
        AlignmentReference::Datum(path) => (plane(path.start())?, plane(path.end())?),
    };
    let (a, b) = clip(a, b)?.ok_or_else(outside)?;
    let marker = if a == b {
        a
    } else if let Some(p) = pointer {
        let path = WallPath::Straight { start: a, end: b };
        path.point(path.project(p))
    } else if aligned.distance(a) > aligned.distance(b) {
        a
    } else {
        b
    };
    Ok(Guide {
        markers: [aligned, marker],
        strokes: vec![[aligned, marker]],
    })
}

/// The lock stays in force when its host, symbol or reference is hidden.
pub(super) fn locked_guide(
    model: &os_model::Model,
    drawing: &PlanDrawing,
    context: PlanContext,
    id: Id,
) -> Option<Guide> {
    let rule = model.opening_clearances.get(&id)?.alignment_rule()?;
    let lines = drawing.provider_lines(context).ok()?;
    let symbol = |opening| lines.iter().any(|line| line.entity == opening);
    if !symbol(id) {
        return None;
    }
    let visible = match rule.target {
        Target::Opening(_) => symbol(rule.reference),
        Target::Grid => drawing
            .grids(context)
            .ok()?
            .iter()
            .any(|g| g.entity == rule.reference),
        _ => drawing
            .items(context)
            .ok()?
            .iter()
            .any(|item| item.entity == rule.reference),
    };
    if !visible {
        return None;
    }
    guide_points(
        context,
        model.opening_projection(id, rule).ok()?,
        None,
        None,
    )
    .ok()
}

pub(super) fn paint(
    guide: &Guide,
    locked: bool,
    painter: &egui::Painter,
    camera: PlanCamera,
    rect: egui::Rect,
) {
    let project = |p| {
        camera
            .project(p, [f64::from(rect.width()), f64::from(rect.height())])
            .map(|p| rect.min + egui::vec2(p.x as f32, p.y as f32))
    };
    if let [Ok(a), Ok(b)] = guide.markers.map(project) {
        let stroke = egui::Stroke::new(1., theme::ACCENT);
        for segment in &guide.strokes {
            if let [Ok(start), Ok(end)] = segment.map(project) {
                painter.line_segment([start, end], stroke);
            }
        }
        if locked
            && a.distance(b) > 32.
            && let Some(segment) = guide.strokes.get(guide.strokes.len() / 2)
            && let [Ok(start), Ok(end)] = segment.map(project)
        {
            let middle = start.lerp(end, 0.5);
            let stroke = egui::Stroke::new(1.5, theme::ACCENT);
            painter.circle_stroke(middle - egui::vec2(0., 3.), 3., stroke);
            painter.rect_filled(
                egui::Rect::from_center_size(middle + egui::vec2(0., 2.), egui::vec2(10., 7.)),
                1.,
                theme::ACCENT,
            );
        }
        for p in [a, b] {
            painter.circle_stroke(p, 5., egui::Stroke::new(2., theme::ACCENT));
            painter.line_segment(
                [p - egui::vec2(8., 0.), p + egui::vec2(8., 0.)],
                egui::Stroke::new(1., theme::ACCENT),
            );
            painter.line_segment(
                [p - egui::vec2(0., 8.), p + egui::vec2(0., 8.)],
                egui::Stroke::new(1., theme::ACCENT),
            );
        }
    }
}
