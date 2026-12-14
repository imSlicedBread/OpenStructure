//! Draft-only visual profile editing and previews through the production evaluator.
use super::*;
use os_geometry::{Mesh, Vec3};
use os_render::plan::{PlanContext, PlanLine};

impl OpeningTypeDraft {
    pub(super) fn extrusion_editor(
        &mut self,
        ui: &mut egui::Ui,
        editor: &Editor,
        view: Option<Id>,
    ) {
        use os_model::{OpeningAttachment, OpeningExtrusion, OpeningFamily};
        let paired_sashes = matches!(
            self.window_operation,
            os_model::WindowOperation::PairedCasement { .. }
        );
        let moving_sash = self.kind == OpeningKind::Window
            && matches!(
                self.window_operation,
                os_model::WindowOperation::Casement | os_model::WindowOperation::Sliding
            );
        let paired = self.kind == OpeningKind::Door
            && matches!(self.family.door_leaves, os_model::DoorLeaves::Paired { .. });
        ui.heading("Authored additive solids");
        ui.small("Rectangular openings on straight hosts: fixed accessories, single panels, paired door leaves, or moving window sashes. Up to 16 additive solids.");
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.family.extrusions.len() < OpeningFamily::MAX_EXTRUSIONS,
                    egui::Button::new("Add extrusion"),
                )
                .clicked()
            {
                let mut solid =
                    OpeningExtrusion::new(format!("Solid {}", self.family.extrusions.len() + 1));
                if paired_sashes {
                    solid.attachment = OpeningAttachment::StartSash;
                } else if moving_sash {
                    solid.attachment = OpeningAttachment::MovingSash;
                } else if paired {
                    solid.attachment = OpeningAttachment::ActiveLeaf;
                }
                self.family.extrusions.push(solid);
                self.selected_extrusion = self.family.extrusions.len() - 1;
                self.selected_vertex = 0;
            }
            if !self.family.extrusions.is_empty() {
                self.selected_extrusion = self
                    .selected_extrusion
                    .min(self.family.extrusions.len() - 1);
                if ui
                    .add_enabled(
                        self.family.extrusions.len() < OpeningFamily::MAX_EXTRUSIONS,
                        egui::Button::new("Duplicate extrusion"),
                    )
                    .clicked()
                {
                    let mut solid = self.family.extrusions[self.selected_extrusion].clone();
                    solid.id = Id::new();
                    solid.name.push_str(" Copy");
                    self.family.extrusions.push(solid);
                    self.selected_extrusion = self.family.extrusions.len() - 1;
                }
                if ui.button("Delete extrusion").clicked() {
                    self.family.extrusions.remove(self.selected_extrusion);
                }
            }
        });
        if self.family.extrusions.is_empty() {
            ui.label("No authored solids. Add one to begin.");
            return;
        }
        self.selected_extrusion = self
            .selected_extrusion
            .min(self.family.extrusions.len() - 1);
        egui::ComboBox::from_id_salt("authored_solid_picker")
            .selected_text(&self.family.extrusions[self.selected_extrusion].name)
            .show_ui(ui, |ui| {
                for (i, s) in self.family.extrusions.iter().enumerate() {
                    if ui
                        .selectable_value(&mut self.selected_extrusion, i, &s.name)
                        .changed()
                    {
                        self.selected_vertex = 0;
                    }
                }
            });
        let solid = &mut self.family.extrusions[self.selected_extrusion];
        ui.horizontal_wrapped(|ui| {
            ui.label("Solid name");
            ui.text_edit_singleline(&mut solid.name);
            ui.selectable_value(
                &mut solid.attachment,
                OpeningAttachment::OpeningFixed,
                "Opening fixed",
            );
            if paired {
                ui.selectable_value(
                    &mut solid.attachment,
                    OpeningAttachment::ActiveLeaf,
                    "Active leaf",
                );
                ui.selectable_value(
                    &mut solid.attachment,
                    OpeningAttachment::InactiveLeaf,
                    "Inactive leaf",
                );
            } else if paired_sashes {
                ui.selectable_value(
                    &mut solid.attachment,
                    OpeningAttachment::StartSash,
                    "Start sash",
                );
                ui.selectable_value(
                    &mut solid.attachment,
                    OpeningAttachment::EndSash,
                    "End sash",
                );
            } else if moving_sash {
                ui.selectable_value(
                    &mut solid.attachment,
                    OpeningAttachment::MovingSash,
                    if self.window_operation == os_model::WindowOperation::Sliding {
                        "Moving Start sash"
                    } else {
                        "Moving sash"
                    },
                );
                if solid.attachment == OpeningAttachment::PrimaryPanel {
                    ui.colored_label(
                        theme::ERROR,
                        "Choose a compatible attachment for this operation.",
                    );
                }
            } else {
                ui.selectable_value(
                    &mut solid.attachment,
                    OpeningAttachment::PrimaryPanel,
                    "Primary panel",
                );
                if solid.attachment == OpeningAttachment::MovingSash {
                    ui.colored_label(theme::ERROR, "Moving sash requires Casement or Sliding.");
                }
            }
            let compatible = match solid.attachment {
                OpeningAttachment::OpeningFixed => true,
                OpeningAttachment::PrimaryPanel => !paired && !moving_sash && !paired_sashes,
                OpeningAttachment::StartSash | OpeningAttachment::EndSash => paired_sashes,
                OpeningAttachment::MovingSash => moving_sash,
                OpeningAttachment::ActiveLeaf | OpeningAttachment::InactiveLeaf => paired,
            };
            if !compatible {
                ui.colored_label(
                    theme::ERROR,
                    "Explicitly choose an attachment for this family.",
                );
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (label, value) in [
                ("Position X (m)", &mut solid.position.x),
                ("Position Z (m)", &mut solid.position.y),
                ("Exact depth (m)", &mut solid.depth),
                ("Normal offset (m)", &mut solid.normal_offset),
            ] {
                ui.label(label);
                ui.add(crate::length_input::drag(value).speed(0.001));
            }
            material_selector(
                ui,
                editor.document.model(),
                "Solid material",
                &mut solid.material,
            );
        });
        ui.small("Profile fractions use the selected attachment frame. Position is metric; positive normal follows its left side. Nothing changes until Apply type.");
        let model = editor.document.model();
        let evaluated = os_model::evaluate_parameters(&model.length_parameters);
        for (label, binding, value) in [
            ("X driver", &mut solid.bindings.x, &mut solid.position.x),
            ("Y driver", &mut solid.bindings.y, &mut solid.position.y),
            ("Depth driver", &mut solid.bindings.depth, &mut solid.depth),
            (
                "Normal driver",
                &mut solid.bindings.normal_offset,
                &mut solid.normal_offset,
            ),
        ] {
            ui.horizontal(|ui| {
                ui.label(label);
                // Refresh before changing the binding so unbinding freezes the shown value.
                if let Some(id) = *binding
                    && let Ok(values) = &evaluated
                    && let Some(v) = values.get(&id)
                {
                    *value = v.value;
                }
                egui::ComboBox::from_id_salt(("solid driver", solid.id, label))
                    .selected_text(
                        binding
                            .and_then(|id| model.length_parameters.get(&id))
                            .map_or("Literal".to_owned(), |p| p.parameters.name.clone()),
                    )
                    .show_ui(ui, |ui| {
                        ui.selectable_value(binding, None, "Literal (freeze on unbind)");
                        for p in model
                            .length_parameters
                            .values()
                            .filter(|p| p.parameters.unit == os_model::LengthUnit::Metres)
                        {
                            ui.selectable_value(
                                binding,
                                Some(p.id()),
                                format!("{} · {}", p.parameters.name, p.id()),
                            );
                        }
                    });
            });
        }
        self.profile_editor(ui, editor, view);
    }
    pub(super) fn material_editor(&mut self, ui: &mut egui::Ui, editor: &Editor) {
        ui.heading("Materials and appearance");
        ui.small("Assign project materials independently to the door leaf/window pane and generated frame rails.");
        ui.horizontal(|ui| {
            material_selector(
                ui,
                editor.document.model(),
                "Panel material",
                &mut self.family.panel_material,
            );
            material_selector(
                ui,
                editor.document.model(),
                "Frame material",
                &mut self.family.frame_material,
            );
        });
        ui.small("Swatches use shared project material colors.");
        if !self.editing_extrusions
            && let Some(lite) = &mut self.family.side_lite
        {
            material_selector(
                ui,
                editor.document.model(),
                "Lite material",
                &mut lite.material,
            );
            ui.small("No lite material inherits the panel material and its default swatch.");
        }
    }

    pub(super) fn preview_model(&self, editor: &Editor) -> Result<Model> {
        ensure(self.current(editor), "Opening type draft is stale")?;
        let model = editor.document.preview_commands(self.commands(editor)?)?;
        for opening in model
            .openings
            .values()
            .filter(|o| o.parameters.type_id() == Some(self.id))
        {
            // Preflight all placements, not only the instance displayed in preview.
            super::super::opening_tools::panel_mesh(&model, opening.id())?;
            super::super::opening_tools::validate_host_mesh(&model, opening.parameters.host)?;
        }
        Ok(model)
    }

    #[cfg(test)]
    pub(super) fn preview_geometry(
        &self,
        editor: &Editor,
        view: Option<Id>,
    ) -> Result<(Mesh, Vec<PlanLine>)> {
        self.evaluate_preview(editor, view, false)
    }

    fn evaluate_preview(
        &self,
        editor: &Editor,
        view: Option<Id>,
        include_host: bool,
    ) -> Result<(Mesh, Vec<PlanLine>)> {
        let mut model = self.preview_model(editor)?;
        let instance = model
            .openings
            .values()
            .find(|o| o.parameters.type_id() == Some(self.id))
            .map(|o| o.id());
        let id = if let Some(id) = instance {
            id
        } else {
            let p = model.resolve_opening_type(self.id)?.parameters;
            let wall = os_model::Wall::new(
                os_walls::WALL_TYPE,
                WallParams {
                    name: "Preview host".into(),
                    path: os_model::WallPath::Straight {
                        start: Point2::new(0., 0.),
                        end: Point2::new(p.width + 2., 0.),
                    },
                    height: p.sill + p.height + 1.,
                    thickness: 0.2,
                    level: *model.levels.keys().next().unwrap(),
                    material: None,
                },
            );
            let opening = os_model::Opening::new(
                "core.opening",
                os_model::OpeningParams {
                    open_state: Default::default(),
                    width_override: None,
                    height_override: None,
                    sill_override: None,
                    pane_position_override: None,
                    lite_side_override: None,
                    name: "Preview".into(),
                    host: wall.id(),
                    offset: 1.,
                    definition: OpeningDefinition::Typed { type_id: self.id },
                    hinge: Default::default(),
                    swing: Default::default(),
                },
            );
            let id = opening.id();
            model.walls.insert(wall.id(), wall);
            model.openings.insert(id, opening);
            id
        };
        let p = model.resolve_opening(&model.openings[&id].parameters)?;
        let wall = model.resolve_wall(p.host)?;
        let elevation = model.levels[&wall.parameters.level].parameters.elevation;
        let context = view
            .and_then(|id| editor.native_plan_context(id).ok())
            .unwrap_or(PlanContext {
                annotation_crop: None,
                session_id: self.session,
                model_revision: self.revision,
                view_id: self.id,
                settings_revision: 0,
                basis: Default::default(),
                range: os_geometry::plan::PlanRange {
                    cut: elevation + p.sill + p.height * 0.5,
                    top: elevation + p.sill + p.height + 1.,
                    bottom: elevation,
                    depth: elevation - 1.,
                },
                crop: None,
                scale_denominator: 100.,
                show_walls: true,
                show_extensions: true,
            });
        let mut mesh = super::super::opening_tools::panel_mesh(&model, id)?;
        let mut lines =
            super::super::opening_tools::plan_symbol(id, &p, &wall.parameters, elevation, context)?;
        if include_host {
            let mut host = os_geometry::walls::NativeWall::from_model(&model, p.host)?;
            if host.has_overlapping_opening_stations() {
                let lifecycle = model
                    .element_lifecycle(id)
                    .ok_or_else(|| Error::Invalid("Opening preview lifecycle is missing".into()))?;
                let phase = view
                    .and_then(|view| model.views.get(&view)?.parameters.plan)
                    .and_then(|settings| settings.target_phase.or_else(|| model.latest_phase()))
                    .filter(|phase| {
                        matches!(
                            model.phase_status(id, *phase),
                            Ok(os_model::PhaseStatus::Existing
                                | os_model::PhaseStatus::New
                                | os_model::PhaseStatus::Temporary)
                        )
                    })
                    .unwrap_or(lifecycle.created_in);
                let (members, diagnostics) =
                    crate::viewport::physical_wall_membership(&model, phase);
                if let Some(message) = diagnostics.into_iter().next() {
                    return Err(Error::Invalid(message));
                }
                host = os_geometry::walls::NativeWall::from_model_scoped(&model, p.host, &members)?;
            }
            let part = host.mesh()?;
            let offset = mesh.vertices.len() as u32;
            if !mesh.surfaces.is_empty() {
                mesh.surfaces.resize(
                    mesh.triangles.len() + part.triangles.len(),
                    Default::default(),
                );
            }
            mesh.triangles
                .extend(part.triangles.iter().map(|t| t.map(|i| i + offset)));
            mesh.vertices.extend(part.vertices);
            for (_, footprints) in
                host.layer_plan_footprints(context.range, context.basis, context.crop)?
            {
                for footprint in footprints {
                    for (a, b) in footprint
                        .vertices()
                        .iter()
                        .zip(footprint.vertices().iter().cycle().skip(1))
                        .take(footprint.vertices().len())
                    {
                        lines.push(PlanLine {
                            entity: p.host,
                            feature: lines.len() as u32,
                            start: *a,
                            end: *b,
                            role: footprint.role,
                        });
                    }
                }
            }
        }
        Ok((mesh, lines))
    }

    pub(super) fn profile_editor(&mut self, ui: &mut egui::Ui, editor: &Editor, view: Option<Id>) {
        ui.separator();
        if !self.editing_extrusions
            && let Some(lite) = &mut self.family.side_lite
        {
            ui.horizontal_wrapped(|ui| {
                ui.label("Lite at");
                ui.selectable_value(&mut lite.side, os_model::LiteSide::Start, "Start");
                ui.selectable_value(&mut lite.side, os_model::LiteSide::End, "End");
                ui.label("Lite width / total width");
                ui.add(
                    egui::DragValue::new(&mut lite.width_fraction)
                        .speed(0.01)
                        .range(0.001..=0.999),
                );
                ui.label("Mullion (m)");
                ui.add(
                    crate::length_input::drag(&mut lite.mullion_width)
                        .speed(0.001)
                        .range(0.001..=0.3),
                );
            });
            ui.small("Rectangles only. Clear lite width scales with total width; each bay needs at least 1 mm after reserving the frame and mullion.");
        }
        if !self.editing_extrusions {
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(!self.editing_cut, "Component profile")
                    .clicked()
                {
                    self.editing_cut = false;
                    self.selected_vertex = 0;
                }
                if ui
                    .selectable_label(self.editing_cut, "Host cut profile")
                    .clicked()
                {
                    self.editing_cut = true;
                    self.selected_vertex = 0;
                }
                let mut enabled = self.family.side_lite.is_some();
                if ui
                    .checkbox(&mut enabled, "Fixed side lite / two bays")
                    .changed()
                {
                    self.family.side_lite = enabled.then_some(os_model::SideLite {
                        side: os_model::LiteSide::End,
                        width_fraction: 0.25,
                        mullion_width: 0.05,
                        material: None,
                    });
                    self.error = None;
                }
            });
        }
        let mut profile = if self.editing_extrusions {
            self.family.extrusions[self.selected_extrusion]
                .profile
                .clone()
        } else if self.editing_cut {
            self.family.cut_profile.clone()
        } else {
            self.family.profile.clone()
        };
        ui.small("Drag vertices; select a vertex to edit, insert or remove. Coordinates scale with type width/height.");
        ui.small("Cut and component are independent. The component must fit inside the cut; generated frames require a rectangular cut.");
        if self.editing_cut && ui.button("Copy component to cut").clicked() {
            profile = self.family.profile.clone();
            self.error = None;
        }
        self.selected_vertex = self.selected_vertex.min(profile.len() - 1);
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(240., 160.), egui::Sense::hover());
            let plot = rect.shrink(12.);
            let width = crate::length_input::metres(&self.values[0]).unwrap_or(1.);
            let height = crate::length_input::metres(&self.values[1]).unwrap_or(1.);
            let ratio = if width.is_finite() && height.is_finite() && width > 0. && height > 0. {
                (width / height).clamp(0.1, 10.) as f32
            } else {
                1.
            };
            let size = if plot.width() / plot.height() > ratio {
                egui::vec2(plot.height() * ratio, plot.height())
            } else {
                egui::vec2(plot.width(), plot.width() / ratio)
            };
            let plot = egui::Rect::from_center_size(plot.center(), size);
            let screen = |p: Point2| {
                egui::pos2(
                    plot.left() + p.x as f32 * plot.width(),
                    plot.bottom() - p.y as f32 * plot.height(),
                )
            };
            ui.painter().rect_stroke(
                plot,
                0.,
                egui::Stroke::new(1., theme::MUTED),
                egui::StrokeKind::Inside,
            );
            for (i, point) in profile.iter_mut().enumerate() {
                let pos = screen(*point);
                let response = ui.interact(
                    egui::Rect::from_center_size(pos, egui::vec2(14., 14.)),
                    ui.id().with(("profile_vertex", i)),
                    egui::Sense::click_and_drag(),
                );
                if response.clicked() || response.drag_started() {
                    self.selected_vertex = i;
                }
                if response.dragged()
                    && let Some(pos) = response.interact_pointer_pos()
                {
                    self.error = None;
                    *point = Point2::new(
                        ((pos.x - plot.left()) / plot.width()).clamp(0., 1.) as f64,
                        ((plot.bottom() - pos.y) / plot.height()).clamp(0., 1.) as f64,
                    );
                }
            }
            let mut candidate = self.family.clone();
            if self.editing_extrusions {
                candidate.extrusions[self.selected_extrusion].profile = profile.clone();
            } else if self.editing_cut {
                candidate.cut_profile = profile.clone();
                candidate.host_cut = os_model::OpeningHostCut::Profile;
            } else {
                candidate.profile = profile.clone();
            }
            let valid = candidate.validate_for(width, height, self.kind).is_ok();
            let color = if valid { theme::ACCENT } else { theme::ERROR };
            for i in 0..profile.len() {
                let p = screen(profile[i]);
                ui.painter().line_segment(
                    [p, screen(profile[(i + 1) % profile.len()])],
                    egui::Stroke::new(2., color),
                );
                ui.painter().circle_filled(
                    p,
                    if i == self.selected_vertex { 5. } else { 3. },
                    color,
                );
            }
            ui.vertical(|ui| {
                ui.label(format!(
                    "Vertex {} / {}",
                    self.selected_vertex + 1,
                    profile.len()
                ));
                let p = &mut profile[self.selected_vertex];
                ui.horizontal(|ui| {
                    ui.label("Width fraction");
                    if ui
                        .add(egui::DragValue::new(&mut p.x).speed(0.01).range(0.0..=1.0))
                        .changed()
                    {
                        self.error = None;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Height fraction");
                    if ui
                        .add(egui::DragValue::new(&mut p.y).speed(0.01).range(0.0..=1.0))
                        .changed()
                    {
                        self.error = None;
                    }
                });
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            profile.len() < os_model::OpeningFamily::MAX_VERTICES,
                            egui::Button::new("Insert vertex"),
                        )
                        .clicked()
                    {
                        self.error = None;
                        let a = profile[self.selected_vertex];
                        let b = profile[(self.selected_vertex + 1) % profile.len()];
                        self.selected_vertex += 1;
                        profile.insert(
                            self.selected_vertex,
                            Point2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5),
                        );
                    }
                    if ui
                        .add_enabled(profile.len() > 3, egui::Button::new("Remove vertex"))
                        .clicked()
                    {
                        self.error = None;
                        profile.remove(self.selected_vertex);
                        self.selected_vertex = self.selected_vertex.min(profile.len() - 1);
                    }
                });
                if ui.button("Reset rectangle").clicked() {
                    self.error = None;
                    profile = os_model::OpeningFamily::default().profile;
                    self.selected_vertex = 0;
                }
                if !self.editing_extrusions {
                    if self.family.frame_width == 0.0 {
                        if ui.button("Add frame").clicked() {
                            self.error = None;
                            self.family.frame_width = 0.05;
                        }
                    } else {
                        if ui.button("Remove frame").clicked() {
                            self.error = None;
                            self.family.frame_width = 0.0;
                        }
                        ui.horizontal(|ui| {
                            ui.label("Frame width (m)");
                            if ui
                                .add(
                                    crate::length_input::drag(&mut self.family.frame_width)
                                        .speed(0.001)
                                        .range(0.001..=0.3),
                                )
                                .changed()
                            {
                                self.error = None;
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label("Frame depth (m)");
                            if ui
                                .add(
                                    crate::length_input::drag(&mut self.family.frame_depth)
                                        .speed(0.001)
                                        .range(0.001..=0.5),
                                )
                                .changed()
                            {
                                self.error = None;
                            }
                        });
                        ui.small(if self.kind == OpeningKind::Door {
                            "Door frame: two jambs and a head; no threshold."
                        } else {
                            "Window frame: jambs, head and sill around the inset pane."
                        });
                    }
                    ui.horizontal(|ui| {
                        ui.label("Depth cap (m)");
                        if ui
                            .add(
                                crate::length_input::drag(&mut self.family.depth)
                                    .speed(0.001)
                                    .range(0.001..=0.2),
                            )
                            .changed()
                        {
                            self.error = None;
                        }
                    });
                    ui.small("Depth is also capped at 20% of host thickness and opening width.");
                }
            });
        });
        if self.editing_extrusions {
            self.family.extrusions[self.selected_extrusion].profile = profile;
        } else if self.editing_cut {
            self.family.cut_profile = profile;
            self.family.host_cut = if self.family.rectangular_cut() {
                os_model::OpeningHostCut::Rectangular
            } else {
                os_model::OpeningHostCut::Profile
            };
        } else {
            self.family.profile = profile;
        }
        match self.evaluate_preview(editor, view, self.editing_cut) {
            Ok((mesh, lines)) => {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(if self.editing_cut {
                            "3D host cut preview"
                        } else {
                            "3D component preview"
                        });
                        let project =
                            |p: Vec3| Point2::new(p.x - p.y * 0.65, p.z + (p.x + p.y) * 0.25);
                        let edges: Vec<_> = mesh
                            .triangles
                            .iter()
                            .flat_map(|t| (0..3).map(move |i| (t[i], t[(i + 1) % 3])))
                            .map(|(a, b)| {
                                (
                                    project(mesh.vertices[a as usize]),
                                    project(mesh.vertices[b as usize]),
                                )
                            })
                            .collect();
                        let colors: Vec<_> = mesh
                            .triangles
                            .iter()
                            .enumerate()
                            .flat_map(|(i, _)| {
                                let color = mesh
                                    .surfaces
                                    .get(i)
                                    .and_then(|s| s.color_in(editor.document.model()))
                                    .map_or(theme::ACCENT, |[r, g, b]| {
                                        egui::Color32::from_rgb(r, g, b)
                                    });
                                [color; 3]
                            })
                            .collect();
                        paint_colored_lines(ui, &edges, &colors);
                    });
                    ui.vertical(|ui| {
                        ui.label("Plan preview · current cut/range");
                        paint_lines(
                            ui,
                            &lines.iter().map(|l| (l.start, l.end)).collect::<Vec<_>>(),
                        );
                    });
                });
            }
            Err(error) => {
                ui.colored_label(theme::ERROR, error.to_string());
            }
        }
    }
}

