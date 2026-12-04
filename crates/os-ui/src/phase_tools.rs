//! Local, revision-bound phase and lifecycle drafts. No plan filtering is applied.
pub(super) mod demolition;

use super::*;
use os_model::{ElementLifecycle, MAX_PHASES, Phase};

#[derive(Clone, Copy, PartialEq, Eq)]
struct Context {
    session: Id,
    revision: u64,
}
impl Context {
    fn new(document: &Document) -> Self {
        Self {
            session: document.session_id(),
            revision: document.revision(),
        }
    }
    fn check(self, document: &Document) -> Result<()> {
        os_core::ensure(
            self == Self::new(document),
            "Document changed; cancel and reopen phase editing",
        )
    }
}

pub(super) struct PhaseDraft {
    context: Context,
    phases: Vec<Phase>,
    selected: usize,
    error: Option<String>,
}

#[derive(Clone, Copy)]
enum PhaseAction {
    Add,
    Up,
    Down,
    Delete,
}

impl PhaseDraft {
    fn edit(&mut self, document: &Document, action: PhaseAction) -> Result<()> {
        self.context.check(document)?;
        let index = self.selected;
        match action {
            PhaseAction::Add => {
                os_core::ensure(
                    self.phases.len() < MAX_PHASES,
                    "Project requires 1 to 64 phases",
                )?;
                let mut suffix = self.phases.len() + 1;
                let name = loop {
                    let name = format!("Phase {suffix}");
                    if !self
                        .phases
                        .iter()
                        .any(|p| p.parameters.name.eq_ignore_ascii_case(&name))
                    {
                        break name;
                    }
                    suffix += 1;
                };
                self.phases
                    .push(os_model::new_phase(name, self.phases.len() as u32));
                self.selected = self.phases.len() - 1;
            }
            PhaseAction::Up | PhaseAction::Down => {
                let other = if matches!(action, PhaseAction::Up) {
                    index.checked_sub(1)
                } else {
                    index.checked_add(1)
                };
                os_core::ensure(
                    index > 0 && other.is_some_and(|i| i > 0 && i < self.phases.len()),
                    "The first phase is pinned; move only adjacent non-first phases",
                )?;
                let other = other.unwrap();
                self.phases.swap(index, other);
                self.selected = other;
            }
            PhaseAction::Delete => {
                os_core::ensure(
                    index > 0 && index < self.phases.len(),
                    "The first phase is pinned and cannot be deleted",
                )?;
                let id = self.phases[index].id();
                os_core::ensure(
                    !referenced(document.model(), id),
                    "Phase is in use and cannot be deleted",
                )?;
                self.phases.remove(index);
                self.selected = index.min(self.phases.len() - 1);
            }
        }
        for (order, phase) in self.phases.iter_mut().enumerate() {
            phase.parameters.order = order as u32;
        }
        Ok(())
    }

    fn commands(&self, document: &Document) -> Result<Vec<Command>> {
        self.context.check(document)?;
        let model = document.model();
        os_core::ensure(
            self.phases.first().map(Phase::id) == model.existing_phase(),
            "The first phase is pinned",
        )?;
        let mut commands = Vec::new();
        for phase in model.phases.values() {
            if !self.phases.iter().any(|p| p.id() == phase.id()) {
                os_core::ensure(
                    !referenced(model, phase.id()),
                    "Phase is in use and cannot be deleted",
                )?;
                commands.push(Command::RemovePhase(phase.id()));
            }
        }
        for phase in &self.phases {
            match model.phases.get(&phase.id()) {
                None => commands.push(Command::AddPhase(phase.clone())),
                Some(old) if old.parameters != phase.parameters => {
                    commands.push(Command::UpdatePhase {
                        id: phase.id(),
                        parameters: phase.parameters.clone(),
                    })
                }
                _ => {}
            }
        }
        Ok(commands)
    }
}

