//! Session-owned Hide/Isolate. Resolve IDs once per drawing revision so
//! the worker sees no editor, plugin runtime or mutable document.
use super::selection_filters::Category;
use super::*;
use os_core::ensure;
use std::{collections::BTreeSet, sync::Arc};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Hide,
    HideCategory,
    Isolate,
    IsolateCategory,
    BoxSelection,
    BoxModel,
    BoxPlan,
    Reset,
    Apply,
}

#[derive(Clone)]
enum Only {
    Elements(BTreeSet<Id>),
    Categories(BTreeSet<Category>),
}

#[derive(Clone, Default)]
pub(crate) struct Rules {
    hidden: BTreeSet<Id>,
    categories: BTreeSet<Category>,
    only: Option<Only>,
}

pub(crate) struct Prefix {
    key: egui::Key,
    time: f64,
    drawing: Id,
    selection: BTreeSet<Id>,
}

#[derive(Default)]
pub(super) struct State {
    prefix: Option<Prefix>,
    views: BTreeMap<Id, (Id, Rules)>,
    current: Option<(PlanContext, Id)>,
    pub(super) mask: Option<Arc<Mask>>,
}

pub(crate) struct Mask {
    hidden: BTreeSet<Id>,
    only: Option<BTreeSet<Id>>,
    show_room_faces: bool,
}

impl Mask {
    pub(crate) fn include_hosts(&mut self, model: &Model, inserts: &BTreeSet<Id>) {
        if let Some(only) = &mut self.only {
            only.extend(
                inserts
                    .iter()
                    .filter_map(|id| model.openings.get(id).map(|o| o.parameters.host)),
            );
        }
    }
    pub(super) fn hidden_by_rule(&self, id: Id) -> bool {
        self.hidden.contains(&id)
    }
    pub(crate) fn allows(&self, id: Id) -> bool {
        !self.hidden.contains(&id) && self.only.as_ref().is_none_or(|ids| ids.contains(&id))
    }
    pub(crate) fn isolated(&self) -> bool {
        self.only.is_some()
    }

    pub(super) fn apply(&self, drawing: &mut PlanDrawing) -> Result<()> {
        drawing.filter_plan_for_screen(|id| self.allows(id), self.isolated(), self.show_room_faces)
    }
}

// Match the existing plan selection filters. Re-expand category IDs after
// changes (including undo) rather than remembering only the initial members.
fn members(model: &Model, categories: &BTreeSet<Category>) -> BTreeSet<Id> {
    let mut ids = BTreeSet::new();
    for category in categories {
        match category {
            Category::Wall => ids.extend(model.walls.keys()),
            Category::Door | Category::Window => ids.extend(
                model
                    .openings
                    .keys()
                    .filter(|id| Category::classify(model, **id) == *category),
            ),
            Category::Floor => ids.extend(model.floors.keys()),
            Category::Ceiling => ids.extend(model.ceilings.keys()),
            Category::Column => ids.extend(model.columns.keys()),
            Category::Casework => ids.extend(model.casework.keys()),
            Category::Stair => ids.extend(model.stairs.keys()),
            Category::Ramp => ids.extend(model.ramps.keys()),
            Category::Roof => ids.extend(model.roofs.keys()),
            Category::Railing => ids.extend(model.railings.keys()),
            Category::Grid => ids.extend(model.grids.keys()),
            Category::Room => ids.extend(model.rooms.keys()),
            Category::Annotation => {
                ids.extend(model.dimensions.keys());
                ids.extend(model.opening_tags.keys());
                ids.extend(model.room_tags.keys());
                ids.extend(model.detail_lines.keys());
                ids.extend(model.room_separation_lines.keys());
            }
            // A miscellaneous selection is never a single category.
            Category::Other => {}
        }
    }
    ids
}

