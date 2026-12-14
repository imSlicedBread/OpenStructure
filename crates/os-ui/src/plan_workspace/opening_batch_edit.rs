//! Atomic instance-property editing with a disposable whole-selection preview.
use super::opening_batch::{Preview, Scope};
use super::*;
use crate::opening_tools::DoorFlip;
use os_core::ensure;
use os_model::{
    DoorLeaves, LiteSide, OpeningState, ResolvedOpening, WindowOperation, WindowPanePosition,
};
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq)]
enum GapAction {
    Lock(os_model::GapExtent),
    Release,
}

pub(super) struct Draft {
    scope: Scope,
    gap_action: Option<GapAction>,
    pub fields: [Field; 3],
    pub station_delta: String,
    pub space_evenly: bool,
    pub hinge: Orientation<os_model::DoorHinge>,
    pub swing: Orientation<os_model::DoorSwing>,
    pub pane_position: Override<WindowPanePosition>,
    pub lite_side: Override<LiteSide>,
    pub pose: PoseEdit,
    all_typed: bool,
    can_space_evenly: bool,
    all_side_lites: bool,
    all_support_pose: bool,
    has_explicit_pose: bool,
    summary: Vec<String>,
    pub preview: Result<Preview>,
}

impl Draft {
    pub fn begin(app: &DesktopApp) -> Result<Self> {
        Self::start(app, Scope::begin(app)?, None)
    }

    fn spacing(app: &DesktopApp) -> Result<Self> {
        let scope = Scope::for_spacing(app)?;
        let model = app.editor.document.model();
        let host = model.openings[scope.ids.first().unwrap()].parameters.host;
        ensure(
            scope.ids.len() >= 2
                && scope
                    .ids
                    .iter()
                    .all(|id| model.openings[id].parameters.host == host),
            "Select at least two doors or windows on one wall",
        )?;
        let linked = scope.ids.iter().any(|id| {
            model
                .opening_clearances
                .get(id)
                .and_then(|c| c.gap_member())
                .is_some()
        });
        let action = if linked {
            GapAction::Release
        } else {
            GapAction::Lock(os_model::GapExtent::WallEnds)
        };
        Self::start(app, scope, Some(action))
    }

    fn start(app: &DesktopApp, scope: Scope, gap_action: Option<GapAction>) -> Result<Self> {
        let model = app.editor.document.model();
        let mut all_side_lites = true;
        let mut all_support_pose = true;
        let mut has_explicit_pose = false;
        for &id in &app.selected_ids {
            let opening = model.openings.get(&id).ok_or_else(|| {
                Error::Invalid("Every selected item must be a native opening".into())
            })?;
            let resolved = model.resolve_opening(&opening.parameters)?;
            all_side_lites &= resolved.family.side_lite.is_some();
            all_support_pose &=
                resolved.supports_open_state(&model.walls[&resolved.host].parameters);
            has_explicit_pose |= opening.parameters.open_state != OpeningState::Default;
        }
        let all_typed = app
            .selected_ids
            .iter()
            .all(|id| model.openings[id].parameters.type_id().is_some());
        let mut hosts = scope
            .ids
            .iter()
            .map(|id| model.openings[id].parameters.host);
        let can_space_evenly = scope.ids.len() >= 3
            && hosts
                .next()
                .is_some_and(|first| hosts.all(|host| host == first));
        let summary = if gap_action.is_none() {
            summary(model, &scope.ids, scope.kind)?
        } else {
            Vec::new()
        };
        let mut draft = Self {
            scope,
            gap_action,
            fields: Default::default(),
            station_delta: String::new(),
            space_evenly: false,
            hinge: Orientation::Keep,
            swing: Orientation::Keep,
            pane_position: Override::Keep,
            lite_side: Override::Keep,
            pose: PoseEdit::Keep,
            all_typed,
            can_space_evenly,
            all_side_lites,
            all_support_pose,
            has_explicit_pose,
            summary,
            preview: Err(Error::Invalid("No candidate".into())),
        };
        draft.preview = draft.candidate(model);
        Ok(draft)
    }

