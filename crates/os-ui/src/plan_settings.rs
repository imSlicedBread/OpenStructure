//! Revision-bound settings drafts: incomplete text never mutates the document.
use super::*;
use os_model::{PlanSettings, PlanViewBasis, PlanViewCrop, PlanViewRange, PlanVisibility};
mod element_overrides;
mod graphics;
#[cfg(test)]
mod rule_tests;
mod rules;
mod underlay;

const LABELS: [&str; 12] = [
    "Top offset (m)",
    "Cut offset (m)",
    "Bottom offset (m)",
    "Depth offset (m)",
    "Origin X (m)",
    "Origin Y (m)",
    "Rotation (rad)",
    "Scale denominator",
    "Crop min X (m)",
    "Crop min Y (m)",
    "Crop max X (m)",
    "Crop max Y (m)",
];

pub(super) struct PlanDraft {
    session: Id,
    revision: u64,
    view: Id,
    pub(super) name: String,
    level: Option<Id>,
    values: [String; 12],
    crop: bool,
    annotation_crop: bool,
    annotation_values: [String; 4],
    visibility: PlanVisibility,
    underlay: Option<os_model::PlanUnderlay>,
    hidden_project_links: BTreeSet<Id>,
    target_phase: Option<Id>,
    phase_filter: os_model::PhaseFilter,
    graphics: graphics::GraphicsDraft,
    element_overrides: element_overrides::ElementOverridesDraft,
    rules: rules::RulesDraft,
    error: Option<String>,
}
impl PlanDraft {
    pub(super) fn begin(editor: &Editor, id: Id) -> Result<Self> {
        let view = editor
            .document
            .model()
            .views
            .get(&id)
            .ok_or_else(|| Error::Invalid("plan view missing".into()))?;
        os_core::ensure(
            view.parameters.kind == os_model::ViewKind::Plan,
            "view is not a floor plan",
        )?;
        let s = view
            .parameters
            .plan
            .ok_or_else(|| Error::Invalid("plan settings missing".into()))?;
        let crop = s.crop.unwrap_or(PlanViewCrop {
            min: Point2::new(-10.0, -10.0),
            max: Point2::new(10.0, 10.0),
        });
        Ok(Self {
            session: editor.document.session_id(),
            revision: editor.document.revision(),
            view: id,
            name: view.parameters.name.clone(),
            level: view.parameters.level,
            values: [
                s.range.top,
                s.range.cut,
                s.range.bottom,
                s.range.depth,
                s.basis.origin.x,
                s.basis.origin.y,
                s.basis.rotation,
                s.scale_denominator,
                crop.min.x,
                crop.min.y,
                crop.max.x,
                crop.max.y,
            ]
            .map(|v| v.to_string()),
            crop: s.crop.is_some(),
            annotation_crop: s.annotation_crop.is_some(),
            annotation_values: {
                let c = s.annotation_crop.unwrap_or(crop);
                [c.min.x, c.min.y, c.max.x, c.max.y].map(|v| v.to_string())
            },
            visibility: s.visibility,
            underlay: s.underlay,
            hidden_project_links: editor
                .document
                .model()
                .plan_hidden_project_links
                .get(&id)
                .cloned()
                .unwrap_or_default(),
            target_phase: s.target_phase,
            phase_filter: s.phase_filter,
            graphics: graphics::GraphicsDraft::begin(editor.document.model(), id),
            element_overrides: element_overrides::ElementOverridesDraft::begin(
                editor.document.model(),
                id,
            ),
            error: None,
            rules: rules::RulesDraft::begin(editor.document.model(), id),
        })
    }
    fn apply(&self, editor: &mut Editor, active: Option<Id>) -> Result<()> {
        os_core::ensure(
            self.session == editor.document.session_id()
                && self.revision == editor.document.revision()
                && active == Some(self.view),
            "Plan draft is stale. Cancel and reopen Plan settings.",
        )?;
        let level = self
            .level
            .ok_or_else(|| Error::Invalid("Choose an associated level.".into()))?;
        let mut numbers = [0.0; 12];
        for (i, value) in self
            .values
            .iter()
            .enumerate()
            .take(if self.crop { 12 } else { 8 })
        {
            numbers[i] = value
                .trim()
                .parse::<f64>()
                .map_err(|_| Error::Invalid(format!("{} needs a number", LABELS[i])))?;
            os_core::ensure(
                numbers[i].is_finite(),
                format!("{} must be finite", LABELS[i]),
            )?;
        }
        let s = PlanSettings {
            annotation_crop: if self.annotation_crop {
                let mut a = [0.; 4];
                for (i, value) in self.annotation_values.iter().enumerate() {
                    a[i] = value.trim().parse().map_err(|_| {
                        Error::Invalid("Annotation crop coordinates need finite numbers".into())
                    })?;
                }
                Some(PlanViewCrop {
                    min: Point2::new(a[0], a[1]),
                    max: Point2::new(a[2], a[3]),
                })
            } else {
                None
            },
            view_type: editor.document.model().views[&self.view]
                .parameters
                .plan
                .ok_or_else(|| Error::Invalid("plan settings missing".into()))?
                .view_type,
            schema_version: os_model::PLAN_SETTINGS_VERSION,
            target_phase: self.target_phase,
            phase_filter: self.phase_filter,
            range: PlanViewRange {
                top: numbers[0],
                cut: numbers[1],
                bottom: numbers[2],
                depth: numbers[3],
            },
            basis: PlanViewBasis {
                origin: Point2::new(numbers[4], numbers[5]),
                rotation: numbers[6],
            },
            scale_denominator: numbers[7],
            crop: self.crop.then_some(PlanViewCrop {
                min: Point2::new(numbers[8], numbers[9]),
                max: Point2::new(numbers[10], numbers[11]),
            }),
            visibility: self.visibility,
            underlay: self.underlay,
        };
        let mut parameters = editor.document.model().views[&self.view].parameters.clone();
        parameters.name = self.name.clone();
        parameters.level = Some(level);
        parameters.plan = Some(s);
        let mut commands = self.graphics.commands(editor.document.model(), self.view);
        if let Some(command) = self
            .element_overrides
            .command(editor.document.model(), self.view)
        {
            commands.push(command);
        }
        if let Some(command) = self.rules.command(editor.document.model(), self.view) {
            commands.push(command);
        }
        let saved = editor
            .document
            .model()
            .plan_hidden_project_links
            .get(&self.view);
        if saved.map_or(!self.hidden_project_links.is_empty(), |hidden| {
            hidden != &self.hidden_project_links
        }) {
            commands.push(Command::SetPlanHiddenProjectLinks {
                view: self.view,
                hidden: self.hidden_project_links.clone(),
            });
        }
        commands.push(Command::UpdateView {
            id: self.view,
            parameters,
        });
        editor
            .document
            .execute("Update plan settings and graphics standards", commands)?;
        editor.regenerate()
    }
}

