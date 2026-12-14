//! Temporary 3D visibility belongs to the active view, never to the model.
//! In split mode the right pane has its own rules and inspection camera.
use super::*;
use crate::plan_workspace::temporary::{self, Action, Mask, Prefix, Rules};
use os_core::ensure;
use std::collections::BTreeMap;

type ShortcutContext = (Option<Id>, u64, Option<Id>, Option<Id>);

#[derive(Default)]
pub(crate) struct Visibility {
    session: Option<Id>,
    // A saved plan exclusion must not discard the same element's 3D pick.
    pub(crate) picked_from_split: Option<(Id, u64)>,
    // A plan/section ID for its split pane, a perspective ID for standalone
    // 3D, or None for the aggregate display without a named view.
    modes: BTreeMap<Option<Id>, Mode>,
    pub(super) tool: section_box::Tool,
    prefix: Option<Prefix>,
    shortcut_context: Option<ShortcutContext>,
}

pub(super) struct Mode {
    rules: Rules,
    revision: u64,
    pub(super) mask: Mask,
    pub(super) camera: Camera,
    pub(super) fit: bool,
    pub(super) edges: bool,
    pub(super) section: Option<section_box::View>,
    // Keep the picked insert IDs separate from the temporary host context.
    inserts: BTreeSet<Id>,
    with_hosts: bool,
}

/// Persist only authored bounds and display preferences. Regenerate the
/// clipped meshes, cache identity and pointer state in the destination.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SavedBox {
    center: [f64; 3],
    size: [f64; 3],
    yaw: f64,
    camera: [f64; 6],
    follow: bool,
    opening: Option<Id>,
    grips: bool,
    edges: bool,
}

impl SavedBox {
    fn bounds(&self) -> Result<os_render::SectionBox> {
        let [x, y, z] = self.center;
        os_render::SectionBox::new(Vec3::new(x, y, z), self.size, self.yaw)
    }

    pub(crate) fn valid(&self) -> bool {
        let [x, y, z, yaw, pitch, scale] = self.camera;
        self.bounds().is_ok()
            && self.yaw.abs() <= 1e9
            && [x, y, z, yaw].iter().all(|v| v.abs() <= 1e9)
            && (0.0..=std::f64::consts::FRAC_PI_2).contains(&pitch)
            && (0.001..=1_000_000.).contains(&scale)
            && !(self.follow && self.opening.is_some())
    }
}

impl Visibility {
    pub(crate) fn saved_box(&self, key: Option<Id>) -> Option<SavedBox> {
        let mode = self.modes.get(&key)?;
        let view = mode.section?;
        let c = view.bounds.center();
        let camera = mode.camera;
        let t = camera.target;
        Some(SavedBox {
            center: [c.x, c.y, c.z],
            size: view.bounds.size(),
            yaw: view.bounds.yaw(),
            camera: [
                t.x,
                t.y,
                t.z,
                camera.yaw,
                camera.pitch,
                camera.pixels_per_metre,
            ],
            follow: view.follow,
            opening: view.opening,
            grips: view.grips,
            edges: mode.edges,
        })
    }

