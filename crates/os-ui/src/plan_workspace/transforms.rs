//! Single-wall edits. All preview geometry belongs to a disposable candidate.
use super::*;
use crate::plan_gesture::WallGesture;
use os_core::ensure;
use os_model::{DoorSwing, Model, WindowPanePosition};
mod assembly;
mod corner;
#[path = "transforms/fillet_rooms.rs"]
pub(super) mod room_checks;
mod split;
mod trim_multiple;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Rotate,
    Mirror,
    Align,
    Split,
    Corner,
    Fillet,
    TrimMultiple,
    TrimAndJoin,
    MatchWallType,
    MatchOpeningType,
}

impl Mode {
    pub(super) fn is_wall_batch(self) -> bool {
        matches!(
            self,
            Self::TrimMultiple | Self::TrimAndJoin | Self::MatchWallType | Self::MatchOpeningType
        )
    }

    fn picks_two_walls(self) -> bool {
        matches!(self, Self::Corner | Self::Fillet)
    }
}

pub(super) struct Draft {
    context: PlanContext,
    id: Id,
    drawing: Id,
    providers: Vec<(String, Id)>,
    adapter: Option<WallGesture>,
    activation: Option<Id>,
    original: Model,
    align_targets: Vec<os_render::plan::PlanItem>,
    pub mode: Mode,
    pub degrees: String,
    pub exact_length: String,
    pub axis: Option<Point2>,
    pressed: bool,
    corner_press: Option<Id>,
    multiple: trim_multiple::Batch,
    split_id: Id,
    split_join_id: Id,
    assembly: Option<super::wall_set_move::Draft>,
    ids: BTreeSet<Id>,
}

pub(super) struct Candidate {
    pub model: Model,
    pub commands: Vec<Command>,
}