    fn spacing_candidate(&self, model: &Model, action: GapAction) -> Result<Preview> {
        let mut candidate = model.clone();
        let mut commands = Vec::new();
        let host = model.openings[self.scope.ids.first().unwrap()]
            .parameters
            .host;
        match action {
            GapAction::Lock(extent) => {
                for (id, lock) in model.equal_gap_locks(&self.scope.ids, extent)? {
                    if candidate.opening_clearances.insert(id, lock) != Some(lock) {
                        commands.push(Command::SetOpeningClearance {
                            id,
                            clearance: Some(lock),
                        });
                    }
                }
            }
            GapAction::Release => {
                let ids: BTreeSet<_> = self
                    .scope
                    .ids
                    .iter()
                    .flat_map(|&id| model.gap_members(id))
                    .collect();
                ensure(
                    !ids.is_empty(),
                    "Select a member of a locked spacing series",
                )?;
                for id in ids {
                    candidate.opening_clearances.remove(&id);
                    commands.push(Command::SetOpeningClearance {
                        id,
                        clearance: None,
                    });
                }
            }
        }
        self.scope.finish(model, candidate, commands, [host].into())
    }

    pub fn candidate(&self, model: &Model) -> Result<Preview> {
        if let Some(action) = self.gap_action {
            return self.spacing_candidate(model, action);
        }
        let station_delta = self.station_delta.trim();
        let station_delta = if station_delta.is_empty() {
            0.0
        } else {
            crate::length_input::metres(station_delta)
                .ok()
                .filter(|delta| delta.is_finite())
                .ok_or_else(|| {
                    Error::Invalid("Enter a finite host movement in metres, feet or inches".into())
                })?
        };
        ensure(
            self.pane_position == Override::Keep
                || (self.scope.kind == OpeningKind::Window && self.all_typed),
            "Pane position requires every selected opening to be a typed window",
        )?;
        ensure(
            self.lite_side == Override::Keep || self.all_side_lites,
            "Fixed lite side requires a sidelight on every selected opening",
        )?;
        let mut candidate = model.clone();
        let mut hosts = BTreeSet::new();
        let flips = [
            (
                self.scope.kind == OpeningKind::Door && self.hinge == Orientation::Flip,
                DoorFlip::Hinge,
            ),
            (
                self.scope.kind == OpeningKind::Door && self.swing == Orientation::Flip,
                DoorFlip::Swing,
            ),
            (self.pane_position == Override::Flip, DoorFlip::Pane),
            (self.lite_side == Override::Flip, DoorFlip::Lite),
        ];
        let needs_effective = flips.iter().any(|(enabled, _)| *enabled)
            || self.fields.iter().any(|field| field.mode == Mode::Adjust);
        for &id in &self.scope.ids {
            let source = &model.openings[&id].parameters;
            let effective = needs_effective
                .then(|| model.resolve_opening(source))
                .transpose()?;
            let mut parameters = source.clone();
            if station_delta != 0.0 {
                ensure(
                    !model.opening_clearances.contains_key(&id),
                    format!("Opening {id} has a locked host-end clearance"),
                )?;
                parameters.offset += station_delta;
            }
            for (index, field) in self.fields.iter().enumerate() {
                if index == 2 && self.scope.kind == OpeningKind::Door {
                    continue;
                }
                field
                    .apply(
                        &mut parameters,
                        index,
                        self.all_typed,
                        effective.as_ref(),
                        model,
                    )
                    .map_err(|e| Error::Invalid(format!("Opening {id}: {e}")))?;
            }
            if self.scope.kind == OpeningKind::Door {
                if let Orientation::Set(hinge) = self.hinge {
                    parameters.hinge = hinge;
                }
                if let Orientation::Set(swing) = self.swing {
                    parameters.swing = swing;
                }
            }
            self.pane_position
                .apply(&mut parameters.pane_position_override);
            self.lite_side.apply(&mut parameters.lite_side_override);
            if let Some(resolved) = &effective {
                for (enabled, flip) in flips {
                    let centered_pane = matches!(flip, DoorFlip::Pane)
                        && resolved.pane_position == WindowPanePosition::Center;
                    if enabled && !centered_pane {
                        parameters = flip
                            .parameters(&parameters, resolved)
                            .map_err(|e| Error::Invalid(format!("Opening {id}: {e}")))?;
                    }
                }
            }
            parameters.open_state = match self.pose {
                PoseEdit::Keep => source.open_state,
                PoseEdit::Default => OpeningState::Default,
                PoseEdit::Close => closed_pose(model, source)
                    .map_err(|e| Error::Invalid(format!("Opening {id}: {e}")))?,
            };
            hosts.insert(parameters.host);
            candidate.openings.get_mut(&id).unwrap().parameters = parameters;
        }
        if self.space_evenly {
            ensure(
                self.can_space_evenly,
                "Select at least three openings on the same wall to space them evenly",
            )?;
            candidate.settle_opening_clearances(model)?;
            space_selected_openings(model, &mut candidate, &self.scope.ids)?;
        }
        let commands = self
            .scope
            .ids
            .iter()
            .filter_map(|&id| {
                let parameters = &candidate.openings[&id].parameters;
                if parameters == &model.openings[&id].parameters {
                    None
                } else {
                    Some(Command::UpdateOpening {
                        id,
                        parameters: parameters.clone(),
                    })
                }
            })
            .collect();
        self.scope.finish(model, candidate, commands, hosts)
    }
}

