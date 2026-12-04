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
}

pub(super) struct PlanPreview {
    pub drawing: PlanDrawing,
    pub hosts: BTreeSet<Id>,
    pub symbols: BTreeSet<Id>,
}

struct PlanScope {
    context: PlanContext,
    visible: Option<VisibleTargets>,
}

struct VisibleTargets {
    hosts: BTreeSet<Id>,
    symbols: BTreeSet<Id>,
}

impl PlanScope {
    fn for_project(app: &DesktopApp, view: Id) -> Result<Self> {
        let context = app.editor.native_plan_context(view)?;
        let drawing = app.editor.native_drawing(view)?;
        let model = app.editor.document.model();
        let selected_hosts: BTreeSet<_> = app
            .selected_ids
            .iter()
            .map(|id| model.openings[id].parameters.host)
            .collect();
        let hosts = drawing
            .items(context)?
            .iter()
            .map(|item| item.entity)
            .filter(|id| selected_hosts.contains(id))
            .collect();
        let symbols = drawing
            .provider_lines(context)?
            .iter()
            .map(|line| line.entity)
            .filter(|id| app.selected_ids.contains(id))
            .collect();
        Ok(Self {
            context,
            visible: Some(VisibleTargets { hosts, symbols }),
        })
    }

    fn preview(
        &self,
        model: &Model,
        ids: &BTreeSet<Id>,
        hosts: &BTreeSet<Id>,
    ) -> Result<PlanPreview> {
        let (hosts, symbols) = match &self.visible {
            Some(visible) => (
                hosts.intersection(&visible.hosts).copied().collect(),
                ids.intersection(&visible.symbols).copied().collect(),
            ),
            None => (hosts.clone(), ids.clone()),
        };
        let context = self.context;
        let phase = model.views[&context.view_id]
            .parameters
            .plan
            .and_then(|settings| settings.target_phase)
            .or_else(|| model.latest_phase())
            .ok_or_else(|| Error::Invalid("Plan phase missing".into()))?;
        let (physical, diagnostics) = crate::viewport::physical_wall_membership(model, phase);
        if let Some(error) = diagnostics.into_iter().next() {
            return Err(Error::Invalid(error));
        }
        let mut host_cells = BTreeMap::new();
        let mut host_seams = BTreeMap::new();
        for &host in &hosts {
            // A visible demolition host has an outline, but no physical apertures.
            let mut members = &physical;
            let ghost_scope;
            if !physical.contains(&host) {
                ghost_scope = BTreeSet::from([host]);
                members = &ghost_scope;
            }
            let wall = os_geometry::walls::NativeWall::from_model_scoped(model, host, members)?;
            let mut cells = Vec::new();
            for (layer, footprints) in
                wall.layer_plan_footprints(context.range, context.basis, context.crop)?
            {
                let surface = os_geometry::SurfaceIdentity {
                    layer: layer.id,
                    material: layer.material,
                };
                cells.extend(footprints.into_iter().map(|footprint| (surface, footprint)));
            }
            host_cells.insert(host, cells);
            let seams = wall
                .seams()
                .into_iter()
                .map(|(a, b)| {
                    Ok((
                        context.basis.world_to_plane(a)?,
                        context.basis.world_to_plane(b)?,
                    ))
                })
                .collect::<Result<Vec<_>>>()?;
            host_seams.insert(host, seams);
        }
        let mut lines = BTreeMap::new();
        for &id in &symbols {
            let p = model.resolve_opening(&model.openings[&id].parameters)?;
            let wall = model.resolve_wall(p.host)?.parameters;
            let elevation = model.levels[&wall.level].parameters.elevation;
            lines.insert(
                id,
                crate::opening_tools::plan_symbol(id, &p, &wall, elevation, context)?,
            );
        }
        let drawing = PlanDrawing::from_layered_footprints(
            context,
            &host_cells,
            symbols.iter().copied().collect(),
        )?
        .without_wall_seams(&host_seams)?
        .with_native_lines(lines)?;
        Ok(PlanPreview {
            drawing,
            hosts,
            symbols,
        })
    }
}

impl Scope {
    pub fn begin(app: &DesktopApp) -> Result<Self> {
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
                kind.is_none_or(|k| k == resolved.kind),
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
        let plan = if let Some((context, _)) = local {
            Some(PlanScope {
                context,
                visible: None,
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
        hosts: BTreeSet<Id>,
    ) -> Result<Preview> {
        candidate.settle_opening_clearances(model)?;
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
            .map(|plan| plan.preview(&candidate, &self.ids, &hosts))
            .transpose()?;
        Ok(Preview { commands, plan })
    }
}
