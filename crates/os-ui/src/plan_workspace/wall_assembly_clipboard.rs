use super::*;

/// Source-level topology and shared definitions can affect optional rooms, ceilings and typed
/// openings. Check these together once when paste starts. The modal then guards the revision.
fn source_state<'a>(
    m: &'a Model,
    view: Id,
    level: Id,
    walls: &BTreeSet<Id>,
    placements: &BTreeSet<Id>,
) -> impl PartialEq + 'a {
    let source_walls: BTreeSet<_> = m
        .walls
        .values()
        .filter(|w| w.parameters.level == level && !placements.contains(&w.id()))
        .map(|w| w.id())
        .collect();
    let openings: Vec<_> = m
        .openings
        .values()
        .filter(|o| walls.contains(&o.parameters.host))
        .collect();
    let rooms: Vec<_> = m
        .rooms
        .values()
        .filter(|r| r.parameters.level == level)
        .collect();
    let lines: Vec<_> = m
        .room_separation_lines
        .values()
        .filter(|l| l.parameters.level == level)
        .collect();
    let ceilings: Vec<_> = m
        .ceilings
        .values()
        .filter(|c| c.parameters.level == level)
        .collect();
    let joins: Vec<_> = m
        .wall_joins
        .values()
        .filter(|j| {
            j.parameters
                .members()
                .iter()
                .any(|id| source_walls.contains(id))
        })
        .collect();
    let mut members = source_walls.clone();
    members.extend(openings.iter().map(|o| o.id()));
    members.extend(rooms.iter().map(|r| r.id()));
    members.extend(lines.iter().map(|l| l.id()));
    members.extend(ceilings.iter().map(|c| c.id()));
    members.extend(joins.iter().map(|j| j.id()));
    let wall_state: Vec<_> = source_walls
        .iter()
        .map(|id| (&m.walls[id], m.wall_type_assignments.get(id)))
        .collect();
    let opening_state: Vec<_> = openings
        .iter()
        .map(|o| {
            (
                *o,
                m.opening_marks.get(&o.id()),
                m.opening_clearances.get(&o.id()),
            )
        })
        .collect();
    let annotations = (
        m.opening_tags
            .values()
            .filter(|t| {
                t.parameters.view == view
                    && !m
                        .openings
                        .get(&t.parameters.opening)
                        .is_some_and(|o| placements.contains(&o.parameters.host))
            })
            .collect::<Vec<_>>(),
        m.room_tags
            .values()
            .filter(|t| t.parameters.view == view)
            .collect::<Vec<_>>(),
        m.dimensions
            .values()
            .filter(|d| d.parameters.view == view && !placements.contains(&d.id()))
            .collect::<Vec<_>>(),
    );
    let lifecycle: Vec<_> = members
        .iter()
        .map(|id| (*id, m.element_lifecycles.get(id)))
        .collect();
    (
        (
            wall_state,
            opening_state,
            rooms,
            lines,
            ceilings,
            joins,
            annotations,
            lifecycle,
        ),
        (
            &m.phases,
            &m.wall_types,
            &m.opening_types,
            &m.length_parameters,
            &m.opening_type_length_bindings,
            &m.materials,
            &m.material_patterns,
            &m.group_instances,
            &m.group_definitions,
        ),
        (
            m.views.get(&view),
            m.levels.get(&level),
            &m.project,
            m.plan_graphics.get(&view),
            &m.plan_graphics_templates,
            m.plan_hidden_openings.get(&view),
            m.plan_element_graphics_overrides.get(&view),
            m.plan_graphics_rules.get(&view),
        ),
    )
}

pub(super) struct PasteGuard {
    session: Id,
    revision: u64,
    context: PlanContext,
    drawing: Id,
    providers: Vec<(String, Id)>,
}

impl PasteGuard {
    pub(super) fn current(&self, app: &DesktopApp) -> bool {
        app.editor.document.session_id() == self.session
            && app.editor.document.revision() == self.revision
            && app.plans.active == Some(self.context.view_id)
            && app.plans.active_sheet.is_none()
            && !app.editor.plugin_work_pending()
            && plan_provider_signature(&app.editor) == self.providers
            && app.editor.native_plan_context(self.context.view_id).ok() == Some(self.context)
            && app
                .plans
                .drawing
                .as_ref()
                .is_some_and(|d| d.identity() == self.drawing)
    }
}

impl DesktopApp {
    pub(in crate::plan_workspace) fn assembly_clipboard_toolbar(
        &mut self,
        ui: &mut egui::Ui,
        wall_selection: bool,
    ) {
        if self
            .plans
            .assembly_clipboard
            .as_ref()
            .is_some_and(|c| c.captured_source().1 != self.editor.document.session_id())
        {
            self.plans.assembly_clipboard = None;
            self.plans.clipboard_placements.clear();
        }
        if wall_selection
            && ui
                .button("Copy assembly")
                .on_hover_text(
                    "Copy selected walls to the project clipboard (Ctrl+C or Command+C).",
                )
                .clicked()
        {
            self.copy_assembly();
        }
        let positioned = self
            .plans
            .assembly_clipboard
            .as_ref()
            .is_some_and(|capture| {
                let model = self.editor.document.model();
                self.plans
                    .active
                    .and_then(|view| floor_level(model, view).ok())
                    .is_some_and(|level| {
                        floor_level(model, capture.captured_source().2).ok() == Some(level)
                    })
            });
        if self.plans.assembly_clipboard.is_some()
            && ui
                .button(if positioned {"Paste at point"} else {"Paste aligned"})
                .on_hover_text("Paste on this floor plan (Ctrl+V or Command+V). On the source level, pick a base point and a destination.")
                .clicked()
        {
            self.paste_assembly();
        }
    }