impl Rules {
    pub(crate) fn is_empty(&self) -> bool {
        self.only.is_none() && self.hidden.is_empty() && self.categories.is_empty()
    }
    /// Build a proposed rule set atomically. The caller checks membership
    /// against the current plan drawing or phase-specific 3D scene first.
    pub(crate) fn changed(
        &self,
        model: &Model,
        action: Action,
        ids: &BTreeSet<Id>,
    ) -> Result<Self> {
        use Action::*;
        ensure(!ids.is_empty(), "Select visible elements first")?;
        let mut rules = self.clone();
        let categories: BTreeSet<_> = ids
            .iter()
            .map(|id| Category::classify(model, *id))
            .collect();
        if matches!(action, HideCategory | IsolateCategory) {
            ensure(
                !categories.contains(&Category::Other),
                "Select elements of known categories",
            )?;
        }
        match action {
            Hide => rules.hidden.extend(ids),
            HideCategory => rules.categories.extend(categories),
            Isolate => rules.only = Some(Only::Elements(ids.clone())),
            IsolateCategory => rules.only = Some(Only::Categories(categories)),
            Reset | Apply | BoxSelection | BoxModel | BoxPlan => {
                return Err(Error::Invalid(
                    "Expected a visibility selection action".into(),
                ));
            }
        }
        ensure(
            rules.hidden.len() <= os_render::plan::MAX_PLAN_ELEMENTS,
            "Too many temporarily hidden elements. Reset the view first.",
        )?;
        if matches!(action, Isolate | IsolateCategory) {
            let mask = rules.resolve(model);
            ensure(
                ids.iter().all(|id| mask.allows(*id)),
                "Include the references of the selected tags and dimensions when isolating them",
            )?;
        }

        Ok(rules)
    }

    pub(crate) fn resolve(&self, model: &Model) -> Mask {
        let mut hidden = self.hidden.clone();
        hidden.extend(members(model, &self.categories));
        // Explicitly hidden hosts take their inserts with them. Isolating
        // an insert, however, must leave its own symbol available for edits.
        let children: Vec<_> = model
            .openings
            .iter()
            .filter_map(|(id, o)| hidden.contains(&o.parameters.host).then_some(*id))
            .collect();
        hidden.extend(children);
        for (id, railing) in &model.railings {
            if hidden.contains(&railing.parameters.stair) {
                hidden.insert(*id);
            }
        }
        let mut mask = Mask {
            hidden,
            only: self.only.as_ref().map(|only| match only {
                Only::Elements(ids) => ids.clone(),
                Only::Categories(categories) => members(model, categories),
            }),
            show_room_faces: self.only.is_none() && !self.categories.contains(&Category::Room),
        };
        let anchored = model
            .dimensions
            .iter()
            .filter_map(|(id, dim)| {
                dim.parameters
                    .references()
                    .any(|r| !mask.allows(r.entity()))
                    .then_some(*id)
            })
            .chain(
                model
                    .opening_tags
                    .iter()
                    .filter_map(|(id, t)| (!mask.allows(t.parameters.opening)).then_some(*id)),
            )
            .chain(
                model
                    .room_tags
                    .iter()
                    .filter_map(|(id, t)| (!mask.allows(t.parameters.room)).then_some(*id)),
            )
            .collect::<Vec<_>>();
        mask.hidden.extend(anchored);
        mask
    }

    fn can_apply(&self) -> bool {
        self.only.is_none()
            && self.categories.iter().all(|c| {
                matches!(
                    c,
                    Category::Wall | Category::Door | Category::Window | Category::Ceiling
                )
            })
    }

    /// Reuse persistent category switches and per-opening exclusions only
    /// when the complete temporary set has a saved equivalent.
    fn commands(&self, model: &Model, view: Id) -> Result<Vec<os_document::Command>> {
        use os_document::Command;
        ensure(
            self.can_apply(),
            "This temporary combination has no equivalent in the saved plan",
        )?;
        let mut commands = Vec::new();
        let mut parameters = model.views[&view].parameters.clone();
        let plan = parameters
            .plan
            .as_mut()
            .ok_or_else(|| Error::Invalid("Plan settings missing".into()))?;
        let v = &mut plan.visibility;
        v.walls &= !self.categories.contains(&Category::Wall);
        v.doors &= !self.categories.contains(&Category::Door);
        v.windows &= !self.categories.contains(&Category::Window);
        v.ceilings &= !self.categories.contains(&Category::Ceiling);
        if parameters != model.views[&view].parameters {
            commands.push(Command::UpdateView {
                id: view,
                parameters,
            });
        }
        if !self.hidden.is_empty() {
            ensure(
                self.hidden
                    .iter()
                    .all(|id| model.plan_hidden_opening_compatible(view, *id)),
                "Only doors and windows on this floor support saved individual hiding",
            )?;
            let mut hidden = model
                .plan_hidden_openings
                .get(&view)
                .cloned()
                .unwrap_or_default();
            let original = hidden.len();
            hidden.extend(&self.hidden);
            if original != hidden.len() {
                model.validate_plan_hidden_openings_replacement(view, &hidden)?;
                commands.push(Command::SetPlanHiddenOpenings { view, hidden });
            }
        }
        Ok(commands)
    }
}

