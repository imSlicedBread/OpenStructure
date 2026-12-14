//! A temporary, per-view section volume. One active cache and one gesture
//! are shared by all views. Inactive views retain only their box and camera.
use super::*;
use os_render::{SectionBox, SectionScene};
use std::hash::{DefaultHasher, Hash, Hasher};
mod handles;

#[derive(Clone, Copy)]
pub(super) struct View {
    pub(super) bounds: SectionBox,
    pub(super) grips: bool,
    pub(super) follow: bool,
    pub(super) opening: Option<Id>,
    id: Id,
}

impl View {
    pub(super) fn new(bounds: SectionBox) -> Self {
        Self {
            bounds,
            grips: true,
            follow: false,
            opening: None,
            id: Id::new(),
        }
    }

    pub(super) fn refiltered(self) -> Self {
        Self {
            id: Id::new(),
            ..self
        }
    }
}

/// The legacy projection looks toward the positive horizontal depth
/// axis with increasing screen X. Reverse X for right-handed model-space
/// sections. At yaw = plan rotation + pi the view aligns with plan +X/+Y.
pub(super) fn screen_x(x: f32, width: f32) -> f32 {
    width - x
}

pub(super) fn orient(camera: &mut Camera, bounds: SectionBox, top: bool) {
    camera.yaw = bounds.yaw() + std::f64::consts::PI - if top { 0. } else { 0.40 };
    camera.pitch = if top {
        std::f64::consts::FRAC_PI_2
    } else {
        0.87
    };
}

pub(super) fn floor_bounds<'a>(
    ctx: os_render::plan::PlanContext,
    meshes: impl Iterator<Item = &'a os_geometry::Mesh>,
) -> Result<SectionBox> {
    let yaw = ctx.basis.rotation;
    let z = (ctx.range.depth + ctx.range.cut) * 0.5;
    let height = ctx.range.cut - ctx.range.depth;
    let (x, y, w, d) = if let Some(crop) = ctx.crop {
        let mid = ctx.basis.plane_to_world(Point2::new(
            (crop.min.x + crop.max.x) * 0.5,
            (crop.min.y + crop.max.y) * 0.5,
        ))?;
        (
            mid.x,
            mid.y,
            crop.max.x - crop.min.x,
            crop.max.y - crop.min.y,
        )
    } else {
        // Uncropped plans fit physically intersecting geometry only.
        let bounds = SectionBox::around(
            meshes.filter(|m| {
                m.vertices.iter().any(|v| v.z < ctx.range.cut)
                    && m.vertices.iter().any(|v| v.z > ctx.range.depth)
            }),
            yaw,
            0.15,
        )?;
        (
            bounds.center().x,
            bounds.center().y,
            bounds.size()[0],
            bounds.size()[1],
        )
    };
    SectionBox::new(Vec3::new(x, y, z), [w, d, height], yaw)
}

pub(super) fn dimensions(b: SectionBox) -> String {
    let [w, d, h] = b.size().map(|v| v * 1000.);
    format!("{w:.0} × {d:.0} × {h:.0} mm")
}

#[derive(Default)]
pub(super) struct Tool {
    cache: Option<(SceneKey, SectionBox, Result<SectionScene>)>,
    edit: Option<Values>,
    pointer: handles::Pointer,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct SceneKey {
    view: Id,
    revision: u64,
    phase: Option<Id>,
    link: Option<Id>,
    geometry: u64,
}
impl SceneKey {
    pub(super) fn new<'a>(
        view: View,
        revision: u64,
        phase: Option<Id>,
        link: Option<Id>,
        meshes: impl Iterator<Item = (&'a Id, &'a os_geometry::Mesh)>,
    ) -> Self {
        // A worker can replace geometry within one document revision.
        // Include the visible source here and in the drag's freshness check.
        let mut hash = DefaultHasher::new();
        for (id, m) in meshes {
            id.hash(&mut hash);
            m.vertices.len().hash(&mut hash);
            for p in &m.vertices {
                [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()].hash(&mut hash);
            }
            m.triangles.hash(&mut hash);
            m.surfaces.len().hash(&mut hash);
            for s in &m.surfaces {
                (s.layer, s.material).hash(&mut hash);
            }
        }
        Self {
            view: view.id,
            revision,
            phase,
            link,
            geometry: hash.finish(),
        }
    }
}

