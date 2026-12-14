//! One-placement center choices. References are distances along the host axis,
//! so reversed walls and signed arcs use the same calculation.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Reference {
    host: Id,
    station: f64,
    drawing: Id,
}

#[derive(Clone, Copy, Default)]
enum Mode {
    #[default]
    Session,
    Raw,
    Wall,
    Equal,
    Between(Option<Reference>),
}

#[derive(Clone, Copy, Default)]
pub(super) struct Intent {
    mode: Mode,
    prefix_time: Option<f64>,
}

impl Intent {
    pub(super) fn awaiting_first(self) -> bool {
        matches!(self.mode, Mode::Between(None))
    }

    pub(super) fn anchored(self) -> bool {
        matches!(self.mode, Mode::Between(Some(_)))
    }

    pub(super) fn centered(self) -> bool {
        matches!(self.mode, Mode::Wall | Mode::Equal | Mode::Between(Some(_)))
    }

    pub(super) fn keep_centered(self) -> bool {
        matches!(self.mode, Mode::Equal)
    }

    pub(super) fn anchor(&mut self, reference: Reference) {
        self.mode = Mode::Between(Some(reference));
        self.prefix_time = None;
    }

    pub(super) fn menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("Placement snap", |ui| {
            for (name, keys, mode) in [
                ("Wall midpoint", "SM", Mode::Wall),
                ("Keep centered", "", Mode::Equal),
                ("Between two points", "S2", Mode::Between(None)),
                ("Use pointer", "SO", Mode::Raw),
                ("Restore settings", "SS", Mode::Session),
            ] {
                let selected = std::mem::discriminant(&self.mode) == std::mem::discriminant(&mode);
                if ui
                    .add(
                        egui::Button::new(name)
                            .shortcut_text(keys)
                            .selected(selected),
                    )
                    .clicked()
                {
                    self.mode = mode;
                    self.prefix_time = None;
                    ui.close();
                }
            }
        });
    }

    pub(super) fn keyboard(&mut self, ctx: &egui::Context, allowed: bool) {
        if !allowed {
            self.prefix_time = None;
            return;
        }
        if let Some(key) = wall_snaps::shortcut(ctx, &mut self.prefix_time) {
            self.mode = match key {
                egui::Key::M => Mode::Wall,
                egui::Key::Num2 => Mode::Between(None),
                egui::Key::O => Mode::Raw,
                egui::Key::S => Mode::Session,
                _ => return,
            };
        }
    }

    pub(super) fn paint(
        self,
        painter: &egui::Painter,
        model: &Model,
        context: PlanContext,
        view: (PlanCamera, egui::Rect),
        first_hover: Option<Reference>,
        preview: Option<&OpeningPlacementPreview>,
    ) {
        let (camera, canvas) = view;
        let prompt = if self.prefix_time.is_some() {
            "SM wall midpoint · S2 between points · SO pointer · SS reset"
        } else {
            match self.mode {
                Mode::Session => return,
                Mode::Raw => "Use pointer · SS to reset",
                Mode::Wall => "Wall midpoint · pick a wall · SS to reset",
                Mode::Equal => "Keep centered · pick a wall to lock equal end gaps · SS to reset",
                Mode::Between(None) => {
                    "Between points · pick the first wall reference · SS to reset"
                }
                Mode::Between(Some(_)) => {
                    "Between points · pick a second reference on the same wall · SS to reset"
                }
            }
        };
        painter.text(
            canvas.left_bottom() + egui::vec2(8., -8.),
            egui::Align2::LEFT_BOTTOM,
            prompt,
            egui::FontId::proportional(12.),
            theme::TEXT,
        );
        let mark = |host, station, label, color| {
            let Some(wall) = model.walls.get(&host) else {
                return;
            };
            let Some(at) = crate::opening_tools::spacing::project(
                wall.parameters.path.point(station),
                context,
                camera,
                canvas,
            ) else {
                return;
            };
            painter.circle_filled(at, 4., theme::CANVAS);
            painter.circle_stroke(at, 4., egui::Stroke::new(1.5, color));
            painter.text(
                at + egui::vec2(6., -7.),
                egui::Align2::LEFT_BOTTOM,
                label,
                egui::FontId::proportional(12.),
                color,
            );
        };
        if let Mode::Between(first) = self.mode
            && let Some(point) = first.or(first_hover)
        {
            mark(point.host, point.station, "1", theme::ACCENT);
        }
        if self.centered()
            && let Some(p) = preview
        {
            let center = p.parameters.offset + p.resolved.width * 0.5;
            let label = if let Mode::Between(Some(first)) = self.mode {
                mark(p.host, 2. * center - first.station, "2", theme::ACCENT);
                "Midpoint"
            } else if self.keep_centered() {
                "EQ · wall midpoint"
            } else {
                "Wall midpoint"
            };
            mark(
                p.host,
                center,
                label,
                if p.message.is_none() {
                    theme::ACCENT
                } else {
                    theme::ERROR
                },
            );
        }
    }
}

