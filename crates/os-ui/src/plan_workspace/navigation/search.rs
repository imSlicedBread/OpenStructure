//! Session-local project index. Only build it while filtering, from current
//! model data, and invalidate it on every document revision (including undo).
use super::*;
use os_model::OpeningKind;

#[derive(Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Scope {
    #[default]
    All,
    Views,
    Sheets,
    Schedules,
    Doors,
    Windows,
    Rooms,
    Walls,
    Levels,
    Types,
    Elements,
    Notes,
}

const FILTERS: &[(Scope, &str)] = &[
    (Scope::All, "All"),
    (Scope::Views, "Views"),
    (Scope::Sheets, "Sheets"),
    (Scope::Schedules, "Schedules"),
    (Scope::Doors, "Doors"),
    (Scope::Windows, "Windows"),
    (Scope::Rooms, "Rooms"),
    (Scope::Walls, "Walls"),
    (Scope::Levels, "Levels"),
    (Scope::Types, "Types"),
    (Scope::Elements, "Other model"),
    (Scope::Notes, "Notes & tags"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Page(Page),
    Level(Id),
    Schedule(Id),
    Opening(Id),
    Room(Id),
    Annotation(Id, Id),
    Select(Id),
}

struct Entry {
    scope: Scope,
    target: Target,
    title: String,
    detail: String,
    terms: String,
    key: String,
}

fn entries(model: &Model) -> Vec<Entry> {
    let mut rows = Vec::new();
    let mut add = |scope, target, title: String, key: &str, detail: String| {
        let terms = format!("{title} {detail}").to_lowercase();
        rows.push(Entry {
            scope,
            target,
            title,
            detail,
            terms,
            key: key.to_lowercase(),
        });
    };
    let level = |id: Id| {
        model
            .levels
            .get(&id)
            .map_or("", |l| l.parameters.name.as_str())
    };
    let view = |id: Id| {
        model
            .views
            .get(&id)
            .map_or("", |v| v.parameters.name.as_str())
    };
    let mut placements = BTreeMap::<Id, Vec<&str>>::new();
    for (&id, sheet) in &model.sheets {
        let p = &sheet.parameters;
        let mut names = Vec::new();
        for viewport in &p.viewports {
            placements.entry(viewport.view).or_default().push(&p.number);
            names.push(view(viewport.view));
        }
        for placement in &p.schedule_placements {
            placements
                .entry(placement.schedule)
                .or_default()
                .push(&p.number);
            if let Some(s) = model.schedules.get(&placement.schedule) {
                names.push(&s.parameters.name);
            }
        }
        add(
            Scope::Sheets,
            Target::Page(Page::Sheet(id)),
            format!("Sheet · {} · {}", p.number, p.name),
            &p.number,
            names.join(" · "),
        );
    }
    let placed = |id: Id| {
        placements.get(&id).map_or_else(
            || "Unplaced".to_owned(),
            |numbers| format!("On sheet {}", numbers.join(", ")),
        )
    };
    for (&id, v) in &model.views {
        let p = &v.parameters;
        let kind = view_kind(model, id);
        let mut detail = Vec::new();
        if let Some(id) = p.level {
            detail.push(level(id).to_owned());
        }
        if p.kind != ViewKind::Perspective {
            detail.push(placed(id));
        }
        add(
            Scope::Views,
            Target::Page(Page::View(id)),
            format!("{kind} · {}", p.name),
            &p.name,
            detail.join(" · "),
        );
    }
    for (&id, schedule) in &model.schedules {
        let p = &schedule.parameters;
        add(
            Scope::Schedules,
            Target::Schedule(id),
            format!("Schedule · {}", p.name),
            &p.name,
            format!("{:?} · {}", p.category, placed(id)),
        );
    }
    for (&id, opening) in &model.openings {
        let p = &opening.parameters;
        let Ok(o) = model.resolve_opening(p) else {
            continue;
        };
        let (scope, kind) = match o.kind {
            OpeningKind::Door => (Scope::Doors, "Door"),
            OpeningKind::Window => (Scope::Windows, "Window"),
        };
        let mark = model.opening_mark(id);
        let label = mark
            .filter(|mark| !mark.eq_ignore_ascii_case(&p.name))
            .map_or_else(|| p.name.clone(), |m| format!("{m} · {}", p.name));
        let mut detail = Vec::new();
        if let Some(host) = model.walls.get(&p.host) {
            detail.push(level(host.parameters.level));
            detail.push(&host.parameters.name);
        }
        if let Some(ty) = o.type_id.and_then(|t| model.opening_types.get(&t)) {
            detail.push(&ty.parameters.name);
        }
        add(
            scope,
            Target::Opening(id),
            format!("{kind} · {label}"),
            mark.unwrap_or(&p.name),
            detail.join(" · "),
        );
    }
    for (&id, ty) in &model.opening_types {
        let p = &ty.parameters;
        add(
            Scope::Types,
            Target::Select(id),
            format!("{:?} type · {}", p.kind, p.name),
            &p.name,
            format!("{:.0} × {:.0} mm", p.width * 1000., p.height * 1000.),
        );
    }
    for (&id, room) in &model.rooms {
        let p = &room.parameters;
        add(
            Scope::Rooms,
            Target::Room(id),
            format!("Room · {} · {}", p.number, p.name),
            &p.number,
            level(p.level).to_owned(),
        );
    }
    for (&id, wall) in &model.walls {
        let p = &wall.parameters;
        add(
            Scope::Walls,
            Target::Select(id),
            format!("Wall · {}", p.name),
            &p.name,
            level(p.level).to_owned(),
        );
    }
    for (&id, l) in &model.levels {
        let p = &l.parameters;
        add(
            Scope::Levels,
            Target::Level(id),
            format!("Level · {} · {:.2} m", p.name, p.elevation),
            &p.name,
            String::new(),
        );
    }
    let mut element = |id, kind: &str, name: &str, location: &str| {
        add(
            Scope::Elements,
            Target::Select(id),
            format!("{kind} · {name}"),
            name,
            location.to_owned(),
        );
    };
    for (&id, e) in &model.floors {
        element(id, "Floor", &e.parameters.name, level(e.parameters.level));
    }
    for (&id, e) in &model.ceilings {
        element(id, "Ceiling", &e.parameters.name, level(e.parameters.level));
    }
    for (&id, e) in &model.roofs {
        element(id, "Roof", &e.parameters.name, level(e.parameters.level));
    }
    for (&id, e) in &model.columns {
        element(id, "Column", &e.parameters.name, level(e.parameters.level));
    }
    for (&id, e) in &model.casework {
        element(
            id,
            "Casework",
            &e.parameters.name,
            level(e.parameters.level),
        );
    }
    for (&id, e) in &model.curtain_systems {
        element(id, "Curtain", &e.parameters.name, level(e.parameters.level));
    }
    for (&id, e) in &model.stairs {
        element(
            id,
            "Stair",
            &e.parameters.name,
            level(e.parameters.lower_level),
        );
    }
    for (&id, e) in &model.ramps {
        element(
            id,
            "Ramp",
            &e.parameters.name,
            level(e.parameters.lower_level),
        );
    }
    for (&id, e) in &model.railings {
        element(id, "Railing", &e.parameters.name, "");
    }
    for (&id, e) in &model.grids {
        element(id, "Grid", &e.parameters.name, "");
    }
    for (&id, e) in &model.extensions {
        element(id, "Plugin", &e.name, "");
    }
    for (&id, note) in &model.text_notes {
        let p = &note.parameters;
        add(
            Scope::Notes,
            Target::Annotation(p.view, id),
            format!(
                "Note · {}",
                p.text.split_whitespace().collect::<Vec<_>>().join(" ")
            ),
            "",
            view(p.view).to_owned(),
        );
    }
    for (&id, tag) in &model.opening_tags {
        let p = &tag.parameters;
        add(
            Scope::Notes,
            Target::Annotation(p.view, id),
            format!("Tag · {}", p.label(model).0),
            "",
            view(p.view).to_owned(),
        );
    }
    for (&id, tag) in &model.room_tags {
        let p = &tag.parameters;
        if let Some(room) = model.rooms.get(&p.room) {
            add(
                Scope::Notes,
                Target::Annotation(p.view, id),
                format!(
                    "Room tag · {} · {}",
                    room.parameters.number, room.parameters.name
                ),
                "",
                view(p.view).to_owned(),
            );
        }
    }
    rows.sort_by(|a, b| (a.scope, &a.terms).cmp(&(b.scope, &b.terms)));
    rows
}

#[derive(Default)]
pub(super) struct Search {
    query: String,
    filter: Scope,
    revision: Option<u64>,
    rows: Vec<Entry>,
    matches: Vec<usize>,
    cursor: usize,
}

fn search_id() -> egui::Id {
    egui::Id::new("project_browser_search")
}

impl Search {
    fn refresh(&mut self, model: &Model, revision: u64, changed: bool) -> bool {
        let stale = self.revision != Some(revision);
        if stale {
            self.rows = entries(model);
            self.revision = Some(revision);
        }
        if stale || changed {
            let query = self.query.trim().to_lowercase();
            let terms: Vec<_> = query.split_whitespace().collect();
            self.matches = self
                .rows
                .iter()
                .enumerate()
                .filter(|(_, row)| {
                    (self.filter == Scope::All || self.filter == row.scope)
                        && terms.iter().all(|term| row.terms.contains(term))
                })
                .map(|(i, _)| i)
                .collect();
            if !query.is_empty() {
                self.matches.sort_by_key(|&i| self.rows[i].key != query);
            }
            self.cursor = 0;
        }
        stale
    }

    fn active(&self) -> bool {
        !self.query.trim().is_empty() || self.filter != Scope::All
    }

    fn input(&mut self, ui: &mut egui::Ui, organize: &mut bool) -> bool {
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.heading("Project Browser");
            let active = self.active();
            let width = (ui.available_width() - if active { 89.0 } else { 61.0 }).max(59.0);
            let response = ui.add(egui::TextEdit::singleline(&mut self.query).id(search_id()).hint_text("Search…")
                .desired_width(width-8.0).char_limit(160))
                .on_hover_text("Ctrl+F · Search by mark, name, type, level or sheet. Use the arrow keys and Enter to open.");
            changed |= response.changed();
            if active && ui.small_button("×").on_hover_text("Clear search and filters (Esc)").clicked() {
                *self = Self::default();
                response.surrender_focus();
                changed = true;
            }
            ui.menu_button("Filter", |ui| {
                if ui.button("Organize views…").clicked(){*organize=true;ui.close();}
                ui.separator();
                for &(scope, label) in FILTERS {
                    if ui.selectable_value(&mut self.filter, scope, label).clicked() {
                        response.request_focus();
                        changed = true;
                        ui.close();
                    }
                }
            }).response.on_hover_text("Filter project items");
        });
        ui.separator();
        changed
    }

    fn results(
        &mut self,
        ui: &mut egui::Ui,
        changed: bool,
        direction: i32,
        enter: bool,
    ) -> Option<Target> {
        let n = self.matches.len();
        let filter = FILTERS
            .iter()
            .find(|(scope, _)| *scope == self.filter)
            .unwrap()
            .1;
        if n == 0 {
            ui.label(format!("{filter} · No matches"));
            ui.weak("Try a different name, mark or filter.");
            return None;
        }
        self.cursor = (self.cursor as i32 + direction).clamp(0, n as i32 - 1) as usize;
        ui.horizontal(|ui| {
            ui.strong(format!(
                "{filter} · {n} {}",
                if n == 1 { "result" } else { "results" }
            ));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.weak(if ui.memory(|m| m.has_focus(search_id())) {
                    "Enter to open"
                } else {
                    "Click to open"
                });
            });
        });
        let row_height = ui.spacing().interact_size.y;
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("project_results")
            .auto_shrink([false, false]);
        if direction != 0 || changed {
            let row = row_height + ui.spacing().item_spacing.y;
            let offset = (row * self.cursor as f32 - (ui.available_height() - row) * 0.5).max(0.0);
            scroll = scroll.vertical_scroll_offset(offset);
        }
        let mut selected = enter.then_some(self.cursor);
        scroll.show_rows(ui, row_height, n, |ui, range| {
            for i in range {
                let entry = &self.rows[self.matches[i]];
                let label = if entry.detail.is_empty() {
                    entry.title.clone()
                } else {
                    format!("{} · {}", entry.title, entry.detail)
                };
                let button = egui::Button::selectable(self.cursor == i, &label).truncate();
                let result = ui.add(button).on_hover_text(&label);
                if result.clicked() {
                    selected = Some(i);
                }
            }
        });
        selected.map(|i| {
            self.cursor = i;
            self.rows[self.matches[i]].target
        })
    }
}