impl Draft {
    pub fn begin(app: &DesktopApp, mode: Mode) -> Result<Self> {
        if mode.picks_two_walls() || mode.is_wall_batch() {
            return Self::begin_corner(app, mode);
        }
        if matches!(mode, Mode::Rotate | Mode::Mirror)
            && (app.selected_ids.len() > 1
                || app.selected.is_some_and(|id| {
                    app.editor
                        .document
                        .model()
                        .walls
                        .get(&id)
                        .is_some_and(|wall| !wall.parameters.path.is_straight())
                }))
        {
            return Self::begin_assembly(app, mode);
        }
        ensure(
            app.selected_ids.len() == 1,
            "Select exactly one native wall",
        )?;
        let id = app
            .selected
            .ok_or_else(|| Error::Invalid("Select a wall".into()))?;
        let view = app
            .plans
            .active
            .ok_or_else(|| Error::Invalid("Open a floor plan".into()))?;
        let context = app.editor.native_plan_context(view)?;
        let drawing = app
            .plans
            .drawing
            .as_ref()
            .ok_or_else(|| Error::Invalid("Wait for the plan drawing".into()))?;
        let model = app.editor.document.model();
        ensure(
            model.group_instance_for_member(id).is_none(),
            "Grouped walls are locked; use Duplicate group or Ungroup",
        )?;
        let wall = model
            .walls
            .get(&id)
            .ok_or_else(|| Error::Invalid("Select a native wall".into()))?;
        ensure(
            wall.parameters.path.is_straight() || mode == Mode::Split,
            "Align requires a straight wall",
        )?;
        ensure(
            wall.header.type_id == os_walls::WALL_TYPE,
            "Select a native wall",
        )?;
        ensure(
            context.show_walls && drawing.items(context)?.iter().any(|i| i.entity == id),
            "Selected wall is hidden or outside the crop",
        )?;
        ensure(
            mode == Mode::Split
                || !model
                    .wall_joins
                    .values()
                    .any(|j| j.parameters.members().contains(&id)),
            "Wall transforms are unavailable for joined walls",
        )?;
        // Split preserves world geometry and explicitly remaps references. Rigid
        // transforms still require an annotation relocation policy.
        ensure(
            mode == Mode::Split
                || (!model.dimensions.values().any(|d| {
                    d.parameters.references().any(|r| match r {
                        DimensionReference::ElevationWall { wall, .. }
                        | DimensionReference::SectionWall { wall, .. } => wall == id,
                        DimensionReference::ElevationOpening { opening, .. }
                        | DimensionReference::SectionOpening { opening, .. } => model
                            .openings
                            .get(&opening)
                            .is_some_and(|o| o.parameters.host == id),
                        os_model::DimensionReference::WallEndpoint { wall, .. }
                        | os_model::DimensionReference::WallFace { wall, .. } => wall == id,
                        os_model::DimensionReference::OpeningJamb { opening, .. } => model
                            .openings
                            .get(&opening)
                            .is_some_and(|o| o.parameters.host == id),
                    })
                }) && !model.opening_tags.values().any(|t| {
                    model
                        .openings
                        .get(&t.parameters.opening)
                        .is_some_and(|o| o.parameters.host == id)
                })),
            "Wall transforms are unavailable for walls with attached dimensions or opening tags",
        )?;
        #[cfg(feature = "external-plugins")]
        let installed = app.editor.host.worker_supported(os_walls::PLUGIN_ID);
        #[cfg(not(feature = "external-plugins"))]
        let installed = false;
        ensure(
            !app.editor.plugin_work_pending(),
            "Finish or cancel the pending plugin command",
        )?;
        Self::provider_compatible(model, id, mode, installed, 1)?;
        let adapter =
            if !wall.parameters.path.is_straight() {
                ensure(
                    model.is_native_floor_plan(view)
                        && app.editor.host.manifests().any(|m| {
                            m.id == os_walls::PLUGIN_ID && m.entrypoint == "builtin:os-walls"
                        }),
                    "Circular splits require a floor plan and the bundled Wall provider",
                )?;
                None
            } else {
                #[cfg(feature = "external-plugins")]
                if installed {
                    Some(WallGesture::begin_edit_installed(
                        &app.editor,
                        view,
                        id,
                        WallEdit::Move,
                    )?)
                } else {
                    Some(WallGesture::begin_edit(
                        &app.editor,
                        view,
                        id,
                        WallEdit::Move,
                    )?)
                }
                #[cfg(not(feature = "external-plugins"))]
                Some(WallGesture::begin_edit(
                    &app.editor,
                    view,
                    id,
                    WallEdit::Move,
                )?)
            };
        Ok(Self {
            context,
            id,
            drawing: drawing.identity(),
            providers: plan_provider_signature(&app.editor),
            adapter,
            activation: app.editor.host.activation_id(os_walls::PLUGIN_ID),
            original: model.clone(),
            // Snapshot only visible footprints; current() invalidates this snapshot
            // whenever the drawing, document, view, or provider changes.
            align_targets: if matches!(mode, Mode::Align | Mode::Split) {
                drawing.items(context)?.to_vec()
            } else {
                Vec::new()
            },
            mode,
            degrees: String::new(),
            exact_length: String::new(),
            axis: None,
            pressed: false,
            corner_press: None,
            multiple: Default::default(),
            split_id: Id::new(),
            split_join_id: Id::new(),
            assembly: None,
            ids: app.selected_ids.clone(),
        })
    }

    fn provider_compatible(
        model: &Model,
        id: Id,
        mode: Mode,
        installed: bool,
        count: usize,
    ) -> Result<()> {
        ensure(
            !installed || count == 1,
            "Wall assembly transforms require atomic native support; the installed Wall provider cannot submit this batch",
        )?;
        ensure(
            !(installed && mode == Mode::Split),
            "Split requires the native Wall provider for an atomic transaction",
        )?;
        ensure(
            !installed
                || mode != Mode::Mirror
                || (!model.wall_type_assignments.contains_key(&id)
                    && assembly::reflected_face_locks(model, id).next().is_none()
                    && !model
                        .openings
                        .values()
                        .filter(|o| o.parameters.host == id)
                        .any(|o| {
                            model.resolve_opening(&o.parameters).is_ok_and(|r| {
                                r.kind == OpeningKind::Door
                                    || r.pane_position != WindowPanePosition::Center
                            })
                        })),
            "Use the native Wall provider to mirror door swings, panes, wall layers or face locks in one edit",
        )
    }

    pub fn current(&self, app: &DesktopApp) -> bool {
        if let Some(assembly) = &self.assembly {
            return assembly.current(app);
        }
        self.adapter
            .as_ref()
            .is_none_or(|adapter| adapter.current(&app.editor, app.plans.active))
            && app.plans.active == Some(self.context.view_id)
            && app.editor.native_plan_context(self.context.view_id).ok() == Some(self.context)
            && app.editor.host.activation_id(os_walls::PLUGIN_ID) == self.activation
            && app.plans.active_sheet.is_none()
            && app.selected_ids == self.ids
            && app.selected == self.ids.contains(&self.id).then_some(self.id)
            && app.editor.document.session_id() == self.context.session_id
            && app.editor.document.revision() == self.context.model_revision
            && plan_provider_signature(&app.editor) == self.providers
            && !app.editor.plugin_work_pending()
            && app
                .plans
                .drawing
                .as_ref()
                .is_some_and(|d| d.identity() == self.drawing && d.items(self.context).is_ok())
    }

