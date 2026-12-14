//! Revision-bound reusable wall type editor; a draft is one atomic transaction.
use super::*;
use os_model::{LayerFunction, WallLayer, WallType, WallTypeAssignment, WallTypeParams};

pub(super) struct WallTypeDraft {
    materials: std::collections::BTreeMap<Id, os_model::Material>,
    session: Id,
    revision: u64,
    entity: WallType,
    editing: bool,
    assign: Option<Id>,
    error: Option<String>,
}
impl WallTypeDraft {
    fn commands(&self, document: &Document) -> Result<Vec<Command>> {
        os_core::ensure(
            self.session == document.session_id() && self.revision == document.revision(),
            "Document changed; cancel and reopen the wall type editor",
        )?;
        let mut commands = vec![if self.editing {
            Command::UpdateWallType {
                id: self.entity.id(),
                parameters: self.entity.parameters.clone(),
            }
        } else {
            Command::AddWallType(self.entity.clone())
        }];
        for (id, material) in &self.materials {
            match document.model().materials.get(id) {
                None => commands.push(Command::AddMaterial(material.clone())),
                Some(old) if old != material => commands.push(Command::UpdateMaterial {
                    id: *id,
                    parameters: material.parameters.clone(),
                }),
                _ => {}
            }
        }
        if let Some(wall) = self.assign {
            commands.push(Command::AssignWallType {
                wall,
                assignment: Some(WallTypeAssignment {
                    type_id: self.entity.id(),
                    flipped: false,
                }),
            });
        }
        Ok(commands)
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
enum HeightMode {
    #[default]
    Set,
    Adjust,
    TopElevation,
}

impl HeightMode {
    fn label(self) -> &'static str {
        match self {
            Self::Set => "Set height",
            Self::Adjust => "Adjust height",
            Self::TopElevation => "Set top elevation",
        }
    }
}

#[derive(Clone, Copy)]
enum WallBatchEdit {
    Assign(Id),
    Height(HeightMode, f64),
    FlipEach,
    SetFlipped(bool),
}

impl WallBatchEdit {
    fn label(self) -> &'static str {
        match self {
            Self::Height(_, _) => "Change wall heights",
            Self::Assign(_) => "Assign wall types",
            _ => "Change wall layer order",
        }
    }
}

impl DesktopApp {
    fn wall_batch_candidate(&self, edit: WallBatchEdit) -> Result<(Vec<Command>, Option<Editor>)> {
        os_core::ensure(
            !self.editor.plugin_work_pending(),
            "Wait for pending document work",
        )?;
        let model = self.editor.document.model();
        if let WallBatchEdit::Assign(type_id) = edit {
            os_core::ensure(
                model.wall_types.contains_key(&type_id),
                "Wall type is missing",
            )?;
        }
        if matches!(edit, WallBatchEdit::Height(..)) {
            os_core::ensure(
                self.editor
                    .host
                    .manifests()
                    .any(|m| m.id == os_walls::PLUGIN_ID && m.entrypoint == "builtin:os-walls"),
                "Changing wall heights requires the bundled Wall provider",
            )?;
        }
        let mut commands = Vec::new();
        for &wall in &self.selected_ids {
            os_core::ensure(
                model
                    .walls
                    .get(&wall)
                    .is_some_and(|w| w.header.type_id == os_walls::WALL_TYPE)
                    && model.group_instance_for_member(wall).is_none(),
                "Select independent native walls",
            )?;
            let previous = model.wall_type_assignments.get(&wall).copied();
            let assignment = match edit {
                WallBatchEdit::Height(mode, value) => {
                    let wall_params = &model.walls[&wall].parameters;
                    let height = match mode {
                        HeightMode::Set => value,
                        HeightMode::Adjust => wall_params.height + value,
                        HeightMode::TopElevation => {
                            let base = model.levels[&wall_params.level].parameters.elevation;
                            if (value - (base + wall_params.height)).abs() <= 1e-9 {
                                continue;
                            }
                            value - base
                        }
                    };
                    if height != wall_params.height {
                        let mut parameters = wall_params.clone();
                        parameters.height = height;
                        parameters.validate()?;
                        commands.push(Command::UpdateWall {
                            id: wall,
                            parameters,
                        });
                    }
                    continue;
                }
                WallBatchEdit::Assign(type_id) => WallTypeAssignment {
                    type_id,
                    flipped: previous.is_some_and(|a| a.flipped),
                },
                WallBatchEdit::FlipEach | WallBatchEdit::SetFlipped(_) => {
                    let mut assignment = previous
                        .ok_or_else(|| Error::Invalid("Layer order requires typed walls".into()))?;
                    assignment.flipped = if let WallBatchEdit::SetFlipped(value) = edit {
                        value
                    } else {
                        !assignment.flipped
                    };
                    assignment
                }
            };
            if previous != Some(assignment) {
                commands.push(Command::AssignWallType {
                    wall,
                    assignment: Some(assignment),
                });
            }
        }
        if commands.is_empty() {
            return Ok((commands, None));
        }
        let mut staged = Editor::new()?;
        staged.document = Document::from_model(model.clone())?;
        staged.scene = self.editor.scene.clone();
        staged.pending_geometry = self.editor.pending_geometry.clone();
        staged.document.execute(edit.label(), commands.clone())?;
        staged.regenerate()?;
        if let Some(view) = self
            .plans
            .active
            .filter(|v| self.plans.active_sheet.is_none() && model.is_native_floor_plan(*v))
        {
            staged.native_drawing(view)?;
        }
        Ok((commands, Some(staged)))
    }

