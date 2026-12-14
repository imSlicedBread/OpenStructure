//! Explain missing symbols on the associated floor. Use the current drawing
//! to find missing IDs and resolve only the chosen opening's detailed geometry.
use super::*;
use os_model::PhaseStatus;

pub(super) struct Review {
    drawing: Id,
    reveal: Option<reveal::Reveal>,
    error: Option<String>,
    rows: Vec<(Id, String)>,
    matches: Vec<usize>,
    search: String,
    selected: Option<usize>,
    details: Option<(usize, Result<Vec<Reason>>)>,
}

pub(super) enum Remedy {
    Temporary,
    Restore,
    Settings,
}
pub(super) struct Reason(pub Remedy, pub String);

fn status(value: PhaseStatus) -> &'static str {
    match value {
        PhaseStatus::New => "new",
        PhaseStatus::Existing => "existing",
        PhaseStatus::Demolished => "demolished",
        PhaseStatus::Temporary => "temporary",
        PhaseStatus::Future => "in a later phase",
        PhaseStatus::PreviouslyDemolished => "already demolished",
    }
}

pub(super) fn explain(app: &DesktopApp, view: Id, id: Id) -> Result<Vec<Reason>> {
    let m = app.editor.document.model();
    ensure(
        m.plan_hidden_opening_compatible(view, id),
        "Opening has left this floor",
    )?;
    let c = app.editor.native_plan_context(view)?;
    let settings = m.views[&view]
        .parameters
        .plan
        .ok_or_else(|| Error::Invalid("Missing plan settings".into()))?;
    let opening = m.resolve_opening(&m.openings[&id].parameters)?;
    let wall = m.resolve_wall(opening.host)?.parameters;
    let elevation = m.levels[&wall.level].parameters.elevation;
    let mut reasons = Vec::new();
    if let Some(mask) = &app.plans.temporary.mask
        && !mask.allows(id)
    {
        let reason = if mask.hidden_by_rule(id) {
            "Temporary hide affects this opening or its host."
        } else {
            "This opening is outside the temporary isolation."
        };
        reasons.push(Reason(Remedy::Temporary, reason.into()));
    }
    if m.plan_hidden_openings
        .get(&view)
        .is_some_and(|hidden| hidden.contains(&id))
    {
        reasons.push(Reason(
            Remedy::Restore,
            "This opening is individually hidden in the saved plan.".into(),
        ));
    }
    if !settings.visibility.walls {
        reasons.push(Reason(
            Remedy::Settings,
            "The Walls category is off. Its openings are hidden with it.".into(),
        ));
    }
    if !settings.visibility.shows_opening(opening.kind) {
        let category = match opening.kind {
            OpeningKind::Door => "Doors",
            OpeningKind::Window => "Windows",
        };
        reasons.push(Reason(
            Remedy::Settings,
            format!("The {category} category is off in this plan."),
        ));
    }
    let phase = settings
        .target_phase
        .or_else(|| m.latest_phase())
        .ok_or_else(|| Error::Invalid("Missing plan phase".into()))?;
    let own = m.phase_status(id, phase)?;
    let host = m.phase_status(opening.host, phase)?;
    let filter = settings.phase_filter;
    let phase_name = &m.phases[&phase].parameters.name;
    if !filter.includes(own) {
        reasons.push(Reason(
            Remedy::Settings,
            format!(
                "The opening is {} in {phase_name}. The “{}” phase filter excludes it.",
                status(own),
                filter.label()
            ),
        ));
    }
    if !crate::plan::plan_opening_host_visible(filter, own, host) {
        reasons.push(Reason(
            Remedy::Settings,
            format!(
                "The host wall is {} in {phase_name}. The “{}” phase filter hides the host.",
                status(host),
                filter.label()
            ),
        ));
    }
    let bottom = elevation + opening.sill;
    let top = bottom + opening.height;
    if os_geometry::plan::vertical_span_role(bottom, top, c.range)?.is_none() {
        reasons.push(Reason(
            Remedy::Settings,
            format!(
                "The opening spans {bottom:.2}–{top:.2} m. The view range is {:.2}–{:.2} m in project elevations.",
                c.range.depth, c.range.top
            ),
        ));
    } else if c.crop.is_some()
        && crate::opening_tools::plan_symbol(id, &opening, &wall, elevation, c)?.is_empty()
        && !crate::opening_tools::plan_symbol(
            id,
            &opening,
            &wall,
            elevation,
            PlanContext { crop: None, ..c },
        )?
        .is_empty()
    {
        reasons.push(Reason(
            Remedy::Settings,
            "The model crop excludes the entire opening symbol.".into(),
        ));
    }
    Ok(reasons)
}