    pub fn candidate(&self, point: Point2) -> Result<Candidate> {
        ensure(
            !self.mode.is_wall_batch(),
            "Use Apply to commit staged source walls",
        )?;
        ensure(point.is_finite(), "Invalid transform point")?;
        if self.assembly.is_some() {
            return self.assembly_candidate(point);
        }
        if self.mode.picks_two_walls() {
            return self.corner_candidate(point);
        }
        if self.mode == Mode::Split {
            return self.split_candidate(point);
        }
        let original = &self.original.walls[&self.id].parameters;
        let mut wall = original.clone();
        let world = self.context.basis.plane_to_world(point)?;
        match self.mode {
            Mode::MatchOpeningType
            | Mode::MatchWallType
            | Mode::TrimAndJoin
            | Mode::TrimMultiple
            | Mode::Corner
            | Mode::Fillet
            | Mode::Split => {
                unreachable!("split uses a compound candidate")
            }
            Mode::Align => {
                ensure(
                    self.context.show_walls && point_in_plan_crop(self.context, point),
                    "Choose a reference wall inside the plan crop",
                )?;
                let reference = self
                    .align_targets
                    .iter()
                    .rev()
                    .filter(|item| item.entity != self.id && item.footprint.contains(point))
                    .find_map(|item| {
                        self.original.walls.get(&item.entity).filter(|target| {
                            target.header.type_id == os_walls::WALL_TYPE
                                && target.parameters.path.is_straight()
                                && target.parameters.level == original.level
                        })
                    })
                    .ok_or_else(|| {
                        Error::Invalid(
                            "Choose a visible straight reference wall on the same level".into(),
                        )
                    })?;
                let shift = alignment_shift(
                    original.start(),
                    original.end(),
                    reference.parameters.start(),
                    reference.parameters.end(),
                )?;
                *wall.path.straight_start_mut()? =
                    Point2::new(original.start().x + shift.x, original.start().y + shift.y);
                *wall.path.straight_end_mut()? =
                    Point2::new(original.end().x + shift.x, original.end().y + shift.y);
                ensure(wall != *original, "Wall is already aligned")?;
            }
            Mode::Rotate => {
                let center = Point2::new(
                    original.start().x + (original.end().x - original.start().x) * 0.5,
                    original.start().y + (original.end().y - original.start().y) * 0.5,
                );
                let angle = if self.degrees.trim().is_empty() {
                    ensure(
                        world.distance(center) > 1e-6,
                        "Choose an angle away from the midpoint",
                    )?;
                    (world.y - center.y).atan2(world.x - center.x)
                        - (original.end().y - original.start().y)
                            .atan2(original.end().x - original.start().x)
                } else {
                    let degrees = self
                        .degrees
                        .trim()
                        .parse::<f64>()
                        .map_err(|_| Error::Invalid("Angle needs a number".into()))?;
                    ensure(degrees.is_finite(), "Angle must be finite")?;
                    (degrees % 360.0).to_radians()
                };
                let (s, c) = angle.sin_cos();
                let rotate = |p: Point2| {
                    Point2::new(
                        center.x + c * (p.x - center.x) - s * (p.y - center.y),
                        center.y + s * (p.x - center.x) + c * (p.y - center.y),
                    )
                };
                *wall.path.straight_start_mut()? = rotate(original.start());
                *wall.path.straight_end_mut()? = rotate(original.end());
            }
            Mode::Mirror => {
                let a =
                    self.context.basis.plane_to_world(self.axis.ok_or_else(|| {
                        Error::Invalid("Click the first mirror axis point".into())
                    })?)?;
                let length = a.distance(world);
                ensure(
                    length.is_finite() && length > 1e-6,
                    "Mirror axis must have two distinct points",
                )?;
                let (x, y) = ((world.x - a.x) / length, (world.y - a.y) / length);
                let reflect = |p: Point2| {
                    let (dx, dy) = (p.x - a.x, p.y - a.y);
                    let projection = dx * x + dy * y;
                    Point2::new(
                        a.x + 2.0 * projection * x - dx,
                        a.y + 2.0 * projection * y - dy,
                    )
                };
                *wall.path.straight_start_mut()? = reflect(original.start());
                *wall.path.straight_end_mut()? = reflect(original.end());
            }
        }
        wall.validate()?;
        let mut commands = vec![Command::UpdateWall {
            id: self.id,
            parameters: wall,
        }];
        if self.mode == Mode::Mirror {
            assembly::mirror_dependents(&self.original, self.id, &mut commands)?;
        }
        // Use precisely the document transaction validator on an isolated model.
        let mut candidate = Document::from_model(self.original.clone())?;
        candidate.execute("Validate wall transform", commands.clone())?;
        Ok(Candidate {
            model: candidate.model().clone(),
            commands,
        })
    }

