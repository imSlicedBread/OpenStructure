//! Frozen plan context and pointer ownership for click-to-demolish.
use super::*;
use crate::phase_tools::demolition::{batch_demolition_commands, demolition_commands};
use std::collections::BTreeSet;

pub(super) struct Draft {
    context: PlanContext,
    phase: Id,
    drawing: Id,
    providers: Vec<(String, Id)>,
    filters: selection_filters::SelectionFilters,
    pressed: Option<(Id, PlanCamera, egui::Rect)>,
    preview: Option<(Id, std::result::Result<Vec<Command>, String>)>,
}

impl DesktopApp {
    fn demolition_drawing(&self) -> Option<(PlanContext, Id, &PlanDrawing)> {
        let view = self.plans.active?;
        let model = self.editor.document.model();
        if self.plans.active_sheet.is_some()
            || !model.is_native_floor_plan(view)
            || self.editor.plugin_work_pending()
        {
            return None;
        }
        let settings = model.views.get(&view)?.parameters.plan?;
        let phase = settings.target_phase.or_else(|| model.latest_phase())?;
        let context = self.editor.native_plan_context(view).ok()?;
        let drawing = self.plans.drawing.as_ref()?;
        #[cfg(feature = "external-plugins")]
        let drawing = self
            .plans
            .providers
            .drawing(&self.editor, view)
            .unwrap_or(drawing);
        drawing.items(context).ok()?;
        Some((context, phase, drawing))
    }

    fn demolition_source(&self) -> Option<(PlanContext, Id, Id)> {
        self.demolition_drawing()
            .map(|(context, phase, drawing)| (context, phase, drawing.identity()))
    }

    fn selected_demolition_source(&self) -> Result<(Id, Id)> {
        let selected = &self.selected_ids;
        os_core::ensure(
            (2..=64).contains(&selected.len()),
            "Select 2–64 native walls, doors or windows",
        )?;
        let (context, phase, drawing) = self
            .demolition_drawing()
            .filter(|_| self.plans.ready())
            .ok_or_else(|| {
                Error::Invalid(
                    "Wait for the current floor plan drawing and pending commands".into(),
                )
            })?;
        #[cfg(feature = "external-plugins")]
        os_core::ensure(
            !self.plans.providers.busy()
                && self.plans.providers.current(&self.editor, context.view_id),
            "Wait for the current plan provider drawing",
        )?;
        let model = self.editor.document.model();
        let visible: BTreeSet<_> = drawing
            .items(context)?
            .iter()
            .map(|i| i.entity)
            .chain(
                drawing
                    .provider_lines(context)?
                    .iter()
                    .filter(|l| drawing.is_native_line(l.entity))
                    .map(|l| l.entity),
            )
            .filter(|id| selected.contains(id))
            .collect();
        for &id in selected {
            os_core::ensure(
                model
                    .walls
                    .get(&id)
                    .is_some_and(|w| w.header.type_id == os_walls::WALL_TYPE)
                    || model
                        .openings
                        .get(&id)
                        .is_some_and(|o| o.header.type_id == "core.opening"),
                "Every selected element must be a native wall, door or window",
            )?;
            os_core::ensure(
                self.plans.selection_filters.allows(model, id) && visible.contains(&id),
                "Every selected element must be visible in the plan crop and enabled by the selection filters",
            )?;
        }
        Ok((phase, drawing.identity()))
    }

    fn prepare_selected_demolition(&self, phase: Id) -> Result<Vec<Command>> {
        let model = self.editor.document.model();
        let commands = batch_demolition_commands(model, &self.selected_ids, phase)?;
        if !commands.is_empty() {
            let candidate = self.editor.document.preview_commands(commands.clone())?;
            let hosts: BTreeSet<_> = commands
                .iter()
                .filter_map(|command| match command {
                    Command::SetElementLifecycle { element, .. } => Some(
                        model
                            .openings
                            .get(element)
                            .map_or(*element, |opening| opening.parameters.host),
                    ),
                    _ => None,
                })
                .collect();
            for host in hosts {
                crate::opening_tools::validate_host_mesh(&candidate, host)?;
            }
        }
        Ok(commands)
    }

    pub(super) fn demolition_button(&mut self, ui: &mut egui::Ui) {
        if !self
            .plans
            .active
            .is_some_and(|id| self.editor.document.model().is_native_floor_plan(id))
            || self.plans.active_sheet.is_some()
        {
            return;
        }
        if let Some(draft) = &self.plans.demolition {
            if let Some(p) = self.editor.document.model().phases.get(&draft.phase) {
                ui.label(format!("Demolish at {} · Esc to cancel", p.parameters.name));
            }
            return;
        }
        let plans = &self.plans;
        let other_placement = plans.callouts.draft.is_some()
            || plans.section_callouts.draft.is_some()
            || plans.text_notes.draft.is_some()
            || plans.section_dimension.is_some();
        if (2..=64).contains(&self.selected_ids.len()) {
            let source = self.selected_demolition_source();
            // Bind the button press and release to the same selection and displayed source.
            let key = (
                "demolish_selected",
                &self.selected_ids,
                source.as_ref().ok(),
                self.editor.document.session_id(),
                self.editor.document.revision(),
                plan_provider_signature(&self.editor),
            );
            let clicked = ui.push_id(key, |ui| {
                let response = ui.add_enabled(!other_placement && source.is_ok(),
                    egui::Button::new("Demolish selected"));
                match &source {
                    Err(e) => response.on_disabled_hover_text(e.to_string()),
                    Ok(_) => response.on_hover_text("Demolish the selection and openings hosted by selected walls in one undo step."),
                }.clicked()
            }).inner;
            if clicked && let Ok((phase, _)) = source {
                let result = self.prepare_selected_demolition(phase);
                self.finish_demolition(result);
                return;
            }
        }
        if ui
            .add_enabled(
                !other_placement && self.plans.ready() && !self.editor.plugin_work_pending(),
                egui::Button::new("Demolish"),
            )
            .on_hover_text("Set demolition at the plan phase. A wall includes its hosted openings.")
            .clicked()
            && let Some((context, phase, drawing)) = self.demolition_source()
        {
            self.cancel_wall_set_interactions();
            self.plans.opening_pose = None;
            self.plans.facade = None;
            self.plans.demolition = Some(Draft {
                context,
                phase,
                drawing,
                providers: plan_provider_signature(&self.editor),
                filters: self.plans.selection_filters.clone(),
                pressed: None,
                preview: None,
            });
        }
    }

