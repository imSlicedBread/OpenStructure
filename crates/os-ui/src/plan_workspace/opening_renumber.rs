//! Preview and commit spatially ordered instance marks in a plan or project selection.
use super::*;
use os_core::ensure;
use std::collections::BTreeSet;

#[derive(PartialEq, Clone)]
struct Options {
    kind: OpeningKind,
    selected_only: bool,
    prefix: String,
    start: String,
    digits: String,
    top_to_bottom: bool,
    reverse: bool,
}

struct Row {
    id: Id,
    name: String,
    old: String,
    new: String,
}

enum Scope {
    Plan {
        context: PlanContext,
        drawing: Id,
    },
    Project {
        session: Id,
        revision: u64,
        view: Option<Id>,
        sheet: Option<Id>,
    },
}

pub(super) struct Batch {
    scope: Scope,
    providers: Vec<(String, Id)>,
    activation: Option<Id>,
    primary: Option<Id>,
    selection: BTreeSet<Id>,
    options: Options,
    preview: Result<Vec<Row>>,
}

fn prefix(kind: OpeningKind) -> &'static str {
    match kind {
        OpeningKind::Door => "D-",
        OpeningKind::Window => "W-",
    }
}

impl Batch {
    fn current(&self, app: &DesktopApp) -> bool {
        self.primary == app.selected
            && self.selection == app.selected_ids
            && self.activation == app.editor.host.activation_id(os_walls::PLUGIN_ID)
            && self.providers == plan_provider_signature(&app.editor)
            && match self.scope {
                Scope::Plan { context, drawing } => {
                    !app.project_opening_selection
                        && app.can_tag_all_openings()
                        && app.plans.active == Some(context.view_id)
                        && app.editor.native_plan_context(context.view_id).ok() == Some(context)
                        && app
                            .dimension_repair_drawing()
                            .is_some_and(|d| d.identity() == drawing)
                }
                Scope::Project {
                    session,
                    revision,
                    view,
                    sheet,
                } => {
                    app.project_opening_selection
                        && !app.editor.plugin_work_pending()
                        && app.editor.document.session_id() == session
                        && app.editor.document.revision() == revision
                        && app.plans.active == view
                        && app.plans.active_sheet == sheet
                }
            }
    }

    fn rows(&self, model: &Model, drawing: Option<&PlanDrawing>) -> Result<Vec<Row>> {
        let options = &self.options;
        let start = options
            .start
            .parse::<u64>()
            .map_err(|_| Error::Invalid("Enter a nonnegative whole start number".into()))?;
        let digits = options
            .digits
            .parse::<usize>()
            .ok()
            .filter(|d| (1..=64).contains(d))
            .ok_or_else(|| Error::Invalid("Minimum digits must be from 1 to 64".into()))?;
        let target_ids = match self.scope {
            Scope::Plan { context, .. } => {
                let drawing = drawing
                    .ok_or_else(|| Error::Invalid("Wait for the floor plan drawing".into()))?;
                drawing
                    .provider_lines(context)?
                    .iter()
                    .map(|line| line.entity)
                    .filter(|id| {
                        drawing.is_native_line(*id)
                            && (!options.selected_only || self.selection.contains(id))
                    })
                    .collect()
            }
            Scope::Project { .. } => self.selection.clone(),
        };
        let mut reserved = BTreeSet::new();
        let mut targets = Vec::new();
        for (id, instance) in &model.openings {
            let current = model.opening_mark(*id);
            if !target_ids.contains(id) && current.is_none() {
                continue;
            }
            let opening = model.resolve_opening(&instance.parameters)?;
            if opening.kind != options.kind {
                continue;
            }
            if target_ids.contains(id) {
                let wall = &model.walls[&opening.host].parameters;
                let center = wall.path.point(opening.offset + opening.width * 0.5);
                let (elevation, level, point) = match self.scope {
                    Scope::Plan { context, .. } => {
                        (0., None, context.basis.world_to_plane(center)?)
                    }
                    Scope::Project { .. } => (
                        model.levels[&wall.level].parameters.elevation,
                        Some(wall.level),
                        center,
                    ),
                };
                targets.push((*id, elevation, level, point));
            } else if let Some(mark) = current {
                reserved.insert(mark.to_uppercase());
            }
        }
        targets.sort_by(|(a, ae, al, p), (b, be, bl, q)| {
            let x = p.x.total_cmp(&q.x);
            let y = q.y.total_cmp(&p.y);
            ae.total_cmp(be)
                .then(al.cmp(bl))
                .then(if options.top_to_bottom {
                    y.then(x)
                } else {
                    x.then(y)
                })
                .then(a.cmp(b))
        });
        if options.reverse {
            targets.reverse();
        }

        let mut next = Some(start);
        let mut rows = Vec::with_capacity(targets.len());
        for (id, ..) in targets {
            let new = loop {
                let value = next.ok_or_else(|| {
                    Error::Invalid(
                        "The mark sequence is exhausted; choose a lower start number".into(),
                    )
                })?;
                let mark = format!("{}{value:0digits$}", options.prefix);
                os_model::validate_opening_mark(&mark)?;
                next = value.checked_add(1);
                if !reserved.contains(&mark.to_uppercase()) {
                    break mark;
                }
            };
            rows.push(Row {
                id,
                name: model.openings[&id].parameters.name.clone(),
                old: model.opening_mark(id).unwrap_or_default().to_owned(),
                new,
            });
        }
        Ok(rows)
    }
}