    fn label(&self) -> &'static str {
        match self.mode {
            Mode::Rotate => "Rotate wall",
            Mode::Mirror => "Mirror wall",
            Mode::Align => "Align wall",
            Mode::Split => "Split wall",
            Mode::Corner => "Trim/Extend to Corner",
            Mode::Fillet => "Fillet",
            Mode::TrimMultiple => "Trim/Extend Multiple",
            Mode::TrimAndJoin => "Trim/Extend and Join",
            Mode::MatchOpeningType => "Match Opening Type",
            Mode::MatchWallType => "Match Wall Type",
        }
    }

    pub fn commit(&self, app: &mut DesktopApp, point: Point2) -> Result<()> {
        ensure(self.current(app), "Wall transform is stale")?;
        let candidate = self.candidate(point)?;
        if candidate.model == self.original {
            return Ok(());
        }
        if self.assembly.is_some() {
            return self.commit_assembly(app, candidate);
        }

        #[cfg(feature = "external-plugins")]
        if let Some(adapter) = self
            .adapter
            .as_ref()
            .filter(|adapter| adapter.is_installed())
        {
            Self::provider_compatible(&self.original, self.id, self.mode, true, 1)?;
            let parameters = candidate.model.walls[&self.id].parameters.clone();
            let (draft, context, view) =
                adapter.installed_parameters(&app.editor, app.plans.active, parameters)?;
            return app.submit_installed_wall(draft, context, view);
        }
        if matches!(self.mode, Mode::Split | Mode::Corner | Mode::Fillet) {
            self.commit_native(app, candidate.commands)
        } else if candidate.commands.len() == 1 {
            app.editor.wall_command(
                self.label(),
                os_plugin_api::Request::EditWall {
                    id: self.id,
                    parameters: candidate.model.walls[&self.id].parameters.clone(),
                },
            )
        } else {
            app.editor
                .document
                .execute(self.label(), candidate.commands)?;
            app.editor.regenerate()
        }
    }

    fn preflight_native(
        &self,
        app: &DesktopApp,
        commands: &[Command],
    ) -> Result<(Editor, PlanDrawing)> {
        let mut staged = Editor::new()?;
        staged.document = Document::from_model(self.original.clone())?;
        staged.scene = app.editor.scene.clone();
        staged.pending_geometry = app.editor.pending_geometry.clone();
        staged.document.execute(self.label(), commands.to_vec())?;
        if matches!(self.mode, Mode::TrimMultiple | Mode::TrimAndJoin) {
            room_checks::validate_trim(&self.original, staged.document.model(), commands)?;
        }
        staged.regenerate()?;
        let drawing = if matches!(
            self.mode,
            Mode::TrimAndJoin | Mode::MatchWallType | Mode::MatchOpeningType
        ) {
            // The canvas uses the frozen live context to read this disposable plan.
            let mut snapshot = staged.plan_snapshot(self.context.view_id)?;
            snapshot.context = self.context;
            snapshot.derive()?
        } else {
            staged.native_drawing(self.context.view_id)?
        };
        Ok((staged, drawing))
    }

    fn commit_native(&self, app: &mut DesktopApp, commands: Vec<Command>) -> Result<()> {
        ensure(self.current(app), "Wall transform is stale")?;
        let (staged, _) = self.preflight_native(app, &commands)?;
        app.editor.document.execute(self.label(), commands)?;
        app.editor.scene = staged.scene;
        app.editor.pending_geometry = staged.pending_geometry;
        Ok(())
    }

    fn paint(
        &self,
        candidate: &Candidate,
        painter: &egui::Painter,
        camera: PlanCamera,
        rect: egui::Rect,
    ) -> Result<()> {
        if self.mode.picks_two_walls() {
            for command in &candidate.commands {
                if let Command::UpdateWall { id, .. } = command {
                    self.paint_wall(candidate, painter, camera, rect, *id)?;
                } else if let Command::AddWall(wall) = command {
                    self.paint_wall(candidate, painter, camera, rect, wall.id())?;
                }
            }
            return Ok(());
        }
        if self.assembly.is_some() {
            for &id in &self.ids {
                self.paint_wall(candidate, painter, camera, rect, id)?;
            }
            return Ok(());
        }
        self.paint_wall(candidate, painter, camera, rect, self.id)?;
        if self.mode == Mode::Split {
            self.paint_wall(candidate, painter, camera, rect, self.split_id)?;
        }
        Ok(())
    }

    fn paint_wall(
        &self,
        candidate: &Candidate,
        painter: &egui::Painter,
        camera: PlanCamera,
        rect: egui::Rect,
        id: Id,
    ) -> Result<()> {
        let mut model = std::borrow::Cow::Borrowed(&candidate.model);
        let plan_phase = || -> Result<_> {
            let settings = candidate.model.views[&self.context.view_id]
                .parameters
                .plan
                .ok_or_else(|| Error::Invalid("Wall preview plan settings are missing".into()))?;
            let phase = settings
                .target_phase
                .or_else(|| candidate.model.latest_phase())
                .ok_or_else(|| Error::Invalid("Wall preview plan phase is missing".into()))?;
            Ok((settings, phase))
        };
        let mut visibility = if self.mode.picks_two_walls() {
            let (settings, phase) = plan_phase()?;
            for (join_id, join) in &candidate.model.wall_joins {
                let members = join.parameters.members();
                if members.contains(&id) {
                    for member in members {
                        let status = candidate.model.phase_status(member, phase)?;
                        let retained = settings.phase_filter.includes(status)
                            || (crate::plan::plan_retains_existing_join_support(
                                settings.phase_filter,
                            ) && status == os_model::PhaseStatus::Existing);
                        if !retained {
                            model.to_mut().wall_joins.remove(join_id);
                            break;
                        }
                    }
                }
            }
            Some((settings, phase))
        } else {
            None
        };
        let mut native = os_geometry::walls::NativeWall::from_model(&model, id)?;
        if visibility.is_none() && native.has_overlapping_opening_stations() {
            visibility = Some(plan_phase()?);
        }
        use os_model::PhaseStatus::{Existing, New, Temporary};
        let host_status = visibility
            .map(|(_, phase)| model.phase_status(id, phase))
            .transpose()?;
        if visibility.is_some() {
            native.openings.clear();
        }
        let mut lines = Vec::new();
        for opening in model.openings.values().filter(|o| o.parameters.host == id) {
            let resolved = model.resolve_opening(&opening.parameters)?;
            if let (Some((settings, phase)), Some(host_status)) = (visibility, host_status) {
                let status = model.phase_status(opening.id(), phase)?;
                if matches!(host_status, Existing | New | Temporary)
                    && matches!(status, Existing | New | Temporary)
                {
                    native.openings.push(resolved.clone());
                }
                if !settings.phase_filter.includes(status)
                    || !crate::plan::plan_opening_host_visible(
                        settings.phase_filter,
                        status,
                        host_status,
                    )
                    || !settings.visibility.shows_opening(resolved.kind)
                    || model
                        .plan_hidden_openings
                        .get(&self.context.view_id)
                        .is_some_and(|hidden| hidden.contains(&opening.id()))
                {
                    continue;
                }
            }
            lines.extend(
                crate::opening_tools::plan_symbol(
                    opening.id(),
                    &resolved,
                    &native.parameters,
                    native.elevation,
                    self.context,
                )?
                .into_iter()
                .map(|l| (l.start, l.end)),
            );
        }
        let mut drawing = wall_preview_drawing(&native, self.context)?;
        if self.mode.picks_two_walls() {
            let seams = native
                .seams()
                .into_iter()
                .map(|(a, b)| {
                    Ok((
                        self.context.basis.world_to_plane(a)?,
                        self.context.basis.world_to_plane(b)?,
                    ))
                })
                .collect::<Result<Vec<_>>>()?;
            drawing = drawing.without_wall_seams(&BTreeMap::from([(id, seams)]))?;
        }
        let outlines = drawing
            .items(self.context)?
            .iter()
            .flat_map(|item| item.outline());
        for (a, b) in outlines.chain(lines) {
            paint_line(painter, camera, rect, self.context, a, b)?;
        }
        Ok(())
    }
}

