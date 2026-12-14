//! Exact, revision-bound native doors/windows and their host-derived graphics.
use super::*;
use os_core::ensure;
use os_geometry::openings::{component_point, frame_offset, frame_thickness, pane_offset, world};
use os_model::{
    AlignmentTarget, DoorHinge, DoorSwing, Opening, OpeningAlignment, OpeningAnchor,
    OpeningDefinition, OpeningKind, OpeningParams, OpeningType, OpeningTypeParams, ResolvedOpening,
    WindowPanePosition,
};
use os_render::plan::{PlanContext, PlanLine};

pub(super) mod spacing;

#[cfg(test)]
#[path = "opening_elevation_tests.rs"]
mod elevation_tests;
#[cfg(test)]
#[path = "opening_sill_tests.rs"]
mod sill_tests;

pub(super) fn anchor_name(anchor: OpeningAnchor) -> &'static str {
    match anchor {
        OpeningAnchor::Start => "Start jamb",
        OpeningAnchor::Center => "Center",
        OpeningAnchor::End => "End jamb",
    }
}

pub(super) fn target_name(target: AlignmentTarget) -> &'static str {
    match target {
        AlignmentTarget::Opening(OpeningAnchor::Start) => "Opening start",
        AlignmentTarget::Opening(OpeningAnchor::Center) => "Opening center",
        AlignmentTarget::Opening(OpeningAnchor::End) => "Opening end",
        AlignmentTarget::Grid => "Grid axis",
        AlignmentTarget::WallAxis => "Wall centerline",
        AlignmentTarget::LeftFace => "Left wall face",
        AlignmentTarget::RightFace => "Right wall face",
    }
}

pub(super) fn alignment_label(model: &Model, rule: OpeningAlignment) -> String {
    let id = rule.reference;
    let name = match rule.target {
        AlignmentTarget::Opening(_) => {
            let p = &model.openings[&id].parameters;
            format!(
                "{} on {}",
                model.opening_mark(id).unwrap_or(&p.name),
                model.walls[&p.host].parameters.name
            )
        }
        AlignmentTarget::Grid => model.grids[&id].parameters.name.clone(),
        _ => model.walls[&id].parameters.name.clone(),
    };
    let name = match rule.target {
        AlignmentTarget::Grid => name,
        _ => {
            let host = model.openings.get(&id).map_or(id, |o| o.parameters.host);
            let level = model.walls[&host].parameters.level;
            format!("{name} · {}", model.levels[&level].parameters.name)
        }
    };
    format!(
        "{} aligned to {} · {name}",
        anchor_name(rule.anchor),
        target_name(rule.target)
    )
}

pub(super) fn has_openings(model: &Model, host: Id) -> bool {
    model.openings.values().any(|o| o.parameters.host == host)
}

#[cfg(test)]
pub(super) fn host_mesh(model: &Model, id: Id) -> Result<os_geometry::Mesh> {
    os_geometry::walls::NativeWall::from_model(model, id)?.mesh()
}

/// The aggregate 3D display has no physical wall when it contains competing
/// historical apertures. A scoped view can still build the wall for any phase.
pub(super) fn unphased_host_mesh(model: &Model, id: Id) -> Result<Option<os_geometry::Mesh>> {
    let wall = os_geometry::walls::NativeWall::from_model(model, id)?;
    if wall.has_overlapping_opening_stations() {
        model.validate_temporal_opening_conflicts()?;
        return Ok(None);
    }
    wall.mesh().map(Some)
}

/// Check that a host affected by an edit can be built in every physical phase.
pub(super) fn validate_host_mesh(model: &Model, id: Id) -> Result<()> {
    if unphased_host_mesh(model, id)?.is_some() {
        return Ok(());
    }
    for phase in model.ordered_phases() {
        let (included, diagnostics) = crate::viewport::physical_wall_membership(model, phase.id());
        if let Some(message) = diagnostics.into_iter().next() {
            return Err(Error::Invalid(message));
        }
        if included.contains(&id) {
            os_geometry::walls::NativeWall::from_model_scoped(model, id, &included)?.mesh()?;
        }
    }
    Ok(())
}

pub(super) fn panel_mesh(model: &Model, id: Id) -> Result<os_geometry::Mesh> {
    let p = model.resolve_opening(&model.openings[&id].parameters)?;
    let host = &model.resolve_wall(p.host)?.parameters;
    os_geometry::openings::component_mesh(&p, host, model.levels[&host.level].parameters.elevation)
}

#[cfg(test)]
#[test]
fn unphased_host_mesh_omits_temporally_disjoint_alternatives_and_rejects_live_collisions() {
    use os_model::ElementLifecycle;

    let (editor, _, walls, phases, openings) = crate::viewport::split_phase_fixture();
    let mut model = editor.document.model().clone();
    let host = walls[0];
    assert_eq!(
        unphased_host_mesh(&model, host).unwrap().unwrap(),
        host_mesh(&model, host).unwrap()
    );
    let offset = model.openings[&openings[0]].parameters.offset;
    model
        .openings
        .get_mut(&openings[1])
        .unwrap()
        .parameters
        .offset = offset;
    assert!(unphased_host_mesh(&model, host).unwrap().is_none());
    validate_host_mesh(&model, host).unwrap();
    for phase in [phases[0], phases[1]] {
        let (included, diagnostics) = crate::viewport::physical_wall_membership(&model, phase);
        assert!(diagnostics.is_empty());
        assert!(
            os_geometry::walls::NativeWall::from_model_scoped(&model, host, &included)
                .unwrap()
                .mesh()
                .is_ok()
        );
    }
    model.element_lifecycles.insert(
        openings[1],
        ElementLifecycle {
            created_in: phases[0],
            demolished_in: None,
        },
    );
    assert!(unphased_host_mesh(&model, host).is_err());
    assert!(validate_host_mesh(&model, host).is_err());
}

/// Validate and derive a disposable endpoint-resize candidate for every hosted
/// opening, including followers on other walls. Only derived locks move jambs.
pub(super) fn endpoint_resize_preview(
    model: &Model,
    wall_id: Id,
    parameters: &os_model::WallParams,
    context: PlanContext,
) -> Result<Vec<PlanLine>> {
    if !has_openings(model, wall_id)
        && !model
            .opening_clearances
            .values()
            .any(|lock| lock.alignment() == Some(wall_id))
    {
        return Ok(Vec::new());
    }
    let mut candidate = model.clone();
    let assigned_type = candidate.wall_type_assignments.contains_key(&wall_id);
    let wall = candidate
        .walls
        .get_mut(&wall_id)
        .ok_or_else(|| Error::Invalid("Endpoint resize host is missing".into()))?;
    let mut parameters = parameters.clone();
    if assigned_type {
        parameters.thickness = wall.parameters.thickness;
        parameters.material = wall.parameters.material;
    }
    wall.parameters = parameters;
    let moved = candidate.settle_opening_clearances(model)?;
    let mut affected_hosts = std::collections::BTreeSet::from([wall_id]);
    for &id in &moved {
        affected_hosts.insert(candidate.openings[&id].parameters.host);
        // Endpoint gestures retain the original offset for a fixed end lock.
        ensure(
            matches!(
                candidate.opening_clearances[&id].end,
                os_model::ClearanceEnd::Equal
                    | os_model::ClearanceEnd::EqualGaps(_)
                    | os_model::ClearanceEnd::AlignedTo(_)
                    | os_model::ClearanceEnd::Align(_)
            ) || (candidate.openings[&id].parameters.offset
                - model.openings[&id].parameters.offset)
                .abs()
                <= 1e-8,
            "Endpoint resize conflicts with an opening clearance lock",
        )?;
    }
    candidate.validate()?;
    let settings = candidate
        .views
        .get(&context.view_id)
        .and_then(|view| view.parameters.plan)
        .ok_or_else(|| Error::Invalid("Endpoint resize plan settings are missing".into()))?;
    let target_phase = settings
        .target_phase
        .or_else(|| candidate.latest_phase())
        .ok_or_else(|| Error::Invalid("Endpoint resize plan phase is missing".into()))?;

    // A valid model is not sufficient: preflight the host cut and every panel
    // mesh so commit and the transient symbols agree about geometric support.
    let (physical, diagnostics) =
        crate::viewport::physical_wall_membership(&candidate, target_phase);
    if let Some(message) = diagnostics.into_iter().next() {
        return Err(Error::Invalid(message));
    }
    let mut lines = Vec::new();
    for &host in &affected_hosts {
        validate_host_mesh(&candidate, host)?;
        if physical.contains(&host) {
            os_geometry::walls::NativeWall::from_model_scoped(&candidate, host, &physical)?
                .mesh()?;
        }
    }
    for instance in candidate.openings.values() {
        let id = instance.id();
        let host = instance.parameters.host;
        if host != wall_id && !moved.contains(&id) {
            continue;
        }
        let resolved_wall = candidate.resolve_wall(host)?;
        let elevation = candidate.levels[&resolved_wall.parameters.level]
            .parameters
            .elevation;
        let wall_status = candidate.phase_status(host, target_phase)?;
        panel_mesh(&candidate, id)?;
        let opening = candidate.resolve_opening(&candidate.openings[&id].parameters)?;
        let status = candidate.phase_status(id, target_phase)?;
        if !context.show_walls
            || !settings.visibility.shows_opening(opening.kind)
            || !crate::plan::plan_opening_host_visible(settings.phase_filter, status, wall_status)
            || !settings.phase_filter.includes(status)
            || candidate
                .plan_hidden_openings
                .get(&context.view_id)
                .is_some_and(|hidden| hidden.contains(&id))
        {
            continue;
        }
        let symbol = plan_symbol(id, &opening, &resolved_wall.parameters, elevation, context)?;
        ensure(
            lines.len().saturating_add(symbol.len()) <= os_render::plan::MAX_PLAN_ELEMENTS,
            "hosted opening preview exceeds the plan line limit",
        )?;
        lines.extend(symbol);
    }
    Ok(lines)
}

const SWING_SEGMENTS: usize = 16;

/// A selected instance and the exact plan snapshot in which Rehost began.
pub(super) struct OpeningRehost {
    context: PlanContext,
    session: Id,
    revision: u64,
    activation: Option<Id>,
    providers: Vec<(String, Id)>,
    drawing: Id,
    pub id: Id,
    original: OpeningParams,
    pub exact_position: Option<crate::plan_workspace::placement_position::ExactPosition>,
}

impl OpeningRehost {
    pub fn begin(
        editor: &Editor,
        view: Option<Id>,
        selected: Option<Id>,
        drawing: &os_render::plan::PlanDrawing,
    ) -> Result<Self> {
        let view = view.ok_or_else(|| Error::Invalid("Open a floor plan first".into()))?;
        let context = editor.native_plan_context(view)?;
        let id =
            selected.ok_or_else(|| Error::Invalid("Select a door or window to rehost".into()))?;
        let opening = editor
            .document
            .model()
            .openings
            .get(&id)
            .ok_or_else(|| Error::Invalid("Select a door or window to rehost".into()))?;
        ensure(
            context.show_walls
                && drawing
                    .provider_lines(context)?
                    .iter()
                    .any(|line| line.entity == id),
            "Selected opening is hidden in this plan",
        )?;
        ensure(
            editor.document.model().views[&view].parameters.level
                == Some(
                    editor.document.model().walls[&opening.parameters.host]
                        .parameters
                        .level,
                ),
            "Use a floor plan on the host wall level",
        )?;
        Ok(Self {
            context,
            session: editor.document.session_id(),
            revision: editor.document.revision(),
            activation: editor.host.activation_id(os_walls::PLUGIN_ID),
            providers: crate::plan_workspace::plan_provider_signature(editor),
            drawing: drawing.identity(),
            id,
            original: opening.parameters.clone(),
            exact_position: None,
        })
    }

    pub fn current(
        &self,
        editor: &Editor,
        view: Option<Id>,
        selected: Option<Id>,
        drawing: Option<&os_render::plan::PlanDrawing>,
    ) -> bool {
        view == Some(self.context.view_id)
            && selected == Some(self.id)
            && editor.document.session_id() == self.session
            && editor.document.revision() == self.revision
            && editor.native_plan_context(self.context.view_id).ok() == Some(self.context)
            && editor.host.activation_id(os_walls::PLUGIN_ID) == self.activation
            && crate::plan_workspace::plan_provider_signature(editor) == self.providers
            && drawing.is_some_and(|d| d.identity() == self.drawing)
    }

    pub fn host(&self) -> Id {
        self.original.host
    }

    pub fn candidate(
        &self,
        editor: &Editor,
        drawing: &os_render::plan::PlanDrawing,
        camera: os_render::plan::PlanCamera,
        viewport: [f64; 2],
        pointer: Point2,
    ) -> Result<(OpeningParams, os_render::plan::PlanDrawing)> {
        let current = editor.document.model();
        let (host, station) = crate::plan_workspace::opening_host_hit(
            current,
            drawing,
            self.context,
            camera,
            viewport,
            pointer,
        )?
        .ok_or_else(|| Error::Invalid("Choose a visible native wall on this plan level".into()))?;
        ensure(host != self.original.host, "Choose a different host wall")?;
        let mut parameters = self.original.clone();
        parameters.host = host;
        let width = current.resolve_opening(&self.original)?.width;
        parameters.offset = if let Some(position) = &self.exact_position {
            let path = current.walls[&host].parameters.path;
            let offset = position.clearance()?.offset(path.length(), width)?;
            let center = self
                .context
                .basis
                .world_to_plane(path.point(offset + width * 0.5))?;
            ensure(
                crate::plan_workspace::point_in_plan_crop(self.context, center),
                "Exact opening position is outside the plan crop",
            )?;
            offset
        } else {
            station - width * 0.5
        };
        let mut model = current.clone();
        model
            .openings
            .get_mut(&self.id)
            .ok_or_else(|| Error::Invalid("Opening no longer exists".into()))?
            .parameters = parameters.clone();
        model.settle_opening_clearances(current)?;
        model.validate()?;
        let preview = dependent_opening_preview(current, &model, self.id, self.context)?;
        Ok((parameters, preview))
    }
}

/// One press owns a same-host move or anchored width resize. Geometry comes from a
/// disposable model; only `commit` is allowed to touch document history.
pub(super) struct OpeningMove {
    context: PlanContext,
    session: Id,
    revision: u64,
    activation: Option<Id>,
    providers: Vec<(String, Id)>,
    drawing: Id,
    pub id: Id,
    original: OpeningParams,
    origin: egui::Pos2,
    anchor: Point2,
    handle: OpeningAnchor,
    offset: f64,
    width: f64,
    original_width: f64,
    moved: bool,
}

pub(super) fn locked_center(
    lock: Option<&os_model::OpeningClearance>,
    length: f64,
    offset: f64,
    width: f64,
) -> Option<f64> {
    let lock = lock?;
    if lock.end == os_model::ClearanceEnd::Equal {
        return Some(length * 0.5);
    }
    (lock.alignment_rule()?.anchor == OpeningAnchor::Center).then_some(offset + width * 0.5)
}