impl State {
    pub(super) fn refresh(&mut self, editor: &Editor, context: Option<PlanContext>) -> bool {
        let model = editor.document.model();
        self.views.retain(|view, _| model.views.contains_key(view));
        let key = context.and_then(|c| Some((c, self.views.get(&c.view_id)?.0)));
        if self.current == key {
            return false;
        }
        self.current = key;
        self.mask = key.map(|(c, _)| Arc::new(self.views[&c.view_id].1.resolve(model)));
        true
    }

    pub(crate) fn isolated(&self) -> bool {
        self.mask.as_ref().is_some_and(|m| m.isolated())
    }

    pub(super) fn paint(&self, painter: &egui::Painter, rect: egui::Rect) {
        if self.mask.is_none() {
            return;
        }
        let accent = egui::Color32::from_rgb(17, 166, 191);
        painter.rect_stroke(
            rect.shrink(1.),
            0.,
            egui::Stroke::new(2., accent),
            egui::StrokeKind::Inside,
        );
        let text = if self.isolated() {
            "Temporary isolate"
        } else {
            "Temporary hide"
        };
        let label = painter.layout_no_wrap(
            text.into(),
            egui::FontId::proportional(12.),
            egui::Color32::WHITE,
        );
        let pos = rect.center_top() + egui::vec2(-label.size().x / 2., 5.);
        painter.rect_filled(
            egui::Rect::from_min_size(pos, label.size()).expand2(egui::vec2(8., 4.)),
            3.,
            egui::Color32::from_rgb(13, 102, 119),
        );
        painter.galley(pos, label, egui::Color32::WHITE);
    }
}

pub(crate) fn shortcut(
    ctx: &egui::Context,
    prefix: &mut Option<Prefix>,
    drawing: Id,
    selection: &BTreeSet<Id>,
    can_reset: bool,
) -> Option<Action> {
    use egui::Key::*;
    ctx.input(|input| {
        if !input.focused || input.pointer.any_pressed() || input.modifiers.any() {
            *prefix = None;
            return None;
        }
        if prefix.as_ref().is_some_and(|p| {
            input.time - p.time >= 2. || p.drawing != drawing || &p.selection != selection
        }) {
            *prefix = None;
        }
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
                continue;
            }
            if let Some(first) = prefix.take() {
                return match (first.key, *key) {
                    (H, R) if can_reset => Some(Action::Reset),
                    _ if selection.is_empty() => None,
                    (H, H) => Some(Action::Hide),
                    (H, C) => Some(Action::HideCategory),
                    (H, I) => Some(Action::Isolate),
                    (I, C) => Some(Action::IsolateCategory),
                    (B, X) => Some(Action::BoxSelection),
                    _ => None,
                };
            }
            if matches!(key, H | I | B) {
                *prefix = Some(Prefix {
                    key: *key,
                    time: input.time,
                    drawing,
                    selection: selection.clone(),
                });
            }
        }
        None
    })
}

impl DesktopApp {
    fn temporary_view(&self) -> Option<Id> {
        self.plans.active.filter(|view| {
            self.plans.active_sheet.is_none()
                && self
                    .editor
                    .document
                    .model()
                    .views
                    .get(view)
                    .is_some_and(|v| {
                        v.parameters.kind == os_model::ViewKind::Plan && v.parameters.plan.is_some()
                    })
        })
    }

    // Fresh in-view type selection and schedule navigation also respect
    // temporary visibility, even while a canvas job is still pending.
    pub(super) fn interactive_plan(&self, view: Id) -> Result<PlanDrawing> {
        let mut drawing = self.editor.native_drawing(view)?;
        if self.plans.session == Some(self.editor.document.session_id())
            && let Some((_, rules)) = self.plans.temporary.views.get(&view)
        {
            rules
                .resolve(self.editor.document.model())
                .apply(&mut drawing)?;
        }
        Ok(drawing)
    }