fn space_selected_openings(
    original: &Model,
    candidate: &mut Model,
    ids: &BTreeSet<Id>,
) -> Result<()> {
    let mut ids: Vec<_> = ids.iter().copied().collect();
    ids.sort_by(|a, b| {
        original.openings[a]
            .parameters
            .offset
            .total_cmp(&original.openings[b].parameters.offset)
    });
    let widths = ids
        .iter()
        .map(|id| {
            candidate
                .resolve_opening(&candidate.openings[id].parameters)
                .map(|opening| opening.width)
        })
        .collect::<Result<Vec<_>>>()?;
    let first = candidate.openings[&ids[0]].parameters.offset;
    let last_index = ids.len() - 1;
    let last = candidate.openings[&ids[last_index]].parameters.offset;
    let occupied: f64 = widths[..last_index].iter().sum();
    let gap = (last - first - occupied) / last_index as f64;
    ensure(
        gap.is_finite() && gap >= 0.001,
        "The outer openings leave less than 1 mm of clearance per gap",
    )?;
    let mut offset = first + widths[0] + gap;
    for index in 1..last_index {
        let id = ids[index];
        let current = candidate.openings[&id].parameters.offset;
        if (current - offset).abs() > 1e-9 {
            ensure(
                !candidate.opening_clearances.contains_key(&id),
                format!("Opening {id} has a locked host-end clearance"),
            )?;
            candidate.openings.get_mut(&id).unwrap().parameters.offset = offset;
        }
        offset += widths[index] + gap;
    }
    Ok(())
}

impl DesktopApp {
    pub(crate) fn begin_opening_batch_edit(&mut self) {
        self.start_instance_edit(Draft::begin(self));
    }

    fn begin_equal_gaps(&mut self) {
        self.start_instance_edit(Draft::spacing(self));
    }

    fn start_instance_edit(&mut self, draft: Result<Draft>) {
        match draft {
            Ok(draft) => {
                self.cancel_plan_wall();
                self.cancel_opening_placement();
                self.cancel_opening_controls();
                self.cancel_aligned_dimension();
                self.plans.crop.mode = None;
                self.plans.column_placement = None;
                self.plans.casework_placement = None;
                self.plans.floor_sketch = None;
                self.plans.floor_hole_sketch = None;
                self.plans.ceiling_draft = None;
                self.plans.section_placement = None;
                self.plans.room_placement_active = false;
                self.plans.area_selection.cancel();
                self.opening_draft = None;
                self.plans.opening_batch_edit = Some(draft);
            }
            Err(e) => self.report(Err(e), ""),
        }
    }