/// Mirror a dragged jamb about the station controlled by the lock.
pub(super) fn centered_width(center: f64, target: f64, start: bool) -> Result<f64> {
    let width = 2.
        * if start {
            center - target
        } else {
            target - center
        };
    ensure(
        width.is_finite() && width > 0.,
        "A jamb cannot cross the locked center",
    )?;
    Ok(width)
}

impl OpeningMove {
    pub fn current(
        &self,
        editor: &Editor,
        view: Option<Id>,
        selected: Option<Id>,
        drawing: Option<&os_render::plan::PlanDrawing>,
    ) -> bool {
        view == Some(self.context.view_id)
            && selected == Some(self.id)
            && editor.document.session_id() == self.session
            && editor.document.revision() == self.revision
            && drawing.is_some_and(|drawing| drawing.identity() == self.drawing)
            && editor.native_plan_context(self.context.view_id).ok() == Some(self.context)
            && editor.host.activation_id(os_walls::PLUGIN_ID) == self.activation
            && crate::plan_workspace::plan_provider_signature(editor) == self.providers
    }

    pub(super) fn parameters(&self) -> OpeningParams {
        let mut parameters = self.original.clone();
        parameters.offset = if (self.offset - self.original.offset).abs() <= 1e-6 {
            self.original.offset
        } else {
            self.offset
        };
        if self.handle != OpeningAnchor::Center && (self.width - self.original_width).abs() > 1e-6 {
            match &mut parameters.definition {
                OpeningDefinition::Legacy { width, .. } => *width = self.width,
                OpeningDefinition::Typed { .. } => parameters.width_override = Some(self.width),
            }
        }
        parameters
    }

    fn update_pointer(
        &mut self,
        editor: &Editor,
        drawing: &os_render::plan::PlanDrawing,
        query: os_render::snapping::SnapQuery,
        point: Point2,
    ) -> Result<()> {
        let wall = &editor.document.model().walls[&self.original.host].parameters;
        let point = self.context.basis.plane_to_world(point)?;
        let anchor = self.context.basis.plane_to_world(self.anchor)?;
        let station = |p: Point2| wall.path.project(p);
        // Retain the press-to-grip station offset, so an off-center grab never jumps.
        let delta = station(point) - station(anchor);
        self.offset = self.original.offset;
        self.width = self.original_width;
        if !self.moved || delta.abs() <= 1e-6 {
            return Ok(());
        }
        let target = self.original.offset + self.original_width * self.handle.fraction() + delta;
        let projected = self
            .context
            .basis
            .world_to_plane(world(wall, target, 0.0))?;
        let snapped = host_axis_snap(editor, self, drawing, query, projected)?;
        let target = station(self.context.basis.plane_to_world(snapped)?);
        let lock = editor.document.model().opening_clearances.get(&self.id);
        if self.handle == OpeningAnchor::Center {
            self.offset = target - self.original_width * 0.5;
        } else if let Some(member) = lock.and_then(|c| c.gap_member()) {
            let start = self.handle == OpeningAnchor::Start;
            self.width =
                member.resized_width(self.original.offset, self.original_width, target, start)?;
            self.offset = if start { target } else { target - self.width };
            return Ok(());
        } else if let Some(center) = locked_center(
            lock,
            wall.length(),
            self.original.offset,
            self.original_width,
        ) {
            self.width = centered_width(center, target, self.handle == OpeningAnchor::Start)?;
            self.offset = center - self.width * 0.5;
            return Ok(());
        } else if self.handle == OpeningAnchor::Start {
            self.offset = target;
            self.width = self.original.offset + self.original_width - target;
        } else {
            self.width = target - self.original.offset;
        }
        // A jamb grip authors width. The persistent endpoint owns the resulting
        // offset; a center grip remains an explicit move and must conflict.
        if self.handle != OpeningAnchor::Center
            && lock.is_some_and(|c| {
                matches!(
                    c.end,
                    os_model::ClearanceEnd::Start | os_model::ClearanceEnd::End
                )
            })
        {
            self.offset = self.original.offset;
        }
        Ok(())
    }

    fn candidate(&self, editor: &Editor) -> Result<Model> {
        if self.moved && self.handle != OpeningAnchor::Center {
            ensure(
                editor
                    .document
                    .model()
                    .opening_clearances
                    .get(&self.id)
                    .and_then(|lock| lock.alignment_rule())
                    .is_none_or(|rule| rule.anchor != self.handle),
                "Unlock alignment before moving the aligned jamb",
            )?;
        }
        ensure(
            self.offset.is_finite() && self.width.is_finite(),
            "Invalid opening drag",
        )?;
        let mut model = editor.document.model().clone();
        let opening = model
            .openings
            .get_mut(&self.id)
            .ok_or_else(|| Error::Invalid("Opening no longer exists".into()))?;
        opening.parameters = self.parameters();
        model.settle_opening_clearances(editor.document.model())?;
        model.validate()?;
        Ok(model)
    }

    pub fn preview(&self, editor: &Editor) -> Result<os_render::plan::PlanDrawing> {
        let model = self.candidate(editor)?;
        dependent_opening_preview(editor.document.model(), &model, self.id, self.context)
    }

    pub fn host(&self) -> Id {
        self.original.host
    }

    pub fn commit(
        self,
        editor: &mut Editor,
        view: Option<Id>,
        selected: Option<Id>,
        drawing: Option<&os_render::plan::PlanDrawing>,
    ) -> Result<()> {
        ensure(
            self.current(editor, view, selected, drawing),
            "Opening move is stale",
        )?;
        // Revalidate the final pointer candidate, never a cached last-valid one.
        self.candidate(editor)?;
        let parameters = self.parameters();
        if self.moved && parameters != self.original {
            editor.command(
                if self.handle == OpeningAnchor::Center {
                    "Move opening"
                } else {
                    "Resize opening"
                },
                Command::UpdateOpening {
                    id: self.id,
                    parameters,
                },
            )?;
        }
        Ok(())
    }
}

/// Repaint solved neighbors too. The canvas restores only symbols visible in
/// the original view, so phase and category exclusions still apply.
pub(super) fn dependent_opening_preview(
    before: &Model,
    candidate: &Model,
    id: Id,
    context: PlanContext,
) -> Result<os_render::plan::PlanDrawing> {
    let mut ids = vec![id];
    let mut hosts = std::collections::BTreeSet::from([candidate.openings[&id].parameters.host]);
    if let Some(original) = before.openings.get(&id) {
        hosts.insert(original.parameters.host);
    }
    for &other in candidate.opening_clearances.keys() {
        let opening = &candidate.openings[&other].parameters;
        if other != id
            && before
                .openings
                .get(&other)
                .is_some_and(|old| old.parameters.offset != opening.offset)
        {
            panel_mesh(candidate, other)?;
            ids.push(other);
            hosts.insert(opening.host);
        }
    }
    for &host in &hosts {
        validate_host_mesh(candidate, host)?;
    }
    opening_batch_preview(
        candidate,
        &ids,
        &hosts.into_iter().collect::<Vec<_>>(),
        context,
    )
}

/// Derive replacement host graphics and the selected symbol from a disposable model.
pub(super) fn opening_edit_preview(
    model: &Model,
    id: Id,
    hosts: &[Id],
    context: PlanContext,
) -> Result<os_render::plan::PlanDrawing> {
    opening_batch_preview(model, &[id], hosts, context)
}

