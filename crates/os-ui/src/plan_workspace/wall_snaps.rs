//! One-pick wall snap overrides. The gesture owns the whole transient state,
//! including an unfinished two-key shortcut. No session preference is written.
use super::SnapOptions;
use crate::plan_gesture::{NextWallSnap, WallGesture};
use eframe::egui::{self, Key};

/// Collect an unmodified two-key snap shortcut inside the active tool.
/// Each draft owns its prefix so changing tools cannot complete an old shortcut.
pub(super) fn shortcut(ctx: &egui::Context, prefix: &mut Option<f64>) -> Option<Key> {
    let choice = ctx.input(|input| {
        if prefix.is_some_and(|time| input.time - time >= 2.) {
            *prefix = None;
        }
        let mut choice = None;
        for event in &input.events {
            let egui::Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } = event
            else {
                continue;
            };
            if modifiers.any() {
                *prefix = None;
            } else if prefix.take().is_some() {
                choice = Some(*key);
            } else if *key == Key::S {
                *prefix = Some(input.time);
            }
        }
        choice
    });
    if prefix.is_some() {
        ctx.request_repaint_after(std::time::Duration::from_secs(2));
    }
    choice
}

impl NextWallSnap {
    const CHOICES: [(Key, Self, &'static str); 10] = [
        (Key::E, Self::Endpoint, "Endpoint"),
        (Key::I, Self::Intersection, "Intersection"),
        (Key::P, Self::Perpendicular, "Perpendicular"),
        (Key::T, Self::Tangent, "Tangent"),
        (Key::M, Self::Midpoint, "Midpoint"),
        (Key::C, Self::Center, "Center"),
        (Key::Q, Self::Quadrant, "Quadrant"),
        (Key::N, Self::Nearest, "Nearest"),
        (Key::O, Self::Off, "Snaps off for one point"),
        (Key::S, Self::Session, "Restore session settings"),
    ];

    fn available(self, anchored: bool) -> bool {
        anchored || !matches!(self, Self::Perpendicular | Self::Tangent)
    }

    pub(super) fn needs_target(self) -> bool {
        !matches!(self, Self::Off | Self::Session)
    }

    pub(super) fn options(self, session: SnapOptions) -> SnapOptions {
        if self == Self::Session {
            return session;
        }
        SnapOptions {
            enabled: self != Self::Off,
            endpoints: self == Self::Endpoint,
            intersections: self == Self::Intersection,
            perpendicular: self == Self::Perpendicular,
            tangents: self == Self::Tangent,
            centers: self == Self::Center,
            quadrants: self == Self::Quadrant,
            midpoints: self == Self::Midpoint,
            nearest: self == Self::Nearest,
            axis_extensions: false,
        }
    }
}

impl WallGesture {
    pub(super) fn next_snap_menu(&mut self, ui: &mut egui::Ui) {
        if self.is_trim_extend() || self.has_exact_destination() {
            return;
        }
        ui.menu_button("Next wall point", |ui| {
            for (key, choice, label) in NextWallSnap::CHOICES {
                let button = egui::Button::new(label)
                    .selected(self.next_snap == choice)
                    .shortcut_text(format!("S{key:?}"));
                if ui
                    .add_enabled(choice.available(self.start.is_some()), button)
                    .clicked()
                {
                    self.next_snap = choice;
                    self.snap_prefix_time = None;
                    ui.close();
                }
            }
        });
    }

    pub(super) fn wall_snap_input(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        canvas: &egui::Response,
    ) {
        if self.is_trim_extend() || self.has_exact_destination() {
            self.clear_next_snap();
            return;
        }
        let rect = canvas.rect;
        if ctx.memory(|m| {
            m.top_modal_layer().is_some() || m.focused().is_some_and(|id| id != canvas.id)
        }) || egui::Popup::is_any_open(ctx)
        {
            self.snap_prefix_time = None;
            return;
        }
        if let Some(key) = shortcut(ctx, &mut self.snap_prefix_time)
            && let Some((_, choice, _)) = NextWallSnap::CHOICES.iter().find(|(k, _, _)| *k == key)
            && choice.available(self.start.is_some())
        {
            self.next_snap = *choice;
        }
        let hint = if self.snap_prefix_time.is_some() {
            "S … choose a snap".to_owned()
        } else if self.next_snap != NextWallSnap::Session
            && let Some((_, _, label)) = NextWallSnap::CHOICES
                .iter()
                .find(|(_, choice, _)| *choice == self.next_snap)
        {
            format!("Next point · {label}   (SS to reset)")
        } else {
            return;
        };
        painter.text(
            rect.left_bottom() + egui::vec2(8., -8.),
            egui::Align2::LEFT_BOTTOM,
            hint,
            egui::FontId::proportional(12.),
            crate::theme::TEXT,
        );
    }

    pub(super) fn clear_next_snap(&mut self) {
        self.next_snap = NextWallSnap::Session;
        self.snap_prefix_time = None;
    }
}