    pub(super) fn finish_demolition(&mut self, outcome: Result<Vec<Command>>) {
        let commands = match outcome {
            Ok(commands) => commands,
            Err(error) => {
                self.report(Err(error), "");
                return;
            }
        };
        if commands.is_empty() {
            self.report(Ok(()), "Already demolished at or before this phase.");
        } else {
            let result = self.editor.commands("Demolish at plan phase", commands);
            self.report(result, "Demolition applied at the plan phase.");
        }
        self.plans.demolition = None;
    }

    pub(super) fn validate_demolition(&mut self, ctx: &egui::Context) {
        let Some(draft) = &self.plans.demolition else {
            return;
        };
        let cancel = ctx.input(|i| {
            !i.focused
                || i.key_pressed(egui::Key::Escape)
                || i.events
                    .iter()
                    .any(|e| matches!(e, egui::Event::PointerGone))
                || (i.pointer.primary_pressed()
                    && i.pointer
                        .press_origin()
                        .is_some_and(|p| self.plans.canvas_rect.is_none_or(|r| !r.contains(p))))
        });
        if cancel
            || self.plan_draft.is_some()
            || self.phase_draft.is_some()
            || ctx.memory(|m| m.top_modal_layer().is_some())
            || egui::Popup::is_any_open(ctx)
            || self.demolition_source() != Some((draft.context, draft.phase, draft.drawing))
            || plan_provider_signature(&self.editor) != draft.providers
            || self.plans.selection_filters != draft.filters
        {
            self.plans.demolition_claimed |=
                ctx.input(|i| i.pointer.primary_down() || i.pointer.primary_released());
            self.plans.demolition = None;
        }
    }
}

impl Draft {
    fn checked(&self, editor: &Editor, id: Id) -> Result<Vec<Command>> {
        let model = editor.document.model();
        let commands = demolition_commands(model, id, self.phase)?;
        if !commands.is_empty() {
            let host = model
                .openings
                .get(&id)
                .map_or(id, |opening| opening.parameters.host);
            let candidate = editor.document.preview_commands(commands.clone())?;
            crate::opening_tools::validate_host_mesh(&candidate, host)?;
        }
        Ok(commands)
    }

    pub(super) fn input(
        &mut self,
        editor: &Editor,
        drawing: &PlanDrawing,
        camera: PlanCamera,
        response: &egui::Response,
        ctx: &egui::Context,
        claimed: &mut bool,
    ) -> Option<Result<Vec<Command>>> {
        let rect = response.rect;
        let model = editor.document.model();
        let hit = response
            .hover_pos()
            .filter(|p| rect.contains(*p))
            .and_then(|p| {
                drawing
                    .hits_screen(
                        self.context,
                        camera,
                        [rect.width() as f64, rect.height() as f64],
                        Point2::new((p.x - rect.left()) as f64, (p.y - rect.top()) as f64),
                        6.,
                    )
                    .ok()?
                    .into_iter()
                    .find(|id| model.openings.contains_key(id) || model.walls.contains_key(id))
                    .filter(|id| self.filters.allows(model, *id))
            });
        if self.preview.as_ref().map(|p| p.0) != hit {
            self.preview = hit.map(|id| (id, self.checked(editor, id).map_err(|e| e.to_string())));
        }
        if let Some((_, result)) = &self.preview {
            let label = match result {
                Ok(commands) if commands.is_empty() => {
                    "Already demolished at or before this phase".to_owned()
                }
                Ok(commands) => format!("Demolish · {} affected", commands.len()),
                Err(message) => message.clone(),
            };
            response.clone().on_hover_text_at_pointer(label);
        }
        if response.contains_pointer() && ctx.input(|i| i.pointer.primary_pressed()) {
            *claimed = true;
            self.pressed = hit.map(|id| (id, camera, rect));
        }
        if ctx.input(|i| i.pointer.primary_released()) {
            let (id, start_camera, start_rect) = self.pressed.take()?;
            if response.clicked_by(egui::PointerButton::Primary)
                && hit == Some(id)
                && camera == start_camera
                && rect == start_rect
            {
                return self
                    .preview
                    .take()
                    .map(|(_, result)| result.map_err(Error::Invalid));
            }
        }
        None
    }
}