fn material_selector(ui: &mut egui::Ui, model: &Model, label: &str, value: &mut Option<Id>) {
    let name = value.map_or("No material", |id| {
        model
            .materials
            .get(&id)
            .map_or("Missing material", |m| m.parameters.name.as_str())
    });
    egui::ComboBox::from_id_salt(label)
        .selected_text(format!("{label}: {name}"))
        .show_ui(ui, |ui| {
            ui.selectable_value(value, None, "No material");
            for material in model.materials.values() {
                ui.selectable_value(value, Some(material.id()), &material.parameters.name);
            }
        });
    if let Some([r, g, b]) = (os_geometry::SurfaceIdentity {
        layer: None,
        material: *value,
    })
    .color_in(model)
    {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(12., 12.), egui::Sense::hover());
        ui.painter()
            .rect_filled(rect, 2., egui::Color32::from_rgb(r, g, b));
    }
}

fn paint_lines(ui: &mut egui::Ui, lines: &[(Point2, Point2)]) {
    paint_colored_lines(ui, lines, &[]);
}

fn paint_colored_lines(ui: &mut egui::Ui, lines: &[(Point2, Point2)], colors: &[egui::Color32]) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(280., 100.), egui::Sense::hover());
    if lines.is_empty() {
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "Outside plan range/crop",
            egui::FontId::proportional(12.),
            theme::MUTED,
        );
        return;
    }
    let mut min = Point2::new(f64::INFINITY, f64::INFINITY);
    let mut max = Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in lines.iter().flat_map(|(a, b)| [a, b]) {
        min.x = min.x.min(p.x);
        min.y = min.y.min(p.y);
        max.x = max.x.max(p.x);
        max.y = max.y.max(p.y);
    }
    let scale = (260. / (max.x - min.x).max(0.001)).min(80. / (max.y - min.y).max(0.001));
    let screen = |p: Point2| {
        rect.center()
            + egui::vec2(
                ((p.x - (min.x + max.x) * 0.5) * scale) as f32,
                (-(p.y - (min.y + max.y) * 0.5) * scale) as f32,
            )
    };
    for (i, &(a, b)) in lines.iter().enumerate() {
        ui.painter().line_segment(
            [screen(a), screen(b)],
            egui::Stroke::new(1., colors.get(i).copied().unwrap_or(theme::ACCENT)),
        );
    }
}