#[test]
fn wall_split_installed_provider_requires_native_atomic_batch() {
    let model = Model::new("Provider guard");
    assert!(Draft::provider_compatible(&model, Id::new(), Mode::Split, true, 1).is_err());
    assert!(Draft::provider_compatible(&model, Id::new(), Mode::Split, false, 1).is_ok());
}

#[test]
fn opening_alignment_mirror_installed_wall_cannot_drop_companion_face_edits() {
    use os_model::{AlignmentTarget, OpeningAlignment, OpeningAnchor};
    let mut model = Model::new("Mirror guard");
    let reference = Id::new();
    let id = Id::new();
    for target in [
        AlignmentTarget::LeftFace,
        AlignmentTarget::RightFace,
        AlignmentTarget::WallAxis,
    ] {
        let lock = OpeningAlignment {
            anchor: OpeningAnchor::Start,
            reference,
            target,
        };
        model.opening_clearances.insert(id, lock.clearance());
        assert_eq!(
            Draft::provider_compatible(&model, reference, Mode::Mirror, true, 1).is_ok(),
            target == AlignmentTarget::WallAxis
        );
        assert!(Draft::provider_compatible(&model, reference, Mode::Mirror, false, 1).is_ok());
        assert!(Draft::provider_compatible(&model, reference, Mode::Rotate, true, 1).is_ok());
    }
}