impl Tool {
    pub(super) fn clipped<'a>(
        &mut self,
        key: SceneKey,
        bounds: SectionBox,
        meshes: impl Iterator<Item = (&'a Id, &'a os_geometry::Mesh)>,
    ) -> &Result<SectionScene> {
        if !self
            .cache
            .as_ref()
            .is_some_and(|(k, b, _)| *k == key && *b == bounds)
        {
            self.cache = Some((key, bounds, SectionScene::clip(bounds, meshes)));
        }
        &self.cache.as_ref().expect("section cache populated").2
    }
}

struct Values {
    id: Id,
    revision: u64,
    original: [f64; 7],
    fields: [String; 7],
    error: Option<String>,
}

impl Values {
    fn new(view: View, revision: u64) -> Self {
        let c = view.bounds.center();
        let [w, d, h] = view.bounds.size();
        let original = [
            w * 1000.,
            d * 1000.,
            h * 1000.,
            c.x * 1000.,
            c.y * 1000.,
            c.z * 1000.,
            view.bounds.yaw().to_degrees(),
        ];
        Self {
            id: view.id,
            revision,
            original,
            fields: original.map(Self::format),
            error: None,
        }
    }

    fn format(n: f64) -> String {
        format!("{n:.6}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }

    fn parse(&self) -> Result<SectionBox> {
        let mut values = self.original;
        for (v, text) in values.iter_mut().zip(&self.fields) {
            if text.trim() != Self::format(*v) {
                *v = text
                    .trim()
                    .parse()
                    .map_err(|_| Error::Invalid("Enter a number in each field.".into()))?;
            }
        }
        let [w, d, h, x, y, z, rotation] = values;
        SectionBox::new(
            Vec3::new(x / 1000., y / 1000., z / 1000.),
            [w / 1000., d / 1000., h / 1000.],
            rotation.to_radians(),
        )
    }
}

impl DesktopApp {
    #[cfg(test)]
    pub(crate) fn box_state(&mut self) -> Option<(SectionBox, Camera)> {
        let key = self.model_view_id();
        let mode = self.model_visibility.current(key)?;
        Some((mode.section?.bounds, mode.camera))
    }

    pub(super) fn begin_section_box_edit(&mut self) {
        let key = self.model_view_id();
        if let Some(view) = self.model_visibility.current(key).and_then(|m| m.section) {
            self.model_visibility.tool.edit =
                Some(Values::new(view, self.editor.document.revision()));
        }
    }

    /// Consume the same frame as the other plan dialogs, including when
    /// Escape or a successful Apply closes the dialog.
    pub(crate) fn section_box_dialog(&mut self, ctx: &egui::Context) -> bool {
        let Some(mut edit) = self.model_visibility.tool.edit.take() else {
            return false;
        };
        let key = self.model_view_id();
        let Some(mode) = self.model_visibility.current(key) else {
            return false;
        };
        let Some(view) = mode.section.as_mut() else {
            return false;
        };
        if view.id != edit.id
            || edit.revision != self.editor.document.revision()
            || self.editor.plugin_work_pending()
        {
            return true;
        }
        let mut cancel = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let mut apply = false;
        egui::Modal::new(egui::Id::new(("section_box_values", view.id))).show(ctx, |ui| {
            ui.set_width(357.);
            ui.heading("Section box");
            ui.weak("Dimensions and project coordinates in millimetres");
            ui.add_space(8.);
            egui::Grid::new("box_fields")
                .min_col_width(108.)
                .spacing([12., 6.])
                .show(ui, |ui| {
                    for (i, label) in [
                        "Width",
                        "Depth",
                        "Height",
                        "Center X",
                        "Center Y",
                        "Center Z",
                        "Rotation (°)",
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let name = ui.label(label);
                        ui.add(
                            egui::TextEdit::singleline(&mut edit.fields[i])
                                .id_salt(("bounds", view.id, i))
                                .desired_width(184.),
                        )
                        .labelled_by(name.id);
                        ui.end_row();
                    }
                });
            if let Some(message) = &edit.error {
                ui.colored_label(theme::ERROR, message);
            }
            ui.add_space(8.);
            ui.horizontal(|ui| {
                apply = ui.button("Apply box").clicked();
                cancel |= ui.button("Cancel").clicked();
            });
        });
        if !cancel && apply {
            match edit.parse() {
                Ok(bounds) => {
                    if view.bounds != bounds {
                        view.follow = false;
                        view.opening = None;
                    }
                    view.bounds = bounds;
                    mode.fit = true;
                    return true;
                }
                Err(err) => edit.error = Some(err.to_string()),
            }
        }
        if !cancel {
            self.model_visibility.tool.edit = Some(edit);
        }
        true
    }
}
