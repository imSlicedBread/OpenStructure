//! The open pages belong to a desktop session. The document owns the views,
//! including their identity, title, visibility and undo history.
use super::*;
use os_model::ViewKind;
mod organization;
mod saved;
mod search;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
enum Page {
    Model,
    View(Id),
    Sheet(Id),
}

fn view_kind(model: &Model, id: Id) -> &'static str {
    match model.views[&id].parameters.kind {
        ViewKind::Plan if model.is_native_floor_plan(id) => "Plan",
        ViewKind::Plan => "Ceiling",
        ViewKind::Perspective => "3D",
        ViewKind::Elevation => "Elevation",
        ViewKind::Section => "Section",
        ViewKind::Facade => "Facade",
        ViewKind::Drafting => "Drafting",
    }
}

impl Page {
    fn exists(self, model: &Model) -> bool {
        match self {
            Self::View(id) => model.views.contains_key(&id),
            Self::Sheet(id) => model.sheets.contains_key(&id),
            Self::Model => true,
        }
    }

    fn title(self, model: &Model) -> String {
        match self {
            Self::Model => "3D · Model".into(),
            Self::View(id) => {
                let view = &model.views[&id].parameters;
                let kind = view_kind(model, id);
                if view.name == kind {
                    format!("{kind} · View")
                } else {
                    format!("{kind} · {}", view.name)
                }
            }
            Self::Sheet(id) => {
                let sheet = &model.sheets[&id].parameters;
                format!("{} · {}", sheet.number, sheet.name)
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Navigation {
    session: Option<Id>,
    pages: Vec<Page>,
    search: search::Search,
    manager: Option<saved::Manager>,
    org: organization::Organization,
    organizing: Option<organization::Draft>,
    pending_review: Option<(PlanContext, Id)>,
}

impl DesktopApp {
    fn current_page(&self) -> Page {
        if let Some(id) = self.plans.active_sheet {
            Page::Sheet(id)
        } else if let Some(id) = self.plans.active.or_else(|| self.standalone_view_id()) {
            Page::View(id)
        } else {
            Page::Model
        }
    }

    // Observe the existing navigation paths (markers, sheets, schedule rows,
    // new views, etc.) without requiring each tool to manage tabs.
    fn sync_pages(&mut self) {
        let active = self.current_page();
        let session = self.editor.document.session_id();
        let model = self.editor.document.model();
        let state = &mut self.plans.navigation;
        if state.session != Some(session) {
            *state = Navigation {
                session: Some(session),
                ..Default::default()
            };
        }
        state.pages.retain(|page| page.exists(model));
        if self.plans.session == Some(session)
            && active.exists(model)
            && !state.pages.contains(&active)
        {
            state.pages.push(active);
        }
    }

    fn can_navigate(&mut self) -> bool {
        if self
            .plans
            .sheet_draft
            .as_ref()
            .is_some_and(|draft| draft.dirty())
        {
            self.report(
                Err(Error::Invalid(
                    "Apply or cancel the sheet layout changes first.".into(),
                )),
                "",
            );
            return false;
        }
        true
    }

    fn activate_page(&mut self, page: Page) -> bool {
        if !page.exists(self.editor.document.model()) || !self.can_navigate() {
            return false;
        }
        if self.current_page() == page {
            return true;
        }
        self.cancel_plan_authoring_for_modal();
        // Paper and the source of its first viewport may share a view UUID.
        // Always leave paper explicitly, including sheets without a viewport.
        self.plans.active_sheet = None;
        match page {
            Page::View(id)
                if self.editor.document.model().views[&id].parameters.kind
                    == ViewKind::Perspective =>
            {
                self.focus_perspective(id)
            }
            Page::View(id) => self.focus_plan(Some(id)),
            Page::Sheet(id) => self.open_sheet(id),
            Page::Model => {
                self.standalone_view = None;
                self.focus_plan(None);
            }
        }
        self.sync_pages();
        true
    }

    pub(crate) fn activate_view_tab(&mut self, id: Id) {
        self.activate_page(Page::View(id));
    }

    pub(super) fn activate_model_tab(&mut self) {
        self.activate_page(self.standalone_view_id().map_or(Page::Model, Page::View));
    }

    fn close_page(&mut self, index: usize) {
        let pages = &self.plans.navigation.pages;
        if pages.len() < 2 {
            return;
        }
        if pages[index] == self.current_page() {
            let next = if index + 1 == pages.len() {
                index - 1
            } else {
                index + 1
            };
            if !self.activate_page(pages[next]) {
                return;
            }
        }
        self.plans.navigation.pages.remove(index);
    }

    pub(crate) fn navigation_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
            self.focus_search(ctx);
            return;
        }
        let reverse = ctx.input_mut(|i| {
            i.consume_key(
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                egui::Key::Tab,
            )
        });
        let cycle =
            reverse || ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Tab));
        let close = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::W));
        if !cycle && !close {
            return;
        }
        if cycle {
            ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        }
        let pages = &self.plans.navigation.pages;
        let Some(index) = pages.iter().position(|p| *p == self.current_page()) else {
            return;
        };
        if close {
            self.close_page(index);
        } else {
            let offset = if reverse { pages.len() - 1 } else { 1 };
            self.activate_page(pages[(index + offset) % pages.len()]);
        }
    }

    // Fixed height, even with many views open. Keep the active page in the
    // visible range and offer the full list (with unabridged titles) in Tabs.
    pub(crate) fn view_tabs(&mut self, ui: &mut egui::Ui) {
        self.sync_pages();
        let active = self.current_page();
        let pages = &self.plans.navigation.pages;
        let Some(index) = pages.iter().position(|page| *page == active) else {
            return;
        };
        let mut open = None;
        let mut close = None;
        let mut keep_active = false;
        let mut manage = false;
        let model = self.editor.document.model();
        let n = pages.len();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            // Leave room for the project title, dirty state and tab menu.
            let space = (ui.available_width() - 342.0).max(96.0);
            let count = n.min((space / 126.0).floor() as usize).max(1);
            let first = (n - count).min(index.saturating_sub(count / 2));
            let width = (space / count as f32).min(192.0);
            for (slot, &page) in pages.iter().enumerate().skip(first).take(count) {
                ui.push_id(page, |ui| {
                    let current = active == page;
                    let title = page.title(model);
                    let label = egui::RichText::new(&title).color(if current {
                        theme::ACCENT
                    } else {
                        theme::TEXT
                    });
                    let tab = ui
                        .add_sized(
                            [width - 29.0, 24.0],
                            egui::Button::selectable(current, label).truncate(),
                        )
                        .on_hover_text(format!(
                            "{title}\nCtrl+Tab to switch · Middle-click to close"
                        ));
                    if tab.clicked() {
                        open = Some(page);
                    }
                    if tab.middle_clicked() {
                        close = Some(slot);
                    }
                    let x = ui
                        .add_enabled(
                            n > 1,
                            egui::Button::new("×")
                                .frame(false)
                                .min_size(egui::vec2(22., 24.)),
                        )
                        .on_hover_text(format!("Close {title}"));
                    if x.clicked() {
                        close = Some(slot);
                    }
                    if current {
                        ui.painter().line_segment(
                            [tab.rect.left_bottom(), x.rect.right_bottom()],
                            egui::Stroke::new(2.0, theme::ACCENT),
                        );
                    }
                });
            }
            ui.menu_button(format!("Tabs ({n})"), |ui| {
                ui.set_max_width(360.0);
                if ui.button("Saved workspaces…").clicked() {
                    manage = true;
                    ui.close();
                }
                if ui
                    .add_enabled(n > 1, egui::Button::new("Close other tabs"))
                    .clicked()
                {
                    keep_active = true;
                    ui.close();
                }
                ui.separator();
                egui::ScrollArea::vertical().max_height(300.0).show_rows(
                    ui,
                    ui.spacing().interact_size.y,
                    n,
                    |ui, range| {
                        for &page in &pages[range] {
                            let title = page.title(model);
                            if ui
                                .add(egui::Button::selectable(active == page, &title).truncate())
                                .on_hover_text(&title)
                                .clicked()
                            {
                                open = Some(page);
                                ui.close();
                            }
                        }
                    },
                );
            })
            .response
            .on_hover_text("Switch tabs (Ctrl+Tab or Ctrl+Shift+Tab) · Close tab (Ctrl+W)");
        });
        if manage {
            self.manage_workspaces();
        } else if let Some(page) = open {
            self.activate_page(page);
        } else if let Some(slot) = close {
            self.close_page(slot);
        } else if keep_active {
            self.plans.navigation.pages.retain(|p| *p == active);
        }
    }
}
