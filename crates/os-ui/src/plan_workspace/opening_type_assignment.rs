//! Existing-type assignment with a disposable, whole-batch candidate.
use super::opening_batch::{Preview, Scope};
use super::*;
use os_core::ensure;
use std::collections::BTreeSet;

pub(super) fn type_label(ty: &OpeningType) -> String {
    // Names need not be unique. Include the stable ID in every displayed choice.
    format!("{} · {}", ty.parameters.name, ty.id())
}

pub(super) fn assignment_parameters(
    model: &Model,
    source: &OpeningParams,
    destination: &OpeningType,
    reset_pose: bool,
) -> Result<OpeningParams> {
    let effective = model.resolve_opening(source)?;
    let ty = &destination.parameters;
    ensure(
        effective.kind == ty.kind,
        "Choose a target of the same opening kind",
    )?;
    let mut parameters = source.clone();
    if !source
        .open_state
        .matches_type(ty.kind, ty.family.door_leaves, ty.window_operation)
    {
        ensure(
            reset_pose,
            "Opening pose is incompatible with the destination type",
        )?;
        parameters.open_state = os_model::OpeningState::Default;
    }
    if matches!(source.definition, OpeningDefinition::Legacy { .. }) {
        parameters.width_override = Some(effective.width);
        parameters.height_override = Some(effective.height);
        if ty.kind == OpeningKind::Window {
            parameters.sill_override = Some(effective.sill);
        }
    }
    parameters.definition = OpeningDefinition::Typed {
        type_id: destination.id(),
    };
    Ok(parameters)
}

pub(super) struct Draft {
    scope: Scope,
    pub destination: Id,
    pub reset_paired_poses: bool,
    pub picking_source: bool,
    pub preview: Result<Preview>,
}

impl Draft {
    pub fn begin(app: &DesktopApp) -> Result<Self> {
        let scope = Scope::begin(app)?;
        let model = app.editor.document.model();
        let kind = scope.kind;
        let destination = app
            .selected_ids
            .first()
            .filter(|_| scope.is_project())
            .and_then(|id| model.openings[id].parameters.type_id())
            .or_else(|| {
                model
                    .opening_types
                    .values()
                    .find(|ty| ty.parameters.kind == kind)
                    .map(OpeningType::id)
            })
            .ok_or_else(|| Error::Invalid("Create a project type of this kind first".into()))?;
        let mut draft = Self {
            scope,
            destination,
            reset_paired_poses: false,
            picking_source: false,
            preview: Err(Error::Invalid("Choose a type".into())),
        };
        draft.preview = draft.candidate(model);
        Ok(draft)
    }

    pub fn candidate(&self, model: &Model) -> Result<Preview> {
        let ty = model
            .opening_types
            .get(&self.destination)
            .ok_or_else(|| Error::Invalid("Destination type is missing".into()))?;
        ensure(
            ty.parameters.kind == self.scope.kind,
            "Destination type must have the same opening kind",
        )?;
        let mut candidate = model.clone();
        let mut commands = Vec::new();
        let mut hosts = BTreeSet::new();
        for &id in &self.scope.ids {
            let source = &model.openings[&id].parameters;
            let parameters = assignment_parameters(model, source, ty, self.reset_paired_poses)?;
            hosts.insert(parameters.host);
            if parameters != *source {
                candidate.openings.get_mut(&id).unwrap().parameters = parameters.clone();
                commands.push(Command::UpdateOpening { id, parameters });
            }
        }
        self.scope.finish(model, candidate, commands, hosts)
    }

    pub fn contains(&self, id: Id) -> bool {
        self.scope.ids.contains(&id)
    }

    pub fn source_pick_prompt(&self) -> &'static str {
        match self.scope.kind {
            OpeningKind::Door => "Pick a typed source door · Esc cancels",
            OpeningKind::Window => "Pick a typed source window · Esc cancels",
        }
    }

    pub fn pick_source_type(
        &mut self,
        editor: &Editor,
        drawing: &PlanDrawing,
        camera: PlanCamera,
        viewport: [f64; 2],
        pointer: Point2,
    ) -> Result<()> {
        let model = editor.document.model();
        let context = self
            .scope
            .plan_context()
            .ok_or_else(|| Error::Invalid("Open a native floor plan".into()))?;
        let source = drawing
            .pick_screen(context, camera, viewport, pointer, 7.)?
            .filter(|id| !self.contains(*id))
            .and_then(|id| model.openings.get(&id))
            .ok_or_else(|| Error::Invalid("Pick a source opening outside the selection".into()))?;
        crate::opening_tools::OpeningRehost::begin(
            editor,
            Some(context.view_id),
            Some(source.id()),
            drawing,
        )?;
        let OpeningDefinition::Typed { type_id } = source.parameters.definition else {
            return Err(Error::Invalid(
                "The source opening needs a project type".into(),
            ));
        };
        ensure(
            model.opening_types[&type_id].parameters.kind == self.scope.kind,
            "The source must be the same kind as the selected openings",
        )?;
        self.destination = type_id;
        self.preview = self.candidate(model);
        self.picking_source = false;
        Ok(())
    }
}

