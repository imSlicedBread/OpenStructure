//! Native two-point wall draft. Previews never enter document history.
//! The explicit installed adapter freezes API-2 inputs for worker-only commit.
use crate::Editor;
use os_core::{Id, Point2, Result, ensure};
use os_model::{WallParams, WallPath};
use os_render::plan::PlanContext;

pub(crate) fn compensate_trim_start(
    model: &os_model::Model,
    source: Id,
    parameters: &WallParams,
    commands: &mut Vec<os_document::Command>,
) {
    let original = &model.walls[&source].parameters;
    let dx = original.end().x - original.start().x;
    let dy = original.end().y - original.start().y;
    let length = dx.hypot(dy);
    let moved_start = Point2::new(
        parameters.start().x - original.start().x,
        parameters.start().y - original.start().y,
    );
    let station = (moved_start.x * dx + moved_start.y * dy) / length;
    compensate_opening_stations(model, source, station, commands);
}

pub(crate) fn compensate_opening_stations(
    model: &os_model::Model,
    source: Id,
    station: f64,
    commands: &mut Vec<os_document::Command>,
) {
    for opening in model
        .openings
        .values()
        .filter(|o| o.parameters.host == source)
    {
        let mut opening_parameters = opening.parameters.clone();
        if model.opening_clearances.contains_key(&opening.id()) {
            continue;
        }
        opening_parameters.offset -= station;
        commands.push(os_document::Command::UpdateOpening {
            id: opening.id(),
            parameters: opening_parameters,
        });
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallEdit {
    Move,
    ResizeStart,
    ResizeEnd,
    TrimStart,
    TrimEnd,
    OffsetCopy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NextWallSnap {
    Session,
    Off,
    Endpoint,
    Intersection,
    Perpendicular,
    Tangent,
    Midpoint,
    Center,
    Quadrant,
    Nearest,
}

mod chain;
mod coordinates;
mod rectangle;
pub struct WallGesture {
    pub(crate) rectangle: bool,
    pub(crate) chain: Option<chain::Chain>,
    coordinates: coordinates::Coordinates,
    pub(crate) next_snap: NextWallSnap,
    pub(crate) snap_prefix_time: Option<f64>,
    context: PlanContext,
    activation: Id,
    installed: bool,
    parameters: WallParams,
    edit: Option<(Id, WallEdit)>,
    pub start: Option<Point2>,
    pub length: String,
    pub angle_degrees: String,
    pub(crate) arc: bool,
    pub(crate) arc_bulge: Option<Point2>,
    pub(crate) new_wall_room_bounding: bool,
}
impl WallGesture {
    /// Internal exact-input adapter for a native batch translation. The synthetic
    /// wall starts at world zero, so parameters().start() is the displacement.
    /// This adapter is never committed through the single-wall command route.
    pub(crate) fn begin_move_vector(
        editor: &Editor,
        view: Id,
        parameters: WallParams,
    ) -> Result<Self> {
        let mut gesture = Self::begin(editor, view, parameters)?;
        gesture.edit = Some((Id::new(), WallEdit::Move));
        Ok(gesture)
    }
    #[cfg(feature = "external-plugins")]
    pub(crate) fn is_installed(&self) -> bool {
        self.installed
    }
    pub fn begin(editor: &Editor, view: Id, parameters: WallParams) -> Result<Self> {
        Self::begin_with_provider(editor, view, parameters, false, false)
    }
    fn begin_with_provider(
        editor: &Editor,
        view: Id,
        mut parameters: WallParams,
        installed: bool,
        allow_arc: bool,
    ) -> Result<Self> {
        ensure(
            parameters.path.is_straight() || allow_arc,
            "Circular walls require native arc tools",
        )?;
        ensure(
            editor.host.manifests().any(|m| {
                m.id == os_walls::PLUGIN_ID && (installed || m.entrypoint == "builtin:os-walls")
            }),
            "Pointer Wall currently requires the trusted bundled Wall provider",
        )?;
        let context = editor.native_plan_context(view)?;
        parameters.level = editor.document.model().views[&view]
            .parameters
            .level
            .expect("validated plan level");
        parameters.validate()?;
        Ok(Self {
            context,
            installed,
            activation: editor
                .host
                .activation_id(os_walls::PLUGIN_ID)
                .expect("checked provider"),
            parameters,
            edit: None,
            start: None,
            coordinates: Default::default(),
            rectangle: false,
            chain: None,
            length: String::new(),
            angle_degrees: String::new(),
            arc: false,
            arc_bulge: None,
            new_wall_room_bounding: true,
            next_snap: NextWallSnap::Session,
            snap_prefix_time: None,
        })
    }
    /// Explicit independent Wall adapter. It uses the existing API-2 metre-field
    /// contract, not arbitrary plugin gesture callbacks. No guest runs in preview.
    #[cfg(feature = "external-plugins")]
    pub fn begin_installed(editor: &Editor, view: Id, parameters: WallParams) -> Result<Self> {
        ensure(
            editor.host.worker_supported(os_walls::PLUGIN_ID),
            "Installed pointer Wall needs a bounded Wasm worker",
        )?;
        ensure(
            parameters.material.is_none(),
            "Installed Wall creation does not support material assignment",
        )?;
        Self::installed_descriptor(editor, os_plugin_api::generic::Mode::Create)?;
        Self::begin_with_provider(editor, view, parameters, true, false)
    }

    #[cfg(feature = "external-plugins")]
    fn installed_descriptor(editor: &Editor, mode: os_plugin_api::generic::Mode) -> Result<&str> {
        Self::command(
            editor.host.catalog(os_walls::PLUGIN_ID).ok_or_else(|| {
                os_core::Error::Invalid("Installed Wall catalog is unavailable".into())
            })?,
            mode,
        )
    }

    #[cfg(feature = "external-plugins")]
    fn command(
        catalog: &os_plugin_api::generic::Catalog,
        mode: os_plugin_api::generic::Mode,
    ) -> Result<&str> {
        use os_plugin_api::generic::{FieldKind, Unit};
        let commands: Vec<_> = catalog
            .commands
            .iter()
            .filter(|c| c.mode == mode && c.element_type == os_plugin_api::wall::TYPE)
            .collect();
        ensure(
            commands.len() == 1,
            "Installed pointer Wall requires one unambiguous matching command",
        )?;
        let command = commands[0];
        let fields = [
            "start_x",
            "start_y",
            "end_x",
            "end_y",
            "thickness",
            "height",
        ];
        ensure(
            command.fields.len() == fields.len()
                && command.fields.iter().all(|f| {
                    fields.contains(&f.key.as_str())
                        && matches!(
                            f.kind,
                            FieldKind::Number {
                                unit: Unit::Metres,
                                ..
                            }
                        )
                }),
            "Installed Wall does not expose the supported six metre inputs",
        )?;
        ensure(
            command.enabled,
            command
                .disabled_reason
                .as_deref()
                .unwrap_or("Installed Wall command is disabled"),
        )?;
        Ok(&command.id)
    }

    /// Freeze the exact destination into a normal scoped tool draft. Callers must
    /// submit with this view ticket and retain cancellation until worker commit.
    #[cfg(feature = "external-plugins")]
    pub fn installed_command(
        &self,
        editor: &Editor,
        active: Option<Id>,
        point: Point2,
    ) -> Result<(
        crate::plugin_tools::ToolDraft,
        crate::plugin_tools::ToolContext,
        os_plugin_host::worker::ViewContext,
    )> {
        ensure(
            self.installed && self.current(editor, active),
            "Installed Wall gesture is stale or belongs to another provider",
        )?;
        let parameters = self.parameters(point)?;
        if let Some((source, WallEdit::ResizeStart | WallEdit::ResizeEnd)) = self.edit {
            crate::opening_tools::endpoint_resize_preview(
                editor.document.model(),
                source,
                &parameters,
                self.context,
            )?;
        }
        self.installed_parameters(editor, active, parameters)
    }
    /// Reuse the bounded Wall adapter for an already validated rigid transform.
    #[cfg(feature = "external-plugins")]
    pub(crate) fn installed_parameters(
        &self,
        editor: &Editor,
        active: Option<Id>,
        p: WallParams,
    ) -> Result<(
        crate::plugin_tools::ToolDraft,
        crate::plugin_tools::ToolContext,
        os_plugin_host::worker::ViewContext,
    )> {
        ensure(
            self.installed && self.current(editor, active),
            "Stale Wall transform",
        )?;
        p.validate()?;
        let context = crate::plugin_tools::ToolContext {
            level: p.level,
            selection: self
                .edit
                .and_then(|(id, mode)| (mode != WallEdit::OffsetCopy).then_some(id)),
        };
        let mode = if context.selection.is_some() {
            os_plugin_api::generic::Mode::Edit
        } else {
            os_plugin_api::generic::Mode::Create
        };
        let mut draft = crate::plugin_tools::ToolDraft::begin(
            &editor.host,
            &editor.document,
            os_walls::PLUGIN_ID,
            Self::installed_descriptor(editor, mode)?,
            context,
        )?;
        for (key, value) in [
            ("start_x", p.start().x),
            ("start_y", p.start().y),
            ("end_x", p.end().x),
            ("end_y", p.end().y),
            ("thickness", p.thickness),
            ("height", p.height),
        ] {
            draft.set(key, serde_json::Value::from(value))?;
        }
        draft.validate()?;
        Ok((
            draft,
            context,
            os_plugin_host::worker::ViewContext {
                id: self.context.view_id,
                settings_revision: self.context.settings_revision,
            },
        ))
    }
    pub fn begin_edit(editor: &Editor, view: Id, id: Id, mode: WallEdit) -> Result<Self> {
        Self::begin_edit_with_provider(editor, view, id, mode, false)
    }
    #[cfg(feature = "external-plugins")]
    pub fn begin_edit_installed(editor: &Editor, view: Id, id: Id, mode: WallEdit) -> Result<Self> {
        ensure(
            editor.host.worker_supported(os_walls::PLUGIN_ID),
            "Installed pointer Wall needs a bounded Wasm worker",
        )?;
        Self::installed_descriptor(
            editor,
            if mode == WallEdit::OffsetCopy {
                os_plugin_api::generic::Mode::Create
            } else {
                os_plugin_api::generic::Mode::Edit
            },
        )?;
        Self::begin_edit_with_provider(editor, view, id, mode, true)
    }
    fn begin_edit_with_provider(
        editor: &Editor,
        view: Id,
        id: Id,
        mode: WallEdit,
        installed: bool,
    ) -> Result<Self> {
        let original = editor.document.model().resolve_wall(id)?.parameters;
        ensure(
            editor
                .document
                .model()
                .group_instance_for_member(id)
                .is_none(),
            "Grouped walls are locked; use Duplicate group or Ungroup",
        )?;
        ensure(
            !installed
                || !editor
                    .document
                    .model()
                    .wall_type_assignments
                    .contains_key(&id),
            "Generic API 2 cannot edit or copy typed walls; use native wall tools",
        )?;
        let arc_offset = !original.path.is_straight() && !installed && mode == WallEdit::OffsetCopy;
        let mut gesture =
            Self::begin_with_provider(editor, view, original.clone(), installed, arc_offset)?;
        if installed {
            ensure(
                original.level == gesture.parameters.level,
                "Installed Wall edits require the source wall's level plan",
            )?;
            ensure(
                mode != WallEdit::OffsetCopy || original.material.is_none(),
                "Installed Wall copies do not support material assignment",
            )?;
            ensure(
                mode != WallEdit::TrimStart
                    || !editor
                        .document
                        .model()
                        .openings
                        .values()
                        .any(|opening| opening.parameters.host == id),
                "Installed Wall cannot atomically preserve hosted openings when trimming/extending the start",
            )?;
        }
        if matches!(mode, WallEdit::TrimStart | WallEdit::TrimEnd) {
            ensure(
                editor.document.model().walls[&id].header.type_id == os_walls::WALL_TYPE,
                "Trim/Extend supports native straight walls only",
            )?;
            ensure(
                !editor
                    .document
                    .model()
                    .wall_joins
                    .values()
                    .any(|join| join.parameters.members().contains(&id)),
                "Trim/Extend is unavailable for explicitly joined walls",
            )?;
        }
        let c = gesture.context;
        let model = editor.document.model();
        let visible = if arc_offset {
            ensure(
                model.walls[&id].header.type_id == os_walls::WALL_TYPE
                    && original.level == gesture.parameters.level,
                "Arc offset requires a native wall on this plan's level",
            )?;
            let settings = model.views[&view].parameters.plan.expect("validated plan");
            let target = settings
                .target_phase
                .or_else(|| model.latest_phase())
                .ok_or_else(|| os_core::Error::Invalid("Plan phase is missing".into()))?;
            let (mut physical, diagnostics) =
                crate::viewport::physical_wall_membership(model, target);
            if let Some(message) = diagnostics.into_iter().next() {
                return Err(os_core::Error::Invalid(message));
            }
            // A graphically visible demolished arc contributes its bare wall
            // body. Its historical apertures are absent at the target phase.
            physical.insert(id);
            settings
                .phase_filter
                .includes(model.phase_status(id, target)?)
                && os_geometry::walls::NativeWall::from_model_scoped(model, id, &physical)?
                    .layer_plan_footprints(c.range, c.basis, c.crop)?
                    .iter()
                    .any(|(_, footprints)| !footprints.is_empty())
        } else {
            let elevation = model.levels[&original.level].parameters.elevation;
            os_geometry::plan::rectangular_plan(
                &os_walls::wall_solid(&original, elevation)?,
                c.range,
                c.basis,
                c.crop,
            )?
            .is_some()
        };
        ensure(
            c.show_walls && visible,
            "Selected wall is not visible in this plan",
        )?;
        gesture.parameters = original.clone(); // Editing never reassigns the wall's level.
        gesture.edit = Some((id, mode));
        gesture.start = match mode {
            WallEdit::Move => None,
            WallEdit::ResizeStart | WallEdit::TrimStart => {
                Some(c.basis.world_to_plane(original.end())?)
            }
            WallEdit::ResizeEnd | WallEdit::TrimEnd | WallEdit::OffsetCopy => {
                Some(c.basis.world_to_plane(original.start())?)
            }
        };
        Ok(gesture)
    }
    pub fn edit_mode(&self) -> Option<WallEdit> {
        self.edit.map(|(_, mode)| mode)
    }
    pub fn source_id(&self) -> Option<Id> {
        self.edit.map(|(id, _)| id)
    }
    pub fn is_trim_extend(&self) -> bool {
        matches!(
            self.edit_mode(),
            Some(WallEdit::TrimStart | WallEdit::TrimEnd)
        )
    }
    /// Resolve a picked finite reference wall to the exact source-axis crossing.
    /// The returned point is in the active plan's local basis.
    pub fn trim_extend_point(&self, boundary: &WallParams) -> Result<Point2> {
        ensure(
            boundary.path.is_straight(),
            "Trim/Extend requires a straight boundary; circular boundaries are unsupported",
        )?;
        let mode = self
            .edit_mode()
            .ok_or_else(|| os_core::Error::Invalid("Trim/Extend needs an edited wall".into()))?;
        ensure(
            matches!(mode, WallEdit::TrimStart | WallEdit::TrimEnd),
            "Trim/Extend needs a start or end endpoint",
        )?;
        ensure(
            boundary.level == self.parameters.level,
            "Choose a boundary wall on the same level",
        )?;
        boundary.validate()?;
        let p = self.parameters.start();
        let r = Point2::new(self.parameters.end().x - p.x, self.parameters.end().y - p.y);
        let q = boundary.start();
        let s = Point2::new(boundary.end().x - q.x, boundary.end().y - q.y);
        let cross = |a: Point2, b: Point2| a.x * b.y - a.y * b.x;
        let denominator = cross(r, s);
        let source_length = r.x.hypot(r.y);
        let boundary_length = s.x.hypot(s.y);
        ensure(
            denominator.is_finite() && denominator.abs() > source_length * boundary_length * 1e-12,
            "Source and boundary walls are parallel",
        )?;
        let qp = Point2::new(q.x - p.x, q.y - p.y);
        let station = cross(qp, s) / denominator * source_length;
        let boundary_station = cross(qp, r) / denominator * boundary_length;
        ensure(
            boundary_station >= -1e-8 && boundary_station <= boundary_length + 1e-8,
            "Source axis does not meet the picked boundary wall",
        )?;
        match mode {
            WallEdit::TrimStart => ensure(
                station < source_length - 1e-6,
                "Start intersection would cross the fixed end",
            )?,
            WallEdit::TrimEnd => ensure(
                station > 1e-6,
                "End intersection would cross the fixed start",
            )?,
            _ => unreachable!("mode checked above"),
        }
        let t = station / source_length;
        let world = Point2::new(p.x + r.x * t, p.y + r.y * t);
        ensure(world.is_finite(), "Wall intersection is not finite")?;
        self.context.basis.world_to_plane(world)
    }
    /// Fully specified drafts do not need snap acquisition. Invalid exact text
    /// still follows this route so its validation error is not masked by snapping.
    pub fn has_exact_destination(&self) -> bool {
        self.uses_coordinates()
            || self.start.is_some()
                && !self.length.trim().is_empty()
                && (self.edit_mode() == Some(WallEdit::OffsetCopy)
                    || !self.angle_degrees.trim().is_empty())
    }
    pub fn snap_exclusion(&self) -> Option<Id> {
        self.start.and(self.edit.map(|(id, _)| id))
    }
    pub fn offset_measurement(&self, preview: &WallParams) -> Option<f64> {
        (self.edit_mode() == Some(WallEdit::OffsetCopy)).then(|| {
            if let (
                WallPath::CircularArc {
                    radius,
                    signed_sweep_rad,
                    ..
                },
                WallPath::CircularArc { radius: copy, .. },
            ) = (self.parameters.path, preview.path)
            {
                return (radius - copy) * signed_sweep_rad.signum();
            }
            let dx = self.parameters.end().x - self.parameters.start().x;
            let dy = self.parameters.end().y - self.parameters.start().y;
            ((preview.start().x - self.parameters.start().x) * (-dy / self.parameters.length()))
                + ((preview.start().y - self.parameters.start().y)
                    * (dx / self.parameters.length()))
        })
    }
    pub fn prompt(&self) -> &'static str {
        if self.chain.is_some() {
            return if self.chain_closed() {
                "Closed chain"
            } else if self.start.is_none() {
                "Pick chain start"
            } else {
                "Pick next corner"
            };
        }
        if self.rectangle {
            return if self.start.is_none() {
                "Choose first corner"
            } else {
                "Choose opposite corner"
            };
        }
        if self.arc {
            return if self.start.is_none() {
                "Arc: click start"
            } else if self.arc_bulge.is_none() {
                "Arc: click a point on the curve"
            } else {
                "Arc: click end (Escape cancels)"
            };
        }
        match self.edit_mode() {
            None => {
                if self.start.is_none() {
                    "Click wall start"
                } else {
                    "Click wall end"
                }
            }
            Some(WallEdit::Move) => {
                if self.start.is_none() {
                    "Click move base point"
                } else {
                    "Click move destination"
                }
            }
            Some(WallEdit::ResizeStart) => "Place wall start (end stays fixed)",
            Some(WallEdit::ResizeEnd) => "Place wall end (start stays fixed)",
            Some(WallEdit::TrimStart) => "Click a boundary wall to trim/extend the start",
            Some(WallEdit::TrimEnd) => "Click a boundary wall to trim/extend the end",
            Some(WallEdit::OffsetCopy) => "Place parallel copy (+ left, - right)",
        }
    }
    pub fn current(&self, editor: &Editor, active: Option<Id>) -> bool {
        active == Some(self.context.view_id)
            && editor.host.activation_id(os_walls::PLUGIN_ID) == Some(self.activation)
            && editor
                .native_plan_context(self.context.view_id)
                .is_ok_and(|c| c == self.context)
            && editor.host.manifests().any(|m| {
                m.id == os_walls::PLUGIN_ID
                    && (self.installed || m.entrypoint == "builtin:os-walls")
            })
    }
    pub fn parameters(&self, pointer: Point2) -> Result<WallParams> {
        let typed = self
            .uses_coordinates()
            .then(|| self.coordinate_point())
            .transpose()?;
        let pointer = typed.map_or(pointer, |(p, _)| p);
        let to_world = |point, exact: Option<Point2>| {
            exact.map_or_else(|| self.context.basis.plane_to_world(point), Ok)
        };
        let exact_world = typed.map(|(_, world)| world);
        if self.arc {
            let start = self
                .start
                .ok_or_else(|| os_core::Error::Invalid("Choose arc start".into()))?;
            let bulge = self
                .arc_bulge
                .ok_or_else(|| os_core::Error::Invalid("Choose a point on the curve".into()))?;
            let mut result = self.parameters.clone();
            result.path = os_model::WallPath::through_three_points(
                to_world(start, self.coordinates.start_world)?,
                to_world(bulge, self.coordinates.bulge_world)?,
                to_world(pointer, exact_world)?,
            )?;
            result.validate()?;
            return Ok(result);
        }
        ensure(pointer.is_finite(), "invalid wall pointer")?;
        ensure(
            !self.is_trim_extend()
                || (self.length.trim().is_empty() && self.angle_degrees.trim().is_empty()),
            "Trim/Extend uses the picked boundary intersection",
        )?;
        let start = self
            .start
            .ok_or_else(|| os_core::Error::Invalid("Choose a start point".into()))?;
        ensure(start.is_finite(), "invalid wall start")?;
        if self.edit_mode() == Some(WallEdit::OffsetCopy) {
            ensure(
                self.angle_degrees.trim().is_empty(),
                "Offset keeps the source direction; angle is not supported",
            )?;
            let exact = if self.length.trim().is_empty() {
                None
            } else {
                Some(
                    crate::length_input::metres(&self.length)
                        .map_err(|_| os_core::Error::Invalid("Offset needs a number".into()))?,
                )
            };
            let (path, distance) = match self.parameters.path {
                WallPath::Straight { start: a, end: b } => {
                    let length = self.parameters.length();
                    let nx = -(b.y - a.y) / length;
                    let ny = (b.x - a.x) / length;
                    // Work in plan coordinates without a large-origin world roundtrip.
                    let (s, c) = self.context.basis.rotation.sin_cos();
                    let distance = exact.unwrap_or_else(|| {
                        (pointer.x - start.x) * (c * nx + s * ny)
                            + (pointer.y - start.y) * (-s * nx + c * ny)
                    });
                    (
                        WallPath::Straight {
                            start: Point2::new(a.x + nx * distance, a.y + ny * distance),
                            end: Point2::new(b.x + nx * distance, b.y + ny * distance),
                        },
                        distance,
                    )
                }
                WallPath::CircularArc {
                    center,
                    radius,
                    start_angle_rad,
                    signed_sweep_rad,
                } => {
                    let sign = signed_sweep_rad.signum();
                    let distance = match exact {
                        Some(distance) => distance,
                        None => {
                            let plan_center = self.context.basis.world_to_plane(center)?;
                            (radius - pointer.distance(plan_center)) * sign
                        }
                    };
                    (
                        WallPath::CircularArc {
                            center,
                            radius: radius - distance * sign,
                            start_angle_rad,
                            signed_sweep_rad,
                        },
                        distance,
                    )
                }
            };
            ensure(
                distance.is_finite() && distance.abs() > 1e-6,
                "Offset magnitude must exceed one micrometre",
            )?;
            let mut result = self.parameters.clone();
            result.path = path;
            result.validate()?;
            ensure(
                result.start() != self.parameters.start() && result.end() != self.parameters.end(),
                "Offset is below coordinate precision",
            )?;
            return Ok(result);
        }
        let delta = Point2::new(pointer.x - start.x, pointer.y - start.y);
        let measured = delta.x.hypot(delta.y);
        let moving = self.edit_mode() == Some(WallEdit::Move);
        if moving
            && !self.uses_coordinates()
            && measured == 0.0
            && self.length.trim().is_empty()
            && self.angle_degrees.trim().is_empty()
        {
            return Ok(self.parameters.clone());
        }
        let parse = |value: &str, label: &str| -> Result<f64> {
            let number = value
                .trim()
                .parse::<f64>()
                .map_err(|_| os_core::Error::Invalid(format!("{label} needs a number")))?;
            ensure(number.is_finite(), format!("{label} must be finite"))?;
            Ok(number)
        };
        let length = if self.length.trim().is_empty() {
            measured
        } else {
            crate::length_input::metres(&self.length).map_err(|_| {
                os_core::Error::Invalid(format!(
                    "Length needs a number. {}",
                    crate::length_input::HELP
                ))
            })?
        };
        ensure(
            length.is_finite() && (length > 1e-6 || (moving && length == 0.0)),
            "Length must exceed one micrometre (move distance may be zero)",
        )?;
        let angle = if self.angle_degrees.trim().is_empty() {
            ensure(
                measured.is_finite() && measured > 1e-9,
                "Move the pointer or enter an exact angle",
            )?;
            delta.y.atan2(delta.x)
        } else {
            parse(&self.angle_degrees, "Angle")?.to_radians()
        };
        let end = Point2::new(
            start.x + length * angle.cos(),
            start.y + length * angle.sin(),
        );
        let mut parameters = self.parameters.clone();
        let destination = if self.length.trim().is_empty() && self.angle_degrees.trim().is_empty() {
            pointer
        } else {
            end
        };
        if moving {
            // Rotate displacement, without adding/subtracting a large basis origin.
            let dx = destination.x - start.x;
            let dy = destination.y - start.y;
            let (s, c) = self.context.basis.rotation.sin_cos();
            let world = if self.uses_coordinates() {
                self.coordinate_translation()?
            } else {
                Point2::new(c * dx - s * dy, s * dx + c * dy)
            };
            *parameters.path.straight_start_mut()? = Point2::new(
                parameters.start().x + world.x,
                parameters.start().y + world.y,
            );
            *parameters.path.straight_end_mut()? =
                Point2::new(parameters.end().x + world.x, parameters.end().y + world.y);
            parameters.validate()?;
            return Ok(parameters);
        }
        *parameters.path.straight_start_mut()? = to_world(start, self.coordinates.start_world)?;
        *parameters.path.straight_end_mut()? = to_world(destination, exact_world)?;
        match self.edit_mode() {
            Some(WallEdit::ResizeStart | WallEdit::TrimStart) => {
                *parameters.path.straight_start_mut()? = parameters.end();
                *parameters.path.straight_end_mut()? = self.parameters.end();
            }
            Some(WallEdit::ResizeEnd | WallEdit::TrimEnd) => {
                *parameters.path.straight_start_mut()? = self.parameters.start()
            }
            _ => {}
        }
        parameters.validate()?;
        Ok(parameters)
    }
    pub fn commit(&self, editor: &mut Editor, active: Option<Id>, point: Point2) -> Result<()> {
        ensure(
            !self.installed,
            "Installed Wall gestures must commit through a bounded worker",
        )?;
        ensure(
            self.current(editor, active),
            "Wall gesture is stale; start again",
        )?;
        ensure(self.chain.is_none(), "Use Finish to commit a wall chain")?;
        let mut parameters = self.parameters(point)?;
        if self.rectangle {
            return self.commit_rectangle(editor, &parameters);
        }
        if let Some((source, _)) = self.edit
            && editor
                .document
                .model()
                .wall_type_assignments
                .contains_key(&source)
        {
            let independent = &editor.document.model().walls[&source].parameters;
            parameters.thickness = independent.thickness;
            parameters.material = independent.material;
        }
        if let Some((source, WallEdit::ResizeStart | WallEdit::ResizeEnd)) = self.edit {
            crate::opening_tools::endpoint_resize_preview(
                editor.document.model(),
                source,
                &parameters,
                self.context,
            )?;
        }
        if let Some((source, mode @ (WallEdit::TrimStart | WallEdit::TrimEnd))) = self.edit {
            let model = editor.document.model();
            let mut commands = vec![os_document::Command::UpdateWall {
                id: source,
                parameters: parameters.clone(),
            }];
            if mode == WallEdit::TrimStart {
                compensate_trim_start(model, source, &parameters, &mut commands);
            }
            let label = if mode == WallEdit::TrimStart {
                "Trim/extend wall start"
            } else {
                "Trim/extend wall end"
            };
            let mut candidate = crate::Document::from_model(model.clone())?;
            candidate.execute(label, commands.clone())?;
            if commands.len() > 1 {
                editor.document.execute(label, commands)?;
                return editor.regenerate();
            }
            return editor.wall_command(
                label,
                os_plugin_api::Request::EditWall {
                    id: source,
                    parameters,
                },
            );
        }
        if let Some((source, WallEdit::OffsetCopy)) = self.edit {
            let model = editor.document.model();
            let assignment = model.wall_type_assignments.get(&source).copied();
            let curved = !parameters.path.is_straight();
            let room_bounding = model.wall_is_room_bounding(source);
            if curved || assignment.is_some() || !room_bounding {
                let wall = os_model::Wall::new(os_walls::WALL_TYPE, parameters);
                let id = wall.id();
                if curved {
                    let mut candidate = model.clone();
                    candidate.walls.insert(id, wall.clone());
                    if let Some(assignment) = assignment {
                        candidate.wall_type_assignments.insert(id, assignment);
                    }
                    os_geometry::walls::NativeWall::from_model(&candidate, id)?.mesh()?;
                }
                let mut commands = vec![os_document::Command::AddWall(wall)];
                if !room_bounding {
                    commands.push(os_document::Command::SetWallRoomBounding { id, enabled: false });
                }
                if let Some(assignment) = assignment {
                    commands.push(os_document::Command::AssignWallType {
                        wall: id,
                        assignment: Some(assignment),
                    });
                }
                let label = if curved {
                    "Offset circular wall in plan"
                } else {
                    "Offset typed wall in plan"
                };
                editor.document.execute(label, commands)?;
                return editor.regenerate();
            }
        }
        let elevation = editor.document.model().levels[&parameters.level]
            .parameters
            .elevation;
        if self.arc {
            let mut candidate = editor.document.model().clone();
            let wall = os_model::Wall::new(os_walls::WALL_TYPE, parameters.clone());
            let id = wall.id();
            candidate.walls.insert(id, wall);
            os_geometry::walls::NativeWall::from_model(&candidate, id)?.mesh()?;
        } else {
            os_geometry::GeometryKernel::tessellate(
                &os_geometry::PrismKernel,
                &os_walls::wall_solid(&parameters, elevation)?,
            )?;
        }
        let (label, request) = match self.edit {
            None => {
                return editor.create_wall_with_room_bounding(
                    "Draw wall in plan",
                    parameters,
                    self.new_wall_room_bounding,
                );
            }
            Some((_, WallEdit::OffsetCopy)) => (
                "Offset wall in plan",
                os_plugin_api::Request::CreateWall(parameters),
            ),
            Some((id, mode)) => (
                match mode {
                    WallEdit::Move => "Move wall in plan",
                    WallEdit::ResizeStart | WallEdit::ResizeEnd => "Resize wall in plan",
                    WallEdit::TrimStart => "Trim/extend wall start",
                    WallEdit::TrimEnd => "Trim/extend wall end",
                    WallEdit::OffsetCopy => unreachable!("offset copy handled above"),
                },
                os_plugin_api::Request::EditWall { id, parameters },
            ),
        };
        editor.wall_command(label, request)
    }
}

#[cfg(all(test, feature = "external-plugins"))]
mod installed_tests {
    use super::*;
    use os_plugin_api::generic::*;

    fn catalog() -> Catalog {
        Catalog {
            types: vec![], // Host catalog validation is upstream of this adapter.
            commands: vec![CommandDescriptor {
                id: "org.openstructure.walls.create".into(),
                element_type: os_plugin_api::wall::TYPE.into(),
                mode: Mode::Create,
                fields: [
                    "start_x",
                    "start_y",
                    "end_x",
                    "end_y",
                    "thickness",
                    "height",
                ]
                .into_iter()
                .map(|key| Field {
                    key: key.into(),
                    label: key.into(),
                    kind: FieldKind::Number {
                        unit: Unit::Metres,
                        min: -1e6,
                        max: 1e6,
                        default: 1.0,
                    },
                })
                .collect(),
                enabled: true,
                disabled_reason: None,
            }],
        }
    }
    #[test]
    fn installed_adapter_requires_exact_units_shape_and_unambiguous_command() {
        let original = catalog();
        assert_eq!(
            WallGesture::command(&original, Mode::Create).unwrap(),
            original.commands[0].id
        );
        let mut c = original.clone();
        c.commands.push(c.commands[0].clone());
        assert!(WallGesture::command(&c, Mode::Create).is_err());
        let mut c = original.clone();
        c.commands[0].fields.pop();
        assert!(WallGesture::command(&c, Mode::Create).is_err());
        let mut c = original.clone();
        c.commands[0].fields[0].kind = FieldKind::Boolean { default: false };
        assert!(WallGesture::command(&c, Mode::Create).is_err());
        let mut c = original.clone();
        if let FieldKind::Number { unit, .. } = &mut c.commands[0].fields[0].kind {
            *unit = Unit::Scalar;
        }
        assert!(WallGesture::command(&c, Mode::Create).is_err());
        let mut c = original.clone();
        c.commands[0].fields[0].key = "screen_x".into();
        assert!(WallGesture::command(&c, Mode::Create).is_err());
        let mut c = original.clone();
        c.commands[0].element_type = "other.wall".into();
        assert!(WallGesture::command(&c, Mode::Create).is_err());
        let mut c = original;
        c.commands[0].enabled = false;
        c.commands[0].disabled_reason = Some("Not supported".into());
        assert!(
            WallGesture::command(&c, Mode::Create)
                .unwrap_err()
                .to_string()
                .contains("Not supported")
        );
    }

    #[test]
    fn installed_edit_selection_does_not_fall_back_to_creation() {
        let mut c = catalog();
        assert!(WallGesture::command(&c, Mode::Edit).is_err());
        let mut edit = c.commands[0].clone();
        edit.id = "org.openstructure.walls.edit".into();
        edit.mode = Mode::Edit;
        c.commands.push(edit.clone());
        assert_eq!(WallGesture::command(&c, Mode::Edit).unwrap(), edit.id);
        assert_eq!(
            WallGesture::command(&c, Mode::Create).unwrap(),
            c.commands[0].id
        );
        c.commands.push(edit);
        assert!(WallGesture::command(&c, Mode::Edit).is_err());
        assert!(WallGesture::command(&c, Mode::Create).is_ok());
    }
}

#[cfg(test)]
#[test]
fn endpoint_preview_accepts_phase_replacements_but_keeps_historical_fit_checks() {
    let (editor, view, walls, phases, openings) = crate::viewport::split_phase_fixture();
    let mut model = editor.document.model().clone();
    let host = walls[0];
    let offset = model.openings[&openings[0]].parameters.offset;
    model
        .openings
        .get_mut(&openings[1])
        .unwrap()
        .parameters
        .offset = offset;
    let original = model.clone();
    let parameters = model.walls[&host].parameters.clone();
    let context = editor.native_plan_context(view).unwrap();
    for (phase, filter, expected, hidden) in [
        (
            phases[0],
            os_model::PhaseFilter::ShowAll,
            openings[0],
            openings[1],
        ),
        (
            phases[1],
            os_model::PhaseFilter::ShowAll,
            openings[1],
            openings[3],
        ),
        (
            phases[1],
            os_model::PhaseFilter::ShowDemolished,
            openings[0],
            openings[1],
        ),
    ] {
        let settings = model
            .views
            .get_mut(&view)
            .unwrap()
            .parameters
            .plan
            .as_mut()
            .unwrap();
        settings.target_phase = Some(phase);
        settings.phase_filter = filter;
        let before = model.clone();
        let lines =
            crate::opening_tools::endpoint_resize_preview(&model, host, &parameters, context)
                .unwrap();
        assert!(lines.iter().any(|line| line.entity == expected));
        assert!(!lines.iter().any(|line| line.entity == hidden));
        assert_eq!(model, before, "preview must not alter the source");
    }
    let mut shortened = parameters;
    let start = shortened.start();
    *shortened.path.straight_end_mut().unwrap() = Point2::new(start.x + 0.6, start.y);
    assert!(
        crate::opening_tools::endpoint_resize_preview(&model, host, &shortened, context,).is_err(),
        "hidden historical openings must still fit the resized host"
    );
    assert_eq!(model.openings, original.openings);
}
