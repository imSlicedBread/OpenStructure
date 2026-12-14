//! Shared selection guards, geometry preflight and plan preview for opening batches.
use super::*;
use os_core::ensure;
use std::collections::BTreeSet;

pub(super) struct Scope {
    guard: Option<crate::opening_tools::OpeningRehost>,
    plan: Option<PlanScope>,
    session: Id,
    revision: u64,
    view: Option<Id>,
    sheet: Option<Id>,
    providers: Vec<(String, Id)>,
    pub ids: BTreeSet<Id>,
    selected: Option<Id>,
    pub kind: OpeningKind,
}

pub(super) struct Preview {
    pub commands: Vec<Command>,
    pub plan: Option<PlanPreview>,
    pub equal_gap: Option<f64>,
}

pub(super) struct PlanPreview {
    pub drawing: PlanDrawing,
    pub hosts: BTreeSet<Id>,
    pub symbols: BTreeSet<Id>,
}

struct PlanScope {
    context: PlanContext,
    visible: VisibleTargets,
}

struct VisibleTargets {
    hosts: BTreeSet<Id>,
    symbols: BTreeSet<Id>,
}

impl PlanScope {
    fn for_project(app: &DesktopApp, view: Id) -> Result<Self> {
        let context = app.editor.native_plan_context(view)?;
        let drawing = app.interactive_plan(view)?;
        let model = app.editor.document.model();
        let hosts = drawing
            .items(context)?
            .iter()
            .map(|item| item.entity)
            .filter(|id| model.walls.contains_key(id))
            .collect();
        let symbols = drawing
            .provider_lines(context)?
            .iter()
            .map(|line| line.entity)
            .filter(|id| model.openings.contains_key(id))
            .collect();
        Ok(Self {
            context,
            visible: VisibleTargets { hosts, symbols },
        })
    }

    fn preview(
        &self,
        model: &Model,
        ids: &BTreeSet<Id>,
        hosts: &BTreeSet<Id>,
    ) -> Result<PlanPreview> {
        let hosts: BTreeSet<_> = hosts.intersection(&self.visible.hosts).copied().collect();
        let symbols: BTreeSet<_> = ids.intersection(&self.visible.symbols).copied().collect();
        let context = self.context;
        let drawing = crate::opening_tools::opening_batch_preview(
            model,
            &symbols.iter().copied().collect::<Vec<_>>(),
            &hosts.iter().copied().collect::<Vec<_>>(),
            context,
        )?;
        Ok(PlanPreview {
            drawing,
            hosts,
            symbols,
        })
    }
}

impl Scope {
    pub fn begin(app: &DesktopApp) -> Result<Self> {
        Self::selection(app, false)
    }

    pub fn for_spacing(app: &DesktopApp) -> Result<Self> {
        Self::selection(app, true)
    }

    fn selection(app: &DesktopApp, allow_mixed: bool) -> Result<Self> {
        ensure(
            (1..=256).contains(&app.selected_ids.len()),
            "Select 1–256 doors or windows",
        )?;
        ensure(
            !app.editor.plugin_work_pending(),
            "Wait for pending document work",
        )?;
        let model = app.editor.document.model();
        let project = app.project_opening_selection;
        let local = if project {
            None
        } else {
            let view = app
                .plans
                .active
                .filter(|view| {
                    app.plans.active_sheet.is_none() && model.is_native_floor_plan(*view)
                })
                .ok_or_else(|| Error::Invalid("Open a native floor plan".into()))?;
            let drawing = app
                .plans
                .drawing
                .as_ref()
                .ok_or_else(|| Error::Invalid("Wait for the plan drawing".into()))?;
            Some((app.editor.native_plan_context(view)?, drawing))
        };
        let mut guard = None;
        let mut kind = None;
        for &id in &app.selected_ids {
            let opening = model.openings.get(&id).ok_or_else(|| {
                Error::Invalid("Every selected item must be a native opening".into())
            })?;
            let resolved = model.resolve_opening(&opening.parameters)?;
            ensure(
                allow_mixed || kind.is_none_or(|k| k == resolved.kind),
                "Select doors or windows, not mixed kinds",
            )?;
            kind = Some(resolved.kind);
            if let Some((context, drawing)) = local {
                let opening_guard = crate::opening_tools::OpeningRehost::begin(
                    &app.editor,
                    Some(context.view_id),
                    Some(id),
                    drawing,
                )
                .map_err(|e| Error::Invalid(format!("Opening {id}: {e}")))?;
                guard.get_or_insert(opening_guard);
            } else {
                ensure(
                    model.group_instance_for_member(id).is_none(),
                    format!("Opening {id} belongs to a model group"),
                )?;
            }
        }
        let kind = kind.unwrap();
        let plan = if let Some((context, drawing)) = local {
            let hosts = drawing
                .items(context)?
                .iter()
                .map(|item| item.entity)
                .filter(|id| model.walls.contains_key(id))
                .collect();
            let symbols = drawing
                .provider_lines(context)?
                .iter()
                .map(|line| line.entity)
                .collect();
            Some(PlanScope {
                context,
                visible: VisibleTargets { hosts, symbols },
            })
        } else {
            app.plans
                .active
                .filter(|view| {
                    app.plans.active_sheet.is_none() && model.is_native_floor_plan(*view)
                })
                .and_then(|view| PlanScope::for_project(app, view).ok())
        };
        Ok(Self {
            guard,
            plan,
            session: app.editor.document.session_id(),
            revision: app.editor.document.revision(),
            view: app.plans.active,
            sheet: app.plans.active_sheet,
            providers: plan_provider_signature(&app.editor),
            ids: app.selected_ids.clone(),
            selected: app.selected,
            kind,
        })
    }