    pub(crate) fn restore_box(
        &mut self,
        doc: &Document,
        key: Option<Id>,
        saved: Option<&SavedBox>,
    ) {
        self.tool = Default::default();
        let Some(saved) = saved else {
            if let Some(mode) = self.modes.get_mut(&key)
                && mode.section.take().is_some()
            {
                if mode.rules.is_empty() {
                    self.modes.remove(&key);
                } else {
                    mode.fit = true;
                }
            }
            return;
        };
        let Ok(bounds) = saved.bounds() else {
            return;
        };
        let mut section = section_box::View::new(bounds);
        section.grips = saved.grips;
        section.follow = saved.follow && key.is_some_and(|id| doc.model().is_native_floor_plan(id));
        section.opening = saved
            .opening
            .filter(|id| doc.model().openings.contains_key(id));
        let [x, y, z, yaw, pitch, pixels_per_metre] = saved.camera;
        let camera = Camera {
            target: Vec3::new(x, y, z),
            yaw,
            pitch,
            pixels_per_metre,
        };
        let mode = self.modes.entry(key).or_insert_with(|| {
            let rules = Rules::default();
            Mode {
                mask: rules.resolve(doc.model()),
                rules,
                revision: doc.revision(),
                camera,
                fit: false,
                edges: saved.edges,
                section: None,
                inserts: BTreeSet::new(),
                with_hosts: false,
            }
        });
        mode.section = Some(section);
        mode.camera = camera;
        mode.fit = false;
        mode.edges = saved.edges;
    }
    pub(crate) fn workspace_camera(&self, key: Option<Id>) -> Option<Camera> {
        self.modes.get(&key).map(|m| m.camera)
    }
    pub(crate) fn restore_workspace_camera(&mut self, key: Option<Id>, camera: Camera) -> bool {
        let Some(mode) = self.modes.get_mut(&key) else {
            return false;
        };
        mode.camera = camera;
        mode.fit = false;
        true
    }
    pub(super) fn current(&mut self, view: Option<Id>) -> Option<&mut Mode> {
        self.modes.get_mut(&view)
    }

    pub(super) fn parts(&mut self, key: Option<Id>) -> (Option<&mut Mode>, &mut section_box::Tool) {
        (self.modes.get_mut(&key), &mut self.tool)
    }

    pub(super) fn sync(&mut self, editor: &Editor, showing: bool) {
        let doc = &editor.document;
        if self.session != Some(doc.session_id()) {
            *self = Self {
                session: Some(doc.session_id()),
                ..Default::default()
            };
        }
        if !showing {
            self.tool = Default::default();
            self.picked_from_split = None;
            self.prefix = None;
        }
        self.modes
            .retain(|id, _| id.is_none_or(|id| doc.model().views.contains_key(&id)));
    }
}

/// Group selection operates on a single occurrence, never on its type or
/// another placement. Its concrete meshes retain their original pick IDs.
pub(super) fn members(model: &Model, ids: &BTreeSet<Id>) -> BTreeSet<Id> {
    let mut result = BTreeSet::new();
    for id in ids {
        if let Some(group) = model.group_instances.get(id) {
            result.extend(group.parameters.members.values());
        } else {
            result.insert(*id);
        }
    }
    result
}

pub(super) fn present(model: &Model, scene: &Scene, id: &Id) -> bool {
    scene.contains_key(id)
        && model
            .openings
            .get(id)
            .is_none_or(|o| scene.contains_key(&o.parameters.host))
        && model
            .railings
            .get(id)
            .is_none_or(|r| scene.contains_key(&r.parameters.stair))
}

fn with_walls(model: &Model, inserts: &BTreeSet<Id>) -> BTreeSet<Id> {
    inserts
        .iter()
        .copied()
        .chain(
            inserts
                .iter()
                .filter_map(|id| model.openings.get(id).map(|o| o.parameters.host)),
        )
        .collect()
}

impl Mode {
    pub(super) fn refresh(&mut self, doc: &Document) {
        if self.revision != doc.revision() {
            self.revision = doc.revision();
            self.mask = self.rules.resolve(doc.model());
            // Rehosting must not leave the previous wall in the inspection.
            if self.with_hosts {
                self.mask.include_hosts(doc.model(), &self.inserts);
            }
        }
    }
}

impl DesktopApp {
    pub(super) fn model_view_id(&self) -> Option<Id> {
        self.plans.active.or_else(|| self.standalone_view_id())
    }

    fn model_scene(&self) -> &Scene {
        self.split_phase_scene
            .as_ref()
            .map_or(&self.editor.scene, |s| &s.scene)
    }

    fn floor_volume(&self) -> Result<os_render::SectionBox> {
        let id = self
            .plans
            .active
            .filter(|id| self.editor.document.model().is_native_floor_plan(*id))
            .ok_or_else(|| Error::Invalid("Open a floor plan first".into()))?;
        section_box::floor_bounds(
            self.editor.native_plan_context(id)?,
            self.model_scene()
                .values()
                .chain(self.links.layer.iter().flat_map(|l| l.scene.values())),
        )
    }