pub(super) fn opening_batch_preview(
    model: &Model,
    ids: &[Id],
    hosts: &[Id],
    context: PlanContext,
) -> Result<os_render::plan::PlanDrawing> {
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
    let mut host_cells = std::collections::BTreeMap::new();
    let mut host_seams = std::collections::BTreeMap::new();
    for &host in hosts {
        // A visible demolition host has an outline, but no physical apertures.
        let mut members = &physical;
        let ghost_scope;
        if !physical.contains(&host) {
            ghost_scope = std::collections::BTreeSet::from([host]);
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
    let mut lines = std::collections::BTreeMap::new();
    for &id in ids {
        let p = model.resolve_opening(&model.openings[&id].parameters)?;
        let wall = model.resolve_wall(p.host)?.parameters;
        let elevation = model.levels[&wall.level].parameters.elevation;
        lines.insert(id, plan_symbol(id, &p, &wall, elevation, context)?);
    }
    os_render::plan::PlanDrawing::from_layered_footprints(context, &host_cells, ids.to_vec())?
        .without_wall_seams(&host_seams)?
        .with_native_lines(lines)
}

#[allow(clippy::too_many_arguments)]
fn opening_grip(
    editor: &Editor,
    id: Id,
    dimensions: Option<(f64, f64)>,
    handle: OpeningAnchor,
    context: PlanContext,
    camera: os_render::plan::PlanCamera,
    rect: egui::Rect,
) -> Option<egui::Pos2> {
    let model = editor.document.model();
    let opening = model.openings.get(&id)?;
    let p = model.resolve_opening(&opening.parameters).ok()?;
    let wall = model.resolve_wall(p.host).ok()?;
    if !context.show_walls
        || model.views[&context.view_id].parameters.level != Some(wall.parameters.level)
    {
        return None;
    }
    let point = context
        .basis
        .world_to_plane(world(
            &wall.parameters,
            dimensions.map_or(p.offset, |p| p.0)
                + dimensions.map_or(p.width, |p| p.1) * handle.fraction(),
            0.0,
        ))
        .ok()?;
    if context.crop.is_some_and(|c| {
        point.x < c.min.x || point.x > c.max.x || point.y < c.min.y || point.y > c.max.y
    }) {
        return None;
    }
    let screen = camera
        .project(point, [f64::from(rect.width()), f64::from(rect.height())])
        .ok()?;
    let pos = rect.min + egui::vec2(screen.x as f32, screen.y as f32);
    (pos.is_finite() && rect.contains(pos)).then_some(pos)
}

fn opening_jambs(
    editor: &Editor,
    id: Id,
    dimensions: Option<(f64, f64)>,
    context: PlanContext,
    camera: os_render::plan::PlanCamera,
    rect: egui::Rect,
) -> Option<[(OpeningAnchor, egui::Pos2); 2]> {
    let center = opening_grip(
        editor,
        id,
        dimensions,
        OpeningAnchor::Center,
        context,
        camera,
        rect,
    )?;
    let start = opening_grip(
        editor,
        id,
        dimensions,
        OpeningAnchor::Start,
        context,
        camera,
        rect,
    )?;
    let end = opening_grip(
        editor,
        id,
        dimensions,
        OpeningAnchor::End,
        context,
        camera,
        rect,
    )?;
    // Suppress both jambs when acquisition discs touch. Keep the center grip usable.
    (start.distance(end) > 20.0 && start.distance(center) > 20.0 && end.distance(center) > 20.0)
        .then_some([(OpeningAnchor::Start, start), (OpeningAnchor::End, end)])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum DoorFlip {
    Hinge,
    Swing,
    Pane,
    Lite,
}

impl DoorFlip {
    pub(super) fn available(self, resolved: &ResolvedOpening) -> bool {
        match self {
            Self::Lite => resolved.type_id.is_some() && resolved.family.side_lite.is_some(),
            Self::Pane => {
                resolved.kind == OpeningKind::Window
                    && resolved.type_id.is_some()
                    && resolved.pane_position != WindowPanePosition::Center
            }
            Self::Hinge | Self::Swing => resolved.kind == OpeningKind::Door,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Hinge => "Flip door hinge",
            Self::Swing => "Flip door swing",
            Self::Pane => "Flip window side",
            Self::Lite => "Flip lite",
        }
    }

    pub(super) fn parameters(
        self,
        original: &OpeningParams,
        resolved: &ResolvedOpening,
    ) -> Result<OpeningParams> {
        let mut parameters = original.clone();
        ensure(
            self.available(resolved),
            "Select an opening with an available flip action",
        )?;
        match self {
            Self::Lite => {
                parameters.lite_side_override =
                    Some(match resolved.family.side_lite.as_ref().unwrap().side {
                        os_model::LiteSide::Start => os_model::LiteSide::End,
                        os_model::LiteSide::End => os_model::LiteSide::Start,
                    });
            }
            Self::Pane => {
                parameters.pane_position_override = Some(match resolved.pane_position {
                    WindowPanePosition::LeftFace => WindowPanePosition::RightFace,
                    WindowPanePosition::RightFace => WindowPanePosition::LeftFace,
                    WindowPanePosition::Center => unreachable!("center has no flip action"),
                });
            }
            Self::Hinge => {
                parameters.hinge = match parameters.hinge {
                    DoorHinge::Start => DoorHinge::End,
                    DoorHinge::End => DoorHinge::Start,
                };
            }
            Self::Swing => {
                parameters.swing = match parameters.swing {
                    DoorSwing::Left => DoorSwing::Right,
                    DoorSwing::Right => DoorSwing::Left,
                };
            }
        }
        Ok(parameters)
    }
}

/// Reuse the revision/selection/provider snapshot used by Rehost. A flip owns
/// its entire press, even if the context changes or the click becomes a drag.
pub(super) struct OpeningFlip {
    snapshot: OpeningRehost,
    control: DoorFlip,
    rect: egui::Rect,
    camera: os_render::plan::PlanCamera,
    canvas: egui::Rect,
    origin: egui::Pos2,
}

impl OpeningFlip {
    pub fn current(
        &self,
        editor: &Editor,
        view: Option<Id>,
        selected: Option<Id>,
        drawing: Option<&os_render::plan::PlanDrawing>,
    ) -> bool {
        self.snapshot.current(editor, view, selected, drawing)
    }

    pub fn commit(
        self,
        editor: &mut Editor,
        view: Option<Id>,
        selected: Option<Id>,
        drawing: Option<&os_render::plan::PlanDrawing>,
    ) -> Result<()> {
        ensure(
            self.current(editor, view, selected, drawing),
            "Opening flip is stale",
        )?;
        let resolved = editor
            .document
            .model()
            .resolve_opening(&self.snapshot.original)?;
        let parameters = self
            .control
            .parameters(&self.snapshot.original, &resolved)?;
        if matches!(
            editor
                .document
                .model()
                .resolve_wall(resolved.host)?
                .parameters
                .path,
            os_model::WallPath::CircularArc { .. }
        ) {
            // Arc flips can change the tessellated component's radius or bay
            // placement. Check its geometry budget before command commits history.
            let mut candidate = editor.document.model().clone();
            candidate
                .openings
                .get_mut(&self.snapshot.id)
                .unwrap()
                .parameters = parameters.clone();
            candidate.validate()?;
            panel_mesh(&candidate, self.snapshot.id)?;
        }
        editor.command(
            self.control.label(),
            Command::UpdateOpening {
                id: self.snapshot.id,
                parameters,
            },
        )
    }
}

fn flip_rects(
    editor: &Editor,
    id: Id,
    drawing: &os_render::plan::PlanDrawing,
    context: PlanContext,
    camera: os_render::plan::PlanCamera,
    canvas: egui::Rect,
) -> Option<Vec<(DoorFlip, egui::Rect)>> {
    let model = editor.document.model();
    let resolved = model
        .resolve_opening(&model.openings.get(&id)?.parameters)
        .ok()?;
    if !drawing
        .provider_lines(context)
        .ok()?
        .iter()
        .any(|l| l.entity == id)
    {
        return None;
    }
    // Flip buttons sit away from the axis, so overlapping resize grips alone
    // must not hide them. Project each visible, uncropped jamb independently.
    let start = opening_grip(
        editor,
        id,
        None,
        OpeningAnchor::Start,
        context,
        camera,
        canvas,
    )?;
    let end = opening_grip(
        editor,
        id,
        None,
        OpeningAnchor::End,
        context,
        camera,
        canvas,
    )?;
    let curved = !model
        .resolve_wall(resolved.host)
        .ok()?
        .parameters
        .path
        .is_straight();
    let center = if curved {
        opening_grip(
            editor,
            id,
            None,
            OpeningAnchor::Center,
            context,
            camera,
            canvas,
        )?
    } else {
        start.lerp(end, 0.5)
    };
    let anchors = [start, center, end];
    let resolved = &resolved;
    let size = [f64::from(canvas.width()), f64::from(canvas.height())];
    // Use the painted badge bounds. Move the whole row just far enough
    // to leave the tag clickable, including a second lite control.
    let badges = drawing
        .opening_tags(context)
        .ok()?
        .iter()
        .map(|tag| tag.bounds(context, camera, size))
        .chain(
            drawing
                .room_tags(context)
                .ok()?
                .iter()
                .map(|tag| tag.bounds(context, camera, size)),
        )
        .filter_map(|bounds| {
            let [a, b] = bounds.ok()??;
            let rect = egui::Rect::from_min_max(
                canvas.min + egui::vec2(a.x as f32, a.y as f32),
                canvas.min + egui::vec2(b.x as f32, b.y as f32),
            );
            (rect.intersects(canvas)
                && rect.left() <= center.x + 65.
                && rect.right() >= center.x - 65.)
                .then_some(rect.expand(3.))
        });
    let mut try_below = curved;
    for (y, outward) in [
        (start.y.min(center.y).min(end.y) - 30.0, -1.0),
        (start.y.max(center.y).max(end.y) + 30.0, 1.0),
    ] {
        if outward > 0. && !try_below {
            break;
        }
        let row = egui::pos2(center.x, y);
        let mut controls = if resolved.kind == OpeningKind::Window {
            if DoorFlip::Pane.available(resolved) {
                vec![(
                    DoorFlip::Pane,
                    egui::Rect::from_center_size(row, egui::vec2(58.0, 24.0)),
                )]
            } else {
                vec![]
            }
        } else {
            vec![
                (
                    DoorFlip::Hinge,
                    egui::Rect::from_center_size(
                        row + egui::vec2(-32.0, 0.0),
                        egui::vec2(58.0, 24.0),
                    ),
                ),
                (
                    DoorFlip::Swing,
                    egui::Rect::from_center_size(
                        row + egui::vec2(32.0, 0.0),
                        egui::vec2(58.0, 24.0),
                    ),
                ),
            ]
        };
        if DoorFlip::Lite.available(resolved) {
            let position = if controls.is_empty() {
                row
            } else {
                row + egui::vec2(0.0, outward * 28.0)
            };
            controls.push((
                DoorFlip::Lite,
                egui::Rect::from_center_size(position, egui::vec2(68.0, 24.0)),
            ));
        }
        if controls.iter().enumerate().all(|(i, (_, rect))| {
            controls[i + 1..]
                .iter()
                .all(|(_, other)| !rect.intersects(*other))
                && canvas.contains_rect(rect.expand(4.0))
                && anchors.iter().all(|p| {
                    !rect
                        .expand(4.0)
                        .intersects(egui::Rect::from_center_size(*p, egui::vec2(20.0, 20.0)))
                })
        }) {
            // Limit displacement and retries in crowded drawings. Preserve
            // the same screen rectangles for picking and temporary dimensions.
            let mut distance = 0.;
            for _ in 0..=3 {
                let mut step = 0_f32;
                for badge in badges.clone() {
                    for (_, rect) in &controls {
                        if badge.intersects(*rect) {
                            let overlap = if outward < 0. {
                                rect.bottom() - badge.top()
                            } else {
                                badge.bottom() - rect.top()
                            };
                            step = step.max(overlap + 1.);
                        }
                    }
                }
                if step == 0. {
                    return Some(controls);
                }
                try_below = true;
                distance += step;
                if distance > 84. {
                    break;
                }
                for (_, rect) in &mut controls {
                    *rect = rect.translate(egui::vec2(0., outward * step));
                }
                if !controls
                    .iter()
                    .all(|(_, rect)| canvas.contains_rect(rect.expand(4.)))
                {
                    break;
                }
            }
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
pub(super) fn flip_input(
    editor: &Editor,
    draft: &mut Option<OpeningFlip>,
    claimed: &mut bool,
    drawing: &os_render::plan::PlanDrawing,
    context: PlanContext,
    camera: os_render::plan::PlanCamera,
    canvas: egui::Rect,
    ui: &mut egui::Ui,
    selected: Option<Id>,
    allow: bool,
) -> (Vec<(DoorFlip, egui::Response)>, bool) {
    let controls = if allow {
        selected.and_then(|id| flip_rects(editor, id, drawing, context, camera, canvas))
    } else {
        None
    };
    let max_click_dist = ui.ctx().options(|o| o.input_options.max_click_dist);
    if draft.as_ref().is_some_and(|d| {
        !d.current(editor, Some(context.view_id), selected, Some(drawing))
            || d.camera != camera
            || d.canvas != canvas
            || !controls
                .as_ref()
                .is_some_and(|controls| controls.contains(&(d.control, d.rect)))
    }) || ui.input(|i| {
        i.key_pressed(egui::Key::Escape)
            || i.events
                .iter()
                .any(|e| matches!(e, egui::Event::PointerGone))
            || draft.as_ref().is_some_and(|d| {
                i.pointer
                    .interact_pos()
                    .is_some_and(|p| p.distance(d.origin) > max_click_dist)
            })
    }) {
        *draft = None;
    }
    let mut responses = Vec::new();
    let mut release = false;
    for (control, rect) in controls.into_iter().flatten() {
        let response = ui.interact(
            rect,
            ui.id().with(("door_flip", selected, control)),
            egui::Sense::click(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, control.label())
        });
        if !*claimed
            && (response.is_pointer_button_down_on() || response.clicked())
            && ui.input(|i| i.pointer.primary_pressed())
            // egui clears press_origin on release, including a same-frame click.
            && let Some(origin) = ui.input(|i| {
                i.events.iter().find_map(|event| match event {
                    egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, .. } => Some(*pos),
                    _ => None,
                })
            })
            && let Ok(snapshot) =
                OpeningRehost::begin(editor, Some(context.view_id), selected, drawing)
        {
            *draft = Some(OpeningFlip {
                snapshot,
                control,
                rect,
                camera,
                canvas,
                origin,
            });
            *claimed = true;
        }
        release |= response.clicked() && draft.as_ref().is_some_and(|d| d.control == control);
        responses.push((control, response));
    }
    (responses, release)
}

pub(super) fn paint_flip_controls(
    ui: &egui::Ui,
    painter: &egui::Painter,
    controls: Vec<(DoorFlip, egui::Response)>,
) {
    for (control, response) in controls {
        let visuals = ui.style().interact(&response);
        painter.rect(
            response.rect,
            3.0,
            visuals.bg_fill,
            visuals.bg_stroke,
            egui::StrokeKind::Inside,
        );
        painter.text(
            response.rect.center(),
            egui::Align2::CENTER_CENTER,
            match control {
                DoorFlip::Hinge => "Hinge",
                DoorFlip::Swing => "Swing",
                DoorFlip::Pane => "Side",
                DoorFlip::Lite => "Flip lite",
            },
            egui::FontId::proportional(12.0),
            visuals.text_color(),
        );
        response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(match control {
            DoorFlip::Hinge => "Flip door hinge: wall start ↔ wall end. Uses the host's stored start → end direction.",
            DoorFlip::Swing => "Flip door swing: left ↔ right of wall. Uses the host's stored start → end direction.",
            DoorFlip::Pane => "Flip window side: left ↔ right of wall. Pins this instance's pane position.",
            DoorFlip::Lite => "Flip fixed lite: start ↔ end along the host wall. Pins this instance's lite side.",
        });
    }
}

/// Restrict the existing snap solver to the host axis and other visible jambs.
/// Never use the selected opening's aperture edges as references for its own move.
fn host_axis_snap(
    editor: &Editor,
    draft: &OpeningMove,
    drawing: &os_render::plan::PlanDrawing,
    query: os_render::snapping::SnapQuery,
    point: Point2,
) -> Result<Point2> {
    opening_axis_snap(
        editor.document.model(),
        draft.original.host,
        Some(draft.id),
        draft.context,
        drawing,
        query,
        point,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn opening_axis_snap(
    model: &Model,
    host: Id,
    exclude: Option<Id>,
    context: PlanContext,
    drawing: &os_render::plan::PlanDrawing,
    mut query: os_render::snapping::SnapQuery,
    point: Point2,
) -> Result<Point2> {
    use os_render::snapping::{SnapArc, SnapScene, SnapSegment};
    let wall = &model.walls[&host].parameters;
    let mut segments = Vec::new();
    let mut arcs = Vec::new();
    match wall.path {
        os_model::WallPath::Straight { start, end } => segments.push(SnapSegment {
            entity: host,
            feature: 0,
            start: context.basis.world_to_plane(start)?,
            end: context.basis.world_to_plane(end)?,
        }),
        os_model::WallPath::CircularArc {
            center,
            radius,
            start_angle_rad,
            signed_sweep_rad,
        } => arcs.push(SnapArc {
            entity: host,
            center: context.basis.world_to_plane(center)?,
            radius,
            start_angle_rad: start_angle_rad - context.basis.rotation,
            signed_sweep_rad,
        }),
    }
    segments.extend(drawing.provider_lines(context)?.iter().filter_map(|line| {
        let opening = model.openings.get(&line.entity)?;
        (Some(line.entity) != exclude
            && opening.parameters.host == host
            && line.feature < 2
            && line.role != os_geometry::plan::PlanRole::Overhead)
            .then_some(SnapSegment {
                entity: line.entity,
                feature: line.feature,
                start: line.start,
                end: line.end,
            })
    }));
    query.pointer = query.camera.project(point, query.viewport)?;
    query.exclude_entity = exclude;
    Ok(SnapScene::new(context, segments)?
        .with_arcs(arcs)?
        .query(context, query)?
        .candidate(context, query)?
        .map_or(point, |candidate| candidate.point))
}

/// Returns a release request. Keep pointer ownership until the workspace has
/// consumed that release, even when Escape or stale context discarded the draft.
#[allow(clippy::too_many_arguments)]
pub(super) fn move_input(
    editor: &Editor,
    draft: &mut Option<OpeningMove>,
    claimed: &mut bool,
    drawing: &os_render::plan::PlanDrawing,
    context: PlanContext,
    camera: os_render::plan::PlanCamera,
    response: &egui::Response,
    ctx: &egui::Context,
    selected: Option<Id>,
    allow: bool,
    snap_query: os_render::snapping::SnapQuery,
) -> bool {
    let rect = response.rect;
    let plane = |pos: egui::Pos2| {
        camera.unproject(
            Point2::new(
                f64::from(pos.x - rect.left()),
                f64::from(pos.y - rect.top()),
            ),
            [f64::from(rect.width()), f64::from(rect.height())],
        )
    };
    if draft.as_ref().is_some_and(|d| {
        !d.current(editor, Some(context.view_id), selected, Some(drawing)) || !allow
    }) || ctx.input(|i| {
        i.events
            .iter()
            .any(|e| matches!(e, egui::Event::PointerGone))
    }) {
        *draft = None;
    }
    if allow
        && !*claimed
        && response.contains_pointer()
        && ctx.input(|i| i.pointer.primary_pressed())
        && let Some(id) = selected
        && !editor.document.model().is_pinned(id)
        && drawing
            .provider_lines(context)
            .is_ok_and(|lines| lines.iter().any(|l| l.entity == id))
        && let Some(pos) = ctx.input(|i| i.pointer.press_origin())
        && let Some(handle) = opening_jambs(editor, id, None, context, camera, rect)
            .into_iter()
            .flatten()
            .find_map(|(handle, grip)| (pos.distance(grip) <= 10.0).then_some(handle))
            .or_else(|| {
                opening_grip(
                    editor,
                    id,
                    None,
                    OpeningAnchor::Center,
                    context,
                    camera,
                    rect,
                )
                .filter(|grip| pos.distance(*grip) <= 10.0)
                .map(|_| OpeningAnchor::Center)
            })
        && let Ok(anchor) = plane(pos)
    {
        let original = editor.document.model().openings[&id].parameters.clone();
        let Ok(resolved) = editor.document.model().resolve_opening(&original) else {
            return false;
        };
        *draft = Some(OpeningMove {
            context,
            session: editor.document.session_id(),
            revision: editor.document.revision(),
            activation: editor.host.activation_id(os_walls::PLUGIN_ID),
            providers: crate::plan_workspace::plan_provider_signature(editor),
            drawing: drawing.identity(),
            id,
            offset: original.offset,
            width: resolved.width,
            original_width: resolved.width,
            original,
            origin: pos,
            anchor,
            handle,
            moved: false,
        });
        *claimed = true;
    }
    if let Some(d) = draft {
        if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
            d.moved |= pos.distance(d.origin) > ctx.options(|o| o.input_options.max_click_dist);
            if plane(pos)
                .and_then(|point| d.update_pointer(editor, drawing, snap_query, point))
                .is_err()
            {
                d.offset = f64::NAN;
                d.width = f64::NAN;
            }
        }
        if ctx.input(|i| i.pointer.primary_released()) {
            if response.contains_pointer()
                && ctx
                    .input(|i| i.pointer.interact_pos())
                    .is_some_and(|p| rect.contains(p))
            {
                return true;
            }
            *draft = None;
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_move_grip(
    editor: &Editor,
    draft: Option<&OpeningMove>,
    selected: Option<Id>,
    drawing: &os_render::plan::PlanDrawing,
    context: PlanContext,
    camera: os_render::plan::PlanCamera,
    response: &egui::Response,
    painter: &egui::Painter,
    allow: bool,
    error: Option<&str>,
) {
    if !allow || selected.is_some_and(|id| editor.document.model().is_pinned(id)) {
        return;
    }
    if let Some(id) = selected
        && drawing
            .provider_lines(context)
            .is_ok_and(|lines| lines.iter().any(|l| l.entity == id))
        && let Some(pos) = opening_grip(
            editor,
            id,
            draft.map(|d| (d.offset, d.width)),
            OpeningAnchor::Center,
            context,
            camera,
            response.rect,
        )
    {
        painter.circle_filled(
            pos,
            6.0,
            if error.is_some() {
                theme::ERROR
            } else {
                theme::ACCENT
            },
        );
        painter.circle_stroke(pos, 6.0, egui::Stroke::new(1.0, theme::TEXT));
        if response
            .hover_pos()
            .is_some_and(|p| p.distance(pos) <= 10.0)
        {
            response.ctx.set_cursor_icon(egui::CursorIcon::Grab);
        }
    }
    if let Some(id) = selected
        && drawing
            .provider_lines(context)
            .is_ok_and(|lines| lines.iter().any(|l| l.entity == id))
        && let Some(jambs) = opening_jambs(
            editor,
            id,
            draft.map(|d| (d.offset, d.width)),
            context,
            camera,
            response.rect,
        )
    {
        let axis = jambs[1].1 - jambs[0].1;
        let cursor = if axis.x.abs() > 2.0 * axis.y.abs() {
            egui::CursorIcon::ResizeHorizontal
        } else if axis.y.abs() > 2.0 * axis.x.abs() {
            egui::CursorIcon::ResizeVertical
        } else if axis.x * axis.y > 0.0 {
            egui::CursorIcon::ResizeNwSe
        } else {
            egui::CursorIcon::ResizeNeSw
        };
        for (handle, pos) in jambs {
            let hovered = response
                .hover_pos()
                .is_some_and(|p| p.distance(pos) <= 10.0);
            let active = draft.is_some_and(|d| d.handle == handle);
            let lock = editor.document.model().opening_clearances.get(&id);
            let alignment = lock.and_then(|l| l.alignment_rule());
            let pinned = alignment.is_some_and(|rule| rule.anchor == handle);
            let color = if error.is_some() {
                theme::ERROR
            } else if pinned {
                theme::MUTED
            } else {
                theme::ACCENT
            };
            painter.add(egui::Shape::convex_polygon(
                vec![
                    pos + egui::vec2(0.0, -6.0),
                    pos + egui::vec2(6.0, 0.0),
                    pos + egui::vec2(0.0, 6.0),
                    pos + egui::vec2(-6.0, 0.0),
                ],
                if active || hovered {
                    color
                } else {
                    egui::Color32::TRANSPARENT
                },
                egui::Stroke::new(2.0, color),
            ));
            if active || hovered {
                response.ctx.set_cursor_icon(if pinned {
                    egui::CursorIcon::NotAllowed
                } else {
                    cursor
                });
                let hint = if pinned {
                    "Aligned jamb · unlock in Edit opening"
                } else if alignment.is_some_and(|rule| rule.anchor == OpeningAnchor::Center)
                    || lock == Some(&os_model::OpeningClearance::EQUAL)
                {
                    "Resize opening · center fixed"
                } else if lock.is_some_and(|l| l.gap_member().is_some()) {
                    "Resize opening · keep equal gaps"
                } else {
                    "Resize opening · opposite jamb fixed"
                };
                painter.text(
                    pos + egui::vec2(0.0, -14.0),
                    egui::Align2::CENTER_BOTTOM,
                    hint,
                    egui::FontId::proportional(12.0),
                    theme::TEXT,
                );
            }
        }
    }
    if let Some(error) = error {
        painter.text(
            response.rect.left_top() + egui::vec2(12.0, 12.0),
            egui::Align2::LEFT_TOP,
            format!("Cannot move: {error}"),
            egui::FontId::proportional(12.0),
            theme::ERROR,
        );
    }
}

pub(super) fn plan_symbol(
    id: Id,
    p: &ResolvedOpening,
    wall: &WallParams,
    elevation: f64,
    context: PlanContext,
) -> Result<Vec<PlanLine>> {
    // Draft symbols must still paint at an invalid offset/clearance so the UI
    // can show the candidate in error color. Model commits validate the host.
    context.range.validate()?;
    context.basis.validate()?;
    let base = elevation + p.sill;
    let top = base + p.height;
    use os_geometry::plan::{PlanRole, vertical_span_role};
    let Some(role) = vertical_span_role(base, top, context.range)? else {
        return Ok(vec![]);
    };
    let overhead = role == PlanRole::Overhead;
    let visible_spans = |opening: &ResolvedOpening| {
        if overhead {
            os_geometry::openings::projected_plan_spans(
                opening,
                elevation,
                context.range.cut,
                context.range.top,
            )
        } else {
            os_geometry::openings::plan_spans(
                opening,
                elevation,
                context.range.cut,
                context.range.depth,
            )
        }
    };
    let aperture = if overhead {
        os_geometry::openings::projected_cut_plan_spans(
            p,
            elevation,
            context.range.cut,
            context.range.top,
        )?
    } else {
        os_geometry::openings::cut_plan_spans(p, elevation, context.range.cut, context.range.depth)?
    };
    let half = wall.thickness / 2.0;
    let bays = p.family.bays(p.width)?;
    let primary = os_geometry::openings::primary_bay(p)?;
    let posed_sash = p.supports_open_state(wall)
        && matches!(p.open_state,
        os_model::OpeningState::SlidingFraction(v) | os_model::OpeningState::CasementAngle(v) if v != 0.);
    let spans = visible_spans(p)?;
    let mut pairs = Vec::new();
    let mut rigid_pairs = std::collections::BTreeMap::<usize, (Point2, Point2)>::new();
    for (a, b) in aperture {
        for u in [a, b] {
            let x = p.offset + u * p.width;
            pairs.push((Point2::new(x, -half), Point2::new(x, half)));
        }
    }
    match p.kind {
        OpeningKind::Door
            if matches!(p.family.door_leaves, os_model::DoorLeaves::Paired { .. }) =>
        {
            if !spans.is_empty() {
                for leaf in os_geometry::openings::door_pair(p)?.unwrap() {
                    pairs.push((
                        component_point(&leaf, wall, 0.),
                        component_point(&leaf, wall, 1.),
                    ));
                    for i in 0..SWING_SEGMENTS {
                        let point = |step: usize| {
                            let mut pose = leaf.clone();
                            pose.open_state = os_model::OpeningState::DoorAngle(
                                leaf.door_angle(wall) * step as f64 / SWING_SEGMENTS as f64,
                            );
                            component_point(&pose, wall, 1.)
                        };
                        pairs.push((point(i), point(i + 1)));
                    }
                }
            }
        }
        OpeningKind::Window
            if matches!(
                p.window_operation,
                os_model::WindowOperation::PairedCasement { .. }
            ) =>
        {
            if !spans.is_empty() {
                pairs.extend(os_geometry::openings::paired_casement_plan_lines(p, wall)?);
                if let Some(bays) = bays {
                    for y in [-half * 0.5, pane_offset(p, wall), half * 0.5] {
                        pairs.push((
                            Point2::new(p.offset + bays.lite.0, y),
                            Point2::new(p.offset + bays.lite.1, y),
                        ));
                    }
                }
            }
        }
        OpeningKind::Window => {
            let spans = if spans.is_empty() {
                spans
            } else {
                bays.map_or_else(
                    || spans.clone(),
                    |b| {
                        vec![
                            (b.primary.0 / p.width, b.primary.1 / p.width),
                            (b.lite.0 / p.width, b.lite.1 / p.width),
                        ]
                    },
                )
            };
            for (row, y) in [-half * 0.5, pane_offset(p, wall), half * 0.5]
                .into_iter()
                .enumerate()
            {
                for (span, &(a, b)) in spans.iter().enumerate() {
                    let mut ends = (
                        Point2::new(p.offset + a * p.width, y),
                        Point2::new(p.offset + b * p.width, y),
                    );
                    let is_primary = bays.is_none() || span == 0;
                    if posed_sash && is_primary {
                        let bay = os_geometry::openings::sash_bay(p)?;
                        let d = os_geometry::openings::depth(p, wall);
                        let center = pane_offset(p, wall);
                        if p.window_operation == os_model::WindowOperation::Sliding && row < 2 {
                            let rail = 0.05_f64.min(bay.width * 0.1).min(bay.height * 0.1);
                            let (start, end, track_y) = if row == 0 {
                                (0., (bay.width + rail) / 2., center - d * 0.275)
                            } else {
                                ((bay.width - rail) / 2., bay.width, center + d * 0.275)
                            };
                            ends = (
                                os_geometry::openings::sash_point(
                                    p,
                                    &bay,
                                    wall,
                                    row,
                                    bay.offset + start,
                                    track_y,
                                ),
                                os_geometry::openings::sash_point(
                                    p,
                                    &bay,
                                    wall,
                                    row,
                                    bay.offset + end,
                                    track_y,
                                ),
                            );
                        } else if p.window_operation == os_model::WindowOperation::Casement {
                            let y = center + (row as f64 - 1.) * d / 2.;
                            ends = (
                                os_geometry::openings::sash_point(p, &bay, wall, 0, bay.offset, y),
                                os_geometry::openings::sash_point(
                                    p,
                                    &bay,
                                    wall,
                                    0,
                                    bay.offset + bay.width,
                                    y,
                                ),
                            );
                        }
                    }
                    pairs.push(ends);
                }
            }
        }
        OpeningKind::Door => {
            let p = &primary;
            let spans = if bays.is_some() {
                visible_spans(p)?
            } else {
                spans
            };
            let closed = if p.hinge == DoorHinge::Start {
                1.0
            } else {
                -1.0
            };
            let side = if p.swing == DoorSwing::Left {
                1.0
            } else {
                -1.0
            };
            let is_arc = matches!(wall.path, os_model::WallPath::CircularArc { .. });
            let station = p.offset
                + if p.hinge == DoorHinge::End {
                    p.width
                } else {
                    0.0
                };
            let hinge = component_point(p, wall, 0.);
            let tangent = wall.path.tangent(station);
            let normal = Point2::new(-tangent.y, tangent.x);
            let center = wall.path.point(station);
            let hinge_world = Point2::new(
                center.x - side * half * normal.x,
                center.y - side * half * normal.y,
            );
            let leaf_point = |u: f64| {
                Point2::new(
                    hinge_world.x + side * u * p.width * normal.x,
                    hinge_world.y + side * u * p.width * normal.y,
                )
            };
            for &(a, b) in &spans {
                if is_arc {
                    let index = pairs.len();
                    pairs.push((Point2::default(), Point2::default()));
                    rigid_pairs.insert(index, (leaf_point(a), leaf_point(b)));
                } else {
                    pairs.push((component_point(p, wall, a), component_point(p, wall, b)));
                }
            }
            let radius = spans.last().map_or(0., |s| s.1 * p.width);
            let tip = if is_arc {
                leaf_point(radius / p.width)
            } else {
                component_point(p, wall, radius / p.width)
            };
            let point = |i: usize| {
                let angle = p.door_angle(wall).to_radians() * i as f64 / SWING_SEGMENTS as f64;
                if i == SWING_SEGMENTS {
                    tip
                } else if is_arc {
                    Point2::new(
                        hinge_world.x
                            + closed * radius * angle.cos() * tangent.x
                            + side * radius * angle.sin() * normal.x,
                        hinge_world.y
                            + closed * radius * angle.cos() * tangent.y
                            + side * radius * angle.sin() * normal.y,
                    )
                } else {
                    Point2::new(
                        hinge.x + closed * radius * angle.cos(),
                        hinge.y + side * radius * angle.sin(),
                    )
                }
            };
            for i in 0..if radius > 0. { SWING_SEGMENTS } else { 0 } {
                if is_arc {
                    let index = pairs.len();
                    pairs.push((Point2::default(), Point2::default()));
                    rigid_pairs.insert(index, (point(i), point(i + 1)));
                } else {
                    pairs.push((point(i), point(i + 1)));
                }
            }
        }
    }
    if let Some(bays) = bays {
        let bottom = elevation
            + p.sill
            + if p.kind == OpeningKind::Window {
                p.family.frame_width
            } else {
                0.
            };
        let top = elevation + p.sill + p.height - p.family.frame_width;
        let visible = if overhead {
            context.range.top > bottom && context.range.cut < top
        } else {
            context.range.cut >= bottom && context.range.depth <= top
        };
        if visible {
            if p.kind == OpeningKind::Door {
                pairs.push((
                    Point2::new(p.offset + bays.lite.0, pane_offset(p, wall)),
                    Point2::new(p.offset + bays.lite.1, pane_offset(p, wall)),
                ));
            }
            let y = frame_offset(p, wall);
            let d = frame_thickness(p, wall) / 2.;
            let (a, b) = (p.offset + bays.mullion.0, p.offset + bays.mullion.1);
            pairs.extend([
                (Point2::new(a, y - d), Point2::new(b, y - d)),
                (Point2::new(b, y - d), Point2::new(b, y + d)),
                (Point2::new(b, y + d), Point2::new(a, y + d)),
                (Point2::new(a, y + d), Point2::new(a, y - d)),
            ]);
        }
    }
    if p.family.frame_width > 0.0 {
        let half_frame_depth = frame_thickness(p, wall) / 2.;
        let frame_center = frame_offset(p, wall);
        let frame_y = [
            frame_center - half_frame_depth,
            frame_center + half_frame_depth,
        ];
        let frame_width = p.family.frame_width;
        for (start, end) in [(0.0, frame_width), (p.width - frame_width, p.width)] {
            let x0 = p.offset + start;
            let x1 = p.offset + end;
            pairs.extend([
                (Point2::new(x0, frame_y[0]), Point2::new(x1, frame_y[0])),
                (Point2::new(x1, frame_y[0]), Point2::new(x1, frame_y[1])),
                (Point2::new(x1, frame_y[1]), Point2::new(x0, frame_y[1])),
                (Point2::new(x0, frame_y[1]), Point2::new(x0, frame_y[0])),
            ]);
        }
        // In overhead projection the visible sill or head rail spans both jambs,
        // even when the top clip intersects only the frame.
        if overhead && (p.kind == OpeningKind::Window || context.range.top > top - frame_width) {
            for y in frame_y {
                pairs.push((
                    Point2::new(p.offset + frame_width, y),
                    Point2::new(p.offset + p.width - frame_width, y),
                ));
            }
        }
    }
    // Append marks so existing frame, lite and pane feature identities stay stable.
    // These are plan symbols only; the primary bay's visible spans bound every mark.
    if p.kind == OpeningKind::Window {
        use os_model::WindowOperation;
        for (a, b) in visible_spans(&primary)? {
            let x0 = primary.offset + a * primary.width;
            let x1 = primary.offset + b * primary.width;
            let at = |t: f64, y: f64| Point2::new(x0 + t * (x1 - x0), y * half);
            let marks_start = pairs.len();
            match p.window_operation {
                WindowOperation::Fixed | WindowOperation::PairedCasement { .. } => {}
                WindowOperation::Sliding => pairs.extend([
                    (at(0., -0.35), at(0.6, -0.35)),
                    (at(0.6, -0.35), at(0.6, 0.)),
                    (at(0.4, 0.35), at(1., 0.35)),
                    (at(0.4, 0.), at(0.4, 0.35)),
                ]),
                // Start-side convention in the stored host frame: -normal at
                // the primary start jamb, +normal at its end jamb.
                WindowOperation::Casement => pairs.push((at(0., -0.5), at(1., 0.5))),
            }
            if posed_sash {
                let bay = os_geometry::openings::sash_bay(p)?;
                for (i, (a, b)) in pairs[marks_start..].iter_mut().enumerate() {
                    let track = usize::from(i >= 2);
                    let pose = |v: Point2| {
                        let x = bay.offset + (v.x - x0) / (x1 - x0) * bay.width;
                        let y = pane_offset(p, wall)
                            + v.y / half * os_geometry::openings::depth(p, wall);
                        os_geometry::openings::sash_point(p, &bay, wall, track, x, y)
                    };
                    *a = pose(*a);
                    *b = pose(*b);
                }
            }
        }
    }
    let mut lines = Vec::new();
    let mut feature = 0u32;
    for (index, (a, b)) in pairs.into_iter().enumerate() {
        if let Some((start, end)) = rigid_pairs.get(&index).copied() {
            let start = context.basis.world_to_plane(start)?;
            let end = context.basis.world_to_plane(end)?;
            let line_feature = feature;
            feature = feature
                .checked_add(1)
                .ok_or_else(|| Error::Invalid("opening symbol feature limit exceeded".into()))?;
            if start.distance(end) <= 1e-10 {
                continue;
            }
            if let Some((start, end)) =
                crate::plan_workspace::clip_plan_segment(start, end, context.crop)
            {
                lines.push(PlanLine {
                    entity: id,
                    feature: line_feature,
                    start,
                    end,
                    role,
                });
            }
            continue;
        }
        let steps = match wall.path {
            os_model::WallPath::Straight { .. } => 1,
            path @ os_model::WallPath::CircularArc { .. } => {
                let max_offset = a.y.abs().max(b.y.abs());
                let total = path.display_segments(max_offset)?;
                let fraction = (b.x - a.x).abs() / path.length();
                ((total as f64 * fraction).ceil() as usize).clamp(1, total)
            }
        };
        for step in 0..steps {
            let t0 = step as f64 / steps as f64;
            let t1 = (step + 1) as f64 / steps as f64;
            let local = |t: f64| Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
            let start = context
                .basis
                .world_to_plane(world(wall, local(t0).x, local(t0).y))?;
            let end = context
                .basis
                .world_to_plane(world(wall, local(t1).x, local(t1).y))?;
            let line_feature = feature;
            feature = feature
                .checked_add(1)
                .ok_or_else(|| Error::Invalid("opening symbol feature limit exceeded".into()))?;
            if let Some((start, end)) =
                crate::plan_workspace::clip_plan_segment(start, end, context.crop)
            {
                lines.push(PlanLine {
                    entity: id,
                    feature: line_feature,
                    start,
                    end,
                    role,
                });
            }
        }
    }
    // A fully closed door has zero-length swing-arc chords. They are not
    // drawable edges and must not reach the checked PlanDrawing adapter.
    lines.retain(|line| line.start.distance(line.end) > 1e-9);
    for (index, (a, b, role, _)) in
        os_geometry::opening_extrusions::plan_edges(p, wall, elevation, context.range)?
            .into_iter()
            .enumerate()
    {
        let a = context.basis.world_to_plane(a)?;
        let b = context.basis.world_to_plane(b)?;
        if let Some((start, end)) = crate::plan_workspace::clip_plan_segment(a, b, context.crop) {
            lines.push(PlanLine {
                entity: id,
                feature: 1_000_000 + index as u32,
                start,
                end,
                role,
            });
        }
    }
    Ok(lines)
}

const LABELS: [&str; 4] = [
    "Offset from wall start (m)",
    "Width (m)",
    "Height (m)",
    "Sill above floor (m)",
];
pub(super) struct OpeningDraft {
    state_supported: bool,
    state_operation: os_model::WindowOperation,
    state_override: bool,
    state_value: String,
    paired: bool,
    inactive_state_value: String,
    context: PlanContext,
    providers: Vec<(String, Id)>,
    clearance_end: Option<os_model::ClearanceEnd>,
    clearance_value: String,
    session: Id,
    revision: u64,
    view: Id,
    selection: Id,
    activation: Option<Id>,
    id: Id,
    editing: bool,
    kind: OpeningKind,
    type_id: Option<Id>,
    params: OpeningParams,
    dimension_overrides: [bool; 2],
    override_sill: bool,
    values: [String; 4],
    error: Option<String>,
}
impl OpeningDraft {
    pub(crate) fn begin(
        editor: &Editor,
        view: Option<Id>,
        selection: Option<Id>,
        kind: Option<OpeningKind>,
        preferred_type: Option<Id>,
    ) -> Result<Self> {
        let view = view.ok_or_else(|| Error::Invalid("Open a floor plan first".into()))?;
        let context = editor.native_view_context(view)?;
        let selection = selection
            .ok_or_else(|| Error::Invalid("Select a native wall or opening first".into()))?;
        let model = editor.document.model();
        let selected_opening = model.openings.get(&selection);
        let host = selected_opening.map_or(selection, |o| o.parameters.host);
        let wall = model
            .walls
            .get(&host)
            .ok_or_else(|| Error::Invalid("Select a native wall".into()))?;
        let elevation = model.views[&view].parameters.elevation;
        ensure(
            elevation.is_some_and(|s| s.host == host)
                || (elevation.is_none()
                    && model.views[&view].parameters.level == Some(wall.parameters.level)),
            "Use a floor plan on the host wall level",
        )?;
        if elevation.is_none() {
            let drawing = editor.native_wall_plan(view)?;
            ensure(
                context.show_walls
                    && drawing
                        .items(context)?
                        .iter()
                        .any(|item| item.entity == host),
                "Host wall is hidden in this plan",
            )?;
        }
        let editing = kind.is_none();
        let (id, params, resolved) = if editing {
            let opening = selected_opening
                .ok_or_else(|| Error::Invalid("Select a door or window to edit".into()))?;
            (
                opening.id(),
                opening.parameters.clone(),
                model.resolve_opening(&opening.parameters)?,
            )
        } else {
            let kind = kind.unwrap();
            let type_id = preferred_type
                .filter(|id| {
                    model
                        .opening_types
                        .get(id)
                        .is_some_and(|t| t.parameters.kind == kind)
                })
                .or_else(|| {
                    model
                        .opening_types
                        .iter()
                        .find(|(_, t)| t.parameters.kind == kind)
                        .map(|(id, _)| *id)
                });
            let dimensions =
                type_id.and_then(|id| model.resolve_opening_type(id).ok().map(|t| t.parameters));
            let width = dimensions.as_ref().map_or_else(
                || if kind == OpeningKind::Door { 0.9 } else { 1.2 },
                |p| p.width,
            );
            let height = dimensions.as_ref().map_or_else(
                || if kind == OpeningKind::Door { 2.1 } else { 1.2 },
                |p| p.height,
            );
            let sill = dimensions.as_ref().map_or_else(
                || if kind == OpeningKind::Door { 0.0 } else { 0.9 },
                |p| p.sill,
            );
            let definition = type_id.map_or(
                OpeningDefinition::Legacy {
                    kind,
                    width,
                    height,
                    sill,
                },
                |type_id| OpeningDefinition::Typed { type_id },
            );
            let parameters = OpeningParams {
                open_state: Default::default(),
                width_override: None,
                height_override: None,
                sill_override: None,
                pane_position_override: None,
                lite_side_override: None,
                hinge: Default::default(),
                swing: Default::default(),
                name: format!("{kind:?}"),
                host,
                offset: ((wall.parameters.length() - width) * 0.5).max(0.001),
                definition,
            };
            let resolved = model.resolve_opening(&parameters)?;
            (Id::new(), parameters, resolved)
        };
        ensure(
            elevation.is_some()
                || model.views[&view]
                    .parameters
                    .plan
                    .is_some_and(|p| p.visibility.shows_opening(resolved.kind)),
            "This opening category is hidden in the plan",
        )?;
        if editing && elevation.is_none() {
            ensure(
                editor.native_drawing(view)?.is_native_line(id),
                "Opening is hidden in this plan",
            )?;
        }
        let values = [
            params.offset,
            resolved.width,
            resolved.height,
            resolved.sill,
        ]
        .map(|n| n.to_string());
        Ok(Self {
            state_supported: resolved.supports_open_state(&wall.parameters),
            paired: matches!(
                resolved.family.door_leaves,
                os_model::DoorLeaves::Paired { .. }
            ),
            inactive_state_value: match params.open_state {
                os_model::OpeningState::CasementPairAngles { end_degrees, .. } => end_degrees,
                os_model::OpeningState::DoorPairAngles {
                    inactive_degrees, ..
                } => inactive_degrees,
                os_model::OpeningState::DoorAngle(v) => v,
                _ => {
                    if resolved.kind == OpeningKind::Window {
                        0.
                    } else {
                        90.
                    }
                }
            }
            .to_string(),
            state_operation: resolved.window_operation,
            state_override: params.open_state != os_model::OpeningState::Default,
            state_value: match params.open_state {
                os_model::OpeningState::CasementPairAngles { start_degrees, .. } => start_degrees,
                os_model::OpeningState::DoorPairAngles { active_degrees, .. } => active_degrees,
                os_model::OpeningState::Default => {
                    if resolved.kind == OpeningKind::Door {
                        90.
                    } else {
                        0.
                    }
                }
                os_model::OpeningState::DoorAngle(v)
                | os_model::OpeningState::SlidingFraction(v)
                | os_model::OpeningState::CasementAngle(v) => v,
            }
            .to_string(),
            context,
            providers: crate::plan_workspace::plan_provider_signature(editor),
            session: editor.document.session_id(),
            revision: editor.document.revision(),
            view,
            selection,
            activation: editor.host.activation_id(os_walls::PLUGIN_ID),
            id,
            editing,
            clearance_end: model.opening_clearances.get(&id).map(|c| c.end),
            clearance_value: model
                .opening_clearances
                .get(&id)
                .map_or(params.offset, |c| c.distance)
                .to_string(),
            kind: resolved.kind,
            type_id: resolved.type_id,
            dimension_overrides: [
                params.width_override.is_some(),
                params.height_override.is_some(),
            ],
            override_sill: params.sill_override.is_some(),
            params,
            values,
            error: None,
        })
    }
    pub(crate) fn current(&self, editor: &Editor, view: Option<Id>, selected: Option<Id>) -> bool {
        self.session == editor.document.session_id()
            && self.revision == editor.document.revision()
            && view == Some(self.view)
            && selected == Some(self.selection)
            && self.activation == editor.host.activation_id(os_walls::PLUGIN_ID)
            && editor.native_view_context(self.view).ok() == Some(self.context)
            && crate::plan_workspace::plan_provider_signature(editor) == self.providers
    }

    #[cfg(test)]
    pub(super) fn set_open_state_for_test(&mut self, value: &str) {
        self.state_override = true;
        self.state_value = value.into();
    }

    fn parameters(&self) -> Result<OpeningParams> {
        let mut values = [0.0; 4];
        for (i, text) in self.values.iter().enumerate() {
            if i == 0
                && matches!(
                    self.clearance_end,
                    Some(
                        os_model::ClearanceEnd::Equal
                            | os_model::ClearanceEnd::EqualGaps(_)
                            | os_model::ClearanceEnd::AlignedTo(_)
                            | os_model::ClearanceEnd::Align(_)
                    )
                )
            {
                // The solver owns the offset while the field is disabled.
                values[i] = self.params.offset;
                continue;
            }
            if self.type_id.is_some()
                && !match i {
                    0 => true,
                    1 | 2 => self.dimension_overrides[i - 1],
                    _ => self.override_sill,
                }
            {
                continue;
            }
            values[i] = crate::length_input::metres(text)
                .map_err(|_| Error::Invalid(format!("{} needs a number", LABELS[i])))?;
        }
        let mut p = self.params.clone();
        if self.state_supported {
            p.open_state = if self.state_override {
                let value =
                    self.state_value.trim().parse::<f64>().map_err(|_| {
                        Error::Invalid("Opening state needs a finite number".into())
                    })?;
                if self.kind == OpeningKind::Door {
                    if self.paired {
                        os_model::OpeningState::DoorPairAngles {
                            active_degrees: value,
                            inactive_degrees: self.inactive_state_value.trim().parse().map_err(
                                |_| Error::Invalid("Inactive leaf angle needs a number".into()),
                            )?,
                        }
                    } else {
                        os_model::OpeningState::DoorAngle(value)
                    }
                } else if matches!(
                    self.state_operation,
                    os_model::WindowOperation::PairedCasement { .. }
                ) {
                    os_model::OpeningState::CasementPairAngles {
                        start_degrees: value,
                        end_degrees: self
                            .inactive_state_value
                            .trim()
                            .parse()
                            .map_err(|_| Error::Invalid("End sash angle needs a number".into()))?,
                    }
                } else if self.state_operation == os_model::WindowOperation::Sliding {
                    os_model::OpeningState::SlidingFraction(value)
                } else {
                    os_model::OpeningState::CasementAngle(value)
                }
            } else {
                os_model::OpeningState::Default
            };
        }
        p.offset = values[0];
        if self.type_id.is_some() {
            p.width_override = self.dimension_overrides[0].then_some(values[1]);
            p.height_override = self.dimension_overrides[1].then_some(values[2]);
            p.sill_override = self.override_sill.then_some(values[3]);
        }
        if let OpeningDefinition::Legacy {
            kind,
            width,
            height,
            sill,
        } = &mut p.definition
        {
            *width = values[1];
            *height = values[2];
            *sill = if *kind == OpeningKind::Door {
                0.0
            } else {
                values[3]
            };
        }
        Ok(p)
    }

    fn clearance(&self) -> Result<Option<os_model::OpeningClearance>> {
        self.clearance_end
            .map(|end| {
                if let os_model::ClearanceEnd::Align(rule) = end {
                    return Ok(rule.clearance());
                }
                if let os_model::ClearanceEnd::AlignedTo(reference) = end {
                    return Ok(os_model::OpeningClearance::aligned_to(reference));
                }
                if let os_model::ClearanceEnd::EqualGaps(member) = end {
                    return Ok(member.clearance());
                }
                if end == os_model::ClearanceEnd::Equal {
                    return Ok(os_model::OpeningClearance::EQUAL);
                }
                let distance =
                    crate::length_input::metres(&self.clearance_value).map_err(|_| {
                        Error::Invalid("Clearance needs a finite number of metres".into())
                    })?;
                ensure(
                    distance.is_finite() && distance >= 0.,
                    "Clearance must be finite and nonnegative",
                )?;
                Ok(os_model::OpeningClearance { end, distance })
            })
            .transpose()
    }

    fn placement_lifecycle(&self, model: &Model) -> Result<os_model::ElementLifecycle> {
        if let Some(settings) = model.views[&self.view].parameters.elevation
            && let Some(created_in) = settings.resolve_phase(model)?
        {
            let host = self.params.host;
            ensure(
                matches!(
                    model.phase_status(host, created_in)?,
                    os_model::PhaseStatus::Existing
                        | os_model::PhaseStatus::New
                        | os_model::PhaseStatus::Temporary
                ),
                "The host is outside the elevation phase",
            )?;
            let host_lifecycle = model
                .element_lifecycle(host)
                .ok_or_else(|| Error::Invalid("Elevation host lifecycle is missing".into()))?;
            return Ok(os_model::ElementLifecycle {
                created_in,
                demolished_in: host_lifecycle.demolished_in,
            });
        }
        let created_in = model
            .latest_phase()
            .ok_or_else(|| Error::Invalid("project has no phases".into()))?;
        Ok(os_model::ElementLifecycle {
            created_in,
            demolished_in: None,
        })
    }

    /// Validate a disposable candidate. Preview never changes model or history.
    pub(crate) fn preview(
        &self,
        editor: &Editor,
        view: Option<Id>,
        selected: Option<Id>,
    ) -> Result<Vec<PlanLine>> {
        ensure(
            self.current(editor, view, selected),
            "Opening draft is stale; reopen it",
        )?;
        let mut model = editor.document.model().clone();
        let params = self.parameters()?;
        if self.editing {
            model.openings.get_mut(&self.id).unwrap().parameters = params;
        } else {
            let lifecycle = self.placement_lifecycle(&model)?;
            let mut opening = Opening::new("core.opening", params);
            opening.header.id = self.id;
            model.openings.insert(self.id, opening);
            model.element_lifecycles.insert(self.id, lifecycle);
        }
        if let Some(lock) = self.clearance()? {
            model.opening_clearances.insert(self.id, lock);
        } else {
            for id in model.gap_members(self.id) {
                model.opening_clearances.remove(&id);
            }
            model.opening_clearances.remove(&self.id);
        }
        model.settle_opening_clearances(editor.document.model())?;
        model.validate()?;
        let resolved = model.resolve_opening(&model.openings[&self.id].parameters)?;
        validate_host_mesh(&model, resolved.host)?;
        for opening in model
            .openings
            .values()
            .filter(|o| o.parameters.host == resolved.host)
        {
            panel_mesh(&model, opening.id())?;
        }
        if let Some(settings) = model.views[&self.view].parameters.elevation {
            if let Some(phase) = settings.resolve_phase(&model)? {
                ensure(
                    crate::viewport::physically_present(&model, resolved.host, phase)?
                        && crate::viewport::physically_present(&model, self.id, phase)?,
                    "Opening is outside the elevation phase. Choose a phase where the host and opening are present.",
                )?;
            }
            return Ok(crate::plan::elevations::preview(&model, self.context)?
                .provider_lines(self.context)?
                .to_vec());
        }
        let wall = &model.walls[&resolved.host].parameters;
        let context = editor.native_plan_context(self.view)?;
        plan_symbol(
            self.id,
            &resolved,
            wall,
            model.levels[&wall.level].parameters.elevation,
            context,
        )
    }
    fn apply(
        &self,
        editor: &mut Editor,
        view: Option<Id>,
        selected: Option<Id>,
        delete: bool,
    ) -> Result<Id> {
        ensure(
            self.current(editor, view, selected),
            "Opening draft is stale; reopen it",
        )?;
        if delete {
            ensure(self.editing, "Only an existing opening can be deleted")?;
            editor.command("Delete opening", Command::RemoveOpening(self.id))?;
        } else if self.editing {
            self.preview(editor, view, selected)?;
            let clearance = self.clearance()?;
            let mut commands = vec![
                Command::UpdateOpening {
                    id: self.id,
                    parameters: self.parameters()?,
                },
                Command::SetOpeningClearance {
                    id: self.id,
                    clearance,
                },
            ];
            if clearance.is_none() {
                for id in editor.document.model().gap_members(self.id) {
                    if id != self.id {
                        commands.push(Command::SetOpeningClearance {
                            id,
                            clearance: None,
                        });
                    }
                }
            }
            editor.document.execute("Edit opening", commands)?;
            editor.regenerate()?;
        } else {
            self.preview(editor, view, selected)?;
            let lifecycle = self.placement_lifecycle(editor.document.model())?;
            let mut parameters = self.parameters()?;
            let mut commands = Vec::new();
            if self.type_id.is_none() {
                let resolved = editor.document.model().resolve_opening(&parameters)?;
                let opening_type = OpeningType::new(
                    "core.opening_type",
                    OpeningTypeParams {
                        window_operation: Default::default(),
                        family: Default::default(),
                        name: match resolved.kind {
                            OpeningKind::Door => "Basic Door 900 × 2100".into(),
                            OpeningKind::Window => "Basic Window 1200 × 1200".into(),
                        },
                        kind: resolved.kind,
                        width: resolved.width,
                        height: resolved.height,
                        sill: resolved.sill,
                        pane_position: resolved.pane_position,
                    },
                );
                parameters.definition = OpeningDefinition::Typed {
                    type_id: opening_type.id(),
                };
                commands.push(Command::AddOpeningType(opening_type));
            }
            let mut opening = Opening::new("core.opening", parameters);
            opening.header.id = self.id;
            commands.push(Command::AddOpening(opening));
            commands.push(Command::SetElementLifecycle {
                element: self.id,
                lifecycle,
            });
            editor.document.execute("Create opening", commands)?;
            editor.regenerate()?;
        }
        Ok(if delete { self.params.host } else { self.id })
    }
}

impl OpeningDraft {
    /// Elevation x is host station; y is absolute project elevation. A click
    /// positions the opening centre horizontally and a window's sill vertically.
    pub(crate) fn elevation_point(&mut self, model: &Model, point: Point2) -> Result<()> {
        let resolved = model.resolve_opening(&self.params)?;
        let wall = model.resolve_wall(resolved.host)?.parameters;
        let z = model.levels[&wall.level].parameters.elevation;
        self.values[0] = (point.x - resolved.width * 0.5).to_string();
        if self.kind == OpeningKind::Window {
            self.override_sill = true;
            self.values[3] = (point.y - z).to_string();
        }
        Ok(())
    }
}

impl DesktopApp {
    pub(super) fn begin_opening(&mut self, kind: Option<OpeningKind>) {
        match OpeningDraft::begin(
            &self.editor,
            self.plans.active,
            self.selected,
            kind,
            kind.and_then(|kind| self.preferred_type(kind)),
        ) {
            Ok(draft) => {
                self.cancel_plan_wall();
                self.cancel_opening_placement();
                self.cancel_aligned_dimension();
                self.plans.room_placement_active = false;
                self.opening_draft = Some(draft);
            }
            Err(error) => self.report(Err(error), ""),
        }
    }
    pub(super) fn opening_commands(&mut self, ui: &mut egui::Ui) {
        let types: Vec<_> = self
            .editor
            .document
            .model()
            .opening_types
            .iter()
            .map(|(id, ty)| (*id, ty.parameters.kind, ty.parameters.name.clone()))
            .collect();
        ui.add_enabled_ui(self.plans.active.is_some(), |ui| {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            self.plan_shows_opening_kind(OpeningKind::Door),
                            egui::Button::new("Door"),
                        )
                        .on_hover_text("Place a door by clicking a visible wall")
                        .clicked()
                    {
                        self.begin_opening_placement(OpeningKind::Door);
                    }
                    if ui
                        .add_enabled(
                            self.plan_shows_opening_kind(OpeningKind::Window),
                            egui::Button::new("Window"),
                        )
                        .on_hover_text("Place a window by clicking a visible wall")
                        .clicked()
                    {
                        self.begin_opening_placement(OpeningKind::Window);
                    }
                    if ui.button("Change opening type…").clicked() {
                        self.begin_opening_type_assignment();
                    }
                    if ui.button("Edit selected openings…").clicked() {
                        self.begin_opening_batch_edit();
                    }
                    if ui
                        .add_enabled(
                            self.selected_ids.len() == 1
                                && self.selected.is_some_and(|id| {
                                    self.editor.document.model().openings.contains_key(&id)
                                }),
                            egui::Button::new("Array along wall"),
                        )
                        .clicked()
                    {
                        self.begin_opening_array();
                    }
                    if ui
                        .add_enabled(
                            self.selected.is_some_and(|id| {
                                self.editor.document.model().openings.contains_key(&id)
                            }),
                            egui::Button::new("Opening Tag"),
                        )
                        .clicked()
                    {
                        self.begin_opening_tag();
                    }
                });
                ui.horizontal(|ui| {
                    ui.menu_button("Exact new…", |ui| {
                        if ui
                            .add_enabled(
                                self.plan_shows_opening_kind(OpeningKind::Door),
                                egui::Button::new("Door dimensions…"),
                            )
                            .clicked()
                        {
                            self.begin_opening(Some(OpeningKind::Door));
                            ui.close();
                        }
                        if ui
                            .add_enabled(
                                self.plan_shows_opening_kind(OpeningKind::Window),
                                egui::Button::new("Window dimensions…"),
                            )
                            .clicked()
                        {
                            self.begin_opening(Some(OpeningKind::Window));
                            ui.close();
                        }
                    });
                    for (kind, label) in [
                        (OpeningKind::Door, "Door type…"),
                        (OpeningKind::Window, "Window type…"),
                    ] {
                        ui.menu_button(label, |ui| {
                            for (id, candidate_kind, name) in &types {
                                if *candidate_kind == kind
                                    && ui
                                        .selectable_label(
                                            self.preferred_type(kind) == Some(*id),
                                            name,
                                        )
                                        .clicked()
                                {
                                    self.remember_type(kind, Some(*id));
                                    self.change_placement_type(kind, *id);
                                    ui.close();
                                }
                            }
                            if ui.button("New type…").clicked() {
                                self.begin_new_opening_type(kind);
                                ui.close();
                            }
                        });
                    }
                    if ui.button("Edit opening").clicked() {
                        self.begin_opening(None);
                    }
                    if ui
                        .add_enabled(
                            self.selected.is_some_and(|id| {
                                self.editor.document.model().openings.contains_key(&id)
                            }),
                            egui::Button::new("Rehost"),
                        )
                        .on_hover_text(
                            "Move the selected door or window to another visible native wall",
                        )
                        .clicked()
                    {
                        self.begin_opening_rehost();
                    }
                    if ui
                        .add_enabled(
                            self.selected_ids.len() == 1
                                && self.selected.is_some_and(|id| {
                                    self.editor.document.model().openings.contains_key(&id)
                                }),
                            egui::Button::new("Align opening"),
                        )
                        .on_hover_text(
                            "Align a jamb or center with another opening, a grid or a straight wall",
                        )
                        .clicked()
                    {
                        self.begin_opening_align();
                    }
                });
            });
        });
    }
    pub(super) fn opening_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.opening_draft.take() else {
            return;
        };
        if !draft.current(&self.editor, self.plans.active, self.selected) {
            self.report(Err(Error::Invalid("Opening draft cancelled because its document, view, selection or provider changed".into())), "");
            return;
        }
        let mut close = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let mut edit_type = None;
        let mut make_type = false;
        egui::Modal::new(egui::Id::new("opening_dialog")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.heading(format!("{} {:?}", if draft.editing { "Edit" } else { "New" }, draft.kind));
            let host = &self.editor.document.model().walls[&draft.params.host].parameters;
            ui.label(format!("Host: {} · {:.3} m long · {:.3} m high", host.name, host.length(), host.height));
            ui.label("Inherit type dimensions or override them for this instance. Windows can also override sill. All dimensions are in metres.");
            egui::ScrollArea::vertical()
                .id_salt(("opening-properties", draft.id))
                .max_height((ctx.content_rect().height()-260.0).max(100.0))
                .show(ui, |ui| {
                ui.group(|ui| {
                    ui.label("Opening state");
                    ui.add_enabled_ui(draft.state_supported, |ui| {
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut draft.state_override, false, "Default pose");
                            ui.radio_value(&mut draft.state_override, true, "Override pose");
                        });
                        let pair_sashes = matches!(draft.state_operation, os_model::WindowOperation::PairedCasement { .. });
                        let label = if pair_sashes { "Start sash angle (0-90 degrees)" } else if draft.paired { "Active leaf angle (0–90°)" }
                            else if draft.kind == OpeningKind::Door { "Door angle (0–90°)" }
                            else if draft.state_operation == os_model::WindowOperation::Sliding { "Sliding fraction (0–1)" }
                            else { "Casement angle (0–90°)" };
                        ui.label(label);
                        ui.add_enabled(draft.state_override, egui::TextEdit::singleline(&mut draft.state_value)
                            .char_limit(64).desired_width(170.0));
                        if draft.paired || pair_sashes {
                            ui.label(if pair_sashes { "End sash angle (0-90 degrees)" } else { "Inactive leaf angle (0-90 degrees)" });
                            ui.add_enabled(draft.state_override, egui::TextEdit::singleline(&mut draft.inactive_state_value).char_limit(64).desired_width(170.0));
                            if ui.button("Reset paired poses to Default").clicked() {
                                draft.state_override = false;
                            }
                        }
                    });
                    if !draft.state_supported {
                        ui.label("Pose unavailable: requires a straight host and rectangular door or Sliding/Casement/Paired Casement window. Stored pose is retained; current geometry is preserved.");
                    } else {
                        ui.label("Default: doors 90°, windows closed. Sliding Start sash travels toward End; Casements hinge at both jambs and open outward.");
                    }
                });
                egui::Grid::new("opening_fields").num_columns(2).show(ui, |ui| {
                    ui.label("Name"); ui.add(egui::TextEdit::singleline(&mut draft.params.name).char_limit(256).desired_width(170.0)); ui.end_row();
                    ui.label(LABELS[0]);
                    if matches!(draft.clearance_end, Some(os_model::ClearanceEnd::AlignedTo(_) | os_model::ClearanceEnd::Align(_))) {
                        ui.label("Set by alignment");
                    } else if matches!(draft.clearance_end, Some(os_model::ClearanceEnd::EqualGaps(_))) {
                        ui.label("Set by equal spacing");
                    } else if draft.clearance_end == Some(os_model::ClearanceEnd::Equal) {
                        ui.label("Set by equal end gaps");
                    } else {
                        ui.add_enabled(draft.clearance_end.is_none(), egui::TextEdit::singleline(&mut draft.values[0]).char_limit(64).desired_width(170.0));
                    }
                    ui.end_row();
                    match self.editor.document.model().resolve_opening(&draft.params) {
                        Ok(resolved) if resolved.type_id.is_some() => {
                            let defaults = self.editor.document.model().resolve_opening_type(resolved.type_id.unwrap()).expect("validated opening type").parameters;
                            ui.label("Assigned type");
                            ui.label(format!("{} · defaults {:.3} × {:.3} m · sill {:.3} m",
                                resolved.type_name.unwrap_or_else(|| "Opening type".into()),
                                defaults.width, defaults.height, defaults.sill));
                            ui.end_row();
                            for (index, label, default) in [(1, "width", defaults.width), (2, "height", defaults.height)] {
                                ui.label(LABELS[index]);
                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.radio_value(&mut draft.dimension_overrides[index - 1], false, format!("Inherit {label}"));
                                        ui.radio_value(&mut draft.dimension_overrides[index - 1], true, format!("Override {label}"));
                                    });
                                    ui.add_enabled(draft.dimension_overrides[index - 1],
                                        egui::TextEdit::singleline(&mut draft.values[index]).char_limit(64).desired_width(170.0));
                                    let effective = if draft.dimension_overrides[index - 1] {
                                        crate::length_input::metres(&draft.values[index]).ok()
                                    } else { Some(default) };
                                    ui.label(effective.map_or_else(|| "Invalid value".into(), |v| format!("Effective {label}: {v:.3} m · default {default:.3} m")));
                                    if ui.button(format!("Reset {label} to type default")).clicked() {
                                        draft.dimension_overrides[index - 1] = false;
                                        draft.values[index] = default.to_string();
                                    }
                                });
                                ui.end_row();
                            }
                            if let Some(lite) = defaults.family.side_lite.as_ref() {
                                ui.label("Lite side");
                                ui.vertical(|ui| {
                                    for (value, label) in [(None, "Inherit lite side"), (Some(os_model::LiteSide::Start), "Lite at start"), (Some(os_model::LiteSide::End), "Lite at end")] {
                                        ui.radio_value(&mut draft.params.lite_side_override, value, label);
                                    }
                                    let effective = draft.params.lite_side_override.unwrap_or(lite.side);
                                    ui.label(format!("Effective lite: {effective:?} · type {:?}", lite.side));
                                    if ui.button("Reset lite to type default").clicked() {
                                        draft.params.lite_side_override = None;
                                    }
                                });
                                ui.end_row();
                            }
                            if resolved.kind == OpeningKind::Window {
                                ui.label("Pane position");
                                ui.vertical(|ui| {
                                    ui.radio_value(&mut draft.params.pane_position_override, None, "Inherit pane position");
                                    for (position, label) in [
                                        (WindowPanePosition::Center, "Center"),
                                        (WindowPanePosition::LeftFace, "Left face"),
                                        (WindowPanePosition::RightFace, "Right face"),
                                    ] {
                                        ui.radio_value(&mut draft.params.pane_position_override, Some(position), label);
                                    }
                                    let effective = draft.params.pane_position_override.unwrap_or(defaults.pane_position);
                                    ui.label(format!("Effective pane: {effective:?} · default {:?}", defaults.pane_position));
                                    if ui.button("Reset pane to type default").clicked() {
                                        draft.params.pane_position_override = None;
                                    }
                                });
                                ui.end_row();
                                ui.label("Sill mode");
                                ui.vertical(|ui| {
                                    ui.radio_value(&mut draft.override_sill, false, "Use type default");
                                    ui.radio_value(&mut draft.override_sill, true, "Override sill");
                                });
                                ui.end_row();
                                let default_sill = defaults.sill;
                                ui.label(LABELS[3]);
                                ui.add_enabled(draft.override_sill,
                                    egui::TextEdit::singleline(&mut draft.values[3]).char_limit(64).desired_width(170.0));
                                ui.end_row();
                                ui.label("Effective sill");
                                let effective = if draft.override_sill { crate::length_input::metres(&draft.values[3]).ok() } else { Some(default_sill) };
                                ui.label(effective.map_or_else(|| "Invalid value".into(), |v| format!("{v:.3} m (type default {default_sill:.3} m)")));
                                ui.end_row();
                                if ui.button("Reset sill to type default").clicked() {
                                    draft.override_sill = false;
                                    draft.values[3] = default_sill.to_string();
                                }
                                ui.end_row();
                            }
                            if let Some(type_id) = resolved.type_id
                                && ui.button("Edit shared type dimensions…").clicked() {
                                edit_type = Some(type_id);
                            }
                        }
                        Ok(resolved) => {
                            for (index, label) in LABELS.iter().enumerate().skip(1) {
                                ui.label(*label);
                                ui.add_enabled(index != 3 || resolved.kind == OpeningKind::Window,
                                    egui::TextEdit::singleline(&mut draft.values[index]).char_limit(64).desired_width(170.0));
                                ui.end_row();
                            }
                            if draft.editing && ui.button("Create reusable type from this opening…").clicked() {
                                make_type = true;
                            }
                        }
                        Err(error) => { ui.colored_label(theme::ERROR, error.to_string()); }
                    }
                    if draft.kind == OpeningKind::Door {
                        ui.end_row();
                        ui.label("Hinge");
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut draft.params.hinge, DoorHinge::Start, "Wall start");
                            ui.selectable_value(&mut draft.params.hinge, DoorHinge::End, "Wall end");
                        });
                        ui.end_row();
                        ui.label("Swing");
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut draft.params.swing, DoorSwing::Left, "Left of wall");
                            ui.selectable_value(&mut draft.params.swing, DoorSwing::Right, "Right of wall");
                        });
                        ui.end_row();
                    }
                });
                if draft.editing {
                    ui.group(|ui| {
                        let model = self.editor.document.model();
                        if let Some(rule) = model.opening_clearances.get(&draft.id).and_then(|lock| lock.alignment_rule()) {
                            ui.label(alignment_label(model, rule));
                            let mut release = draft.clearance_end.is_none();
                            if ui.checkbox(&mut release, "Unlock alignment").changed() {
                                draft.clearance_end = (!release).then_some(rule.clearance().end);
                            }
                            return;
                        }
                        if let Some(member) = model.opening_clearances.get(&draft.id).and_then(|lock| lock.gap_member()) {
                            ui.label(format!("EQ · {} equal clear gaps", member.count + 1));
                            let mut release = draft.clearance_end.is_none();
                            if ui.checkbox(&mut release, format!("Release equal spacing for {} opening(s)", member.count)).changed() {
                                draft.clearance_end = (!release).then_some(os_model::ClearanceEnd::EqualGaps(member));
                            }
                            return;
                        }
                        ui.label("Host-end clearance");
                        let previous = draft.clearance_end;
                        ui.horizontal_wrapped(|ui| {
                            ui.selectable_value(&mut draft.clearance_end, None, "Unlocked");
                            ui.selectable_value(&mut draft.clearance_end, Some(os_model::ClearanceEnd::Start), "Lock Start");
                            ui.selectable_value(&mut draft.clearance_end, Some(os_model::ClearanceEnd::End), "Lock End");
                            ui.selectable_value(&mut draft.clearance_end, Some(os_model::ClearanceEnd::Equal), "Keep centered");
                        });
                        if previous != draft.clearance_end
                            && let Some(end) = draft.clearance_end
                            && let Ok(parameters) = draft.parameters()
                            && let Ok(resolved) = self.editor.document.model().resolve_opening(&parameters)
                        {
                            draft.clearance_value = match end {
                                os_model::ClearanceEnd::Start => resolved.offset,
                                os_model::ClearanceEnd::End => host.length() - resolved.width - resolved.offset,
                                os_model::ClearanceEnd::Equal | os_model::ClearanceEnd::EqualGaps(_) | os_model::ClearanceEnd::AlignedTo(_) | os_model::ClearanceEnd::Align(_) => 0.,
                            }.to_string();
                        }
                        if draft.clearance_end == Some(os_model::ClearanceEnd::Equal) {
                            if let Ok(parameters) = draft.parameters()
                                && let Ok(resolved) = self.editor.document.model().resolve_opening(&parameters)
                                && let Ok(gap) = os_model::OpeningClearance::EQUAL.offset(host.length(), resolved.width)
                            {
                                ui.label(format!("EQ · {gap:.3} m clear at each wall end"));
                            }
                        } else if draft.clearance_end.is_some() {
                            ui.label("Centerline clearance (m)");
                            ui.add(egui::TextEdit::singleline(&mut draft.clearance_value).char_limit(64).desired_width(170.0));
                        }
                    });
                }
                ui.label("Keep at least 1 mm at wall ends, above the opening and between openings. Left/right are viewed along wall start → end. Reversing the wall reverses this frame.");
                match draft.preview(&self.editor, self.plans.active, self.selected) {
                    Ok(lines) if !lines.is_empty() => {
                        ui.label("Opening preview");
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(300.0, 110.0), egui::Sense::hover());
                        let mut min = Point2::new(f64::INFINITY, f64::INFINITY);
                        let mut max = Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
                        for p in lines.iter().flat_map(|line| [line.start, line.end]) {
                            min.x = min.x.min(p.x); min.y = min.y.min(p.y);
                            max.x = max.x.max(p.x); max.y = max.y.max(p.y);
                        }
                        let scale = (280.0 / (max.x-min.x).max(0.001)).min(90.0 / (max.y-min.y).max(0.001));
                        let screen = |p: Point2| rect.center() + egui::vec2(
                            ((p.x - (min.x+max.x)*0.5)*scale) as f32,
                            (-(p.y - (min.y+max.y)*0.5)*scale) as f32);
                        for line in lines {
                            ui.painter().line_segment([screen(line.start), screen(line.end)], egui::Stroke::new(2.0, theme::ACCENT));
                        }
                    }
                    Ok(_) => { ui.label("Opening is outside the current plan crop/range."); }
                    Err(error) => { ui.colored_label(theme::ERROR, error.to_string()); }
                }
            });
            if let Some(error) = &draft.error { ui.colored_label(theme::ERROR, error); }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Cancel opening").clicked() { close = true; }
                let apply = ui.button("Apply opening").clicked();
                let delete = draft.editing && ui.button("Delete opening").clicked();
                if (apply || delete) && !close && edit_type.is_none() && !make_type {
                    match draft.apply(&mut self.editor, self.plans.active, self.selected, delete) {
                        Ok(id) => {
                            close = true;
                            if let Some(opening) = self.editor.document.model().openings.get(&id)
                                && let Ok(resolved) = self.editor.document.model().resolve_opening(&opening.parameters)
                            {
                                self.remember_type(resolved.kind, resolved.type_id);
                            }
                            self.select(Some(id));
                            self.report(Ok(()), "Opening applied.");
                            ctx.request_repaint();
                        }
                        Err(error) => draft.error = Some(error.to_string()),
                    }
                }
            });
        });
        if let Some(id) = edit_type {
            self.begin_edit_opening_type(id);
        } else if make_type {
            self.begin_type_from_opening(draft.id);
        } else if !close {
            self.opening_draft = Some(draft);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paired_doors_plan_mesh_coordinates_preview_history_and_invalid_pose() {
        let mut e = Editor::new().unwrap();
        let level = *e.document.model().levels.keys().next().unwrap();
        let view = e.create_floor_plan("Pair plan", level).unwrap();
        let mut wp = default_wall(level);
        wp.path = os_model::WallPath::Straight {
            start: Point2::new(2., 3.),
            end: Point2::new(8., 11.),
        };
        let wall = os_model::Wall::new(os_walls::WALL_TYPE, wp);
        let host = wall.id();
        e.command("Host", Command::AddWall(wall)).unwrap();
        let new =
            OpeningDraft::begin(&e, Some(view), Some(host), Some(OpeningKind::Door), None).unwrap();
        let id = new.apply(&mut e, Some(view), Some(host), false).unwrap();
        let ty = e.document.model().openings[&id]
            .parameters
            .type_id()
            .unwrap();
        let mut parameters = e.document.model().opening_types[&ty].parameters.clone();
        parameters.family.door_leaves = os_model::DoorLeaves::Paired {
            active_fraction: 0.65,
        };
        parameters.family.frame_width = 0.04;
        parameters.family.side_lite = Some(os_model::SideLite {
            side: os_model::LiteSide::End,
            width_fraction: 0.2,
            mullion_width: 0.04,
            material: None,
        });
        e.command("Pair", Command::UpdateOpeningType { id: ty, parameters })
            .unwrap();
        let before = e.document.model().clone();
        let scene = e.scene.clone();
        let stats = e.document.history_stats();
        let mut draft = OpeningDraft::begin(&e, Some(view), Some(id), None, None).unwrap();
        draft.state_override = true;
        draft.state_value = "30".into();
        draft.inactive_state_value = "75".into();
        let lines = draft.preview(&e, Some(view), Some(id)).unwrap();
        assert_eq!(e.document.model(), &before);
        assert_eq!(e.scene, scene);
        let p = before
            .resolve_opening(&draft.parameters().unwrap())
            .unwrap();
        let wall = before.resolve_wall(host).unwrap().parameters;
        let context = e.native_plan_context(view).unwrap();
        let mut overhead_context = context;
        overhead_context.range.bottom = -0.4;
        overhead_context.range.cut = -0.2;
        let lite = p.family.bays(p.width).unwrap().unwrap().lite;
        let lite_points = [lite.0, lite.1].map(|station| {
            overhead_context
                .basis
                .world_to_plane(world(&wall, p.offset + station, pane_offset(&p, &wall)))
                .unwrap()
        });
        let overhead_lines = plan_symbol(id, &p, &wall, 0., overhead_context).unwrap();
        assert!(overhead_lines.iter().any(|line| {
            line.role == os_geometry::plan::PlanRole::Overhead
                && line.start.distance(lite_points[0]) < 1e-9
                && line.end.distance(lite_points[1]) < 1e-9
        }));
        let mesh = os_geometry::openings::component_mesh(&p, &wall, 0.).unwrap();
        for leaf in os_geometry::openings::door_pair(&p).unwrap().unwrap() {
            let ends = [0., 1.].map(|u| {
                let q = component_point(&leaf, &wall, u);
                world(&wall, q.x, q.y)
            });
            let projected = ends.map(|q| context.basis.world_to_plane(q).unwrap());
            assert!(
                lines.iter().any(|l| l.start.distance(projected[0]) < 1e-9
                    && l.end.distance(projected[1]) < 1e-9)
            );
            // Each leaf end's centerline is the midpoint of its two lower mesh corners.
            for end in ends {
                assert!(mesh.vertices.iter().filter(|v| v.z.abs() < 1e-9).any(|a| {
                    mesh.vertices.iter().filter(|v| v.z.abs() < 1e-9).any(|b| {
                        (a.x - b.x).hypot(a.y - b.y) > 1e-6
                            && Point2::new((a.x + b.x) / 2., (a.y + b.y) / 2.).distance(end) < 1e-9
                    })
                }));
            }
        }
        for invalid in ["NaN", "-1", "91"] {
            draft.inactive_state_value = invalid.into();
            assert!(draft.apply(&mut e, Some(view), Some(id), false).is_err());
            assert_eq!(e.document.model(), &before);
            assert_eq!(e.document.history_stats(), stats);
        }
        draft.inactive_state_value = "75".into();
        draft.apply(&mut e, Some(view), Some(id), false).unwrap();
        let after = e.document.model().clone();
        assert_eq!(after.openings[&id].header, before.openings[&id].header);
        assert_eq!(e.scene[&host], scene[&host]);
        assert_eq!(
            e.document.history_stats().undo_entries,
            stats.undo_entries + 1
        );
        e.undo().unwrap();
        assert_eq!(e.document.model(), &before);
        e.redo().unwrap();
        assert_eq!(e.document.model(), &after);
    }
    #[test]
    fn equal_gaps_single_member_properties_release_series_atomically() {
        let mut editor = Editor::new().unwrap();
        let level = *editor.document.model().levels.keys().next().unwrap();
        let view = Some(editor.create_floor_plan("Plan", level).unwrap());
        let mut parameters = default_wall(level);
        parameters.path = os_model::WallPath::Straight {
            start: Point2::default(),
            end: Point2::new(8., 0.),
        };
        let wall = os_model::Wall::new(os_walls::WALL_TYPE, parameters);
        let host = Some(wall.id());
        editor.command("Host", Command::AddWall(wall)).unwrap();
        let ids = [1., 3., 5.].map(|offset| {
            let mut new =
                OpeningDraft::begin(&editor, view, host, Some(OpeningKind::Door), None).unwrap();
            new.values[0] = offset.to_string();
            new.apply(&mut editor, view, host, false).unwrap()
        });
        let locks = editor
            .document
            .model()
            .equal_gap_locks(&ids.into(), os_model::GapExtent::WallEnds)
            .unwrap();
        editor
            .document
            .execute(
                "Space",
                locks
                    .into_iter()
                    .map(|(id, lock)| Command::SetOpeningClearance {
                        id,
                        clearance: Some(lock),
                    })
                    .collect(),
            )
            .unwrap();
        editor.regenerate().unwrap();
        let before = editor.document.model().clone();
        let mut edit = OpeningDraft::begin(&editor, view, Some(ids[1]), None, None).unwrap();
        edit.clearance_end = None;
        edit.preview(&editor, view, Some(ids[1])).unwrap();
        assert_eq!(editor.document.model(), &before);
        edit.apply(&mut editor, view, Some(ids[1]), false).unwrap();
        assert!(editor.document.model().opening_clearances.is_empty());
        assert_eq!(editor.document.model().openings, before.openings);
        assert!(editor.document.undo());
        assert_eq!(editor.document.model(), &before);
    }

    #[test]
    fn aligned_opening_properties_preserve_and_release_without_repositioning() {
        let mut editor = Editor::new().unwrap();
        let level = *editor.document.model().levels.keys().next().unwrap();
        let view = Some(editor.create_floor_plan("Plan", level).unwrap());
        let [reference, id] =
            [(OpeningKind::Door, 0.), (OpeningKind::Window, 4.)].map(|(kind, y)| {
                let mut parameters = default_wall(level);
                parameters.path = os_model::WallPath::Straight {
                    start: Point2::new(0., y),
                    end: Point2::new(8., y),
                };
                let wall = os_model::Wall::new(os_walls::WALL_TYPE, parameters);
                let host = Some(wall.id());
                editor.command("Host", Command::AddWall(wall)).unwrap();
                let new = OpeningDraft::begin(&editor, view, host, Some(kind), None).unwrap();
                new.apply(&mut editor, view, host, false).unwrap()
            });
        editor
            .command(
                "Align",
                Command::SetOpeningClearance {
                    id,
                    clearance: Some(os_model::OpeningClearance::aligned_to(reference)),
                },
            )
            .unwrap();
        let before = editor.document.model().clone();
        let mut edit = OpeningDraft::begin(&editor, view, Some(id), None, None).unwrap();
        edit.clearance_value = "unused".into();
        edit.values[0] = "disabled".into();
        edit.preview(&editor, view, Some(id)).unwrap();
        assert_eq!(
            edit.clearance().unwrap(),
            Some(before.opening_clearances[&id])
        );
        let mut release = OpeningDraft::begin(&editor, view, Some(id), None, None).unwrap();
        release.clearance_end = None;
        release.apply(&mut editor, view, Some(id), false).unwrap();
        assert_eq!(editor.document.model().openings, before.openings);
        assert!(editor.document.model().opening_clearances.is_empty());
        assert!(editor.document.undo());
        assert_eq!(editor.document.model(), &before);
    }

    #[test]
    fn equal_clearance_properties_preview_apply_and_unlock() {
        for kind in [OpeningKind::Door, OpeningKind::Window] {
            let mut editor = Editor::new().unwrap();
            let level = *editor.document.model().levels.keys().next().unwrap();
            let view = Some(editor.create_floor_plan("Plan", level).unwrap());
            let wall = os_model::Wall::new(os_walls::WALL_TYPE, default_wall(level));
            let host = Some(wall.id());
            editor.command("Host", Command::AddWall(wall)).unwrap();
            let new = OpeningDraft::begin(&editor, view, host, Some(kind), None).unwrap();
            let id = new.apply(&mut editor, view, host, false).unwrap();
            let before = editor.document.model().clone();
            let mut draft = OpeningDraft::begin(&editor, view, Some(id), None, None).unwrap();
            draft.clearance_end = Some(os_model::ClearanceEnd::Equal);
            draft.clearance_value = "unused".into();
            draft.values[0] = "unfinished offset".into();
            draft.preview(&editor, view, Some(id)).unwrap();
            assert_eq!(editor.document.model(), &before);
            draft.apply(&mut editor, view, Some(id), false).unwrap();
            let centered = editor.document.model().clone();
            let p = centered
                .resolve_opening(&centered.openings[&id].parameters)
                .unwrap();
            assert!(
                (p.offset * 2. + p.width - centered.walls[&p.host].parameters.length()).abs()
                    < 1e-9
            );
            assert_eq!(
                centered.opening_clearances[&id],
                os_model::OpeningClearance::EQUAL
            );
            let mut edit = OpeningDraft::begin(&editor, view, Some(id), None, None).unwrap();
            edit.clearance_end = None;
            edit.apply(&mut editor, view, Some(id), false).unwrap();
            assert_eq!(editor.document.model().openings, centered.openings);
            assert!(!editor.document.model().opening_clearances.contains_key(&id));
        }
    }

    #[test]
    fn opening_state_disposable_preview_atomic_apply_history_and_stale() {
        for (kind, operation, value) in [
            (OpeningKind::Door, os_model::WindowOperation::Fixed, "45"),
            (
                OpeningKind::Window,
                os_model::WindowOperation::Sliding,
                "0.5",
            ),
            (
                OpeningKind::Window,
                os_model::WindowOperation::Casement,
                "45",
            ),
        ] {
            let mut e = Editor::new().unwrap();
            let level = *e.document.model().levels.keys().next().unwrap();
            let view = e.create_floor_plan("Plan", level).unwrap();
            let wall = os_model::Wall::new(os_walls::WALL_TYPE, default_wall(level));
            let host = wall.id();
            e.command("Host", Command::AddWall(wall)).unwrap();
            let new = OpeningDraft::begin(&e, Some(view), Some(host), Some(kind), None).unwrap();
            let id = new.apply(&mut e, Some(view), Some(host), false).unwrap();
            if kind == OpeningKind::Window {
                let ty = e.document.model().openings[&id]
                    .parameters
                    .type_id()
                    .unwrap();
                let mut parameters = e.document.model().opening_types[&ty].parameters.clone();
                parameters.window_operation = operation;
                e.command(
                    "Operation",
                    Command::UpdateOpeningType { id: ty, parameters },
                )
                .unwrap();
            }
            let before = e.document.model().clone();
            let scene = e.scene.clone();
            let stats = e.document.history_stats();
            let revision = e.document.revision();
            let mut draft = OpeningDraft::begin(&e, Some(view), Some(id), None, None).unwrap();
            let closed = draft.preview(&e, Some(view), Some(id)).unwrap();
            draft.state_override = true;
            for invalid in ["NaN", "inf", "-1", "91"] {
                draft.state_value = invalid.into();
                assert!(draft.apply(&mut e, Some(view), Some(id), false).is_err());
                assert_eq!(e.document.model(), &before);
                assert_eq!(e.scene, scene);
                assert_eq!(e.document.history_stats(), stats);
                assert_eq!(e.document.revision(), revision);
            }
            draft.state_value = value.into();
            let preview = draft.preview(&e, Some(view), Some(id)).unwrap();
            assert_ne!(preview, closed);
            assert_eq!(
                preview.iter().map(|l| l.feature).collect::<Vec<_>>(),
                closed.iter().map(|l| l.feature).collect::<Vec<_>>()
            );
            assert_eq!(e.document.model(), &before);
            assert_eq!(e.scene, scene);
            drop(draft);
            let mut draft = OpeningDraft::begin(&e, Some(view), Some(id), None, None).unwrap();
            draft.state_override = true;
            draft.state_value = value.into();
            draft.apply(&mut e, Some(view), Some(id), false).unwrap();
            let after = e.document.model().clone();
            assert_eq!(after.openings[&id].header, before.openings[&id].header);
            assert_eq!(after.opening_types, before.opening_types);
            assert_eq!(e.scene[&host], scene[&host]);
            assert_ne!(e.scene[&id], scene[&id]);
            assert_eq!(
                e.document.history_stats().undo_entries,
                stats.undo_entries + 1
            );
            let old_host = os_geometry::walls::NativeWall::from_model(&before, host).unwrap();
            let new_host = os_geometry::walls::NativeWall::from_model(&after, host).unwrap();
            assert_eq!(
                old_host.layer_quantities().unwrap(),
                new_host.layer_quantities().unwrap()
            );
            assert!(draft.apply(&mut e, Some(view), Some(id), false).is_err());
            e.undo().unwrap();
            assert_eq!(e.document.model(), &before);
            assert_eq!(e.scene, scene);
            e.redo().unwrap();
            assert_eq!(e.document.model(), &after);
            let stale = OpeningDraft::begin(&e, Some(view), Some(id), None, None).unwrap();
            e.document = Document::from_model(after.clone()).unwrap();
            assert!(!stale.current(&e, Some(view), Some(id)));
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("state.osb");
            e.save(&path).unwrap();
            let mut reopened = Editor::new().unwrap();
            reopened.open(&path).unwrap();
            assert_eq!(reopened.scene, e.scene);
        }
    }

    #[test]
    fn orientation_edit_preview_apply_invalid_cancel_stale_and_undo_redo() {
        let mut e = Editor::new().unwrap();
        let level = *e.document.model().levels.keys().next().unwrap();
        let view = e.create_floor_plan("Plan", level).unwrap();
        let wall = os_model::Wall::new(os_walls::WALL_TYPE, default_wall(level));
        let host = wall.id();
        e.command("Wall", Command::AddWall(wall)).unwrap();
        let draft =
            OpeningDraft::begin(&e, Some(view), Some(host), Some(OpeningKind::Door), None).unwrap();
        assert_eq!(
            (draft.params.hinge, draft.params.swing),
            (DoorHinge::Start, DoorSwing::Left)
        );
        let id = draft.apply(&mut e, Some(view), Some(host), false).unwrap();
        let initial = e.document.model().clone();
        let history = e.document.history_stats();
        let scene = e.scene.clone();
        let mut edit = OpeningDraft::begin(&e, Some(view), Some(id), None, None).unwrap();
        let baseline = edit.preview(&e, Some(view), Some(id)).unwrap();
        edit.params.hinge = DoorHinge::End;
        edit.params.swing = DoorSwing::Right;
        let changed = edit.preview(&e, Some(view), Some(id)).unwrap();
        assert_ne!(baseline, changed);
        assert_eq!(e.document.model(), &initial);
        assert_eq!(e.document.history_stats(), history);
        assert_eq!(e.scene, scene);
        drop(edit); // Cancel drops the draft; no command or history entry.
        let mut edit = OpeningDraft::begin(&e, Some(view), Some(id), None, None).unwrap();
        assert_eq!(edit.preview(&e, Some(view), Some(id)).unwrap(), baseline);
        edit.params.hinge = DoorHinge::End;
        edit.params.swing = DoorSwing::Right;
        edit.values[0] = "NaN".into();
        assert!(edit.preview(&e, Some(view), Some(id)).is_err());
        assert!(edit.apply(&mut e, Some(view), Some(id), false).is_err());
        assert_eq!(e.document.model(), &initial);
        assert_eq!(e.document.history_stats(), history);
        edit.values[0] = initial.openings[&id].parameters.offset.to_string();
        assert!(edit.preview(&e, None, Some(id)).is_err());
        assert!(edit.preview(&e, Some(view), Some(host)).is_err());
        edit.apply(&mut e, Some(view), Some(id), false).unwrap();
        assert_eq!(
            e.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        let applied = e.document.model().clone();
        let applied_scene = e.scene.clone();
        assert_eq!(
            (
                applied.openings[&id].parameters.hinge,
                applied.openings[&id].parameters.swing
            ),
            (DoorHinge::End, DoorSwing::Right)
        );
        assert_eq!(applied.opening_types, initial.opening_types);
        assert!(edit.preview(&e, Some(view), Some(id)).is_err());
        e.undo().unwrap();
        assert_eq!(e.document.model(), &initial);
        assert_eq!(e.scene, scene);
        e.redo().unwrap();
        assert_eq!(e.document.model(), &applied);
        assert_eq!(e.scene, applied_scene);
    }

    #[test]
    fn exact_drafts_reject_invalid_stale_selection_view_document_and_provider() {
        let mut e = Editor::new().unwrap();
        let level = *e.document.model().levels.keys().next().unwrap();
        let view = e.create_floor_plan("Plan", level).unwrap();
        let wall = os_model::Wall::new(os_walls::WALL_TYPE, default_wall(level));
        let id = wall.id();
        e.command("Wall", Command::AddWall(wall)).unwrap();
        assert!(OpeningDraft::begin(&e, None, Some(id), Some(OpeningKind::Door), None).is_err());
        let mut draft =
            OpeningDraft::begin(&e, Some(view), Some(id), Some(OpeningKind::Door), None).unwrap();
        assert!((draft.params.offset - 2.05).abs() < 1e-12);
        let before = e.document.model().clone();
        let stats = e.document.history_stats();
        for invalid in ["NaN", "inf", "-1", "6"] {
            draft.values[0] = invalid.into();
            assert!(draft.apply(&mut e, Some(view), Some(id), false).is_err());
            assert_eq!(e.document.model(), &before);
            assert_eq!(e.document.history_stats(), stats);
        }
        draft.values[0] = "0.5".into();
        assert!(draft.apply(&mut e, None, Some(id), false).is_err());
        assert!(draft.apply(&mut e, Some(view), None, false).is_err());
        let opening = draft.apply(&mut e, Some(view), Some(id), false).unwrap();
        assert!(draft.apply(&mut e, Some(view), Some(id), false).is_err());
        let created = e.document.model().clone();
        let mut edit = OpeningDraft::begin(&e, Some(view), Some(opening), None, None).unwrap();
        edit.values[0] = "0.75".into();
        edit.apply(&mut e, Some(view), Some(opening), false)
            .unwrap();
        assert_eq!(
            e.document.model().openings[&opening].header,
            created.openings[&opening].header
        );
        e.undo().unwrap();
        assert_eq!(e.document.model(), &created);
        assert!(
            edit.apply(&mut e, Some(view), Some(opening), false)
                .is_err()
        );
        let stale = OpeningDraft::begin(&e, Some(view), Some(opening), None, None).unwrap();
        e.document = Document::from_model(created).unwrap();
        assert!(!stale.current(&e, Some(view), Some(opening)));
        let mut stale = OpeningDraft::begin(&e, Some(view), Some(opening), None, None).unwrap();
        stale.activation = Some(Id::new());
        assert!(!stale.current(&e, Some(view), Some(opening)));
    }
}