fn referenced(model: &Model, phase: Id) -> bool {
    model
        .element_lifecycles
        .values()
        .any(|l| l.created_in == phase || l.demolished_in == Some(phase))
        || model.views.values().any(|view| {
            view.parameters
                .plan
                .is_some_and(|plan| plan.target_phase == Some(phase))
                || view.parameters.section.is_some_and(|section| section.phase == (os_model::SectionPhase::Pinned { phase }))
                || view.parameters.facade.is_some_and(|facade| facade.phase == (os_model::SectionPhase::Pinned { phase }))
                || view.parameters.perspective.as_ref().is_some_and(|p| p.phase == (os_model::SectionPhase::Pinned { phase }))
                || view.parameters.elevation.is_some_and(|elevation| elevation.phase == (os_model::SectionPhase::Pinned { phase }))
        })
        || model
            .project_links
            .values()
            .any(|link| link.parameters.phase_map.contains_key(&phase))
        || model.schedules.values().any(|s| {
            matches!(s.parameters.phase, os_model::SchedulePhase::PhaseAware { target: Some(id), .. } if id == phase)
                || s.parameters.filters.iter().any(|f| f.referenced_phase() == Some(phase))
        })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DemolitionEdit {
    Keep,
    Clear,
    Phase(Id),
}

pub(super) struct BatchLifecycleDraft {
    context: Context,
    originals: Vec<(Id, ElementLifecycle)>,
    phases: Vec<(Id, String)>,
    creation: Option<Id>,
    demolition: DemolitionEdit,
    affected: usize,
    error: Option<String>,
}

impl BatchLifecycleDraft {
    fn current(&self, app: &DesktopApp) -> bool {
        self.context == Context::new(&app.editor.document)
            && self
                .originals
                .iter()
                .map(|(id, _)| id)
                .eq(app.selected_ids.iter())
    }

    fn commands(&self) -> Vec<Command> {
        self.originals
            .iter()
            .filter_map(|&(element, original)| {
                let lifecycle = ElementLifecycle {
                    created_in: self.creation.unwrap_or(original.created_in),
                    demolished_in: match self.demolition {
                        DemolitionEdit::Keep => original.demolished_in,
                        DemolitionEdit::Clear => None,
                        DemolitionEdit::Phase(id) => Some(id),
                    },
                };
                (lifecycle != original)
                    .then_some(Command::SetElementLifecycle { element, lifecycle })
            })
            .collect()
    }

    fn current_phase_label(&self, field: impl Fn(ElementLifecycle) -> Option<Id>) -> &str {
        let first = field(self.originals[0].1);
        if !self
            .originals
            .iter()
            .all(|(_, lifecycle)| field(*lifecycle) == first)
        {
            return "Mixed";
        }
        first
            .map(|id| self.phase_name(id))
            .unwrap_or("No demolition")
    }

    fn phase_name(&self, id: Id) -> &str {
        self.phases
            .iter()
            .find(|(phase, _)| *phase == id)
            .map(|(_, name)| name.as_str())
            .expect("captured phase")
    }

    fn controls(&mut self, ui: &mut egui::Ui, document: &Document) {
        let previous = (self.creation, self.demolition);
        ui.horizontal(|ui| {
            ui.label("Created in");
            egui::ComboBox::from_id_salt("batch_created")
                .selected_text(
                    self.creation
                        .map(|id| self.phase_name(id))
                        .unwrap_or("Keep"),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.creation, None, "Keep");
                    for (id, name) in &self.phases {
                        ui.selectable_value(&mut self.creation, Some(*id), name.as_str());
                    }
                });
        });
        if self.creation.is_none() {
            ui.small(format!(
                "Current creation: {}",
                self.current_phase_label(|l| Some(l.created_in))
            ));
        }
        ui.horizontal(|ui| {
            ui.label("Demolished in");
            let label = match self.demolition {
                DemolitionEdit::Keep => "Keep",
                DemolitionEdit::Clear => "No demolition",
                DemolitionEdit::Phase(id) => self.phase_name(id),
            };
            egui::ComboBox::from_id_salt("batch_demolished")
                .selected_text(label)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.demolition, DemolitionEdit::Keep, "Keep");
                    ui.selectable_value(
                        &mut self.demolition,
                        DemolitionEdit::Clear,
                        "No demolition",
                    );
                    for (id, name) in &self.phases {
                        ui.selectable_value(
                            &mut self.demolition,
                            DemolitionEdit::Phase(*id),
                            name.as_str(),
                        );
                    }
                });
        });
        if self.demolition == DemolitionEdit::Keep {
            ui.small(format!(
                "Current demolition: {}",
                self.current_phase_label(|l| l.demolished_in)
            ));
        }
        if previous != (self.creation, self.demolition) {
            let commands = self.commands();
            self.affected = commands.len();
            self.error = if commands.is_empty() {
                None
            } else {
                document
                    .preview_commands(commands)
                    .err()
                    .map(|e| e.to_string())
            };
        }
        ui.label(format!(
            "{} of {} openings will change",
            self.affected,
            self.originals.len()
        ));
        if let Some(error) = &self.error {
            ui.colored_label(theme::ERROR, error);
        }
    }
}

pub(super) struct LifecycleDraft {
    context: Context,
    element: Id,
    lifecycle: ElementLifecycle,
    error: Option<String>,
}