    pub(super) fn sync_floor_cutaway(&mut self, key: Option<Id>) {
        if !self
            .model_visibility
            .modes
            .get(&key)
            .and_then(|m| m.section)
            .is_some_and(|s| s.follow)
        {
            return;
        }
        match self.floor_volume() {
            Ok(b) => {
                let Some(mode) = self.model_visibility.current(key) else {
                    return;
                };
                if let Some(view) = &mut mode.section
                    && view.bounds != b
                {
                    mode.camera.yaw += b.yaw() - view.bounds.yaw();
                    mode.fit = true;
                    view.bounds = b;
                }
            }
            Err(err) => {
                self.model_visibility.modes.remove(&key);
                self.report(Err(err), "Floor cutaway closed.");
            }
        }
    }

    fn set_3d_mode(&mut self, action: Action, target: Option<&BTreeSet<Id>>) -> Result<()> {
        let key = self.model_view_id();
        let doc = &self.editor.document;
        let model = doc.model();
        ensure(
            self.model_visibility.session == Some(doc.session_id()),
            "3D session changed",
        )?;
        if action == Action::Reset {
            self.model_visibility.modes.remove(&key);
            self.model_visibility.prefix = None;
            return Ok(());
        }
        ensure(
            !self.editor.plugin_work_pending(),
            "Wait for pending document work",
        )?;
        ensure(
            target.is_some() || !self.project_opening_selection,
            "Select elements in this view first",
        )?;
        let current = self.model_visibility.modes.get(&key);
        let ids = members(model, target.unwrap_or(&self.selected_ids));
        let scene = self.model_scene();
        if matches!(
            action,
            Action::BoxSelection | Action::BoxModel | Action::BoxPlan
        ) {
            let follow = action == Action::BoxPlan;
            let mut opening = None;
            let bounds = if follow {
                self.floor_volume()?
            } else if action == Action::BoxModel {
                os_render::SectionBox::around(
                    scene
                        .values()
                        .chain(self.links.layer.iter().flat_map(|l| l.scene.values())),
                    0.,
                    0.15,
                )?
            } else {
                let ids: BTreeSet<_> = ids
                    .into_iter()
                    .filter(|id| {
                        !model.opening_tags.contains_key(id)
                            && !model.room_tags.contains_key(id)
                            && !model.dimensions.contains_key(id)
                            && !model.rooms.contains_key(id)
                            && !model.detail_lines.contains_key(id)
                    })
                    .collect();
                ensure(
                    !ids.is_empty() && ids.iter().all(|id| present(model, scene, id)),
                    "Select available 3D geometry in this phase",
                )?;
                // Align a single hosted insert to the local tangent of the
                // wall so diagonal and curved openings have useful margins.
                let mut angle = 0.;
                if ids.len() == 1
                    && let Some(id) = ids.first()
                    && let Some(o) = model.openings.get(id)
                {
                    let p = model.resolve_opening(&o.parameters)?;
                    let t = model
                        .resolve_wall(p.host)?
                        .parameters
                        .path
                        .tangent(p.offset + p.width / 2.);
                    angle = t.y.atan2(t.x);
                    opening = Some(*id);
                }
                os_render::SectionBox::around(ids.iter().map(|id| &scene[id]), angle, 0.3)?
            };
            let rules = Rules::default();
            let mut section = section_box::View::new(bounds);
            section.follow = follow;
            section.opening = opening;
            // Leave the plan cutaway easy to read until the user asks to edit.
            section.grips = !follow;
            let mut camera = current.map_or(self.camera, |m| m.camera);
            if follow {
                section_box::orient(&mut camera, bounds, false);
            }
            self.model_visibility.modes.insert(
                key,
                Mode {
                    mask: rules.resolve(model),
                    rules,
                    revision: doc.revision(),
                    camera,
                    fit: true,
                    edges: true,
                    section: Some(section),
                    inserts: BTreeSet::new(),
                    with_hosts: false,
                },
            );
            self.model_visibility.prefix = None;
            return Ok(());
        }
        let prior = current.filter(|_| target.is_none());
        ensure(
            !ids.is_empty()
                && ids.iter().all(|id| {
                    present(model, scene, id) && prior.is_none_or(|mode| mode.mask.allows(*id))
                }),
            "The entire selection needs visible 3D geometry in this phase",
        )?;
        let rules = prior
            .map(|m| &m.rules)
            .unwrap_or(&Rules::default())
            .changed(model, action, &ids)?;
        let isolate = matches!(action, Action::Isolate | Action::IsolateCategory);
        let inserts =
            if action == Action::Isolate && ids.iter().all(|id| model.openings.contains_key(id)) {
                ids
            } else {
                BTreeSet::new()
            };
        let mask = rules.resolve(model);
        let camera = current.map_or(self.camera, |m| m.camera);
        self.model_visibility.modes.insert(
            key,
            Mode {
                rules,
                revision: doc.revision(),
                mask,
                camera,
                fit: isolate,
                edges: prior.map_or(isolate, |m| m.edges),
                section: prior.and_then(|m| m.section).map(|s| s.refiltered()),
                inserts,
                with_hosts: false,
            },
        );
        self.model_visibility.prefix = None;
        if matches!(action, Action::Hide | Action::HideCategory) {
            self.select(None);
        }
        Ok(())
    }