impl Options {
    fn controls(&mut self, ui: &mut egui::Ui, project: bool) {
        let old_kind = self.kind;
        ui.horizontal(|ui| {
            ui.radio_value(&mut self.kind, OpeningKind::Door, "Doors");
            ui.radio_value(&mut self.kind, OpeningKind::Window, "Windows");
        });
        if self.kind != old_kind && self.prefix == prefix(old_kind) {
            self.prefix = prefix(self.kind).into();
        }
        if project {
            ui.label("Project selection · lower to upper levels, using project coordinates within each level.");
        } else {
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.selected_only, false, "All visible openings");
                ui.radio_value(&mut self.selected_only, true, "Selected openings");
            });
        }
        ui.horizontal(|ui| {
            for (label, value, width, limit) in [
                ("Prefix", &mut self.prefix, 65., 64),
                ("Start", &mut self.start, 65., 20),
                ("Minimum digits", &mut self.digits, 36., 2),
            ] {
                let label = ui.label(label);
                ui.add(
                    egui::TextEdit::singleline(value)
                        .desired_width(width)
                        .char_limit(limit),
                )
                .labelled_by(label.id);
            }
        });
        ui.horizontal(|ui| {
            ui.radio_value(&mut self.top_to_bottom, false, "Left to right");
            ui.radio_value(&mut self.top_to_bottom, true, "Top to bottom");
            ui.checkbox(&mut self.reverse, "Reverse");
        });
    }
}

impl DesktopApp {
    pub(crate) fn begin_renumber_openings(&mut self) {
        let result = (|| {
            let model = self.editor.document.model();
            let project = self.project_opening_selection;
            let scope = if project {
                ensure(
                    !self.editor.plugin_work_pending(),
                    "Wait for pending document work",
                )?;
                ensure(
                    !self.selected_ids.is_empty()
                        && self.selected_ids.iter().all(|id| {
                            model.openings.contains_key(id)
                                && model.group_instance_for_member(*id).is_none()
                        }),
                    "Select independent openings across the project",
                )?;
                Scope::Project {
                    session: self.editor.document.session_id(),
                    revision: self.editor.document.revision(),
                    view: self.plans.active,
                    sheet: self.plans.active_sheet,
                }
            } else {
                let view = self
                    .plans
                    .active
                    .filter(|_| self.can_tag_all_openings())
                    .ok_or_else(|| {
                        Error::Invalid("Open a native floor plan to renumber openings".into())
                    })?;
                let context = self.editor.native_plan_context(view)?;
                let drawing = self
                    .dimension_repair_drawing()
                    .ok_or_else(|| Error::Invalid("Wait for the floor plan drawing".into()))?;
                drawing.items(context)?;
                Scope::Plan {
                    context,
                    drawing: drawing.identity(),
                }
            };
            let kind = self
                .selected
                .or_else(|| project.then(|| *self.selected_ids.first().unwrap()))
                .and_then(|id| model.openings.get(&id))
                .and_then(|o| model.resolve_opening(&o.parameters).ok())
                .map_or(OpeningKind::Door, |o| o.kind);
            let mut batch = Batch {
                scope,
                providers: plan_provider_signature(&self.editor),
                activation: self.editor.host.activation_id(os_walls::PLUGIN_ID),
                primary: self.selected,
                selection: self.selected_ids.clone(),
                options: Options {
                    kind,
                    selected_only: project,
                    prefix: prefix(kind).into(),
                    start: "1".into(),
                    digits: "3".into(),
                    top_to_bottom: false,
                    reverse: false,
                },
                preview: Ok(Vec::new()),
            };
            batch.preview = batch.rows(model, self.dimension_repair_drawing());
            Ok(batch)
        })();
        match result {
            Ok(batch) => {
                self.cancel_plan_wall();
                self.cancel_opening_placement();
                self.cancel_opening_controls();
                self.cancel_aligned_dimension();
                self.plans.floor_sketch = None;
                self.plans.room_placement_active = false;
                self.grid_draft = None;
                self.opening_draft = None;
                self.plan_draft = None;
                self.plans.opening_renumber = Some(batch);
            }
            Err(error) => self.report(Err(error), ""),
        }
    }