    pub fn current(&self, app: &DesktopApp) -> bool {
        app.project_opening_selection == self.guard.is_none()
            && app.plans.active == self.view
            && app.plans.active_sheet == self.sheet
            && app.editor.document.session_id() == self.session
            && app.editor.document.revision() == self.revision
            && plan_provider_signature(&app.editor) == self.providers
            && app.selected_ids == self.ids
            && app.selected == self.selected
            && !app.editor.plugin_work_pending()
            && self.guard.as_ref().is_none_or(|guard| {
                guard.current(
                    &app.editor,
                    app.plans.active,
                    Some(guard.id),
                    app.plans.drawing.as_ref(),
                )
            })
    }

    pub fn is_project(&self) -> bool {
        self.guard.is_none()
    }

    pub fn plan_context(&self) -> Option<PlanContext> {
        self.plan.as_ref().map(|plan| plan.context)
    }

    pub fn finish(
        &self,
        model: &Model,
        mut candidate: Model,
        commands: Vec<Command>,
        mut hosts: BTreeSet<Id>,
    ) -> Result<Preview> {
        let moved = candidate.settle_opening_clearances(model)?;
        hosts.extend(
            moved
                .iter()
                .map(|id| candidate.openings[id].parameters.host),
        );
        let mut symbols = self.ids.clone();
        symbols.extend(moved);
        // Diagnose affected instances before the authoritative whole-model check.
        for &host in &hosts {
            for opening in candidate
                .openings
                .values()
                .filter(|o| o.parameters.host == host)
            {
                let id = opening.id();
                opening
                    .parameters
                    .validate(&candidate)
                    .map_err(|e| Error::Invalid(format!("Opening {id}: {e}")))?;
                crate::opening_tools::panel_mesh(&candidate, id)
                    .map_err(|e| Error::Invalid(format!("Opening {id}: {e}")))?;
            }
        }
        candidate.validate()?;
        for &host in &hosts {
            crate::opening_tools::validate_host_mesh(&candidate, host).map_err(|e| {
                Error::Invalid(format!(
                    "Host {host} (openings {:?}): {e}",
                    self.ids
                        .iter()
                        .filter(|id| candidate.openings[id].parameters.host == host)
                        .collect::<Vec<_>>()
                ))
            })?;
        }
        let plan = self
            .plan
            .as_ref()
            .map(|plan| plan.preview(&candidate, &symbols, &hosts))
            .transpose()?;
        let mut equal_gap = None;
        for command in &commands {
            if let Command::SetOpeningClearance {
                id,
                clearance: Some(lock),
            } = command
                && let Some(member) = lock.gap_member()
                && member.index == 0
            {
                let start = if let Some([first, _]) = member.anchors {
                    let p = candidate.resolve_opening(&candidate.openings[&first].parameters)?;
                    p.offset + p.width
                } else {
                    0.
                };
                equal_gap = Some(candidate.openings[id].parameters.offset - start);
                break;
            }
        }
        Ok(Preview {
            commands,
            plan,
            equal_gap,
        })
    }
}