    /// Explicitly inspect even a symbol hidden in the plan, but never bring
    /// an unavailable or out-of-phase mesh into the right-hand viewport.
    pub(crate) fn inspect_in_3d(&mut self, ids: &BTreeSet<Id>) -> Result<()> {
        self.open_inspection(Action::Isolate, ids)
    }

    pub(crate) fn open_plan_cutaway(&mut self) -> Result<()> {
        self.open_inspection(Action::BoxPlan, &BTreeSet::new())
    }

    pub(crate) fn box_plan_selection(&mut self, ids: &BTreeSet<Id>) -> Result<()> {
        self.open_inspection(Action::BoxSelection, ids)
    }

    fn open_inspection(&mut self, action: Action, ids: &BTreeSet<Id>) -> Result<()> {
        ensure(
            self.plans.active.is_some() && self.plans.active_sheet.is_none(),
            "Open a plan first",
        )?;
        self.model_visibility.sync(&self.editor, true);
        let split = self.plans.split;
        self.plans.split = true;
        self.refresh_split_phase_scene();
        if action == Action::BoxPlan {
            self.refresh_project_link_layer();
        }
        if let Err(error) = self.set_3d_mode(action, Some(ids)) {
            self.plans.split = split;
            self.refresh_split_phase_scene();
            return Err(error);
        }
        Ok(())
    }

    pub(super) fn inspection_title(&self) -> Option<String> {
        let mode = self.model_visibility.modes.get(&self.model_view_id())?;
        if let Some(view) = mode.section {
            let model = self.editor.document.model();
            let name = if view.follow {
                "Floor cutaway"
            } else {
                view.opening
                    .and_then(|id| model.opening_mark(id))
                    .unwrap_or("Section")
            };
            return Some(format!(
                "{name} · Box {}",
                section_box::dimensions(view.bounds)
            ));
        }
        if mode.inserts.is_empty() {
            return None;
        }
        let model = self.editor.document.model();
        if mode.inserts.len() > 1 {
            return Some(format!("{} openings", mode.inserts.len()));
        }
        let id = *mode.inserts.first()?;
        let item = &model.openings.get(&id)?.parameters;
        let name = model.opening_mark(id).unwrap_or(&item.name);
        let p = model.resolve_opening(item).ok()?;
        Some(format!(
            "{name} · {:?} · {:.0} × {:.0} mm",
            p.kind,
            p.width * 1000.,
            p.height * 1000.
        ))
    }

    // Look normal to the host at the center station, including signed arcs.
    fn face_inspected_wall(&mut self, opposite: bool) -> Result<()> {
        let key = self.model_view_id();
        let model = self.editor.document.model();
        let mode = self
            .model_visibility
            .current(key)
            .ok_or_else(|| Error::Invalid("No active inspection".into()))?;
        let item = mode
            .inserts
            .first()
            .and_then(|id| model.openings.get(id))
            .ok_or_else(|| Error::Invalid("Opening unavailable".into()))?;
        let opening = model.resolve_opening(&item.parameters)?;
        let path = model.resolve_wall(opening.host)?.parameters.path;
        let t = path.tangent(opening.offset + opening.width / 2.);
        mode.camera.yaw = t.y.atan2(t.x) + if opposite { std::f64::consts::PI } else { 0. };
        mode.camera.pitch = 0.;
        mode.fit = true;
        Ok(())
    }