#[test]
fn wall_assembly_transform_installed_provider_requires_atomic_batch() {
    let model = Model::new("Provider guard");
    for mode in [Mode::Rotate, Mode::Mirror] {
        for count in [2, 64] {
            let error =
                Draft::provider_compatible(&model, Id::new(), mode, true, count).unwrap_err();
            assert!(
                error
                    .to_string()
                    .contains("installed Wall provider cannot submit this batch")
            );
            assert!(Draft::provider_compatible(&model, Id::new(), mode, false, count).is_ok());
        }
        assert!(
            Draft::provider_compatible(&model, Id::new(), mode, true, 1).is_ok(),
            "compatible single-wall installed transforms keep their existing path"
        );
    }
}

/// Treat axes within 1e-8 radians as parallel (including antiparallel).
/// Keep the source direction and axial position; ignore the reference length.
fn alignment_shift(a: Point2, b: Point2, c: Point2, d: Point2) -> Result<Point2> {
    ensure(
        [a, b, c, d].iter().all(|p| p.is_finite()),
        "Invalid wall centerline",
    )?;
    let source_length = a.distance(b);
    let target_length = c.distance(d);
    ensure(
        source_length.is_finite()
            && target_length.is_finite()
            && source_length > 1e-6
            && target_length > 1e-6,
        "Invalid wall centerline",
    )?;
    let (ux, uy) = ((b.x - a.x) / source_length, (b.y - a.y) / source_length);
    let (vx, vy) = ((d.x - c.x) / target_length, (d.y - c.y) / target_length);
    ensure(
        (ux * vy - uy * vx).abs() <= 1e-8,
        "Align requires parallel walls",
    )?;
    // Subtract nearby coordinates before forming the midpoint difference.
    let dx = (c.x - a.x) - (b.x - a.x) * 0.5;
    let dy = (c.y - a.y) - (b.y - a.y) * 0.5;
    let distance = (-vy * dx + vx * dy) / (ux * vx + uy * vy);
    ensure(
        distance.is_finite() && distance.abs() > 1e-6,
        "Wall is already aligned",
    )?;
    Ok(Point2::new(-uy * distance, ux * distance))
}

#[test]
fn wall_align_geometry_parallel_tolerance_and_perpendicular_translation() {
    let a = Point2::new(10.0, 20.0);
    let b = Point2::new(14.0, 23.0);
    let c = Point2::new(7.0, 24.0);
    let d = Point2::new(15.0, 30.0);
    for (c, d) in [(c, d), (d, c)] {
        let shift = alignment_shift(a, b, c, d).unwrap();
        assert!(shift.distance(Point2::new(-3.0, 4.0)) < 1e-12);
        assert!((shift.x * 4.0 + shift.y * 3.0).abs() < 1e-12);
    }
    let a = Point2::new(0.0, 0.0);
    let b = Point2::new(1.0, 0.0);
    for (c, d) in [
        (a, b),
        (Point2::new(0.0, 0.0000005), Point2::new(1.0, 0.0000005)),
        (Point2::new(0.0, 1.0), Point2::new(1.0, 1.00000002)),
        (Point2::new(0.0, 1.0), Point2::new(0.0, 1.0)),
        (Point2::new(f64::NAN, 1.0), b),
        (Point2::new(f64::INFINITY, 1.0), b),
    ] {
        assert!(alignment_shift(a, b, c, d).is_err());
    }
    assert!(alignment_shift(a, b, Point2::new(0.0, 1.0), Point2::new(1.0, 1.000000005)).is_ok());
}