impl Review {
    pub(super) fn capture(
        app: &DesktopApp,
        view: Id,
        reveal: bool,
        requested: Option<Id>,
    ) -> Result<Self> {
        let c = app.editor.native_plan_context(view)?;
        let d = app
            .plans
            .drawing
            .as_ref()
            .ok_or_else(|| Error::Invalid("Wait for the current plan drawing".into()))?;
        let visible: BTreeSet<_> = d.provider_lines(c)?.iter().map(|l| l.entity).collect();
        let m = app.editor.document.model();
        let mut rows = Vec::new();
        for (&id, o) in &m.openings {
            if visible.contains(&id) || !m.plan_hidden_opening_compatible(view, id) {
                continue;
            }
            let mark = m
                .opening_marks
                .get(&id)
                .filter(|s| !s.eq_ignore_ascii_case(&o.parameters.name))
                .map(|s| format!("{s} · "))
                .unwrap_or_default();
            let kind = m.resolve_opening(&o.parameters)?.kind;
            rows.push((id, format!("{mark}{} · {kind:?}", o.parameters.name)));
        }
        rows.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
        let selected = rows
            .iter()
            .position(|(id, _)| Some(*id) == requested.or(app.selected));
        ensure(
            requested.is_none() || selected.is_some(),
            "That opening is no longer hidden in this plan",
        )?;
        let selected = selected.or_else(|| (!rows.is_empty()).then_some(0));
        Ok(Self {
            drawing: d.identity(),
            reveal: reveal.then(reveal::Reveal::default),
            error: None,
            matches: (0..rows.len()).collect(),
            rows,
            search: String::new(),
            selected,
            details: None,
        })
    }

    fn list(&mut self, ui: &mut egui::Ui) {
        if self.rows.is_empty() {
            ui.label("All doors and windows on this level have symbols in the plan.");
            return;
        }
        let input = egui::TextEdit::singleline(&mut self.search)
            .hint_text("Search by mark, name or ID")
            .desired_width(f32::INFINITY)
            .char_limit(256);
        if ui.add(input).changed() {
            let q = self.search.trim().to_lowercase();
            self.matches = self
                .rows
                .iter()
                .enumerate()
                .filter_map(|(index, (id, name))| {
                    (name.to_lowercase().contains(&q) || id.to_string().contains(&q))
                        .then_some(index)
                })
                .collect();
            self.selected = self.matches.first().copied();
        }
        if self.matches.is_empty() {
            ui.weak("No matching openings.");
        }
        let height = ui.spacing().interact_size.y;
        egui::ScrollArea::vertical()
            .id_salt("missing_list")
            .max_height(138.)
            .show_rows(ui, height, self.matches.len(), |ui, rows| {
                for i in rows {
                    let index = self.matches[i];
                    let (id, label) = &self.rows[index];
                    let button =
                        egui::Button::selectable(self.selected == Some(index), label).truncate();
                    let response = ui.push_id(id, |ui| {
                        ui.add_sized([ui.available_width(), height], button)
                            .on_hover_text(id.to_string())
                    });
                    if response.inner.clicked() {
                        self.selected = Some(index);
                    }
                }
            });
    }