impl DesktopApp {
    pub(crate) fn begin_opening_type_assignment(&mut self) {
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
                self.plans.opening_type_assignment = Some(draft);
            }
            Err(e) => self.report(Err(e), ""),
        }
    }

    pub(super) fn validate_opening_type_assignment(&mut self, ctx: &egui::Context) {
        if self.plans.opening_type_assignment.is_some() && ctx.input(|i| i.pointer.primary_down()) {
            self.plans.opening_type_assignment_claimed = true;
        }
        if self
            .plans
            .opening_type_assignment
            .as_ref()
            .is_some_and(|d| !d.scope.current(self))
            || ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.plans.opening_type_assignment = None;
        }
    }

    pub(super) fn apply_opening_type_assignment(&mut self) -> Result<()> {
        let draft = self
            .plans
            .opening_type_assignment
            .as_ref()
            .ok_or_else(|| Error::Invalid("No type assignment draft".into()))?;
        if !draft.scope.current(self) {
            self.plans.opening_type_assignment = None;
            return Err(Error::Invalid("Type assignment context changed".into()));
        }
        let preview = draft.candidate(self.editor.document.model())?;
        if !preview.commands.is_empty() {
            self.editor
                .document
                .execute("Change opening type", preview.commands)?;
            self.plans.opening_type_assignment = None;
            self.editor.regenerate().map_err(|error| {
                Error::Invalid(format!(
                    "Opening types changed, but the scene could not refresh: {error}"
                ))
            })?;
        } else {
            self.plans.opening_type_assignment = None;
        }
        Ok(())
    }

    pub(super) fn opening_type_assignment_dialog(&mut self, ctx: &egui::Context) {
        self.validate_opening_type_assignment(ctx);
        let Some(mut draft) = self.plans.opening_type_assignment.take() else {
            return;
        };
        if draft.picking_source {
            self.plans.opening_type_assignment = Some(draft);
            return;
        }
        let mut apply = false;
        let mut cancel = false;
        egui::Window::new("Change opening type")
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_max_width(370.);
                ui.label(format!(
                    "{} selected {:?} instance(s)",
                    draft.scope.ids.len(),
                    draft.scope.kind
                ));
                if draft.scope.is_project() {
                    ui.label("Entire project selection across levels and view visibility.");
                }
                ui.label(
                    "Instance overrides stay pinned; inherited values follow the chosen type.",
                );
                ui.label(
                    "Legacy openings keep their width, height and window sill as pinned overrides.",
                );
                let previous = draft.destination;
                egui::ComboBox::from_label("Project type")
                    .selected_text(type_label(
                        &self.editor.document.model().opening_types[&draft.destination],
                    ))
                    .show_ui(ui, |ui| {
                        for ty in self
                            .editor
                            .document
                            .model()
                            .opening_types
                            .values()
                            .filter(|ty| ty.parameters.kind == draft.scope.kind)
                        {
                            ui.selectable_value(&mut draft.destination, ty.id(), type_label(ty));
                        }
                    });
                if draft.scope.plan_context().is_some_and(|context| {
                    self.plans
                        .drawing
                        .as_ref()
                        .is_some_and(|drawing| drawing.items(context).is_ok())
                }) && ui.button("Pick type from plan").clicked()
                {
                    draft.picking_source = true;
                }
                let model = self.editor.document.model();
                let target = &model.opening_types[&draft.destination].parameters;
                let reset_changed = if draft.scope.ids.iter().any(|id| {
                    !model.openings[id].parameters.open_state.matches_type(
                        target.kind,
                        target.family.door_leaves,
                        target.window_operation,
                    )
                }) {
                    ui.checkbox(
                        &mut draft.reset_paired_poses,
                        "Reset incompatible opening poses to Default",
                    )
                    .changed()
                } else {
                    false
                };
                if previous != draft.destination || reset_changed {
                    draft.preview = draft.candidate(self.editor.document.model());
                }
                match &draft.preview {
                    Ok(p) => {
                        ui.label(format!("{} instance(s) will change", p.commands.len()));
                    }
                    Err(e) => {
                        ui.colored_label(theme::ERROR, e.to_string());
                    }
                }
                ui.horizontal(|ui| {
                    apply = ui
                        .add_enabled(draft.preview.is_ok(), egui::Button::new("Apply type"))
                        .clicked();
                    cancel = ui.button("Cancel type change").clicked();
                });
            });
        if !cancel {
            self.plans.opening_type_assignment = Some(draft);
        }
        if apply {
            let result = self.apply_opening_type_assignment();
            self.report(result, "Opening type assignment applied.");
        }
    }
}
