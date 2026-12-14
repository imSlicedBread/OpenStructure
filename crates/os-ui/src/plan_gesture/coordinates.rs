//! One coordinate pair per wall pick. Keep explicit world points intact when
//! projecting into rotated plans, including the first two points of an arc.
use super::*;
use eframe::egui;
use os_core::Error;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Space {
    #[default]
    Plan,
    World,
    Relative,
}

#[derive(Default)]
pub(super) struct Coordinates {
    enabled: bool,
    space: Space,
    text: String,
    submit: bool,
    focus: bool,
    pub(super) start_world: Option<Point2>,
    pub(super) bulge_world: Option<Point2>,
}

fn pair(text: &str) -> Result<Point2> {
    let bad = || {
        Error::Invalid(
            "Enter X, Y in metres or separate feet and inches with a comma, e.g. 3 ft, 6 in".into(),
        )
    };
    let (x, y) = if let Some(parts) = text.split_once(',') {
        parts
    } else {
        let mut parts = text.split_whitespace();
        let xy = (parts.next().ok_or_else(bad)?, parts.next().ok_or_else(bad)?);
        if parts.next().is_some() || xy.0.parse::<f64>().is_err() || xy.1.parse::<f64>().is_err() {
            return Err(bad());
        }
        xy
    };
    let point = Point2::new(
        crate::length_input::metres(x).map_err(|_| bad())?,
        crate::length_input::metres(y).map_err(|_| bad())?,
    );
    ensure(point.is_finite(), "Both coordinates must be finite")?;
    Ok(point)
}

impl WallGesture {
    pub(crate) fn uses_coordinates(&self) -> bool {
        self.coordinates.enabled
    }
    pub(crate) fn waiting_for_coordinates(&self) -> bool {
        self.uses_coordinates()
            && self.coordinates.text.trim().is_empty()
            && !self.coordinates.submit
    }
    pub(crate) fn coordinate_submit(&self) -> bool {
        self.coordinates.submit
    }

    pub(crate) fn reset_coordinate_base(&mut self) {
        self.start = None;
        self.coordinates = Coordinates::default();
    }

    pub(crate) fn coordinate_controls(&mut self, ui: &mut egui::Ui) {
        self.coordinate_controls_for_pick(ui, false);
    }

    pub(crate) fn coordinate_controls_for_pick(&mut self, ui: &mut egui::Ui, radial_pivot: bool) {
        let c = &mut self.coordinates;
        c.submit = false;
        if ui
            .selectable_label(c.enabled, "X,Y")
            .on_hover_text("Enter an exact point in metres. Toggle again for pointer input.")
            .clicked()
        {
            c.enabled = !c.enabled;
            c.focus = c.enabled;
            if c.enabled {
                self.length.clear();
                self.angle_degrees.clear();
            }
        }
        if !c.enabled {
            return;
        }
        ui.selectable_value(&mut c.space, Space::Plan, "Plan XY")
            .on_hover_text("From the active plan origin along its axes");
        ui.selectable_value(&mut c.space, Space::World, "World XY")
            .on_hover_text("Absolute model coordinates");
        if self.start.is_some() {
            ui.selectable_value(&mut c.space, Space::Relative, "ΔXY")
                .on_hover_text("Offset along plan axes from the last point or fixed endpoint");
        }
        // Participate in the toolbar's wrap layout even after the assembly summary.
        let field = ui.add(
            egui::TextEdit::singleline(&mut c.text)
                .id(egui::Id::new("wall_coordinate_pair"))
                .desired_width(132.)
                .char_limit(128)
                .hint_text("X, Y (m)"),
        ).on_hover_text("Use a comma between coordinates with units, e.g. 6 ft, -8 in. Plain numbers are metres.");
        if c.focus {
            field.request_focus();
            c.focus = false;
        }
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let button = if radial_pivot {
            "Apply array"
        } else if self.start.is_none() || (self.arc && self.arc_bulge.is_none()) {
            "Set point"
        } else {
            "Apply XY"
        };
        c.submit = ui.button(button).clicked() || enter;
        if enter {
            field.request_focus();
        }
    }

    /// The canvas uses the plan point for feedback. The model consumes the
    /// second value directly to avoid round-tripping typed world coordinates.
    pub(crate) fn coordinate_point(&self) -> Result<(Point2, Point2)> {
        let basis = self.context.basis;
        let p = pair(&self.coordinates.text)?;
        match self.coordinates.space {
            Space::Plan => Ok((p, basis.plane_to_world(p)?)),
            Space::World => Ok((basis.world_to_plane(p)?, p)),
            Space::Relative => {
                let from = self
                    .arc_bulge
                    .or(self.start)
                    .ok_or_else(|| Error::Invalid("Choose a base point first".into()))?;
                let plane = Point2::new(from.x + p.x, from.y + p.y);
                ensure(plane.is_finite(), "Plan coordinate overflow")?;
                let fixed = match self.edit_mode() {
                    Some(WallEdit::ResizeStart) => Some(self.parameters.end()),
                    Some(WallEdit::ResizeEnd) => Some(self.parameters.start()),
                    _ => self
                        .coordinates
                        .bulge_world
                        .or(self.coordinates.start_world),
                };
                let base = match fixed {
                    Some(p) => p,
                    None => basis.plane_to_world(from)?,
                };
                let (s, c) = basis.rotation.sin_cos();
                let world = Point2::new(base.x + (c * p.x - s * p.y), base.y + (s * p.x + c * p.y));
                ensure(world.is_finite(), "World coordinate overflow")?;
                Ok((plane, world))
            }
        }
    }

    pub(super) fn coordinate_translation(&self) -> Result<Point2> {
        let basis = self.context.basis;
        let start = self
            .start
            .ok_or_else(|| Error::Invalid("Choose a base point first".into()))?;
        if self.coordinates.space == Space::World {
            let base = match self.coordinates.start_world {
                Some(p) => p,
                None => basis.plane_to_world(start)?,
            };
            let target = pair(&self.coordinates.text)?;
            return Ok(Point2::new(target.x - base.x, target.y - base.y));
        }
        let mut delta = pair(&self.coordinates.text)?;
        if self.coordinates.space == Space::Plan {
            delta.x -= start.x;
            delta.y -= start.y;
        }
        let (s, c) = basis.rotation.sin_cos();
        Ok(Point2::new(
            c * delta.x - s * delta.y,
            s * delta.x + c * delta.y,
        ))
    }

    pub(crate) fn accept_wall_anchor(&mut self, plane: Point2, world: Option<Point2>) {
        if self.start.is_none() {
            self.start = Some(plane);
            self.coordinates.start_world = world;
        } else {
            self.arc_bulge = Some(plane);
            self.coordinates.bulge_world = world;
        }
        self.coordinates.text.clear();
        self.coordinates.focus = self.uses_coordinates();
        self.coordinates.submit = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wall_coordinates_accept_signed_pairs_only() {
        for text in ["-2.5, +3", " -2.5  3.0 ", "-25e-1,3"] {
            assert_eq!(pair(text).unwrap(), Point2::new(-2.5, 3.));
        }
        for text in [
            "",
            "1",
            "1,",
            "1,2,3",
            "1 2 3",
            "1, 2m",
            "1' 6\"",
            "3ft 4in",
            "2ft, 3/0 in",
            "NaN,0",
            "1e400,0",
            "0,inf",
        ] {
            assert!(pair(text).is_err());
        }
    }
}