    fn apply_wall_batch_edit(&mut self, edit: WallBatchEdit) {
        let result = self
            .wall_batch_candidate(edit)
            .and_then(|(commands, staged)| {
                let Some(staged) = staged else {
                    return Ok(false);
                };
                self.editor.document.execute(edit.label(), commands)?;
                self.editor.scene = staged.scene;
                self.editor.pending_geometry = staged.pending_geometry;
                Ok(true)
            });
        let message = match (&result, edit) {
            (Ok(false), WallBatchEdit::Height(..)) => "Wall heights already match.",
            (_, WallBatchEdit::Height(..)) => "Wall heights applied.",
            (Ok(false), _) => "Selected walls already have the requested assignment.",
            (_, WallBatchEdit::Assign(_)) => "Wall type assignment applied.",
            _ => "Wall layer order applied.",
        };
        self.report(result.map(|_| ()), message);
    }

    pub(super) fn wall_batch_properties(&mut self, ui: &mut egui::Ui) -> bool {
        let model = self.editor.document.model();
        if self.selected_ids.len() < 2
            || !self.selected_ids.iter().all(|id| {
                model
                    .walls
                    .get(id)
                    .is_some_and(|w| w.header.type_id == os_walls::WALL_TYPE)
            })
        {
            return false;
        }
        ui.label(format!("{} selected walls", self.selected_ids.len()));
        let layer_order_available = self.selected_ids.iter().all(|id| {
            model.wall_type_assignments.contains_key(id)
                && model.group_instance_for_member(*id).is_none()
        });
        let key = ui.id().with((
            "wall_batch_type",
            self.editor.document.session_id(),
            self.editor.document.revision(),
            &self.selected_ids,
            self.plans.active,
            self.plans.active_sheet,
        ));
        let mut choice = ui.data(|d| d.get_temp::<Id>(key));
        egui::ComboBox::from_id_salt("wall_batch_type_choice")
            .selected_text(
                choice
                    .and_then(|id| model.wall_types.get(&id))
                    .map_or("Choose wall type", |t| t.parameters.name.as_str()),
            )
            .show_ui(ui, |ui| {
                for ty in model.wall_types.values() {
                    ui.selectable_value(
                        &mut choice,
                        Some(ty.id()),
                        format!("{} \u{00b7} {}", ty.parameters.name, ty.id()),
                    );
                }
            });
        if let Some(id) = choice {
            ui.data_mut(|d| d.insert_temp(key, id));
            let ready_key = key.with((id, self.editor.plugin_work_pending()));
            let ready = ui
                .data(|d| d.get_temp::<std::result::Result<usize, String>>(ready_key))
                .unwrap_or_else(|| {
                    let result = self
                        .wall_batch_candidate(WallBatchEdit::Assign(id))
                        .map(|(commands, _)| commands.len())
                        .map_err(|e| e.to_string());
                    ui.data_mut(|d| d.insert_temp(ready_key, result.clone()));
                    result
                });
            match &ready {
                Ok(0) => {
                    ui.label("All selected walls already have this type.");
                }
                Ok(n) => {
                    ui.label(format!("Ready to assign {n} wall(s)."));
                }
                Err(e) => {
                    ui.colored_label(theme::ERROR, e);
                }
            }
            if ui
                .add_enabled(
                    matches!(ready, Ok(n) if n>0),
                    egui::Button::new("Apply wall type"),
                )
                .clicked()
            {
                self.apply_wall_batch_edit(WallBatchEdit::Assign(id));
            }
        }
        if layer_order_available {
            ui.menu_button("Layer order", |ui| {
                for (label, edit) in [
                    ("Flip each", WallBatchEdit::FlipEach),
                    ("Set as assigned", WallBatchEdit::SetFlipped(false)),
                    ("Set flipped", WallBatchEdit::SetFlipped(true)),
                ] {
                    if ui.button(label).clicked() {
                        self.apply_wall_batch_edit(edit);
                        ui.close();
                    }
                }
            });
        }
        self.wall_batch_height_controls(ui, key);
        self.wall_room_bounding_properties(ui);
        true
    }