    fn details(&mut self, ui: &mut egui::Ui, app: &DesktopApp, view: Id) -> Option<(Id, Remedy)> {
        let index = self.selected?;
        let (id, label) = &self.rows[index];
        let id = *id;
        if self.details.as_ref().is_none_or(|(i, _)| *i != index) {
            self.details = Some((index, explain(app, view, id)));
        }
        ui.add(egui::Label::new(egui::RichText::new(label).strong()).truncate());
        ui.weak(id.to_string());
        let (mut temporary, mut restore, mut settings) = (false, false, false);
        egui::ScrollArea::vertical()
            .id_salt("missing_reasons")
            .max_height(152.)
            .show(ui, |ui| match &self.details.as_ref().unwrap().1 {
                Ok(reasons) if reasons.is_empty() => {
                    ui.label(
                        "No visible strokes at this cut. Check the opening profile and view range.",
                    );
                    settings = true;
                }
                Ok(reasons) => {
                    for Reason(remedy, reason) in reasons {
                        match remedy {
                            Remedy::Temporary => temporary = true,
                            Remedy::Restore => restore = true,
                            Remedy::Settings => settings = true,
                        }
                        ui.label(reason);
                    }
                }
                Err(error) => {
                    ui.colored_label(theme::ERROR, error.to_string());
                }
            });
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            if temporary && ui.button("Reset temporary view").clicked() {
                action = Some((id, Remedy::Temporary));
            }
            if restore && ui.button("Review saved hides").clicked() {
                action = Some((id, Remedy::Restore));
            }
            if settings && ui.button("Edit plan settings").clicked() {
                action = Some((id, Remedy::Settings));
            }
        });
        action
    }

    pub(super) fn ui(&mut self, ctx: &egui::Context, app: &mut DesktopApp, view: Id) -> bool {
        if app.plans.drawing.as_ref().map(PlanDrawing::identity) != Some(self.drawing) {
            return true;
        }
        if let Some(overlay) = &mut self.reveal {
            use reveal::Outcome;
            match overlay.ui(ctx, app, view, &self.rows) {
                Ok(Outcome::Stay) => return false,
                Ok(Outcome::Close) => return true,
                Ok(Outcome::Inspect(row)) => {
                    self.search.clear();
                    self.matches = (0..self.rows.len()).collect();
                    self.selected = Some(row);
                }
                Ok(Outcome::List) => {}
                Err(error) => self.error = Some(error.to_string()),
            }
            self.reveal = None;
            ctx.request_repaint();
            return false;
        }
        let mut close = false;
        let mut inspect = None;
        let mut action = None;
        egui::Modal::new(egui::Id::new("plan_visibility_review")).show(ctx, |ui| {
            ui.set_width(474.);
            ui.heading("Door and window visibility");
            let name = &app.editor.document.model().views[&view].parameters.name;
            let count = self.rows.len();
            ui.add(
                egui::Label::new(format!(
                    "{count} missing from {name} on its associated level"
                ))
                .truncate(),
            );
            self.list(ui);
            ui.separator();
            action = self.details(ui, app, view);
            if let Some(error) = &self.error {
                ui.colored_label(theme::ERROR, error);
            }
            ui.horizontal(|ui| {
                if !self.rows.is_empty() && ui.button("Reveal on plan").clicked() {
                    self.reveal = Some(reveal::Reveal::default());
                    self.error = None;
                }
                if let Some(index) = self.selected
                    && ui.button("Inspect in 3D").clicked()
                {
                    inspect = Some((self.rows[index].0, false));
                }
                if let Some(index) = self.selected
                    && ui.button("Selection box").clicked()
                {
                    inspect = Some((self.rows[index].0, true));
                }
                close = ui.button("Close review").clicked();
            });
        });
        if let Some((id, boxed)) = inspect {
            let result = if boxed {
                app.box_plan_selection(&[id].into())
            } else {
                app.inspect_in_3d(&[id].into())
            };
            return match result {
                Ok(()) => {
                    app.report(
                        Ok(()),
                        if boxed {
                            "Section box active around the opening. The plan is unchanged."
                        } else {
                            "Opening isolated in 3D. The plan is unchanged."
                        },
                    );
                    true
                }
                Err(error) => {
                    self.error = Some(error.to_string());
                    false
                }
            };
        }
        match action {
            Some((_, Remedy::Temporary)) => {
                let result = app.change_temporary(temporary::Action::Reset);
                app.report(result, "Temporary visibility reset.");
            }
            Some((id, Remedy::Restore)) => {
                app.begin_hidden_openings();
                if let Some(draft) = &mut app.plans.hidden_openings {
                    draft.selected.insert(id);
                }
            }
            Some((_, Remedy::Settings)) => {
                match crate::plan_settings::PlanDraft::begin(&app.editor, view) {
                    Ok(draft) => app.plan_draft = Some(draft),
                    Err(error) => app.report(Err(error), ""),
                }
            }
            None => return close,
        }
        true
    }
}