    fn copy_assembly(&mut self) {
        let result = wall_set_move::Draft::begin_level_copy(self).map(|guard| {
            self.plans.clipboard_placements.clear();
            self.plans.assembly_clipboard = Some(Rc::new(guard));
        });
        self.report(result, "Wall assembly copied to the project clipboard.");
    }

    fn paste_assembly(&mut self) {
        if let Err(error) = self.start_clipboard_paste() {
            self.report(Err(error), "");
        }
    }

    pub(crate) fn assembly_clipboard_keys(
        &mut self,
        ctx: &egui::Context,
        initial_focus: Option<egui::Id>,
        allowed: bool,
    ) {
        if ctx.input(|i| !i.focused || (!i.modifiers.command && i.raw.events.is_empty())) {
            self.plans.clipboard_paste_seen = false;
            return;
        }
        let canvas = self.plans.clipboard_canvas;
        let eligible = allowed
            && canvas.is_some()
            && initial_focus.is_none_or(|id| Some(id) == canvas)
            && ctx.memory(|m| {
                m.top_modal_layer().is_none() && m.focused().is_none_or(|id| Some(id) == canvas)
            })
            && !egui::Popup::is_any_open(ctx)
            && self.plans.wall_level_copy.is_none()
            && self.plans.active_sheet.is_none()
            && self.plans.ready()
            && !self.editor.plugin_work_pending()
            && !self.editor.host.worker_supported(os_walls::PLUGIN_ID)
            && self
                .plans
                .active
                .and_then(|id| self.editor.document.model().views.get(&id))
                .is_some_and(|v| {
                    v.parameters
                        .plan
                        .is_some_and(|p| p.view_type == os_model::PlanViewType::FloorPlan)
                });
        let mut copy = false;
        let mut paste = false;
        let seen = &mut self.plans.clipboard_paste_seen;
        ctx.input(|input| {
            // egui-winit replaces shortcut presses with semantic events. With no
            // OS text it emits only the V release. Observe even in text fields
            // and modals so their releases cannot start a second operation.
            if !eligible && input.modifiers.command {
                *seen = true;
            }
            for event in &input.raw.events {
                match event {
                    egui::Event::Copy => copy = true,
                    egui::Event::Paste(_) => {
                        paste = true;
                        *seen = true;
                    }
                    egui::Event::Key {
                        key,
                        pressed,
                        repeat,
                        modifiers,
                        ..
                    } => {
                        let command = modifiers.command && !modifiers.shift && !modifiers.alt;
                        match (*key, *pressed) {
                            (egui::Key::C, true) if command && !repeat => copy = true,
                            (egui::Key::V, true) if command => {
                                paste |= !repeat;
                                *seen = true;
                            }
                            (egui::Key::V, false) => {
                                paste |= command && !*seen;
                                *seen = false;
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
        });
        if !eligible {
            return;
        }
        if copy
            && !self.selected_ids.is_empty()
            && self
                .selected_ids
                .iter()
                .all(|id| self.editor.document.model().walls.contains_key(id))
        {
            self.copy_assembly();
        }
        if paste
            && self.plans.assembly_clipboard.as_ref().is_some_and(|c| {
                let (_, session, source, _) = c.captured_source();
                session == self.editor.document.session_id()
                    && self.plans.active.is_some_and(|view| {
                        let model = self.editor.document.model();
                        floor_level(model, view)
                            .is_ok_and(|level| floor_level(model, source).ok() == Some(level))
                            || destination_level(model, source, view).is_ok()
                    })
            })
        {
            self.paste_assembly();
        }
    }

    fn start_clipboard_paste(&mut self) -> Result<()> {
        let capture = self
            .plans
            .assembly_clipboard
            .as_ref()
            .ok_or_else(|| Error::Invalid("Copy a wall assembly first".into()))?;
        let (before, session, source, walls) = capture.captured_source();
        ensure(
            session == self.editor.document.session_id(),
            "Clipboard belongs to a different document",
        )?;
        let destination = self
            .plans
            .active
            .ok_or_else(|| Error::Invalid("Open a destination floor plan".into()))?;
        let live = self.editor.document.model();
        let destination_level_id = floor_level(live, destination)?;
        let level = before.views[&source].parameters.level.unwrap();
        ensure(
            source_state(
                before,
                source,
                level,
                walls,
                &self.plans.clipboard_placements,
            ) == source_state(live, source, level, walls, &self.plans.clipboard_placements),
            "Source assembly, source plan or shared definitions changed; copy the assembly again",
        )?;
        if level == destination_level_id {
            let draft = wall_set_move::Draft::begin_positioned_paste(self, source, walls)?;
            self.cancel_wall_set_interactions();
            self.cancel_opening_controls();
            self.plans.wall_set_move = Some(draft);
            self.report(
                Ok(()),
                "Paste assembly: choose a base point, then its destination.",
            );
            return Ok(());
        }
        destination_level(live, source, destination)?;
        let context = self.editor.native_plan_context(destination)?;
        let drawing = self
            .plans
            .drawing
            .as_ref()
            .ok_or_else(|| Error::Invalid("Wait for the destination floor plan".into()))?;
        drawing.items(context)?;
        let mut draft = Draft::with_source(Rc::clone(capture), source, false);
        draft.paste = Some(PasteGuard {
            session,
            revision: self.editor.document.revision(),
            context,
            drawing: drawing.identity(),
            providers: plan_provider_signature(&self.editor),
        });
        draft.choose(self, destination);
        self.start_level_transfer(Ok(draft));
        Ok(())
    }
}