impl SnapOptions {
    pub(super) fn station_query(
        self,
        camera: PlanCamera,
        viewport: [f64; 2],
        pointer: Point2,
    ) -> os_render::snapping::SnapQuery {
        let mut q = self
            .point_query(camera, viewport, pointer, None, None)
            .query;
        q.radius_pixels = 10.;
        q.axis_extensions = false;
        q
    }
}

impl OpeningPlacementDraft {
    pub(super) fn reference(
        &self,
        model: &Model,
        drawing: &PlanDrawing,
        camera: PlanCamera,
        viewport: [f64; 2],
        pointer: Point2,
    ) -> Result<Option<Reference>> {
        let hit = opening_width_station(
            model,
            drawing,
            self.context,
            self.width_snaps.station_query(camera, viewport, pointer),
        )?;
        Ok(hit.map(|(host, station)| Reference {
            host,
            station,
            drawing: drawing.identity(),
        }))
    }

    pub(super) fn placement_station(
        &self,
        model: &Model,
        drawing: &PlanDrawing,
        context: PlanContext,
        camera: PlanCamera,
        viewport: [f64; 2],
        pointer: Point2,
    ) -> Result<Option<(Id, f64)>> {
        os_core::ensure(
            self.context == context,
            "Opening placement context is stale",
        )?;
        let raw = || opening_host_hit(model, drawing, context, camera, viewport, pointer);
        if self.exact_position.is_some() || self.draw_width {
            return raw();
        }
        let (host, station) = match self.snap.mode {
            Mode::Session if self.exact_width.is_exact() => {
                return opening_width_station(
                    model,
                    drawing,
                    context,
                    self.width_snaps.station_query(camera, viewport, pointer),
                );
            }
            Mode::Raw | Mode::Session => return raw(),
            Mode::Wall | Mode::Equal => {
                let Some((id, _)) = raw()? else {
                    return Ok(None);
                };
                (id, model.walls[&id].parameters.length() * 0.5)
            }
            Mode::Between(None) => return Ok(None),
            Mode::Between(Some(first)) => {
                os_core::ensure(
                    first.drawing == drawing.identity(),
                    "The reference drawing changed. Pick the first point again",
                )?;
                let Some(other) = self.reference(model, drawing, camera, viewport, pointer)? else {
                    return Ok(None);
                };
                os_core::ensure(
                    first.host == other.host,
                    "Pick both references on the same wall",
                )?;
                os_core::ensure(
                    (first.station - other.station).abs() > 1e-6,
                    "Pick two distinct wall references",
                )?;
                (first.host, (first.station + other.station) * 0.5)
            }
        };
        let center = model.walls[&host].parameters.path.point(station);
        let plane = context.basis.world_to_plane(center)?;
        let pixel = camera.project(plane, viewport)?;
        os_core::ensure(
            point_in_plan_crop(context, plane)
                && (0.0..=viewport[0]).contains(&pixel.x)
                && (0.0..=viewport[1]).contains(&pixel.y),
            "Opening midpoint is outside the visible plan",
        )?;
        Ok(Some((host, station)))
    }
}