impl DesktopApp {
    pub(crate) fn prepare_navigation(&mut self, ctx: &egui::Context, available: bool) {
        self.sync_pages();
        let id = search_id();
        if available
            && ctx.memory(|m| m.had_focus_last_frame(id) || m.has_focus(id))
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.plans.navigation.search = Search::default();
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
    }

    pub(super) fn focus_search(&self, ctx: &egui::Context) {
        let id = search_id();
        ctx.memory_mut(|m| m.request_focus(id));
        if let Some(mut state) = egui::TextEdit::load_state(ctx, id) {
            let n = self.plans.navigation.search.query.chars().count();
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(0),
                    egui::text::CCursor::new(n),
                )));
            state.store(ctx, id);
        }
    }

    pub(crate) fn browser_search(&mut self, ui: &mut egui::Ui) -> bool {
        let id = search_id();
        let search = &mut self.plans.navigation.search;
        let mut direction = 0;
        let mut enter = false;
        if ui.memory(|m| m.has_focus(id)) && !egui::Popup::is_any_open(ui.ctx()) {
            ui.input_mut(|input| {
                let mut key = |k| input.consume_key(egui::Modifiers::NONE, k);
                direction =
                    i32::from(key(egui::Key::ArrowDown)) - i32::from(key(egui::Key::ArrowUp));
                enter = key(egui::Key::Enter);
            });
        }
        let mut organize = false;
        let changed = search.input(ui, &mut organize);
        if organize {
            self.begin_organization();
            return true;
        }
        if !search.active() {
            if changed {
                *search = Search::default();
            }
            return false;
        }
        let previous = search.revision.is_some();
        let stale = search.refresh(
            self.editor.document.model(),
            self.editor.document.revision(),
            changed,
        );
        // Never open a replacement row on a keystroke meant for the old index.
        if let Some(target) = search.results(
            ui,
            changed || stale,
            direction,
            enter && !(previous && stale),
        ) {
            ui.memory_mut(|m| m.surrender_focus(id));
            self.open_result(target);
        }
        true
    }

    // The plan worker can finish several frames after a result was opened
    // from 3D or a sheet. Do not apply that intent to a later view or edit.
    pub(in crate::plan_workspace) fn finish_search_review(&mut self, ctx: &egui::Context) {
        let Some((context, id)) = self.plans.navigation.pending_review.take() else {
            return;
        };
        if self.current_page() != Page::View(context.view_id)
            || self.editor.native_plan_context(context.view_id).ok() != Some(context)
            || !self.selected_ids.is_empty()
            || self.plans.hidden_openings.is_some()
            || self.plans.error.is_some()
            || ctx.memory(|m| m.top_modal_layer().is_some() || m.has_focus(search_id()))
            || ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            return;
        }
        if self.plans.ready() {
            self.review_missing_symbol(context.view_id, false, Some(id));
            ctx.request_repaint();
        } else {
            self.plans.navigation.pending_review = Some((context, id));
        }
    }

    fn open_result(&mut self, target: Target) {
        self.plans.navigation.pending_review = None;
        if !self.can_navigate() {
            return;
        }
        match target {
            Target::Page(page) => {
                self.activate_page(page);
            }
            Target::Level(id) => self.set_active_level(id),
            Target::Schedule(id) => self.open_browser_schedule(id),
            Target::Opening(id) => {
                if let Some(view) = self.locate_opening(id)
                    && self.activate_page(Page::View(view))
                    && let Ok(context) = self.editor.native_plan_context(view)
                {
                    self.select(None);
                    self.plans.navigation.pending_review = Some((context, id));
                }
            }
            Target::Room(id) => self.select_schedule_room(id),
            Target::Annotation(view, id) => {
                if self.activate_page(Page::View(view)) {
                    self.select(Some(id));
                }
            }
            Target::Select(id) => self.select(Some(id)),
        }
    }
}