    pub(super) fn change_temporary(&mut self, action: Action) -> Result<()> {
        use Action::*;
        let view = self.temporary_view().ok_or_else(|| {
            Error::Invalid("Open a plan before changing temporary visibility".into())
        })?;
        ensure(
            self.plans.session == Some(self.editor.document.session_id()),
            "Plan session changed",
        )?;
        let model = self.editor.document.model();
        let state = &self.plans.temporary;
        let rules = state
            .views
            .get(&view)
            .map(|(_, r)| r.clone())
            .unwrap_or_default();
        if action != Reset {
            ensure(
                !self.editor.plugin_work_pending(),
                "Wait for pending document work",
            )?;
        }
        if action == BoxPlan {
            self.open_plan_cutaway()?;
            self.cancel_plan_authoring_for_modal();
            return Ok(());
        }
        if matches!(action, Reset | Apply) {
            ensure(
                state.views.contains_key(&view),
                "No temporary hide or isolation to reset",
            )?;
            if action == Apply {
                let commands = rules.commands(model, view)?;
                if !commands.is_empty() {
                    self.editor
                        .commands("Apply temporary visibility to plan", commands)?;
                }
            }
            self.plans.temporary.views.remove(&view);
        } else {
            ensure(
                !self.selected_ids.is_empty() && !self.project_opening_selection,
                "Select visible elements in this plan",
            )?;
            let context = self.editor.native_plan_context(view)?;
            let drawing = self
                .plans
                .drawing
                .as_ref()
                .ok_or_else(|| Error::Invalid("Wait for the plan to refresh".into()))?;
            #[cfg(feature = "external-plugins")]
            let drawing = self
                .plans
                .providers
                .drawing(&self.editor, view)
                .unwrap_or(drawing);
            let visible = drawing.visible_plan_entities(context)?;
            ensure(
                self.selected_ids.is_subset(&visible),
                "The entire selection must be visible in the active plan",
            )?;
            if action == BoxSelection {
                self.box_plan_selection(&self.selected_ids.clone())?;
                self.cancel_plan_authoring_for_modal();
                return Ok(());
            }
            let rules = rules.changed(model, action, &self.selected_ids)?;
            self.plans.temporary.views.insert(view, (Id::new(), rules));
        }
        self.cancel_plan_authoring_for_modal();
        if matches!(action, Hide | HideCategory | Apply) {
            self.select(None);
        }
        self.plans.poll(&self.editor);
        Ok(())
    }