    pub(super) fn validate_opening_batch_edit(&mut self, ctx: &egui::Context) {
        if self.plans.opening_batch_edit.is_some() && ctx.input(|i| i.pointer.primary_down()) {
            self.plans.opening_batch_edit_claimed = true;
        }
        if self
            .plans
            .opening_batch_edit
            .as_ref()
            .is_some_and(|d| !d.scope.current(self))
            || ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.plans.opening_batch_edit = None;
        }
    }

    pub(super) fn apply_opening_batch_edit(&mut self) -> Result<()> {
        let draft = self
            .plans
            .opening_batch_edit
            .as_ref()
            .ok_or_else(|| Error::Invalid("No instance edit draft".into()))?;
        if !draft.scope.current(self) {
            self.plans.opening_batch_edit = None;
            return Err(Error::Invalid("Instance edit context changed".into()));
        }
        let preview = draft.candidate(self.editor.document.model())?;
        if !preview.commands.is_empty() {
            self.editor.document.execute(
                if draft.gap_action.is_some() {
                    "Change equal opening gaps"
                } else {
                    "Edit selected instances"
                },
                preview.commands,
            )?;
            self.plans.opening_batch_edit = None;
            self.editor.regenerate().map_err(|error| {
                Error::Invalid(format!(
                    "Opening instances changed, but the scene could not refresh: {error}"
                ))
            })?;
        } else {
            self.plans.opening_batch_edit = None;
        }
        Ok(())
    }

    pub(super) fn opening_batch_edit_dialog(&mut self, ctx: &egui::Context) {
        self.validate_opening_batch_edit(ctx);
        let Some(mut draft) = self.plans.opening_batch_edit.take() else {
            return;
        };
        let mut apply = false;
        let mut cancel = false;
        let spacing = draft.gap_action.is_some();
        let title = if spacing {
            "Equal opening gaps"
        } else {
            "Edit selected instances"
        };
        egui::Window::new(title)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_max_width(370.);
                egui::ScrollArea::vertical()
                    .max_height((ctx.content_rect().height() - 130.).max(150.))
                    .show(ui, |ui| {
                        if let Some(mut action) = draft.gap_action {
                            use os_model::GapExtent::{OuterOpenings, WallEnds};
                            ui.label(format!("{} openings on one wall", draft.scope.ids.len()));
                            ui.radio_value(&mut action, GapAction::Lock(WallEnds), "Include both wall ends");
                            ui.add_enabled_ui(draft.can_space_evenly, |ui| {
                                ui.radio_value(&mut action, GapAction::Lock(OuterOpenings), "Between outer openings");
                            });
                            ui.radio_value(&mut action, GapAction::Release, "Release equal spacing");
                            if Some(action) != draft.gap_action {
                                draft.gap_action = Some(action);
                                draft.preview = draft.candidate(self.editor.document.model());
                            }
                            ui.label(match action {
                                GapAction::Lock(WallEnds) => "Keep all clear gaps equal as the wall length or opening widths change.",
                                GapAction::Lock(OuterOpenings) => "The first and last openings drive the gaps. Moving either anchor updates the openings between them.",
                                GapAction::Release => "Remove the entire spacing series for each selected member, including unselected members. Positions stay unchanged.",
                            });
                            match &draft.preview {
                                Ok(p) if p.commands.is_empty() => { ui.label("Equal spacing already applied."); }
                                Ok(p) => {
                                    if let Some(gap) = p.equal_gap {
                                        ui.strong(format!("EQ · {} gaps of {}", p.commands.len()+1,crate::plan_units::get(ui.ctx()).length(gap)));
                                    } else {
                                        ui.strong(format!("Release {} opening locks", p.commands.len()));
                                    }
                                }
                                Err(e) => { ui.colored_label(theme::ERROR, e.to_string()); }
                            }
                            return;
                        }
                        ui.label(format!(
                            "{} selected {:?} instance(s)",
                            draft.scope.ids.len(),
                            draft.scope.kind
                        ));
                        if draft.scope.is_project() {
                            ui.label("Entire project selection across levels and view visibility.");
                        }
                        ui.label(
                            "Only chosen fields change; Keep unchanged preserves each instance.",
                        );
                        for line in &draft.summary {
                            ui.label(line);
                        }
                        let previous = (
                            draft.fields.clone(),
                            draft.station_delta.clone(),
                            draft.space_evenly,
                            draft.hinge,
                            draft.swing,
                            draft.pane_position,
                            draft.lite_side,
                            draft.pose,
                        );
                        for (index, label) in ["Width (m)", "Height (m)", "Window sill (m)"]
                            .iter()
                            .enumerate()
                        {
                            if index == 2 && draft.scope.kind == OpeningKind::Door {
                                continue;
                            }
                            draft.fields[index].ui(ui, label, index, draft.all_typed);
                        }
                        ui.horizontal_wrapped(|ui| {
                            let label = ui.label("Move along host (m)");
                            ui.add(egui::TextEdit::singleline(&mut draft.station_delta)
                                .id(egui::Id::new("opening_batch_station_delta"))
                                .hint_text("Keep unchanged")
                                .desired_width(105.)
                                .char_limit(64))
                                .labelled_by(label.id)
                                .on_hover_text("Positive moves toward each wall’s End. Negative moves toward its Start.");
                        });
                        if draft.can_space_evenly {
                            ui.checkbox(&mut draft.space_evenly, "Space evenly along host")
                                .on_hover_text("Equalize the gaps between jambs, keeping the first and last selected openings fixed.");
                        }
                        if draft.scope.kind == OpeningKind::Door {
                            ui.label("Handing uses each host's Start → End frame.");
                            choice(
                                ui,
                                "Door hinge",
                                "Flip hinge",
                                &mut draft.hinge,
                                [
                                    (os_model::DoorHinge::Start, "Start"),
                                    (os_model::DoorHinge::End, "End"),
                                ],
                            );
                            choice(
                                ui,
                                "Door swing",
                                "Flip swing",
                                &mut draft.swing,
                                [
                                    (os_model::DoorSwing::Left, "Left"),
                                    (os_model::DoorSwing::Right, "Right"),
                                ],
                            );
                        }
                        if draft.scope.kind == OpeningKind::Window && draft.all_typed {
                            draft.pane_position.ui(
                                ui,
                                "Pane position",
                                "Flip pane side",
                                [
                                    (WindowPanePosition::Center, "Center"),
                                    (WindowPanePosition::LeftFace, "Left face"),
                                    (WindowPanePosition::RightFace, "Right face"),
                                ],
                            );
                        }
                        if draft.all_side_lites {
                            draft.lite_side.ui(
                                ui,
                                "Fixed lite side",
                                "Flip lite side",
                                [(LiteSide::Start, "Start"), (LiteSide::End, "End")],
                            );
                        }
                        if draft.all_support_pose || draft.has_explicit_pose {
                            draft.pose.ui(ui, draft.all_support_pose);
                        }
                        if previous
                            != (
                                draft.fields.clone(),
                                draft.station_delta.clone(),
                                draft.space_evenly,
                                draft.hinge,
                                draft.swing,
                                draft.pane_position,
                                draft.lite_side,
                                draft.pose,
                            )
                        {
                            draft.preview = draft.candidate(self.editor.document.model());
                        }
                        match &draft.preview {
                            Ok(p) => {
                                ui.label(format!("{} instance(s) will change", p.commands.len()));
                            }
                            Err(e) => {
                                ui.colored_label(theme::ERROR, e.to_string());
                            }
                        }
                    });
                ui.horizontal(|ui| {
                    apply = ui
                        .add_enabled(draft.preview.as_ref().is_ok_and(|p| !spacing || !p.commands.is_empty()), egui::Button::new(if spacing { "Apply spacing" } else { "Apply instances" }))
                        .clicked();
                    cancel = ui.button("Cancel instance edit").clicked();
                });
            });
        if !cancel {
            self.plans.opening_batch_edit = Some(draft);
        }
        if apply {
            let result = self.apply_opening_batch_edit();
            self.report(result, "Opening instances updated.");
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PoseEdit {
    Keep,
    Close,
    Default,
}

impl PoseEdit {
    fn label(self) -> &'static str {
        match self {
            Self::Keep => "Keep unchanged",
            Self::Close => "Close openings",
            Self::Default => "Use default pose",
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, can_close: bool) {
        egui::ComboBox::from_label("Opening pose")
            .selected_text(self.label())
            .show_ui(ui, |ui| {
                ui.selectable_value(self, Self::Keep, Self::Keep.label());
                ui.add_enabled_ui(can_close, |ui| {
                    ui.selectable_value(self, Self::Close, Self::Close.label())
                })
                .inner
                .on_disabled_hover_text(
                    "Closing requires every selected opening to support pose editing.",
                );
                ui.selectable_value(self, Self::Default, Self::Default.label())
                    .on_hover_text("Restore the default pose: doors at 90°, windows closed.");
            });
    }
}

fn closed_pose(model: &Model, parameters: &OpeningParams) -> Result<OpeningState> {
    let opening = model.resolve_opening(parameters)?;
    let host = model.resolve_wall(opening.host)?;
    ensure(
        opening.supports_open_state(&host.parameters),
        "This opening does not support pose editing",
    )?;
    Ok(
        match (
            opening.kind,
            opening.family.door_leaves,
            opening.window_operation,
        ) {
            (OpeningKind::Door, DoorLeaves::Single, _) => OpeningState::DoorAngle(0.),
            (OpeningKind::Door, DoorLeaves::Paired { .. }, _) => OpeningState::DoorPairAngles {
                active_degrees: 0.,
                inactive_degrees: 0.,
            },
            (OpeningKind::Window, _, WindowOperation::Sliding) => OpeningState::SlidingFraction(0.),
            (OpeningKind::Window, _, WindowOperation::Casement) => OpeningState::CasementAngle(0.),
            (OpeningKind::Window, _, WindowOperation::PairedCasement { .. }) => {
                OpeningState::CasementPairAngles {
                    start_degrees: 0.,
                    end_degrees: 0.,
                }
            }
            (OpeningKind::Window, _, WindowOperation::Fixed) => {
                return Err(Error::Invalid("Fixed windows have no operable pose".into()));
            }
        },
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Override<T> {
    Keep,
    Inherit,
    Set(T),
    Flip,
}

impl<T: Copy + PartialEq> Override<T> {
    fn apply(self, value: &mut Option<T>) {
        match self {
            Self::Keep | Self::Flip => (),
            Self::Inherit => *value = None,
            Self::Set(position) => *value = Some(position),
        }
    }

    fn ui<const N: usize>(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        flip: &str,
        options: [(T, &str); N],
    ) {
        let selected = match *self {
            Self::Keep => "Keep unchanged",
            Self::Inherit => "Use type default",
            Self::Flip => flip,
            Self::Set(value) => options.iter().find(|(item, _)| *item == value).unwrap().1,
        };
        egui::ComboBox::from_label(label)
            .selected_text(selected)
            .show_ui(ui, |ui| {
                ui.selectable_value(self, Self::Keep, "Keep unchanged");
                ui.selectable_value(self, Self::Inherit, "Use type default");
                ui.selectable_value(self, Self::Flip, flip);
                for (value, name) in options {
                    ui.selectable_value(self, Self::Set(value), name);
                }
            });
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Mode {
    #[default]
    Keep,
    Set,
    Adjust,
    Inherit,
    SillElevation,
    HeadElevation,
}

impl Mode {
    fn label(self) -> &'static str {
        match self {
            Self::Keep => "Keep unchanged",
            Self::Set => "Set value",
            Self::Adjust => "Adjust by",
            Self::Inherit => "Inherit assigned type",
            Self::SillElevation => "Set sill elevation",
            Self::HeadElevation => "Set head elevation",
        }
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct Field {
    pub mode: Mode,
    pub text: String,
}

impl Field {
    fn apply(
        &self,
        p: &mut OpeningParams,
        index: usize,
        all_typed: bool,
        effective: Option<&ResolvedOpening>,
        model: &Model,
    ) -> Result<()> {
        if self.mode == Mode::Keep {
            return Ok(());
        }
        ensure(
            self.mode != Mode::Inherit || all_typed,
            "Inherit requires every selected instance to be typed",
        )?;
        let value = if self.mode == Mode::Inherit {
            None
        } else {
            let entered = crate::length_input::metres(&self.text)
                .map_err(|_| Error::Invalid("Enter metres, feet or inches".into()))?;
            let value = match self.mode {
                Mode::Adjust => {
                    let effective =
                        effective.expect("relative fields resolve the original opening");
                    let base = match index {
                        0 => effective.width,
                        1 => effective.height,
                        _ => effective.sill,
                    };
                    let adjusted = base + entered;
                    if adjusted == base {
                        return Ok(());
                    }
                    adjusted
                }
                Mode::SillElevation | Mode::HeadElevation => {
                    ensure(
                        index == 2,
                        "Project elevation requires the window sill field",
                    )?;
                    let opening = model.resolve_opening(p)?;
                    let level = model
                        .walls
                        .get(&p.host)
                        .and_then(|wall| model.levels.get(&wall.parameters.level))
                        .ok_or_else(|| {
                            Error::Invalid("The opening host level is unavailable".into())
                        })?;
                    let base = level.parameters.elevation;
                    let head = if self.mode == Mode::HeadElevation {
                        opening.height
                    } else {
                        0.0
                    };
                    if (entered - (base + opening.sill + head)).abs() <= 1e-9 {
                        return Ok(());
                    }
                    (entered - base) - head
                }
                _ => entered,
            };
            ensure(
                value.is_finite() && value >= if index == 2 { 0. } else { 0.001 },
                "Use a finite value: width/height at least 0.001 m; sill at least 0 m",
            )?;
            Some(value)
        };
        match &mut p.definition {
            OpeningDefinition::Typed { .. } => {
                *match index {
                    0 => &mut p.width_override,
                    1 => &mut p.height_override,
                    _ => &mut p.sill_override,
                } = value;
            }
            OpeningDefinition::Legacy {
                width,
                height,
                sill,
                ..
            } => {
                *match index {
                    0 => width,
                    1 => height,
                    _ => sill,
                } = value
                    .ok_or_else(|| Error::Invalid("Legacy dimensions cannot inherit".into()))?;
            }
        }
        Ok(())
    }

    fn ui(&mut self, ui: &mut egui::Ui, label: &str, index: usize, all_typed: bool) {
        ui.push_id(index, |ui| {
            egui::ComboBox::from_label(label)
                .selected_text(self.mode.label())
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.mode, Mode::Keep, "Keep unchanged");
                    ui.selectable_value(&mut self.mode, Mode::Set, "Set value");
                    ui.add_enabled_ui(all_typed, |ui| {
                        ui.selectable_value(&mut self.mode, Mode::Inherit, "Inherit assigned type");
                    })
                    .response
                    .on_disabled_hover_text(
                        "Inherit is unavailable because the selection includes legacy openings.",
                    );
                    ui.selectable_value(&mut self.mode, Mode::Adjust, "Adjust by")
                        .on_hover_text(
                            "Add a signed distance in metres to each opening’s current dimension.",
                        );
                    if index == 2 {
                        for mode in [Mode::SillElevation, Mode::HeadElevation] {
                            ui.selectable_value(&mut self.mode, mode, mode.label())
                                .on_hover_text("Set an elevation in metres from project zero.");
                        }
                    }
                });
            if !all_typed {
                ui.small("Legacy selection: Inherit unavailable.");
            }
            if !matches!(self.mode, Mode::Keep | Mode::Inherit) {
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.text)
                        .id(egui::Id::new(("opening_batch_value", index)))
                        .char_limit(64)
                        .desired_width(130.),
                );
                if response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    response.surrender_focus();
                }
            }
        });
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Orientation<T> {
    Keep,
    Set(T),
    Flip,
}

fn choice<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    label: &str,
    flip: &str,
    value: &mut Orientation<T>,
    options: [(T, &str); 2],
) {
    let selected = match *value {
        Orientation::Keep => "Keep unchanged",
        Orientation::Flip => flip,
        Orientation::Set(current) => options.iter().find(|(item, _)| *item == current).unwrap().1,
    };
    egui::ComboBox::from_label(label)
        .selected_text(selected)
        .show_ui(ui, |ui| {
            ui.selectable_value(value, Orientation::Keep, "Keep unchanged");
            ui.selectable_value(value, Orientation::Flip, flip);
            for (item, name) in options {
                ui.selectable_value(value, Orientation::Set(item), name);
            }
        });
}

fn common(values: &[String]) -> String {
    if values.iter().all(|v| v == &values[0]) {
        values[0].clone()
    } else {
        "Mixed".into()
    }
}

fn summary(model: &Model, ids: &BTreeSet<Id>, kind: OpeningKind) -> Result<Vec<String>> {
    let mut result = Vec::new();
    for (index, name) in ["Width", "Height", "Window sill"].iter().enumerate() {
        if index == 2 && kind == OpeningKind::Door {
            continue;
        }
        let mut values = Vec::new();
        let mut states = Vec::new();
        for id in ids {
            let p = &model.openings[id].parameters;
            let r = model.resolve_opening(p)?;
            values.push(
                match index {
                    0 => r.width,
                    1 => r.height,
                    _ => r.sill,
                }
                .to_string(),
            );
            let pin = match index {
                0 => p.width_override,
                1 => p.height_override,
                _ => p.sill_override,
            };
            states.push(
                if p.type_id().is_none() {
                    "Legacy"
                } else if pin.is_some() {
                    "Pinned"
                } else {
                    "Inherited"
                }
                .to_string(),
            );
        }
        result.push(format!(
            "{name}: {} m · {}",
            common(&values),
            common(&states)
        ));
    }
    if kind == OpeningKind::Door {
        result.push(format!(
            "Door hinge: {}",
            common(
                &ids.iter()
                    .map(|id| format!("{:?}", model.openings[id].parameters.hinge))
                    .collect::<Vec<_>>()
            )
        ));
        result.push(format!(
            "Door swing: {}",
            common(
                &ids.iter()
                    .map(|id| format!("{:?}", model.openings[id].parameters.swing))
                    .collect::<Vec<_>>()
            )
        ));
    }
    Ok(result)
}

impl DesktopApp {
    pub(crate) fn opening_batch_properties(&mut self, ui: &mut egui::Ui) -> bool {
        let model = self.editor.document.model();
        // Keep the established single-instance Properties layout intact. The
        // Architecture ribbon still exposes the batch editor for one opening.
        if self.selected_ids.len() < 2
            || !self
                .selected_ids
                .iter()
                .all(|id| model.openings.contains_key(id))
        {
            return false;
        }
        let kinds = self
            .selected_ids
            .iter()
            .filter_map(|id| {
                model
                    .resolve_opening(&model.openings[id].parameters)
                    .ok()
                    .map(|r| r.kind)
            })
            .collect::<Vec<_>>();
        if kinds.len() != self.selected_ids.len() {
            return false;
        }
        let first = model.openings[self.selected_ids.first().unwrap()]
            .parameters
            .host;
        let can_space = self
            .selected_ids
            .iter()
            .all(|id| model.openings[id].parameters.host == first);
        let mixed = !kinds.iter().all(|k| *k == kinds[0]);
        if mixed {
            if can_space {
                ui.label(format!("{} doors and windows", self.selected_ids.len()));
                if ui.button("Equal spacing…").clicked() {
                    self.begin_equal_gaps();
                }
            }
            return can_space;
        }
        ui.label(format!(
            "{} {:?} instance(s)",
            self.selected_ids.len(),
            kinds[0]
        ));
        let change_type =
            self.project_opening_selection && ui.button("Change type across project…").clicked();
        if let Ok(lines) = summary(model, &self.selected_ids, kinds[0]) {
            for line in lines {
                ui.label(line);
            }
        }
        if change_type {
            self.begin_opening_type_assignment();
        }
        let edit_label = if self.project_opening_selection {
            "Edit instances across project…"
        } else {
            "Edit selected instances…"
        };
        if ui.button(edit_label).clicked() {
            self.begin_opening_batch_edit();
        }
        if can_space && ui.button("Equal spacing…").clicked() {
            self.begin_equal_gaps();
        }
        true
    }
}