impl DesktopApp {
    pub(super) fn plan_settings_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.plan_draft.take() else {
            return;
        };
        let mut close = ctx.input(|input| input.key_pressed(egui::Key::Escape));
        egui::Modal::new(egui::Id::new("plan_settings_dialog")).show(ctx, |ui| {
            ui.set_width(410.0);
            let view_type = self
                .editor
                .document
                .model()
                .views
                .get(&draft.view)
                .and_then(|view| view.parameters.plan)
                .map(|settings| settings.view_type);
            ui.heading(match view_type {
                Some(os_model::PlanViewType::ReflectedCeilingPlan) => "Reflected ceiling plan settings",
                _ => "Floor plan settings",
            });
            ui.label("Apply changes as one undoable edit. Cancel keeps the saved settings.");
            let links = &self.editor.document.model().project_links;
            let height_before_links = ui.min_size().y;
            if !links.is_empty() {
                ui.collapsing("Project link visibility", |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("plan_project_link_visibility")
                        .max_height(120.0)
                        .show(ui, |ui| {
                            for (id, link) in links {
                                let p = &link.parameters;
                                let [x, y, z] = p.translation;
                                let mut visible = !draft.hidden_project_links.contains(id);
                                let label = format!("{} ({x:.2}, {y:.2}, {z:.2} m)", p.relative_path);
                                let response = ui.push_id(id, |ui| ui.checkbox(&mut visible, label)).inner;
                                if response.on_hover_text(format!("Instance {id}")).changed() {
                                    if visible {
                                        draft.hidden_project_links.remove(id);
                                    } else {
                                        draft.hidden_project_links.insert(*id);
                                    }
                                }
                            }
                        });
                });
            }
            let link_controls_height = (ui.min_size().y - height_before_links).max(0.0);
            // Reserve the viewport on the first layout pass. Otherwise a centered
            // modal grows a row per frame and a quick click hits the next field.
            let form_height = (ctx.content_rect().height() - 230.0 - link_controls_height).max(120.0);
            egui::ScrollArea::vertical().id_salt("plan_settings_scroll")
                .min_scrolled_height(form_height).max_height(form_height).show(ui, |ui| {
                egui::Grid::new("plan_settings_fields").num_columns(2).show(ui, |ui| {
                    ui.label("Plan name");
                    ui.add(egui::TextEdit::singleline(&mut draft.name).char_limit(256).desired_width(220.0)); ui.end_row();
                    ui.label("Associated level");
                    egui::ComboBox::from_id_salt("plan_settings_level")
                        .selected_text(draft.level.and_then(|id| self.editor.document.model().levels.get(&id))
                            .map_or("Choose level", |l| l.parameters.name.as_str()))
                        .show_ui(ui, |ui| {
                            for (id, level) in &self.editor.document.model().levels {
                                ui.selectable_value(&mut draft.level,Some(*id),&level.parameters.name);
                            }
                        }); ui.end_row();
                    draft.underlay_controls(ui, self.editor.document.model());
                    ui.label("Target phase");
                    egui::ComboBox::from_id_salt("plan_target_phase")
                        .selected_text(draft.target_phase.and_then(|id| self.editor.document.model().phases.get(&id))
                            .map_or("Latest phase", |phase| phase.parameters.name.as_str()))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut draft.target_phase, None, "Latest phase");
                            for phase in self.editor.document.model().ordered_phases() {
                                ui.selectable_value(&mut draft.target_phase, Some(phase.id()), &phase.parameters.name);
                            }
                        }); ui.end_row();
                    ui.label("Phase filter");
                    egui::ComboBox::from_id_salt("plan_phase_filter")
                        .height(os_model::PhaseFilter::PRESETS.len() as f32 * (ui.spacing().interact_size.y + ui.spacing().item_spacing.y))
                        .selected_text(draft.phase_filter.label())
                        .show_ui(ui, |ui| {
                            for &filter in os_model::PhaseFilter::PRESETS.iter() {
                                ui.selectable_value(&mut draft.phase_filter, filter, filter.label());
                            }
                        }); ui.end_row();
                    for (i,label) in LABELS.iter().enumerate().take(8) {
                        ui.label(*label);
                        ui.add(egui::TextEdit::singleline(&mut draft.values[i]).char_limit(128).desired_width(220.0)); ui.end_row();
                    }
                });
                ui.label("Offsets are relative to the level. Rotation is horizontal yaw; scale is 1:N, not screen zoom.");
                ui.collapsing("Graphics templates (saved standards)", |ui| {
                    draft.graphics.ui(ui, self.editor.document.model(), draft.view);
                });
                ui.collapsing("Per-element graphics overrides", |ui| {
                    draft
                        .element_overrides
                        .ui(ui, self.editor.document.model(), draft.view);
                });
                if self.editor.document.model().plan_graphics_rules_compatible(draft.view) {
                    ui.collapsing("Rule-based graphics", |ui| draft.rules.ui(ui));
                }
                ui.checkbox(&mut draft.visibility.walls,"Show native walls");
                ui.checkbox(&mut draft.visibility.doors,"Show doors");
                ui.checkbox(&mut draft.visibility.windows,"Show windows");
                ui.checkbox(&mut draft.visibility.ceilings,"Show ceilings in reflected views");
                ui.checkbox(&mut draft.visibility.extensions,"Show extension elements / unavailable warnings");
                ui.checkbox(&mut draft.crop,"Enable rectangular crop");
                if draft.crop {
                    egui::Grid::new("plan_crop_fields").num_columns(2).show(ui, |ui| {
                        for (i,label) in LABELS.iter().enumerate().skip(8) {
                            ui.label(*label);
                            ui.add(egui::TextEdit::singleline(&mut draft.values[i]).char_limit(128).desired_width(220.0)); ui.end_row();
                        }
                    });
                    ui.label("Crop coordinates use the rotated view plane, in metres.");
                }
                if view_type == Some(os_model::PlanViewType::FloorPlan) {
                    let enabled = ui.checkbox(&mut draft.annotation_crop, "Enable annotation crop");
                    if enabled.changed() && draft.annotation_crop {
                        draft.annotation_values = std::array::from_fn(|i| draft.values[i + 8].clone());
                    }
                    if draft.annotation_crop {
                        ui.label("Requires a model crop. Expand these bounds to place annotations outside it.");
                        egui::Grid::new("annotation_crop_fields").num_columns(2).show(ui, |ui| {
                            for (i, label) in ["Annotation min X (m)", "Annotation min Y (m)", "Annotation max X (m)", "Annotation max Y (m)"].iter().enumerate() {
                                ui.label(*label);
                                ui.add(egui::TextEdit::singleline(&mut draft.annotation_values[i]).desired_width(220.));
                                ui.end_row();
                            }
                        });
                    }
                }
            });
            if let Some(error) = &draft.error { ui.colored_label(theme::ERROR,error); }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Cancel plan settings").clicked() { close = true; }
                if ui.button("Apply plan settings").clicked() {
                    match draft.apply(&mut self.editor,self.plans.active) {
                        Ok(()) => {
                            close = true;
                            self.focus_plan(Some(draft.view));
                            self.cancel_opening_placement();
                            self.cancel_opening_controls();
                            self.opening_draft = None;
                            self.discard_hidden_opening_interaction();
                            self.report(Ok(()),"Plan settings applied.");
                            ctx.request_repaint();
                        }
                        Err(error) => draft.error = Some(error.to_string()),
                    }
                }
            });
        });
        if !close {
            self.plan_draft = Some(draft);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn project_link_visibility_drafts_apply_only_to_the_active_plan() {
        let mut editor = Editor::new().unwrap();
        let level = *editor.document.model().levels.keys().next().unwrap();
        let floor = editor.create_floor_plan("Floor", level).unwrap();
        let rcp = editor
            .create_reflected_ceiling_plan("Ceilings", level)
            .unwrap();
        let link = os_model::ProjectLink::new(
            "core.project_link",
            os_model::ProjectLinkParams {
                relative_path: "attached.osb".into(),
                source_project: Id::new(),
                source_sha256: "a".repeat(64),
                phase_map: Default::default(),
                translation: [0.; 3],
                yaw: 0.,
                room_bounding: true,
                room_level_map: Default::default(),
            },
        );
        let link_id = link.id();
        editor
            .command("Attach", Command::AddProjectLink(link))
            .unwrap();
        let mut draft = PlanDraft::begin(&editor, rcp).unwrap();
        draft.hidden_project_links.insert(link_id);
        assert!(editor.document.model().plan_hidden_project_links.is_empty());
        assert!(draft.apply(&mut editor, Some(floor)).is_err());
        let history = editor.document.history_stats().undo_entries;
        draft.apply(&mut editor, Some(rcp)).unwrap();
        assert_eq!(editor.document.history_stats().undo_entries, history + 1);
        assert!(
            PlanDraft::begin(&editor, floor)
                .unwrap()
                .hidden_project_links
                .is_empty()
        );
        let mut reopen = PlanDraft::begin(&editor, rcp).unwrap();
        assert_eq!(reopen.hidden_project_links, [link_id].into_iter().collect());
        reopen.hidden_project_links.clear();
        reopen.apply(&mut editor, Some(rcp)).unwrap();
        assert!(editor.document.model().plan_hidden_project_links.is_empty());
        editor.undo().unwrap();
        assert_eq!(
            editor.document.model().plan_hidden_project_links[&rcp],
            [link_id].into_iter().collect()
        );
        assert!(
            editor.document.model().project_links[&link_id]
                .parameters
                .room_bounding
        );
    }

    #[test]
    fn annotation_crop_staged_settings_validate_atomically_and_disable() {
        let mut editor = Editor::new().unwrap();
        let level = *editor.document.model().levels.keys().next().unwrap();
        let view = editor.create_floor_plan("Annotations", level).unwrap();
        let before = editor.document.model().clone();
        let mut draft = PlanDraft::begin(&editor, view).unwrap();
        draft.annotation_crop = true;
        draft.annotation_values = ["-2", "-2", "2", "2"].map(str::to_owned);
        assert!(draft.apply(&mut editor, Some(view)).is_err());
        assert_eq!(editor.document.model(), &before);
        draft.crop = true;
        draft.values[8..12].clone_from_slice(&["-1", "-1", "1", "1"].map(str::to_owned));
        draft.apply(&mut editor, Some(view)).unwrap();
        let changed = editor.document.model().clone();
        let mut draft = PlanDraft::begin(&editor, view).unwrap();
        draft.values[10] = "3".into();
        assert!(draft.apply(&mut editor, Some(view)).is_err());
        assert_eq!(editor.document.model(), &changed);
        draft.annotation_crop = false;
        draft.apply(&mut editor, Some(view)).unwrap();
        assert!(
            editor.document.model().views[&view]
                .parameters
                .plan
                .unwrap()
                .annotation_crop
                .is_none()
        );
        editor.undo().unwrap();
        assert_eq!(editor.document.model(), &changed);
    }
    #[test]
    fn plan_draft_is_atomic_and_rejects_invalid_and_stale_values() {
        let mut editor = Editor::new().unwrap();
        let level = *editor.document.model().levels.keys().next().unwrap();
        let view = editor.create_floor_plan("Plan", level).unwrap();
        let original = editor.document.model().clone();
        let mut draft = PlanDraft::begin(&editor, view).unwrap();
        draft.name = "Renamed plan".into();
        for invalid in ["-", "NaN", "inf", "1e999", "-10"] {
            draft.values[0] = invalid.into();
            assert!(draft.apply(&mut editor, Some(view)).is_err());
            assert_eq!(editor.document.model(), &original);
        }
        draft.values = [
            "4", "2", "0.2", "-2", "12.3", "45.6", "0.3", "50", "-1", "-2", "7", "8",
        ]
        .map(str::to_owned);
        draft.crop = true;
        draft.visibility.walls = false;
        draft.visibility.doors = false;
        draft.visibility.windows = false;
        draft.apply(&mut editor, Some(view)).unwrap();
        let changed = editor.document.model().clone();
        assert_eq!(changed.views[&view].parameters.name, "Renamed plan");
        assert_eq!(changed.views[&view].parameters.settings_revision, 1);
        assert_eq!(
            changed.views[&view].parameters.plan.unwrap().basis.rotation,
            0.3
        );
        assert!(draft.apply(&mut editor, Some(view)).is_err());
        editor.undo().unwrap();
        assert_eq!(editor.document.model(), &original);
        assert!(draft.apply(&mut editor, Some(view)).is_err());
        // Opening and applying an unchanged form must not clear the redo branch.
        PlanDraft::begin(&editor, view)
            .unwrap()
            .apply(&mut editor, Some(view))
            .unwrap();
        editor.redo().unwrap();
        assert_eq!(editor.document.model(), &changed);
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("plan-draft.osb");
        editor.save(&path).unwrap();
        editor.open(&path).unwrap();
        assert_eq!(editor.document.model(), &changed);
        let restored = PlanDraft::begin(&editor, view).unwrap();
        assert_eq!(restored.values, draft.values);
        assert!(restored.crop);
        assert!(!restored.visibility.walls);
        assert!(!restored.visibility.doors);
        assert!(!restored.visibility.windows);
        let draft = PlanDraft::begin(&editor, view).unwrap();
        assert!(draft.apply(&mut editor, None).is_err());
        editor.document = Document::from_model(changed).unwrap();
        assert!(draft.apply(&mut editor, Some(view)).is_err());
    }

    #[test]
    fn graphics_templates_link_views_propagate_history_and_survive_reopen() {
        let mut editor = Editor::new().unwrap();
        let level = *editor.document.model().levels.keys().next().unwrap();
        let wall = os_model::Wall::new(
            os_walls::WALL_TYPE,
            os_model::WallParams {
                name: "Graphics wall".into(),
                path: os_model::WallPath::Straight {
                    start: os_core::Point2::new(-4.0, 0.0),
                    end: os_core::Point2::new(4.0, 0.0),
                },
                thickness: 0.2,
                height: 3.0,
                level,
                material: None,
            },
        );
        let wall_id = wall.id();
        editor
            .command("Add graphics test wall", Command::AddWall(wall))
            .unwrap();
        let door = os_model::Opening::new(
            "core.opening",
            os_model::OpeningParams {
                open_state: Default::default(),
                width_override: None,
                height_override: None,
                sill_override: None,
                pane_position_override: None,
                lite_side_override: None,
                name: "Graphics door".into(),
                host: wall_id,
                offset: 0.5,
                definition: os_model::OpeningDefinition::Legacy {
                    kind: os_model::OpeningKind::Door,
                    width: 0.9,
                    height: 2.1,
                    sill: 0.0,
                },
                hinge: os_model::DoorHinge::Start,
                swing: os_model::DoorSwing::Left,
            },
        );
        let door_id = door.id();
        editor
            .command("Add graphics test door", Command::AddOpening(door))
            .unwrap();
        let window = os_model::Opening::new(
            "core.opening",
            os_model::OpeningParams {
                open_state: Default::default(),
                width_override: None,
                height_override: None,
                sill_override: None,
                pane_position_override: None,
                lite_side_override: None,
                name: "Graphics window".into(),
                host: wall_id,
                offset: 3.0,
                definition: os_model::OpeningDefinition::Legacy {
                    kind: os_model::OpeningKind::Window,
                    width: 1.2,
                    height: 1.2,
                    sill: 0.8,
                },
                hinge: os_model::DoorHinge::Start,
                swing: os_model::DoorSwing::Left,
            },
        );
        let window_id = window.id();
        editor
            .command("Add graphics test window", Command::AddOpening(window))
            .unwrap();
        let slab = os_model::Floor::new(
            "core.floor",
            os_model::FloorParams {
                name: "Graphics slab".into(),
                level,
                material: None,
                boundary: vec![
                    os_core::Point2::new(-3.0, -2.0),
                    os_core::Point2::new(3.0, -2.0),
                    os_core::Point2::new(3.0, 2.0),
                    os_core::Point2::new(-3.0, 2.0),
                ],
                holes: Vec::new(),
                thickness: 0.2,
                top_offset: 0.0,
            },
        );
        let slab_id = slab.id();
        editor
            .command("Add graphics test slab", Command::AddFloor(slab))
            .unwrap();
        let first = editor.create_floor_plan("Ground", level).unwrap();
        let second = editor.create_floor_plan("Furniture", level).unwrap();

        let mut first_draft = PlanDraft::begin(&editor, first).unwrap();
        first_draft.graphics.create_template();
        let template_id = first_draft.graphics.binding.unwrap().template.unwrap();
        let template = first_draft
            .graphics
            .templates
            .get_mut(&template_id)
            .unwrap();
        template.parameters.name = "Office monochrome".into();
        template.parameters.styles.walls.cut.color = [30, 60, 90];
        template.parameters.styles.walls.cut.weight_mm = 0.8;
        template.parameters.styles.doors.cut = os_model::PlanStrokeStyle {
            color: [120, 60, 10],
            weight_mm: 0.75,
            pattern: os_model::PlanLinePattern::Solid,
        };
        template.parameters.styles.doors.projected = os_model::PlanStrokeStyle {
            color: [140, 20, 30],
            weight_mm: 0.65,
            pattern: os_model::PlanLinePattern::Dashed,
        };
        template.parameters.styles.windows.cut = os_model::PlanStrokeStyle {
            color: [10, 60, 120],
            weight_mm: 0.45,
            pattern: os_model::PlanLinePattern::Dashed,
        };
        template.parameters.styles.windows.projected = os_model::PlanStrokeStyle {
            color: [30, 140, 20],
            weight_mm: 0.55,
            pattern: os_model::PlanLinePattern::Solid,
        };
        template.parameters.styles.slabs.projected = os_model::PlanStrokeStyle {
            color: [20, 30, 140],
            weight_mm: 0.25,
            pattern: os_model::PlanLinePattern::Dashed,
        };
        first_draft.apply(&mut editor, Some(first)).unwrap();

        let mut second_draft = PlanDraft::begin(&editor, second).unwrap();
        second_draft.graphics.binding = Some(os_model::PlanGraphicsBinding {
            template: Some(template_id),
            local: os_model::PlanGraphicsStyles::default(),
        });
        second_draft.apply(&mut editor, Some(second)).unwrap();
        editor.document.drain_events();

        let context = editor.native_plan_context(first).unwrap();
        let drawing = editor.native_drawing(first).unwrap();
        assert_eq!(
            drawing
                .appearance(context, wall_id, os_geometry::plan::PlanRole::Cut)
                .unwrap()
                .unwrap()
                .color,
            [35, 65, 88]
        );
        let door_style = os_render::plan::PlanStroke {
            color: [35, 65, 88],
            weight_mm: 0.65,
            dashed: false,
        };
        let window_style = os_render::plan::PlanStroke {
            color: [35, 65, 88],
            weight_mm: 0.55,
            dashed: false,
        };
        let lines = drawing.provider_lines(context).unwrap();
        let door_lines: Vec<_> = lines.iter().filter(|line| line.entity == door_id).collect();
        let window_lines: Vec<_> = lines
            .iter()
            .filter(|line| line.entity == window_id)
            .collect();
        assert!(!door_lines.is_empty());
        assert!(!window_lines.is_empty());
        let door_cut_style = os_render::plan::PlanStroke {
            color: [35, 65, 88],
            weight_mm: 0.75,
            dashed: false,
        };
        let window_cut_style = os_render::plan::PlanStroke {
            color: [35, 65, 88],
            weight_mm: 0.45,
            dashed: false,
        };
        assert!(door_lines.iter().all(|line| {
            let expected = match line.role {
                os_geometry::plan::PlanRole::Cut => Some(door_cut_style),
                os_geometry::plan::PlanRole::Projected => Some(door_style),
                os_geometry::plan::PlanRole::Overhead => None,
                os_geometry::plan::PlanRole::Depth => None,
            };
            drawing.appearance(context, line.entity, line.role).unwrap() == expected
        }));
        assert!(window_lines.iter().all(|line| {
            let expected = match line.role {
                os_geometry::plan::PlanRole::Cut => Some(window_cut_style),
                os_geometry::plan::PlanRole::Projected => Some(window_style),
                os_geometry::plan::PlanRole::Overhead => None,
                os_geometry::plan::PlanRole::Depth => None,
            };
            drawing.appearance(context, line.entity, line.role).unwrap() == expected
        }));
        assert_eq!(
            drawing
                .appearance(context, slab_id, os_geometry::plan::PlanRole::Projected)
                .unwrap(),
            Some(os_render::plan::PlanStroke {
                color: [35, 65, 88],
                weight_mm: 0.25,
                dashed: false,
            })
        );

        let element_override = os_model::PlanElementGraphicsOverride {
            cut: Some(os_model::PlanStrokeStyle {
                color: [220, 30, 50],
                weight_mm: 0.95,
                pattern: os_model::PlanLinePattern::Dashed,
            }),
            projected: Some(os_model::PlanStrokeStyle {
                color: [20, 150, 70],
                weight_mm: 0.42,
                pattern: os_model::PlanLinePattern::Solid,
            }),
        };
        let mut element_edit = PlanDraft::begin(&editor, first).unwrap();
        element_edit
            .element_overrides
            .overrides
            .insert(door_id, element_override);
        element_edit.apply(&mut editor, Some(first)).unwrap();
        let overridden = editor.native_drawing(first).unwrap();
        let overridden_context = editor.native_plan_context(first).unwrap();
        let overridden_lines = overridden.provider_lines(overridden_context).unwrap();
        let door_override_cut = os_render::plan::PlanStroke {
            color: [220, 30, 50],
            weight_mm: 0.95,
            dashed: true,
        };
        let door_override_projected = os_render::plan::PlanStroke {
            color: [20, 150, 70],
            weight_mm: 0.42,
            dashed: false,
        };
        assert!(
            overridden_lines
                .iter()
                .filter(|line| line.entity == door_id)
                .all(|line| {
                    let expected = match line.role {
                        os_geometry::plan::PlanRole::Cut => Some(door_override_cut),
                        os_geometry::plan::PlanRole::Projected
                        | os_geometry::plan::PlanRole::Overhead
                        | os_geometry::plan::PlanRole::Depth => Some(door_override_projected),
                    };
                    overridden
                        .appearance(overridden_context, door_id, line.role)
                        .unwrap()
                        == expected
                })
        );
        let other_view = editor.native_drawing(second).unwrap();
        let other_context = editor.native_plan_context(second).unwrap();
        let other_door_lines: Vec<_> = other_view
            .provider_lines(other_context)
            .unwrap()
            .iter()
            .filter(|line| line.entity == door_id)
            .collect();
        assert!(!other_door_lines.is_empty());
        assert!(
            other_door_lines.iter().all(|line| {
                let expected = match line.role {
                    os_geometry::plan::PlanRole::Cut => Some(os_render::plan::PlanStroke {
                        color: [35, 65, 88],
                        weight_mm: 0.75,
                        dashed: false,
                    }),
                    os_geometry::plan::PlanRole::Projected => Some(os_render::plan::PlanStroke {
                        color: [35, 65, 88],
                        weight_mm: 0.65,
                        dashed: false,
                    }),
                    os_geometry::plan::PlanRole::Overhead => None,
                    os_geometry::plan::PlanRole::Depth => None,
                };
                other_view
                    .appearance(other_context, door_id, line.role)
                    .unwrap()
                    == expected
            }),
            "element overrides are isolated to their authored view"
        );
        editor.undo().unwrap();
        assert!(
            !editor
                .document
                .model()
                .plan_element_graphics_overrides
                .contains_key(&first)
        );
        editor.redo().unwrap();
        assert_eq!(
            editor.document.model().plan_element_graphics_overrides[&first][&door_id],
            element_override
        );

        let mut edit = PlanDraft::begin(&editor, first).unwrap();
        edit.graphics
            .templates
            .get_mut(&template_id)
            .unwrap()
            .parameters
            .styles
            .walls
            .cut
            .weight_mm = 0.95;
        edit.apply(&mut editor, Some(first)).unwrap();
        assert_eq!(
            editor
                .document
                .model()
                .plan_graphics_styles(second)
                .unwrap()
                .walls
                .cut
                .weight_mm,
            0.95
        );
        let linked_context = editor.native_plan_context(second).unwrap();
        let linked_drawing = editor.native_drawing(second).unwrap();
        assert_eq!(
            linked_drawing
                .appearance(linked_context, wall_id, os_geometry::plan::PlanRole::Cut)
                .unwrap()
                .unwrap()
                .weight_mm,
            0.95,
            "linked template precedence reaches the resolved plan drawing"
        );
        editor.document.drain_events();

        editor.undo().unwrap();
        assert_eq!(
            editor
                .document
                .model()
                .plan_graphics_styles(first)
                .unwrap()
                .walls
                .cut
                .weight_mm,
            0.8
        );
        assert_eq!(
            editor
                .document
                .model()
                .plan_graphics_styles(second)
                .unwrap()
                .walls
                .cut
                .color,
            [30, 60, 90]
        );
        editor.redo().unwrap();

        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("graphics-templates.osb");
        editor.save(&path).unwrap();
        editor.open(&path).unwrap();
        assert_eq!(
            editor
                .document
                .model()
                .plan_graphics_styles(first)
                .unwrap()
                .walls
                .cut
                .weight_mm,
            0.95
        );
        assert_eq!(
            editor.document.model().plan_element_graphics_overrides[&first][&door_id],
            element_override
        );
        assert_eq!(
            editor.document.model().plan_graphics[&second].template,
            Some(template_id)
        );

        let mut local_values = PlanDraft::begin(&editor, second).unwrap();
        let binding = local_values.graphics.binding.as_mut().unwrap();
        binding.local.walls.cut.weight_mm = 0.6;
        local_values.apply(&mut editor, Some(second)).unwrap();
        assert_eq!(
            editor
                .document
                .model()
                .plan_graphics_styles(second)
                .unwrap()
                .walls
                .cut
                .weight_mm,
            0.95,
            "linked template values take precedence over local values"
        );
        let mut unlink = PlanDraft::begin(&editor, second).unwrap();
        unlink.graphics.binding.as_mut().unwrap().template = None;
        unlink.apply(&mut editor, Some(second)).unwrap();
        assert_eq!(
            editor
                .document
                .model()
                .plan_graphics_styles(second)
                .unwrap()
                .walls
                .cut
                .weight_mm,
            0.6,
            "unlinking restores the retained local style"
        );
        editor.undo().unwrap();

        let before = editor.document.model().clone();
        let history = editor.document.history_stats();
        let revision = editor.document.revision();
        editor.document.drain_events();
        let mut invalid = PlanDraft::begin(&editor, first).unwrap();
        invalid
            .graphics
            .templates
            .get_mut(&template_id)
            .unwrap()
            .parameters
            .styles
            .walls
            .cut
            .weight_mm = 2.01;
        assert!(invalid.apply(&mut editor, Some(first)).is_err());
        assert_eq!(editor.document.model(), &before);
        assert_eq!(editor.document.history_stats(), history);
        assert_eq!(editor.document.revision(), revision);
        assert!(editor.document.drain_events().is_empty());
    }
}