    pub(super) fn temporary_controls(&mut self, ui: &mut egui::Ui) {
        use Action::*;
        let Some(view) = self.temporary_view() else {
            return;
        };
        let rules = self.plans.temporary.views.get(&view).map(|(_, r)| r);
        let enabled = !self.selected_ids.is_empty()
            && !self.project_opening_selection
            && self.plans.drawing.is_some()
            && !self.editor.plugin_work_pending();
        let mut action = None;
        let label = egui::RichText::new("Hide/Isolate");
        let label = if rules.is_some() {
            label.strong().color(theme::ACCENT)
        } else {
            label
        };
        let mut review = None;
        let mut inspect = false;
        ui.menu_button(label, |ui| {
            ui.weak("Temporary · current plan");
            for (mode, text, keys) in [
                (Hide, "Hide elements", "HH"),
                (HideCategory, "Hide categories", "HC"),
                (Isolate, "Isolate elements", "HI"),
                (IsolateCategory, "Isolate categories", "IC"),
            ] {
                let button = egui::Button::new(text).shortcut_text(keys);
                if ui.add_enabled(enabled, button).clicked() {
                    action = Some(mode);
                    ui.close();
                }
            }
            if ui.add_enabled(enabled,egui::Button::new("Inspect in 3D"))
                .on_hover_text("Frame just the selected geometry in the split 3D view").clicked() {
                inspect=true;
                ui.close();
            }
            if ui.add_enabled(enabled,egui::Button::new("Selection box").shortcut_text("BX"))
                .on_hover_text("Cut the surrounding model to a box around this selection").clicked() {
                action=Some(BoxSelection);
                ui.close();
            }
            if !enabled {
                ui.weak("Select visible elements in this plan.");
            }
            if let Some(rules) = rules {
                ui.separator();
                if ui.add(egui::Button::new("Reset temporary view").shortcut_text("HR")).clicked() {
                    action = Some(Reset);
                    ui.close();
                }
                let model = self.editor.document.model();
                let available = rules.can_apply() && rules.hidden.iter()
                    .all(|id| model.plan_hidden_opening_compatible(view, *id));
                let help = "Save individual door or window hides and hidden wall, door, window or ceiling categories.";
                if ui.add_enabled(available, egui::Button::new("Apply hides to view"))
                    .on_disabled_hover_text(help).clicked() {
                    action = Some(Apply);
                    ui.close();
                }
            }
            if self.editor.document.model().is_native_floor_plan(view) {
                ui.separator();
                if ui.button("Floor cutaway").on_hover_text("Follow the plan crop, view depth and cut height in split 3D").clicked(){
                    action=Some(BoxPlan);
                    ui.close();
                }
                let button = egui::Button::new("Why hidden?");
                if ui.add_enabled(self.plans.drawing.is_some(), button)
                    .on_hover_text("Check missing doors and windows on this floor").clicked() {
                    review = Some(false);
                    ui.close();
                }
                let reveal = egui::Button::new("Reveal hidden openings");
                if ui.add_enabled(self.plans.drawing.is_some(), reveal)
                    .on_hover_text("Pick a hidden symbol in the current crop, range and phase").clicked() {
                    review = Some(true);
                    ui.close();
                }
            }
        }).response.on_hover_text("Focus this plan without changing its sheets. Reset from this menu.");
        if let Some(action) = action {
            self.perform_temporary(action);
        } else if inspect {
            let result = self.inspect_in_3d(&self.selected_ids.clone());
            if result.is_ok() {
                self.cancel_plan_authoring_for_modal();
            }
            self.report(result, "Selection isolated in 3D.");
        } else if let Some(reveal) = review {
            self.review_hidden_openings(view, reveal);
        }
    }

    fn perform_temporary(&mut self, action: Action) {
        self.plans.temporary.prefix = None;
        let result = self.change_temporary(action);
        self.report(
            result,
            match action {
                Action::Reset => "Temporary visibility reset.",
                Action::Apply => "Saved hidden items in this plan.",
                Action::BoxPlan => "3D follows this floor plan. Editing the box detaches it.",
                Action::BoxSelection => {
                    "Section box active. Drag a blue grip in 3D to adjust the cut."
                }
                _ => "Temporary visibility active. Sheets use the saved view.",
            },
        );
    }

    /// Use the idle canvas gate shared with the clipboard. Do not finish a
    /// pending shortcut after a selection, drawing, modal or focus change.
    pub(super) fn temporary_shortcuts(&mut self, ctx: &egui::Context) {
        let canvas = self.plans.clipboard_canvas;
        let eligible = self.temporary_view().is_some()
            && self.plans.opening_shortcut_allowed
            && canvas.is_some()
            && self
                .plans
                .opening_shortcut_initial_focus
                .is_none_or(|id| Some(id) == canvas)
            && ctx.memory(|m| {
                m.top_modal_layer().is_none() && m.focused().is_none_or(|id| Some(id) == canvas)
            })
            && !egui::Popup::is_any_open(ctx)
            && !self.editor.plugin_work_pending()
            && self.plans.transform.is_none()
            && self.plans.wall_set_move.is_none()
            && self.plans.wall_level_copy.is_none()
            && self.plans.demolition.is_none();
        let Some(drawing) = self
            .plans
            .drawing
            .as_ref()
            .filter(|_| eligible)
            .map(PlanDrawing::identity)
        else {
            self.plans.temporary.prefix = None;
            return;
        };
        let action = shortcut(
            ctx,
            &mut self.plans.temporary.prefix,
            drawing,
            &self.selected_ids,
            self.plans.temporary.mask.is_some(),
        );
        if let Some(action) = action {
            self.perform_temporary(action);
            ctx.request_repaint();
        }
    }
}