pub(super) fn wall_preview_drawing(
    wall: &os_geometry::walls::NativeWall,
    context: PlanContext,
) -> Result<PlanDrawing> {
    if wall.parameters.path.is_straight() {
        return PlanDrawing::from_segmented_prisms(
            context,
            &BTreeMap::from([(wall.entity, wall.cells()?)]),
            vec![],
        );
    }
    let footprints = wall
        .layer_plan_footprints(context.range, context.basis, context.crop)?
        .into_iter()
        .flat_map(|(layer, footprints)| {
            let surface = os_geometry::SurfaceIdentity {
                layer: layer.id,
                material: layer.material,
            };
            footprints
                .into_iter()
                .map(move |footprint| (surface, footprint))
        })
        .collect();
    PlanDrawing::from_layered_footprints(
        context,
        &BTreeMap::from([(wall.entity, footprints)]),
        vec![],
    )
}

pub(super) fn paint_line(
    painter: &egui::Painter,
    camera: PlanCamera,
    rect: egui::Rect,
    context: PlanContext,
    a: Point2,
    b: Point2,
) -> Result<()> {
    if let Some((a, b)) = clip_plan_segment(a, b, context.crop) {
        let project = |p| {
            camera
                .project(p, [f64::from(rect.width()), f64::from(rect.height())])
                .map(|p| rect.min + egui::vec2(p.x as f32, p.y as f32))
        };
        painter.line_segment(
            [project(a)?, project(b)?],
            egui::Stroke::new(2.0, theme::ACCENT),
        );
    }
    Ok(())
}

impl DesktopApp {
    pub(super) fn begin_wall_transform(&mut self, mode: Mode) {
        match Draft::begin(self, mode) {
            Ok(draft) => {
                self.cancel_plan_wall();
                self.cancel_opening_placement();
                self.cancel_aligned_dimension();
                self.plans.area_selection.cancel();
                self.plans.overlap_selection.cancel();
                self.plans.floor_sketch = None;
                self.plans.floor_hole_sketch = None;
                self.plans.floor_vertex_drag = None;
                self.plans.section_placement = None;
                self.plans.room_placement_active = false;
                self.plans.detail_line_draft = None;
                self.plans.room_separation_line_draft = None;
                self.plans.room_tag_draft = None;
                self.plans.opening_tag_draft = None;
                self.plans.opening_move = None;
                self.plans.opening_flip = None;
                self.plans.opening_rehost = None;
                self.plans.column_edit = None;
                self.plans.stair_edit = None;
                self.plans.ceiling_draft = None;
                self.plans.transform = Some(draft);
            }
            Err(error) => self.report(Err(error), ""),
        }
    }

    pub(super) fn validate_wall_transform(&mut self, ctx: &egui::Context) {
        if self.plans.transform.is_some() {
            self.plans.transform_claimed = true;
        }
        let cancel = self.plans.transform.as_ref().is_some_and(|d| {
            !d.current(self)
                || ctx.input(|i| {
                    i.key_pressed(egui::Key::Escape)
                        || !i.focused
                        || i.events
                            .iter()
                            .any(|e| matches!(e, egui::Event::PointerGone))
                        || (d.pressed && !i.pointer.primary_down() && !i.pointer.primary_released())
                })
        });
        if cancel {
            self.plans.transform = None;
        }
    }