    pub(super) fn opening_renumber_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut batch) = self.plans.opening_renumber.take() else {
            return;
        };
        if !batch.current(self) {
            self.status =
                "Renumbering canceled because the plan, document, providers or selection changed."
                    .into();
            return;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            return;
        }
        let mut apply = false;
        let mut cancel = false;
        egui::Modal::new(egui::Id::new("renumber_openings")).show(ctx, |ui| {
            ui.set_width(430.);
            ui.heading("Renumber openings…");
            let old = batch.options.clone();
            batch
                .options
                .controls(ui, matches!(batch.scope, Scope::Project { .. }));
            if batch.options != old {
                batch.preview = batch.rows(
                    self.editor.document.model(),
                    self.dimension_repair_drawing(),
                );
            }
            match &batch.preview {
                Err(error) => {
                    ui.colored_label(theme::ERROR, error.to_string());
                }
                Ok(rows) => {
                    ui.columns(3, |cols| {
                        cols[0].strong("Opening");
                        cols[1].strong("Current mark");
                        cols[2].strong("New mark");
                    });
                    let height = ui.text_style_height(&egui::TextStyle::Body);
                    egui::ScrollArea::vertical().max_height(170.).show_rows(
                        ui,
                        height,
                        rows.len(),
                        |ui, range| {
                            for row in &rows[range] {
                                ui.columns(3, |cols| {
                                    for (col, text) in
                                        cols.iter_mut().zip([&row.name, &row.old, &row.new])
                                    {
                                        col.add(egui::Label::new(text.as_str()).truncate())
                                            .on_hover_text(text.as_str());
                                    }
                                });
                            }
                        },
                    );
                    ui.label(format!(
                        "{} openings · {} changed",
                        rows.len(),
                        rows.iter().filter(|r| r.old != r.new).count()
                    ));
                }
            }
            ui.horizontal(|ui| {
                apply = ui
                    .add_enabled(
                        batch.preview.is_ok(),
                        egui::Button::new("Apply opening marks"),
                    )
                    .clicked();
                cancel = ui.button("Cancel opening marks").clicked();
            });
        });
        if cancel {
            return;
        }
        if !apply {
            self.plans.opening_renumber = Some(batch);
            return;
        }
        let Ok(rows) = batch.preview else {
            return;
        };
        let commands: Vec<_> = rows
            .into_iter()
            .filter(|r| r.old != r.new)
            .map(|r| Command::SetOpeningMark {
                id: r.id,
                mark: Some(r.new),
            })
            .collect();
        let count = commands.len();
        if count == 0 {
            self.report(Ok(()), "No opening marks changed.");
            return;
        }
        let selected_changed = commands.iter().any(|command| matches!(command, Command::SetOpeningMark{id, ..} if Some(*id) == self.selected));
        let result = self.editor.commands("Renumber openings", commands);
        if result.is_ok()
            && selected_changed
            && let Some(id) = self.selected
        {
            self.opening_mark_draft = self
                .editor
                .document
                .model()
                .opening_mark(id)
                .unwrap_or_default()
                .to_owned();
        }
        self.report(result, &format!("Updated {count} opening marks."));
    }
}