    fn toggle_inspection_hosts(&mut self) -> Result<()> {
        let key = self.model_view_id();
        let model = self.editor.document.model();
        let mode = self
            .model_visibility
            .modes
            .get(&key)
            .ok_or_else(|| Error::Invalid("Select an opening to inspect".into()))?;
        let ids = with_walls(model, &mode.inserts);
        ensure(
            !mode.inserts.is_empty()
                && mode
                    .inserts
                    .iter()
                    .all(|id| model.openings.contains_key(id))
                && ids.iter().all(|id| present(model, self.model_scene(), id)),
            "The opening or its host is unavailable in this phase",
        )?;
        let mode = self.model_visibility.current(key).expect("validated mode");
        mode.with_hosts = !mode.with_hosts;
        mode.mask = mode.rules.resolve(model);
        if mode.with_hosts {
            mode.mask.include_hosts(model, &mode.inserts);
        }
        mode.fit = true;
        self.model_visibility.prefix = None;
        Ok(())
    }

    fn perform_3d_action(&mut self, action: Action) {
        let result = self.set_3d_mode(action, None);
        self.report(
            result,
            if action == Action::Reset {
                "3D visibility reset."
            } else {
                "Temporary visibility active in 3D."
            },
        );
    }

    pub(super) fn model_visibility_controls(&mut self, ui: &mut egui::Ui, key: Option<Id>) {
        use Action::*;
        let mode = self.model_visibility.modes.get(&key);
        let active = mode.is_some();
        let enabled = !self.selected_ids.is_empty()
            && !self.project_opening_selection
            && !self.editor.plugin_work_pending();
        let mut action = None;
        let mut hosts = false;
        let mut edit_box = false;
        let mut orient = None;
        let mut remove_box = false;
        let mut grips = mode.and_then(|m| m.section).is_some_and(|s| s.grips);
        let mut edges = mode.is_some_and(|m| m.edges);
        let mut face = None;
        let text = egui::RichText::new("3D visibility");
        ui.menu_button(
            if active {
                text.strong().color(theme::ACCENT)
            } else {
                text
            },
            |ui| {
                ui.weak("Temporary · this 3D view");
                for (op, label, keys) in [
                    (Hide, "Hide elements", "HH"),
                    (HideCategory, "Hide categories", "HC"),
                    (Isolate, "Isolate elements", "HI"),
                    (IsolateCategory, "Isolate categories", "IC"),
                ] {
                    if ui
                        .add_enabled(enabled, egui::Button::new(label).shortcut_text(keys))
                        .clicked()
                    {
                        action = Some(op);
                        ui.close();
                    }
                }
                if !enabled {
                    ui.weak("Select in the plan or model. Ctrl-click to add.");
                }
                ui.separator();
                if ui
                    .add_enabled(
                        enabled,
                        egui::Button::new("Selection box").shortcut_text("BX"),
                    )
                    .on_hover_text(
                        "Replace temporary filters with a box around the selected geometry",
                    )
                    .clicked()
                {
                    action = Some(BoxSelection);
                    ui.close();
                }
                if ui
                    .button("Box entire model")
                    .on_hover_text("Replace temporary filters and frame this phase including links")
                    .clicked()
                {
                    action = Some(BoxModel);
                    ui.close();
                }
                if self
                    .plans
                    .active
                    .is_some_and(|id| self.editor.document.model().is_native_floor_plan(id))
                    && ui
                        .button("Floor cutaway")
                        .on_hover_text("Follow floor plan crop, depth and cut height")
                        .clicked()
                {
                    action = Some(BoxPlan);
                    ui.close();
                }
                if mode.is_some_and(|m| m.section.is_some()) {
                    ui.horizontal(|ui| {
                        for (top, label) in [(true, "Look down"), (false, "Axonometric")] {
                            if ui.button(label).clicked() {
                                orient = Some(top);
                                ui.close();
                            }
                        }
                    });
                    if ui.button("Edit section box…").clicked() {
                        edit_box = true;
                        ui.close();
                    }
                    if ui.checkbox(&mut grips, "Show box grips").changed() {
                        ui.close();
                    }
                    if ui.button("Remove section box").clicked() {
                        remove_box = true;
                        ui.close();
                    }
                }
                if let Some(mode) = mode {
                    ui.separator();
                    if ui.checkbox(&mut edges, "Show edges").changed() {
                        ui.close();
                    }
                    if mode.inserts.len() == 1 {
                        for (opposite, label) in [(false, "Face wall"), (true, "Opposite face")] {
                            if ui.button(label).clicked() {
                                face = Some(opposite);
                                ui.close();
                            }
                        }
                    }
                    if !mode.inserts.is_empty()
                        && ui
                            .button(if mode.with_hosts {
                                "Show inserts only"
                            } else {
                                "Show host walls"
                            })
                            .clicked()
                    {
                        hosts = true;
                        ui.close();
                    }
                    if ui
                        .add(egui::Button::new("Reset 3D visibility").shortcut_text("HR"))
                        .clicked()
                    {
                        action = Some(Reset);
                        ui.close();
                    }
                }
            },
        )
        .response
        .on_hover_text("Hide or isolate selected elements in this 3D pane");
        if active
            && ui
                .button("Reset 3D")
                .on_hover_text("Restore visibility and camera (HR)")
                .clicked()
        {
            action = Some(Reset);
        }
        if let Some(mode) = self.model_visibility.current(key) {
            mode.edges = edges;
            if let Some(section) = &mut mode.section {
                section.grips = grips;
                if let Some(top) = orient {
                    section_box::orient(&mut mode.camera, section.bounds, top);
                    mode.fit = true;
                }
            }
        }
        if edit_box {
            self.begin_section_box_edit();
        } else if remove_box {
            if let Some(mode) = self.model_visibility.current(key) {
                if mode.rules.is_empty() {
                    self.model_visibility.modes.remove(&key);
                } else {
                    mode.section = None;
                    mode.fit = true;
                }
            }
        } else if let Some(opposite) = face {
            let result = self.face_inspected_wall(opposite);
            self.report(result, "Aligned to the wall at the opening center.");
        } else if hosts {
            let result = self.toggle_inspection_hosts();
            self.report(result, "Updated wall context in 3D.");
        } else if let Some(action) = action {
            self.perform_3d_action(action);
        }
    }

