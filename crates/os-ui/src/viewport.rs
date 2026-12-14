use super::*;
mod phase_scene;
mod section_box;
mod visibility;
pub(super) use phase_scene::derive as derive_link_phase;
#[cfg(test)]
pub(crate) use phase_scene::tests::fixture as split_phase_fixture;
pub(super) use phase_scene::{SplitPhaseScene, physical_wall_membership, physically_present};
pub(super) use visibility::{SavedBox, Visibility};

use os_model::SectionPhase;

pub(super) struct ViewportCache {
    document_key: (Id, u64),
    scene_identity: Option<Id>,
    link_identity: Option<Id>,
    link_picks: Option<std::rc::Rc<std::collections::BTreeMap<Id, (Id, Id)>>>,
    triangles: Vec<os_render::Triangle>,
    size: [f32; 2],
    scale: f32,
    pub(super) selected: Option<Id>,
    selected_members: BTreeSet<Id>,
    shaded_edges: bool,
    pub(super) frame: os_render::RasterFrame,
    pub(super) texture: egui::TextureHandle,
}

#[cfg(test)]
impl ViewportCache {
    pub(super) fn contains_rendered_entity(&self, id: Id) -> bool {
        self.triangles.iter().any(|triangle| triangle.entity == id)
    }
}

impl DesktopApp {
    fn perspective_ids(&self) -> impl Iterator<Item = Id> + '_ {
        self.editor
            .document
            .model()
            .views
            .values()
            .filter(|view| view.parameters.kind == os_model::ViewKind::Perspective)
            .map(|view| view.id())
    }

    pub(super) fn standalone_view_id(&self) -> Option<Id> {
        let document = &self.editor.document;
        if self.standalone_phase_session == document.session_id()
            && let Some(id) = self.standalone_view
            && document
                .model()
                .views
                .get(&id)
                .is_some_and(|view| view.parameters.kind == os_model::ViewKind::Perspective)
        {
            return Some(id);
        }
        let mut views = self.perspective_ids();
        let sole = views.next()?;
        views.next().is_none().then_some(sole)
    }

    pub(super) fn focus_perspective(&mut self, id: Id) {
        if self
            .editor
            .document
            .model()
            .views
            .get(&id)
            .is_some_and(|v| v.parameters.kind == os_model::ViewKind::Perspective)
        {
            self.plans.active_sheet = None;
            self.focus_plan(None);
            self.standalone_view = Some(id);
            self.standalone_phase_session = self.editor.document.session_id();
            self.standalone_phase_roster = None;
        }
    }

    fn phase_edit_context(&self) -> Option<(Id, u64, Id)> {
        if self.plans.active.is_some() || self.plans.active_sheet.is_some() {
            return None;
        }
        Some((
            self.editor.document.session_id(),
            self.editor.document.revision(),
            self.standalone_view_id()?,
        ))
    }

    pub(super) fn sync_standalone_view(&mut self) {
        self.model_visibility.sync(
            &self.editor,
            self.plans.active_sheet.is_none() && (self.plans.active.is_none() || self.plans.split),
        );
        let doc = &self.editor.document;
        if self.standalone_phase_session != doc.session_id()
            || self.standalone_view.is_some_and(|id| {
                doc.model()
                    .views
                    .get(&id)
                    .is_none_or(|v| v.parameters.kind != os_model::ViewKind::Perspective)
            })
        {
            self.standalone_view = None;
            self.standalone_phase_session = doc.session_id();
        }
        if self.standalone_phase_roster.is_some()
            && self.standalone_phase_roster != self.phase_edit_context()
        {
            self.standalone_phase_roster = None;
        }
    }

    fn standalone_phase(&self) -> Option<SectionPhase> {
        let view = self
            .editor
            .document
            .model()
            .views
            .get(&self.standalone_view_id()?)?;
        view.parameters.perspective.map(|settings| settings.phase)
    }

    pub(super) fn standalone_phase_target(&self) -> Option<Id> {
        let model = self.editor.document.model();
        model
            .views
            .get(&self.standalone_view_id()?)?
            .parameters
            .perspective?
            .resolve_phase(model)
            .ok()
            .flatten()
    }

    fn create_perspective(&mut self) {
        let model = self.editor.document.model();
        let mut names = (1..).map(|n| {
            if n == 1 {
                "3D".to_owned()
            } else {
                format!("3D {n}")
            }
        });
        let name = names
            .find(|name| {
                !model
                    .views
                    .values()
                    .any(|v| v.parameters.name.eq_ignore_ascii_case(name))
            })
            .unwrap();
        let view = os_model::View::new("core.view", os_model::ViewParams::perspective(name));
        let id = view.id();
        let result = self
            .editor
            .command("Create 3D view", Command::AddView(view));
        if result.is_ok() {
            self.focus_perspective(id);
        }
        self.report(result, "3D view created.");
    }

    fn standalone_view_picker(&mut self, ui: &mut egui::Ui) {
        let selected = self.standalone_view_id();
        if self.perspective_ids().next().is_none() {
            if ui.button("Create 3D view").clicked() {
                self.create_perspective();
            }
            return;
        }
        let model = self.editor.document.model();
        let name = selected.map_or("Choose 3D view", |id| {
            model.views[&id].parameters.name.as_str()
        });
        let mut chosen = None;
        let mut create = false;
        egui::ComboBox::from_id_salt(("standalone_view", self.editor.document.session_id()))
            .selected_text(if selected.is_some() {
                format!("View · {name}")
            } else {
                name.to_owned()
            })
            .width(115.)
            .wrap_mode(egui::TextWrapMode::Truncate)
            .show_ui(ui, |ui| {
                for id in self.perspective_ids() {
                    if ui
                        .push_id(id, |ui| {
                            ui.selectable_label(
                                selected == Some(id),
                                format!("Open {}", model.views[&id].parameters.name),
                            )
                        })
                        .inner
                        .clicked()
                    {
                        chosen = Some(id);
                    }
                }
                create = ui.button("Create 3D view").clicked();
            });
        if let Some(id) = chosen {
            self.focus_perspective(id);
        }
        if create {
            self.create_perspective();
        }
    }

    fn standalone_phase_picker_button(&mut self, ui: &mut egui::Ui) {
        let Some(phase) = self.standalone_phase() else {
            return;
        };
        let selected = match phase {
            SectionPhase::LegacyUnphased => "All phases",
            SectionPhase::Latest => "Latest phase",
            SectionPhase::Pinned { phase } => self
                .editor
                .document
                .model()
                .phases
                .get(&phase)
                .map_or("Missing phase", |p| p.parameters.name.as_str()),
        };
        if ui.button(format!("View phase · {selected}")).clicked() {
            self.standalone_phase_roster = if self.standalone_phase_roster.is_some() {
                None
            } else {
                self.phase_edit_context()
            };
            ui.ctx().request_repaint();
        }
    }

    fn save_standalone_phase(&mut self, context: (Id, u64, Id), phase: SectionPhase) -> Result<()> {
        os_core::ensure(
            self.phase_edit_context() == Some(context),
            "3D view changed; reopen its phase choices",
        )?;
        let id = context.2;
        let model = self.editor.document.model();
        os_model::PerspectiveViewSettings { phase }.resolve_phase(model)?;
        let mut parameters = model.views[&id].parameters.clone();
        let settings = parameters
            .perspective
            .as_mut()
            .ok_or_else(|| Error::Invalid("Missing 3D view settings".into()))?;
        if settings.phase == phase {
            return Ok(());
        }
        settings.phase = phase;
        self.editor.command(
            "Update 3D view phase",
            Command::UpdateView { id, parameters },
        )
    }

    fn standalone_phase_roster(&mut self, ui: &mut egui::Ui, height: f32) {
        let Some(context) = self.standalone_phase_roster else {
            return;
        };
        let selected = self.standalone_phase();
        let mut chosen = None;
        egui::ScrollArea::vertical()
            .max_height(height)
            .show(ui, |ui| {
                let mut choose = |phase, label: &str| {
                    if ui
                        .selectable_label(selected == Some(phase), label)
                        .clicked()
                    {
                        chosen = Some(phase);
                    }
                };
                choose(SectionPhase::LegacyUnphased, "All phases");
                choose(SectionPhase::Latest, "Latest phase");
                for phase in self.editor.document.model().ordered_phases() {
                    choose(
                        SectionPhase::Pinned { phase: phase.id() },
                        &format!("Pin to {}", phase.parameters.name),
                    );
                }
            });
        if let Some(phase) = chosen {
            self.standalone_phase_roster = None;
            let result = self.save_standalone_phase(context, phase);
            self.report(result, "3D view phase saved.");
            ui.ctx().request_repaint();
        }
    }

    pub(super) fn model_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let standalone = self.plans.active.is_none() && self.plans.active_sheet.is_none();
        let roster_open = standalone && self.standalone_phase_roster.is_some();
        let row_height = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
        let roster_height =
            ((self.editor.document.model().phases.len() + 2) as f32 * row_height).min(168.);
        egui::TopBottomPanel::top("view_tab")
            // The panel clips to its previous height by default. Reserve the
            // roster space explicitly so its scroll area receives a usable rect.
            .exact_height(if roster_open {
                30. + roster_height
            } else {
                30.
            })
            .frame(
                egui::Frame::new()
                    .fill(theme::BACKGROUND)
                    .inner_margin(egui::Margin::symmetric(8, 3)),
            )
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("3D").strong().color(theme::ACCENT));
                    ui.separator();
                    if standalone {
                        self.standalone_view_picker(ui);
                        self.standalone_phase_picker_button(ui);
                    } else {
                        let title = self
                            .inspection_title()
                            .unwrap_or_else(|| "Model view".into());
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&title).size(12.0).color(theme::MUTED),
                            )
                            .truncate(),
                        )
                        .on_hover_text(title);
                    }
                });
                if roster_open {
                    self.standalone_phase_roster(ui, roster_height);
                }
            });
        self.refresh_split_phase_scene();
        self.refresh_project_link_layer();
        self.model_visibility.sync(&self.editor, true);
        let view_key = self.model_view_id();
        self.sync_floor_cutaway(view_key);
        if let Some(mode) = self.model_visibility.current(view_key) {
            mode.refresh(&self.editor.document);
        }
        egui::TopBottomPanel::bottom("view_controls")
            .exact_height(30.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::SURFACE)
                    .inner_margin(egui::Margin::symmetric(8, 3)),
            )
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .button("Fit model")
                        .on_hover_text("Frame visible geometry.")
                        .clicked()
                    {
                        self.fit_requested = true;
                    }
                    self.model_visibility_controls(ui, view_key);
                    ui.separator();
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(
                                "Drag to orbit · Scroll to zoom · Ctrl-click to add",
                            )
                            .size(12.0)
                            .color(theme::MUTED),
                        )
                        .truncate(),
                    );
                });
            });
        let links = self.links.layer.as_ref();
        if let Some(layer) = links.filter(|layer| !layer.diagnostics.is_empty()) {
            ui.colored_label(theme::ERROR, &layer.diagnostics[0])
                .on_hover_text(
                    layer
                        .diagnostics
                        .iter()
                        .take(8)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("\n"),
                );
        }
        let model = self.editor.document.model();
        let omitted_walls = if self.split_phase_scene.is_none() {
            model
                .walls
                .keys()
                .filter(|id| !self.editor.scene.contains_key(id))
                .count()
        } else {
            0
        };
        if omitted_walls > 0 {
            egui::TopBottomPanel::top("unphased_wall_geometry").show_inside(ui, |ui| {
                ui.colored_label(
                    theme::ERROR,
                    "All phases has incomplete wall geometry. Select a phase to view the affected walls and openings.",
                );
            });
        }
        let unavailable = self
            .editor
            .document
            .model()
            .extensions
            .keys()
            .filter(|id| !self.editor.scene.contains_key(id))
            .count();
        if unavailable > 0 {
            egui::TopBottomPanel::top("unavailable_extensions")
                    .frame(egui::Frame::new().fill(theme::SURFACE).inner_margin(8))
                    .show_inside(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.colored_label(theme::ERROR, format!("Incomplete view: {unavailable} plugin elements have unavailable geometry."));
                            if ui.button("Inspect preserved data").clicked() { self.show_details = true; }
                        });
                    });
        }
        if let Some(cache) = &self.split_phase_scene
            && !cache.diagnostics.is_empty()
        {
            egui::TopBottomPanel::top("unavailable_phase_geometry")
                .frame(egui::Frame::new().fill(theme::SURFACE).inner_margin(8))
                .show_inside(ui, |ui| {
                    ui.colored_label(
                        theme::ERROR,
                        format!(
                            "Incomplete phase 3D: {} native geometry issues.",
                            cache.diagnostics.len()
                        ),
                    )
                    .on_hover_text(
                        cache
                            .diagnostics
                            .iter()
                            .take(8)
                            .map(String::as_str)
                            .collect::<Vec<_>>()
                            .join("\n"),
                    );
                });
        }
        let (canvas, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::hover());
        let rect = canvas.rect;
        if rect.width() < 1.0 || rect.height() < 1.0 {
            return;
        }
        // Leave the shared edge available to the neighboring palette resize handle.
        let response = ui.interact(
            rect.shrink2(egui::vec2(4.0, 0.0)),
            ui.id().with("model_input"),
            egui::Sense::click_and_drag(),
        );
        painter.rect_filled(rect, 0.0, theme::CANVAS);
        let (mode, box_tool) = self.model_visibility.parts(view_key);
        let shaded_edges = mode.as_ref().is_some_and(|m| m.edges);
        let (camera, mask, fit, section) = match mode {
            Some(mode) => (
                &mut mode.camera,
                Some(&mode.mask),
                std::mem::take(&mut mode.fit),
                mode.section.as_mut(),
            ),
            None => (&mut self.camera, None, false, None),
        };
        let scene = self
            .split_phase_scene
            .as_ref()
            .map_or(&self.editor.scene, |cache| &cache.scene);
        let scene_identity = self.split_phase_scene.as_ref().map(|cache| cache.identity);
        let isolated = mask.is_some_and(|m| m.isolated());
        let temporary = mask.is_some();
        // Links have read-only placement-qualified identities. Leave them
        // untouched for hides and exclude the full layer for local isolation.
        let links = links.filter(|_| !isolated);
        let visible = || {
            scene
                .iter()
                .filter(|(id, _)| {
                    (omitted_walls == 0 || visibility::present(model, scene, id))
                        && mask.is_none_or(|m| m.allows(**id))
                })
                .chain(links.into_iter().flat_map(|layer| layer.scene.iter()))
        };
        let scene_is_empty = visible().next().is_none();
        let link_identity = links.map(|l| l.identity);
        let mut captured = false;
        let boxed = if let Some(view) = section {
            let key = section_box::SceneKey::new(
                *view,
                self.editor.document.revision(),
                scene_identity,
                link_identity,
                visible(),
            );
            let (claimed, bounds) = box_tool.input(view, key, *camera, rect, &response);
            captured = claimed;
            Some((key, bounds, view.grips))
        } else {
            *box_tool = Default::default();
            None
        };
        if !captured && response.dragged() {
            let delta = ctx.input(|i| i.pointer.delta());
            if boxed.is_some() {
                camera.yaw -= f64::from(delta.x) * 0.008;
                camera.pitch = (camera.pitch + f64::from(delta.y) * 0.008)
                    .clamp(0., std::f64::consts::FRAC_PI_2);
            } else {
                camera.orbit(delta.x, delta.y);
            }
        }
        if !captured && response.hovered() {
            camera.zoom(ctx.input(|i| i.smooth_scroll_delta.y));
        }
        if self.fit_requested || fit {
            if let Some((_, bounds, _)) = boxed {
                bounds.fit(camera, rect.width(), rect.height());
            } else {
                camera.fit_meshes(visible().map(|(_, mesh)| mesh), rect.width(), rect.height());
            }
            self.fit_requested = false;
        }
        let pos = |p: os_render::ProjectedPoint| {
            let x = if boxed.is_some() {
                section_box::screen_x(p.x, rect.width())
            } else {
                p.x
            };
            egui::pos2(rect.left() + x, rect.top() + p.y)
        };
        let project = |v| pos(camera.project(v, rect.width(), rect.height()));
        for i in -10..=10 {
            let i = f64::from(i);
            for (a, b) in [
                (Vec3::new(i, -10.0, 0.0), Vec3::new(i, 10.0, 0.0)),
                (Vec3::new(-10.0, i, 0.0), Vec3::new(10.0, i, 0.0)),
            ] {
                painter.line_segment(
                    [project(a), project(b)],
                    egui::Stroke::new(1.0_f32, theme::GRID),
                );
            }
        }
        for (v, color) in [
            (
                Vec3::new(2.0, 0.0, 0.0),
                egui::Color32::from_rgb(210, 100, 95),
            ),
            (
                Vec3::new(0.0, 2.0, 0.0),
                egui::Color32::from_rgb(105, 175, 120),
            ),
            (
                Vec3::new(0.0, 0.0, 2.0),
                egui::Color32::from_rgb(100, 150, 230),
            ),
        ] {
            painter.line_segment(
                [project(Vec3::default()), project(v)],
                egui::Stroke::new(2.0_f32, color),
            );
        }
        let mut notice = None;
        let triangles = if let Some((key, bounds, _)) = boxed {
            match box_tool.clipped(key, bounds, visible()) {
                Ok(section) => {
                    let mut items = section.project(camera, rect.width(), rect.height());
                    for t in &mut items {
                        for p in &mut t.points {
                            p.x = section_box::screen_x(p.x, rect.width());
                        }
                    }
                    if items.is_empty() {
                        notice = Some("No geometry inside box".to_owned());
                    } else if section.open_surfaces() > 0 {
                        notice = Some(format!(
                            "{} open meshes without cut fill",
                            section.open_surfaces()
                        ));
                    }
                    items
                }
                Err(err) => {
                    notice = Some(err.to_string());
                    Vec::new()
                }
            }
        } else {
            os_render::project_meshes(visible(), camera, rect.width(), rect.height())
        };
        let selected_members = visibility::members(model, &self.selected_ids);
        let size = [rect.width(), rect.height()];
        let scale = ctx.pixels_per_point();
        let document_key = (
            self.editor.document.session_id(),
            self.editor.document.revision(),
        );
        let changed = self.viewport_cache.as_ref().is_none_or(|c| {
            c.document_key != document_key
                || c.scene_identity != scene_identity
                || c.link_identity != link_identity
                || c.triangles != triangles
                || c.size != size
                || c.scale != scale
                || c.selected != self.selected
                || c.selected_members != selected_members
                || c.shaded_edges != shaded_edges
        });
        if changed {
            let colors = self
                .editor
                .document
                .model()
                .materials
                .iter()
                .map(|(id, m)| (*id, m.parameters.color))
                .chain(
                    links
                        .into_iter()
                        .flat_map(|layer| layer.colors.iter())
                        .map(|(id, color)| (*id, *color)),
                )
                .collect();
            match os_render::RasterFrame::render_with_selection(
                &triangles,
                size,
                scale,
                |id| selected_members.contains(&id),
                os_render::RasterStyle::default(),
                &colors,
            ) {
                Ok(mut frame) => {
                    if shaded_edges {
                        frame.shade_visible_edges(camera.pixels_per_metre);
                    }
                    let pixels = frame
                        .rgba
                        .iter()
                        .map(|p| egui::Color32::from_rgba_premultiplied(p[0], p[1], p[2], p[3]))
                        .collect();
                    let image = egui::ColorImage::new([frame.width, frame.height], pixels);
                    let texture = if let Some(mut cache) = self.viewport_cache.take() {
                        cache.texture.set(image, egui::TextureOptions::NEAREST);
                        cache.texture
                    } else {
                        ctx.load_texture(
                            "depth_buffered_model",
                            image,
                            egui::TextureOptions::NEAREST,
                        )
                    };
                    self.viewport_cache = Some(ViewportCache {
                        document_key,
                        scene_identity,
                        link_identity,
                        link_picks: links.map(|l| l.picks.clone()),
                        triangles,
                        size,
                        scale,
                        selected: self.selected,
                        selected_members,
                        shaded_edges,
                        frame,
                        texture,
                    });
                }
                Err(error) => {
                    self.viewport_cache = None;
                    painter.text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        error.to_string(),
                        egui::FontId::proportional(14.0),
                        theme::ERROR,
                    );
                }
            }
        }
        if let Some(cache) = &self.viewport_cache {
            painter.image(
                cache.texture.id(),
                rect,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
        if let Some((_, bounds, true)) = boxed {
            box_tool.paint(bounds, *camera, &painter, rect, &response);
        }
        if let Some(message) = notice {
            let label = painter.layout(
                message,
                egui::FontId::proportional(12.),
                theme::ERROR,
                (rect.width() - 20.).max(1.),
            );
            let at = rect.left_top() + egui::vec2(10., 30.);
            painter.rect_filled(
                egui::Rect::from_min_size(at, label.size()).expand(3.),
                2.,
                theme::SURFACE,
            );
            painter.galley(at, label, theme::ERROR);
        }
        if !captured
            && response.clicked()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let selected = self.viewport_cache.as_ref().and_then(|c| {
                c.frame
                    .pick(pointer.x - rect.left(), pointer.y - rect.top())
            });
            let linked = selected.and_then(|id| {
                self.viewport_cache
                    .as_ref()?
                    .link_picks
                    .as_ref()?
                    .get(&id)
                    .copied()
            });
            if let Some((instance, entity)) = linked {
                self.select(None);
                self.report(
                    Ok(()),
                    &format!("Read-only linked element {entity} · link {instance}"),
                );
            } else if let Some(id) = selected
                && ctx.input(|i| i.modifiers.command || i.modifiers.ctrl || i.events.iter().any(|event|
                    matches!(event, egui::Event::PointerButton {button:egui::PointerButton::Primary, pressed:false, modifiers, ..}
                        if modifiers.command || modifiers.ctrl)))
            {
                let owner = model
                    .group_instance_for_member(id)
                    .map_or(id, |group| group.id());
                let mut ids = if self.project_opening_selection {BTreeSet::new()}else{self.selected_ids.clone()};
                if !ids.remove(&owner) {
                    ids.insert(owner);
                }
                self.set_selection_set(ids);
            } else {
                self.select(selected);
            }
            if let Some(view) = self.plans.active
                && !self.selected_ids.is_empty()
            {
                self.model_visibility.picked_from_split =
                    Some((view, self.editor.document.revision()));
            }
            ctx.request_repaint();
        }
        if temporary {
            painter.rect_stroke(
                rect.shrink(1.),
                0.,
                egui::Stroke::new(2., theme::ACCENT),
                egui::StrokeKind::Inside,
            );
            let badge = match (boxed.is_some(), isolated) {
                (true, true) => "Section box · isolate",
                (true, false) => "Section box",
                (false, true) => "3D isolate",
                (false, false) => "3D hide",
            };
            let label = painter.layout_no_wrap(
                badge.into(),
                egui::FontId::proportional(12.),
                theme::SURFACE,
            );
            let corner = rect.left_top() + egui::vec2(11., 6.);
            painter.rect_filled(
                egui::Rect::from_min_size(corner, label.size()).expand2(egui::vec2(8., 4.)),
                2.,
                theme::ACCENT,
            );
            painter.galley(corner, label, theme::SURFACE);
        }
        self.model_shortcuts(ctx, view_key, &response);
        if boxed.is_none() && scene_is_empty && (omitted_walls == 0 || temporary) {
            let welcome = egui::Rect::from_center_size(
                rect.center(),
                egui::vec2((rect.width() - 32.0).min(390.0), 116.0),
            );
            painter.rect(
                welcome,
                2,
                theme::SURFACE,
                egui::Stroke::new(1.0_f32, theme::BORDER),
                egui::StrokeKind::Inside,
            );
            painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    if temporary {
                        "No geometry visible in 3D\nUse Reset 3D to restore this view."
                    } else if self.split_phase_scene.is_some() {
                        "No physically present geometry in this phase"
                    } else if self.editor.document.model().extensions.is_empty() {
                        "Start your model\n\nArchitecture / Wall\nEnter endpoints in Properties, then Create wall"
                    } else {
                        "Plugin geometry unavailable\n\nThis is not an empty project.\nNative save preserves the original plugin data."
                    },
                    egui::FontId::proportional(14.0),
                    theme::MUTED,
                );
        }
    }
}