impl DesktopApp {
    pub(crate) fn browser_views(&mut self, ui: &mut egui::Ui, model: &Model) {
        let active = self.current_page();
        let org = &self.plans.navigation.org;
        let grouped = org.custom().then(|| org.branches(model));
        let reverse = org.reverse;
        let unplaced = org.unplaced;
        let mut group = |ui: &mut egui::Ui, page: Page, title: &str| {
            let response = ui
                .push_id(page, |ui| {
                    ui.add(egui::Button::selectable(active == page, title).truncate())
                        .on_hover_text(page.title(model))
                })
                .inner;
            if response.clicked() {
                self.activate_page(page);
                response.surrender_focus();
            }
        };
        egui::CollapsingHeader::new(if unplaced {
            "Views · Unplaced only"
        } else {
            "Views"
        })
        .id_salt("views")
        .default_open(true)
        .show(ui, |ui| {
            if let Some(branches) = grouped {
                if branches.is_empty() {
                    ui.weak("No matching drawings");
                }
                for branch in branches {
                    branch.show(ui, model, &mut group);
                }
                return;
            }
            let mut views: Vec<_> = model.views.values().collect();
            views.sort_by_cached_key(|v| {
                (view_kind(model, v.id()), v.parameters.name.to_lowercase())
            });
            if reverse {
                views.reverse();
            }
            if !views
                .iter()
                .any(|v| v.parameters.kind == ViewKind::Perspective)
            {
                group(ui, Page::Model, "3D");
            }
            for v in views
                .iter()
                .filter(|v| matches!(v.parameters.kind, ViewKind::Plan | ViewKind::Perspective))
            {
                group(ui, Page::View(v.id()), &v.parameters.name);
            }
            for (kind, title) in [
                (ViewKind::Section, "Sections"),
                (ViewKind::Elevation, "Elevations"),
                (ViewKind::Facade, "Facades"),
                (ViewKind::Drafting, "Drafting views"),
            ] {
                let mut items = views
                    .iter()
                    .filter(|v| v.parameters.kind == kind)
                    .peekable();
                if items.peek().is_some() {
                    egui::CollapsingHeader::new(title).show(ui, |ui| {
                        for v in items {
                            group(ui, Page::View(v.id()), &v.parameters.name);
                        }
                    });
                }
            }
        });
        if !model.sheets.is_empty() {
            egui::CollapsingHeader::new(format!("Sheets ({})", model.sheets.len()))
                .id_salt("sheets")
                .show(ui, |ui| {
                    let mut sheets: Vec<_> = model.sheets.values().collect();
                    sheets.sort_by_key(|s| &s.parameters.number);
                    for s in sheets {
                        group(
                            ui,
                            Page::Sheet(s.id()),
                            &format!("{} · {}", s.parameters.number, s.parameters.name),
                        );
                    }
                });
        }
        if !model.schedules.is_empty() {
            egui::CollapsingHeader::new(format!("Schedules ({})", model.schedules.len()))
                .id_salt("schedules")
                .show(ui, |ui| {
                    let mut schedules: Vec<_> = model.schedules.values().collect();
                    schedules.sort_by_cached_key(|s| s.parameters.name.to_lowercase());
                    for s in schedules {
                        if ui
                            .add(
                                egui::Button::selectable(
                                    self.opening_schedule.open
                                        && self.opening_schedule.selected == Some(s.id()),
                                    &s.parameters.name,
                                )
                                .truncate(),
                            )
                            .clicked()
                        {
                            self.open_browser_schedule(s.id());
                        }
                    }
                });
        }
    }
}