    pub(super) fn model_shortcuts(
        &mut self,
        ctx: &egui::Context,
        key: Option<Id>,
        response: &egui::Response,
    ) {
        let context = (
            key,
            self.editor.document.revision(),
            self.split_phase_scene.as_ref().map(|s| s.identity),
            self.links.layer.as_ref().map(|l| l.identity),
        );
        let state = &mut self.model_visibility;
        if state.shortcut_context != Some(context) {
            state.prefix = None;
            state.shortcut_context = Some(context);
        }
        if response.hovered() {
            // Only the hovered pane may consume the chord in split view.
            self.plans.clipboard_canvas = None;
        }
        let eligible = response.hovered()
            && (self.plans.active.is_none() || self.plans.idle_split_input)
            && self.plans.opening_shortcut_allowed
            && self
                .plans
                .opening_shortcut_initial_focus
                .is_none_or(|id| id == response.id)
            && ctx.memory(|m| {
                m.top_modal_layer().is_none() && m.focused().is_none_or(|id| id == response.id)
            })
            && !ctx.input(|i| i.pointer.any_down())
            && !egui::Popup::is_any_open(ctx)
            && !self.editor.plugin_work_pending();
        if !eligible {
            state.prefix = None;
            return;
        }
        if let Some(action) = temporary::shortcut(
            ctx,
            &mut state.prefix,
            self.editor.document.session_id(),
            &self.selected_ids,
            state.modes.contains_key(&key),
        ) {
            self.perform_3d_action(action);
            ctx.request_repaint();
        }
    }
}