    pub(super) fn wall_transform_frame(
        &mut self,
        ctx: &egui::Context,
        response: &egui::Response,
        painter: &egui::Painter,
        camera: PlanCamera,
    ) {
        let Some(mut draft) = self.plans.transform.take() else {
            return;
        };
        let rect = response.rect;
        let pointer = ctx
            .input(|i| i.pointer.interact_pos())
            .filter(|p| response.contains_pointer() && rect.contains(*p));
        let point = pointer.and_then(|p| {
            draft
                .target(
                    self.plans.drawing.as_ref()?,
                    camera,
                    [f64::from(rect.width()), f64::from(rect.height())],
                    Point2::new(f64::from(p.x - rect.left()), f64::from(p.y - rect.top())),
                    self.plans.snaps,
                )
                .ok()
        });
        if draft.mode.is_wall_batch() {
            draft.multiple_frame(self, ctx, point, painter, camera, rect);
            self.plans.transform = Some(draft);
            return;
        }
        if point.is_some() && ctx.input(|i| i.pointer.primary_pressed()) {
            draft.pressed = true;
            if draft.mode.picks_two_walls() {
                draft.corner_press = point.and_then(|p| draft.corner_pick(p).ok());
            }
        }
        let candidate = point
            .filter(|_| !draft.mode.picks_two_walls() || draft.axis.is_some())
            .map(|p| draft.candidate(p));
        let message = match &candidate {
            Some(Ok(candidate)) => draft
                .paint(candidate, painter, camera, rect)
                .err()
                .map(|e| e.to_string()),
            Some(Err(error)) if draft.mode != Mode::Mirror || draft.axis.is_some() => {
                Some(error.to_string())
            }
            _ => None,
        };
        if !draft.mode.picks_two_walls()
            && let (Some(a), Some(b)) = (draft.axis, point)
        {
            let _ = paint_line(painter, camera, rect, draft.context, a, b);
        }
        let prompt = match draft.mode {
            Mode::MatchOpeningType
            | Mode::MatchWallType
            | Mode::TrimMultiple
            | Mode::TrimAndJoin => {
                unreachable!("batch handles its own picks")
            }
            Mode::Corner | Mode::Fillet if draft.axis.is_none() => {
                "Click the portion of the first wall to keep."
            }
            Mode::Fillet => {
                "Click the second wall portion to create the tangent arc. Escape cancels."
            }
            Mode::Corner => match &candidate {
                Some(Ok(preview))
                    if preview.model.wall_joins.contains_key(&draft.split_join_id) =>
                {
                    "Click to create a Corner join. The first wall owns the corner."
                }
                Some(Ok(_)) => "Click to meet at the centerlines only.",
                _ => "Click the portion of the second wall to keep. Escape cancels.",
            },
            Mode::Split if !draft.exact_length.trim().is_empty() => {
                "Split: click the selected wall to apply the station. Escape cancels."
            }
            Mode::Split => "Split: click an interior station on the selected wall. Escape cancels.",
            Mode::Align => "Align centerlines: click a parallel reference wall. Escape cancels.",
            Mode::Rotate if draft.assembly.is_some() && draft.axis.is_none() => {
                "Rotate walls: click the pivot. Escape cancels."
            }
            Mode::Rotate
                if !draft.original.walls[&draft.id]
                    .parameters
                    .path
                    .is_straight() =>
            {
                "Rotate walls: point along the new start tangent. Exact degrees: Snaps → Wall transforms."
            }
            Mode::Rotate if draft.assembly.is_some() => {
                "Rotate walls: point toward the primary wall's new direction. Exact degrees: Snaps → Wall transforms."
            }
            Mode::Rotate => {
                "Rotate about midpoint: point toward the new end and release. Exact degrees: Snaps → Wall transforms."
            }
            Mode::Mirror if draft.axis.is_none() => {
                "Mirror: click the first axis point. Escape cancels."
            }
            Mode::Mirror => "Mirror: click the second axis point. Escape cancels.",
        };
        painter.text(
            rect.left_bottom() + egui::vec2(8.0, -8.0),
            egui::Align2::LEFT_BOTTOM,
            message.as_deref().unwrap_or(prompt),
            egui::FontId::proportional(12.0),
            if message.is_some() {
                theme::ERROR
            } else {
                theme::ACCENT
            },
        );
        if draft.pressed && ctx.input(|i| i.pointer.primary_released()) {
            draft.pressed = false;
            if let Some(point) = point {
                if draft.mode.picks_two_walls() {
                    let pick = draft.corner_pick(point).ok();
                    if pick.is_some()
                        && draft.corner_press.take() == pick
                        && ctx.input(|i| i.pointer.button_clicked(egui::PointerButton::Primary))
                    {
                        if draft.axis.is_none() {
                            draft.axis = Some(point);
                        } else if matches!(candidate, Some(Ok(_))) {
                            let result = draft.commit(self, point);
                            self.report(result, &format!("{} applied.", draft.label()));
                            ctx.request_repaint();
                            return;
                        }
                    }
                } else if (draft.mode == Mode::Mirror || draft.assembly.is_some())
                    && draft.axis.is_none()
                {
                    draft.axis = Some(point);
                } else {
                    let result = draft.commit(self, point);
                    self.report(result, "Wall transform applied.");
                    ctx.request_repaint();
                    return;
                }
            } else {
                return;
            }
        }
        self.plans.transform = Some(draft);
    }
}