    fn wall_batch_height_controls(&mut self, ui: &mut egui::Ui, scope: egui::Id) {
        let key = scope.with("height");
        let (mut mode, mut text) = ui
            .data(|d| d.get_temp::<(HeightMode, String)>(key))
            .unwrap_or_default();
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt(key.with("mode"))
                .selected_text(mode.label())
                .show_ui(ui, |ui| {
                    for option in [
                        HeightMode::Set,
                        HeightMode::Adjust,
                        HeightMode::TopElevation,
                    ] {
                        ui.selectable_value(&mut mode, option, option.label());
                    }
                });
            ui.add(
                egui::TextEdit::singleline(&mut text)
                    .id(key.with("metres"))
                    .desired_width(74.)
                    .hint_text("Metres"),
            );
        });
        ui.data_mut(|d| d.insert_temp(key, (mode, text.clone())));
        if text.trim().is_empty() {
            return;
        }
        let Some(value) = crate::length_input::metres(&text)
            .ok()
            .filter(|v| v.is_finite())
        else {
            ui.colored_label(theme::ERROR, "Enter a finite distance in metres.");
            return;
        };
        let edit = WallBatchEdit::Height(mode, value);
        let ready_key = key.with((
            mode,
            value.to_bits(),
            self.editor.host.activation_id(os_walls::PLUGIN_ID),
            self.editor.plugin_work_pending(),
        ));
        let ready = ui
            .data(|d| d.get_temp::<std::result::Result<usize, String>>(ready_key))
            .unwrap_or_else(|| {
                let result = self
                    .wall_batch_candidate(edit)
                    .map(|(commands, _)| commands.len())
                    .map_err(|e| e.to_string());
                ui.data_mut(|d| d.insert_temp(ready_key, result.clone()));
                result
            });
        match &ready {
            Ok(0) => {
                ui.label("Wall heights already match.");
            }
            Err(e) => {
                ui.colored_label(theme::ERROR, e);
            }
            Ok(_) => {}
        }
        if ui
            .add_enabled(
                matches!(ready, Ok(n) if n>0),
                egui::Button::new("Apply height"),
            )
            .clicked()
        {
            self.apply_wall_batch_edit(edit);
        }
    }

    fn begin_wall_type(&mut self, ty: Option<WallType>, wall: Option<Id>) {
        let model = self.editor.document.model();
        let editing = ty.is_some();
        let entity = ty.unwrap_or_else(|| {
            let layers = wall
                .and_then(|id| model.resolve_wall(id).ok())
                .map(|profile| {
                    profile
                        .layers
                        .into_iter()
                        .map(|l| WallLayer {
                            id: Id::new(),
                            name: l.name,
                            thickness: l.max - l.min,
                            function: l.function,
                            material: l.material,
                        })
                        .collect()
                })
                .unwrap_or_else(|| {
                    vec![WallLayer {
                        id: Id::new(),
                        name: "Structure".into(),
                        thickness: 0.2,
                        function: LayerFunction::Structure,
                        material: None,
                    }]
                });
            WallType::new(
                "core.wall_type",
                WallTypeParams {
                    name: "New wall type".into(),
                    layers,
                },
            )
        });
        self.wall_type_draft = Some(WallTypeDraft {
            materials: model.materials.clone(),
            session: self.editor.document.session_id(),
            revision: self.editor.document.revision(),
            entity,
            editing,
            assign: if editing { None } else { wall },
            error: None,
        });
    }
    pub(super) fn wall_type_controls(&mut self, ui: &mut egui::Ui) {
        if ui.button("Project materials / Section hatches…").clicked() {
            self.begin_material_graphics();
        }
        theme::section(ui, "Wall type / layers");
        let types: Vec<_> = self
            .editor
            .document
            .model()
            .wall_types
            .values()
            .cloned()
            .collect();
        if let Some(wall) = self
            .selected
            .filter(|id| self.editor.document.model().walls.contains_key(id))
        {
            let previous = self
                .editor
                .document
                .model()
                .wall_type_assignments
                .get(&wall)
                .copied();
            let mut choice = previous.map(|a| a.type_id);
            egui::ComboBox::from_id_salt("wall_type_assignment")
                .selected_text(
                    choice
                        .and_then(|id| types.iter().find(|t| t.id() == id))
                        .map_or("Independent wall", |t| t.parameters.name.as_str()),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut choice, None, "Independent wall (saved dimensions)");
                    for ty in &types {
                        ui.selectable_value(&mut choice, Some(ty.id()), &ty.parameters.name);
                    }
                });
            if choice != previous.map(|a| a.type_id) {
                let result = self.editor.command(
                    "Assign wall type",
                    Command::AssignWallType {
                        wall,
                        assignment: choice.map(|type_id| WallTypeAssignment {
                            type_id,
                            flipped: previous.is_some_and(|a| a.flipped),
                        }),
                    },
                );
                self.report(result, "Wall type assigned.");
            }
            if let Some(assignment) = self
                .editor
                .document
                .model()
                .wall_type_assignments
                .get(&wall)
                .copied()
            {
                let mut flipped = assignment.flipped;
                if ui
                    .checkbox(&mut flipped, "Flip layer order across wall axis")
                    .changed()
                {
                    let result = self.editor.command(
                        "Flip wall layers",
                        Command::AssignWallType {
                            wall,
                            assignment: Some(WallTypeAssignment {
                                flipped,
                                ..assignment
                            }),
                        },
                    );
                    self.report(result, "Layer order flipped.");
                }
                if let Ok(profile) = self.editor.document.model().resolve_wall(wall) {
                    ui.label(format!(
                        "Type thickness: {:.4} m",
                        profile.parameters.thickness
                    ));
                }
                if ui.button("Edit shared type / layers…").clicked() {
                    self.begin_wall_type(
                        types.iter().find(|t| t.id() == assignment.type_id).cloned(),
                        None,
                    );
                }
            }
            if ui.button("Create type from this wall…").clicked() {
                self.begin_wall_type(None, Some(wall));
            }
            let quantities = self.selected_wall_quantities(wall);
            if let Some(layers) = &quantities.layers {
                ui.collapsing("Layer quantities", |ui| {
                    if let Some(phase) = &quantities.phase {
                        ui.label(format!("Phase: {phase}"));
                    }
                    for q in layers {
                        ui.label(format!(
                            "{}: {:.4} m³ · {}",
                            q.name,
                            q.volume_m3,
                            q.mass_kg
                                .map_or("mass unavailable (no material)".into(), |mass| format!(
                                    "{mass:.2} kg"
                                ))
                        ));
                    }
                });
            } else if let Some(phase) = &quantities.phase {
                ui.label(format!("Layer quantities unavailable in {phase}"));
            }
        } else {
            ui.label("Select a placed wall to assign a type.");
        }
        ui.collapsing("Project wall types", |ui| {
            if ui.button("New wall type…").clicked() {
                self.begin_wall_type(None, None);
            }
            for ty in types {
                ui.horizontal(|ui| {
                    ui.label(&ty.parameters.name);
                    if ui.small_button("Edit").clicked() {
                        self.begin_wall_type(Some(ty.clone()), None);
                    }
                    if ui.small_button("Delete").clicked() {
                        let result = self
                            .editor
                            .command("Delete wall type", Command::RemoveWallType(ty.id()));
                        self.report(result, "Wall type deleted.");
                    }
                });
            }
        });
    }
    pub(super) fn wall_type_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.wall_type_draft.take() else {
            return;
        };
        let mut open = true;
        let mut apply = false;
        let mut cancel = false;
        egui::Window::new("Wall type and material layers").open(&mut open).default_width(650.0).show(ctx, |ui| {
            let users = self.editor.document.model().wall_type_assignments.values().filter(|a| a.type_id==draft.entity.id()).count();
            ui.label(format!("Saving updates all {users} assigned walls together. Ordered from right to left of the start → end axis; flip is per wall."));
            ui.text_edit_singleline(&mut draft.entity.parameters.name);
            let mut action = None;
            let count = draft.entity.parameters.layers.len();
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                for (index, layer) in draft.entity.parameters.layers.iter_mut().enumerate() {
                    ui.push_id(layer.id, |ui| {
                        ui.group(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(format!("Layer {}", index+1));
                                ui.text_edit_singleline(&mut layer.name);
                                if ui.add_enabled(index>0, egui::Button::new("↑")).clicked() { action=Some((index, -1)); }
                                if ui.add_enabled(index+1<count, egui::Button::new("↓")).clicked() { action=Some((index, 1)); }
                                if ui.add_enabled(count>1, egui::Button::new("Remove")).clicked() { action=Some((index, 0)); }
                            });
                            ui.horizontal(|ui| {
                                ui.label("Thickness");
                                ui.add(crate::length_input::drag(&mut layer.thickness).speed(0.001).range(0.00001..=10.0).suffix(" m"));
                                egui::ComboBox::from_id_salt("function").selected_text(format!("{:?}",layer.function)).show_ui(ui, |ui| {
                                    for function in [LayerFunction::Structure,LayerFunction::Substrate,LayerFunction::Insulation,LayerFunction::Finish,LayerFunction::Other] { ui.selectable_value(&mut layer.function, function, format!("{function:?}")); }
                                });
                                let materials = &draft.materials;
                                egui::ComboBox::from_id_salt("material").selected_text(layer.material.and_then(|id| materials.get(&id)).map_or("No material", |m| m.parameters.name.as_str())).show_ui(ui, |ui| {
                                    ui.selectable_value(&mut layer.material, None, "No material (mass unavailable)");
                                    for (id,m) in materials { ui.selectable_value(&mut layer.material, Some(*id), &m.parameters.name); }
                                });
                            });
                            ui.small(format!("Layer ID: {}",layer.id));
                        });
                    });
                }
            });
            if let Some((index, direction))=action {
                if direction==0 { draft.entity.parameters.layers.remove(index); }
                else { draft.entity.parameters.layers.swap(index, (index as isize + direction) as usize); }
            }
            if ui.add_enabled(count<os_model::MAX_WALL_LAYERS, egui::Button::new("Add layer")).clicked() {
                draft.entity.parameters.layers.push(WallLayer { id: Id::new(), name: "New layer".into(), thickness: 0.01, function: LayerFunction::Finish, material: None });
            }
            ui.label(format!("Total thickness: {:.4} m", draft.entity.parameters.layers.iter().map(|l|l.thickness).sum::<f64>()));
            ui.collapsing("Project materials / density / color", |ui| {
                ui.label("Density edits update quantities for every use of the material on Save.");
                ui.label("Color edits update all assigned surfaces on Save.");
                for material in draft.materials.values_mut() {
                    ui.push_id(material.id(), |ui| { ui.horizontal(|ui| {
                        ui.text_edit_singleline(&mut material.parameters.name);
                        ui.color_edit_button_srgb(&mut material.parameters.color);
                        ui.add(egui::DragValue::new(&mut material.parameters.density_kg_m3).speed(10.0).range(0.001..=100000.0).suffix(" kg/m³"));
                    }); });
                }
                if ui.button("New project material").clicked() {
                    let material = os_model::Material::new("core.material", os_model::MaterialParams { cut_pattern: None, name: "New material".into(), density_kg_m3: 1000.0, color: [180, 180, 180] });
                    draft.materials.insert(material.id(), material);
                }
            });
            if let Some(error)=&draft.error { ui.colored_label(theme::ERROR,error); }
            ui.horizontal(|ui| { apply=ui.button("Save type / layers").clicked(); cancel=ui.button("Cancel").clicked(); });
        });
        if apply {
            let result = draft
                .commands(&self.editor.document)
                .and_then(|commands| {
                    self.editor
                        .document
                        .execute("Save wall type / layers", commands)
                })
                .and_then(|()| self.editor.regenerate());
            match result {
                Ok(()) => return,
                Err(error) => draft.error = Some(error.to_string()),
            }
        }
        if open && !cancel {
            self.wall_type_draft = Some(draft);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_color_draft_is_atomic_revision_bound_and_undoable() {
        let mut app = DesktopApp::new().unwrap();
        let material = os_model::Material::new(
            "core.material",
            os_model::MaterialParams {
                cut_pattern: None,
                name: "Paint".into(),
                density_kg_m3: 1000.,
                color: [120, 140, 160],
            },
        );
        let mid = material.id();
        app.editor
            .command("Material", Command::AddMaterial(material))
            .unwrap();
        app.draft.material = Some(mid);
        app.apply_wall();
        let wall = app.selected.unwrap();
        app.begin_wall_type(None, Some(wall));
        let draft = app.wall_type_draft.take().unwrap();
        app.editor
            .document
            .execute("Type", draft.commands(&app.editor.document).unwrap())
            .unwrap();
        app.editor.regenerate().unwrap();
        let ty = app.editor.document.model().wall_types[&draft.entity.id()].clone();
        let before = app.editor.document.model().clone();
        let scene = app.editor.scene.clone();
        let history = app.editor.document.history_stats();
        app.begin_wall_type(Some(ty), None);
        let mut draft = app.wall_type_draft.take().unwrap();
        draft.materials.get_mut(&mid).unwrap().parameters.color = [20, 40, 60];
        assert_eq!(
            app.editor.document.model(),
            &before,
            "draft edits are staged"
        );
        assert_eq!(app.editor.document.history_stats(), history);
        app.editor
            .document
            .execute(
                "Save wall type / layers",
                draft.commands(&app.editor.document).unwrap(),
            )
            .unwrap();
        app.editor.regenerate().unwrap();
        let after = app.editor.document.model().clone();
        assert_eq!(app.editor.scene, scene);
        assert_eq!(after.wall_types, before.wall_types);
        assert_eq!(after.wall_type_assignments, before.wall_type_assignments);
        assert_eq!(after.materials[&mid].parameters.color, [20, 40, 60]);
        assert_eq!(
            app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        assert!(
            draft.commands(&app.editor.document).is_err(),
            "stale draft rejected"
        );
        app.editor.undo().unwrap();
        assert_eq!(app.editor.document.model(), &before);
        app.editor.redo().unwrap();
        assert_eq!(app.editor.document.model(), &after);
    }
}