impl DesktopApp {
    pub(super) fn begin_phases(&mut self) {
        self.phase_draft = Some(PhaseDraft {
            context: Context::new(&self.editor.document),
            phases: self
                .editor
                .document
                .model()
                .ordered_phases()
                .into_iter()
                .cloned()
                .collect(),
            selected: 0,
            error: None,
        });
    }

    pub(super) fn phase_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.phase_draft.take() else {
            return;
        };
        if draft.context.check(&self.editor.document).is_err() {
            self.report(
                Err(Error::Invalid(
                    "Phase edits discarded: document session or revision changed.".into(),
                )),
                "",
            );
            return;
        }
        let mut cancel = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let mut apply = false;
        let mut action = None;
        egui::Modal::new(egui::Id::new("phase_manager")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.heading("Project phases");
            ui.label("Changes stay local until Apply. The first phase is pinned.");
            egui::ScrollArea::vertical()
                .max_height(220.0)
                .show(ui, |ui| {
                    for (index, phase) in draft.phases.iter().enumerate() {
                        ui.selectable_value(
                            &mut draft.selected,
                            index,
                            format!("{}. {}", index + 1, phase.parameters.name),
                        );
                    }
                });
            ui.label("Phase name");
            ui.text_edit_singleline(&mut draft.phases[draft.selected].parameters.name);
            ui.horizontal(|ui| {
                if ui.button("Add phase").clicked() {
                    action = Some(PhaseAction::Add);
                }
                if ui
                    .add_enabled(draft.selected > 1, egui::Button::new("Move up"))
                    .clicked()
                {
                    action = Some(PhaseAction::Up);
                }
                if ui
                    .add_enabled(
                        draft.selected > 0 && draft.selected + 1 < draft.phases.len(),
                        egui::Button::new("Move down"),
                    )
                    .clicked()
                {
                    action = Some(PhaseAction::Down);
                }
                if ui
                    .add_enabled(draft.selected > 0, egui::Button::new("Delete phase"))
                    .clicked()
                {
                    action = Some(PhaseAction::Delete);
                }
            });
            if let Some(error) = &draft.error {
                ui.colored_label(theme::ERROR, error);
            }
            ui.horizontal(|ui| {
                apply = ui.button("Apply phases").clicked();
                cancel |= ui.button("Cancel phases").clicked();
            });
        });
        if cancel {
            return;
        }
        if let Some(action) = action {
            draft.error = draft
                .edit(&self.editor.document, action)
                .err()
                .map(|e| e.to_string());
        }
        if apply {
            let result = draft.commands(&self.editor.document).and_then(|commands| {
                if commands.is_empty() {
                    Ok(())
                } else {
                    self.editor
                        .document
                        .execute("Edit project phases", commands)
                }
            });
            if let Err(error) = &result {
                draft.error = Some(error.to_string());
            }
            let success = result.is_ok();
            self.report(result, "Project phases updated.");
            if success {
                return;
            }
        }
        self.phase_draft = Some(draft);
    }

    fn lifecycle_selection(&self) -> Option<Id> {
        self.selected.filter(|id| {
            self.selected_ids.len() == 1
                && self.selected_ids.contains(id)
                && self.editor.document.model().is_phaseable_element(*id)
        })
    }

    pub(super) fn sync_lifecycle_draft(&mut self) {
        if self
            .batch_lifecycle
            .as_ref()
            .is_some_and(|draft| !draft.current(self))
        {
            self.batch_lifecycle = None;
        }
        if self.lifecycle_draft.as_ref().is_some_and(|draft| {
            Some(draft.element) != self.lifecycle_selection()
                || draft.context != Context::new(&self.editor.document)
        }) {
            self.lifecycle_draft = None;
        }
    }

    pub(super) fn cancel_lifecycle_on_escape(&mut self, ctx: &egui::Context) {
        let batch_dirty = self.batch_lifecycle.as_ref().is_some_and(|draft| {
            draft.creation.is_some() || draft.demolition != DemolitionEdit::Keep
        });
        if (batch_dirty
            || self.lifecycle_draft.as_ref().is_some_and(|draft| {
                Some(draft.lifecycle)
                    != self
                        .editor
                        .document
                        .model()
                        .element_lifecycle(draft.element)
                    || draft.error.is_some()
            }))
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.batch_lifecycle = None;
            self.lifecycle_draft = None;
            // Escape owns this frame, even when a document shortcut accompanies it.
            ctx.input_mut(|i| {
                i.events
                    .retain(|event| !matches!(event, egui::Event::Key { .. }))
            });
        }
    }

    pub(super) fn batch_lifecycle_properties(&mut self, ui: &mut egui::Ui) {
        self.sync_lifecycle_draft();
        let model = self.editor.document.model();
        if self.selected_ids.len() < 2
            || !self
                .selected_ids
                .iter()
                .all(|id| model.openings.contains_key(id))
        {
            return;
        }
        egui::CollapsingHeader::new("Opening phasing").show(ui, |ui| {
            let document = &self.editor.document;
            let model = document.model();
            let draft = self
                .batch_lifecycle
                .get_or_insert_with(|| BatchLifecycleDraft {
                    context: Context::new(document),
                    originals: self
                        .selected_ids
                        .iter()
                        .map(|&id| (id, model.element_lifecycle(id).expect("selected opening")))
                        .collect(),
                    phases: model
                        .ordered_phases()
                        .into_iter()
                        .map(|p| (p.id(), p.parameters.name.clone()))
                        .collect(),
                    creation: None,
                    demolition: DemolitionEdit::Keep,
                    affected: 0,
                    error: None,
                });
            draft.controls(ui, document);
            let can_apply = draft.affected > 0 && draft.error.is_none();
            if ui
                .add_enabled(can_apply, egui::Button::new("Apply opening lifecycles"))
                .clicked()
            {
                let mut draft = self.batch_lifecycle.take().expect("batch lifecycle draft");
                if draft.current(self) {
                    let result = self
                        .editor
                        .document
                        .execute("Set opening lifecycles", draft.commands());
                    if let Err(error) = &result {
                        draft.error = Some(error.to_string());
                        self.batch_lifecycle = Some(draft);
                    }
                    self.report(result, "Opening lifecycles updated.");
                }
            } else if ui.button("Cancel lifecycle").clicked() {
                self.batch_lifecycle = None;
            }
        });
    }

    pub(super) fn lifecycle_properties(&mut self, ui: &mut egui::Ui) {
        self.sync_lifecycle_draft();
        let Some(element) = self.lifecycle_selection() else {
            return;
        };
        egui::CollapsingHeader::new("Phasing").show(ui, |ui| {
            let model = self.editor.document.model();
            let draft = self.lifecycle_draft.get_or_insert_with(|| LifecycleDraft {
                context: Context::new(&self.editor.document),
                element,
                lifecycle: model
                    .element_lifecycle(element)
                    .expect("phaseable selection"),
                error: None,
            });
            ui.horizontal(|ui| {
                ui.label("Created in");
                egui::ComboBox::from_id_salt("created_in")
                    .selected_text(&model.phases[&draft.lifecycle.created_in].parameters.name)
                    .show_ui(ui, |ui| {
                        for phase in model.ordered_phases() {
                            ui.selectable_value(
                                &mut draft.lifecycle.created_in,
                                phase.id(),
                                &phase.parameters.name,
                            );
                        }
                    });
            });
            ui.horizontal(|ui| {
                ui.label("Demolished in");
                egui::ComboBox::from_id_salt("demolished_in")
                    .selected_text(
                        draft
                            .lifecycle
                            .demolished_in
                            .map(|id| model.phases[&id].parameters.name.as_str())
                            .unwrap_or("None"),
                    )
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut draft.lifecycle.demolished_in, None, "None");
                        for phase in model.ordered_phases() {
                            ui.selectable_value(
                                &mut draft.lifecycle.demolished_in,
                                Some(phase.id()),
                                &phase.parameters.name,
                            );
                        }
                    });
            });
            if draft.lifecycle.demolished_in == Some(draft.lifecycle.created_in) {
                ui.label("Temporary");
            }
            if let Some(error) = &draft.error {
                ui.colored_label(theme::ERROR, error);
            }
            ui.horizontal(|ui| {
                if ui.button("Apply lifecycle").clicked() {
                    self.apply_lifecycle();
                }
                if ui.button("Cancel lifecycle").clicked() {
                    self.lifecycle_draft = None;
                }
            });
        });
    }

    fn apply_lifecycle(&mut self) {
        let Some(mut draft) = self.lifecycle_draft.take() else {
            return;
        };
        let result = draft.context.check(&self.editor.document).and_then(|()| {
            os_core::ensure(
                self.lifecycle_selection() == Some(draft.element),
                "Selection changed; reselect the element",
            )?;
            self.editor.document.execute(
                "Set element lifecycle",
                vec![Command::SetElementLifecycle {
                    element: draft.element,
                    lifecycle: draft.lifecycle,
                }],
            )
        });
        if let Err(error) = &result {
            draft.error = Some(error.to_string());
            if draft.context == Context::new(&self.editor.document)
                && self.lifecycle_selection() == Some(draft.element)
            {
                self.lifecycle_draft = Some(draft);
            }
        }
        self.report(result, "Element lifecycle updated.");
    }
}
