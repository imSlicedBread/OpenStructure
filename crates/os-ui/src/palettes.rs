use super::*;

pub(crate) fn opening_leader_controls(ui: &mut egui::Ui, style: &mut os_model::OpeningTagLeader) {
    ui.horizontal_wrapped(|ui| {
        use os_model::OpeningTagLeader::*;
        ui.label("Leader");
        for (choice, name) in [(Straight, "Straight"), (Elbow, "Elbow"), (Hidden, "Hidden")] {
            ui.selectable_value(style, choice, name);
        }
    });
}

pub(crate) fn opening_tag_preset(
    ui: &mut egui::Ui,
    id: &str,
    prefix: &str,
    value: &mut os_model::OpeningTagLabelPreset,
) {
    use os_model::OpeningTagLabelPreset::*;
    let presets = [
        Full,
        Mark,
        InstanceName,
        TypeAndDimensions,
        DimensionsOnly,
        CreatedPhase,
        DemolishedPhase,
        PhaseStatus,
    ];

    egui::ComboBox::from_id_salt(id)
        .height(presets.len() as f32 * (ui.spacing().interact_size.y + ui.spacing().item_spacing.y))
        .selected_text(format!("{prefix}{}", opening_tag_preset_name(*value)))
        .show_ui(ui, |ui| {
            for preset in presets {
                ui.selectable_value(value, preset, opening_tag_preset_name(preset));
            }
        });
}

fn opening_tag_preset_name(preset: os_model::OpeningTagLabelPreset) -> &'static str {
    use os_model::OpeningTagLabelPreset::*;
    match preset {
        Full => "Full",
        Mark => "Mark",
        InstanceName => "Instance name",
        TypeAndDimensions => "Type and dimensions",
        DimensionsOnly => "Dimensions only",
        CreatedPhase => "Created in",
        DemolishedPhase => "Demolished in",
        PhaseStatus => "Phase status",
    }
}

impl DesktopApp {
    pub(super) fn palettes(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("workspace_palettes")
            .default_width(320.0)
            .width_range(280.0..=420.0)
            .resizable(true)
            .frame(egui::Frame::new().fill(theme::SURFACE))
            .show(ctx, |ui| {
                let rect = ui.available_rect_before_wrap();
                let usable = (rect.height() - 6.0).max(1.0);
                let mut top_height =
                    (usable * self.properties_fraction).clamp(160.0, (usable - 120.0).max(160.0));
                let divider = egui::Rect::from_min_size(
                    egui::pos2(rect.left(), rect.top() + top_height),
                    egui::vec2(rect.width(), 6.0),
                );
                let response = ui
                    .interact(
                        divider,
                        ui.id().with("palette_divider"),
                        egui::Sense::drag(),
                    )
                    .on_hover_cursor(egui::CursorIcon::ResizeVertical)
                    .on_hover_text("Drag to resize Properties and Project Browser.");
                if response.dragged() {
                    top_height = (top_height + ctx.input(|i| i.pointer.delta().y))
                        .clamp(160.0, (usable - 120.0).max(160.0));
                    self.properties_fraction = top_height / usable;
                }
                let top = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), top_height));
                let bottom =
                    egui::Rect::from_min_max(egui::pos2(rect.left(), top.bottom() + 6.0), rect.max);
                let mut properties = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt("properties_palette")
                        .max_rect(top.shrink(8.0)),
                );
                properties.set_clip_rect(top);
                self.properties_contents(&mut properties);
                let mut browser = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt("browser_palette")
                        .max_rect(bottom.shrink(8.0)),
                );
                browser.set_clip_rect(bottom);
                self.browser_contents(&mut browser);
                let grip = egui::Rect::from_min_max(
                    egui::pos2(rect.left(), top.bottom()),
                    egui::pos2(rect.right(), bottom.top()),
                );
                ui.painter().rect_filled(grip, 0, theme::BACKGROUND);
                ui.painter().line_segment(
                    [grip.left_center(), grip.right_center()],
                    egui::Stroke::new(1.0_f32, theme::BORDER),
                );
                ui.painter().line_segment(
                    [
                        grip.center() - egui::vec2(16.0, 0.0),
                        grip.center() + egui::vec2(16.0, 0.0),
                    ],
                    egui::Stroke::new(
                        2.0_f32,
                        if response.hovered() {
                            theme::ACCENT
                        } else {
                            theme::MUTED
                        },
                    ),
                );
                ui.advance_cursor_after_rect(rect);
            });
    }

    fn properties_contents(&mut self, ui: &mut egui::Ui) {
        let units = crate::plan_units::get(ui.ctx());
        if self
            .selected
            .is_some_and(|id| self.editor.document.model().rooms.contains_key(&id))
            && self.room_draft_context
                != Some((
                    self.editor.document.session_id(),
                    self.editor.document.revision(),
                ))
        {
            self.select(self.selected);
            self.status = "Room edit cancelled: document changed.".into();
        }
        ui.horizontal(|ui| {
            ui.heading("Properties");
            let ids = &self.selected_ids;
            let model = self.editor.document.model();
            if ids.is_empty() || !ids.iter().all(|&id| model.can_pin(id)) {
                return;
            }
            let count = ids.iter().filter(|&&id| model.is_pinned(id)).count();
            let pin = count < ids.len()
                && ui
                    .button("Pin")
                    .on_hover_text(
                        "Protect the selected positions against moves and deletion across views.",
                    )
                    .clicked();
            let unpin = count > 0
                && ui
                    .button("Unpin")
                    .on_hover_text("Allow the selected elements to move again.")
                    .clicked();
            if count > 0 && ids.len() > 1 {
                ui.weak(format!("{count}/{}", ids.len()))
                    .on_hover_text("Pinned / selected");
            }
            if pin || unpin {
                let action = if pin {
                    "Pin selection"
                } else {
                    "Unpin selection"
                };
                let result = self.editor.command(
                    action,
                    Command::SetPositionPins {
                        ids: ids.clone(),
                        pinned: pin,
                    },
                );
                self.report(
                    result,
                    if pin {
                        "Selection pinned."
                    } else {
                        "Selection unpinned."
                    },
                );
            }
        });
        if let Some(curtain) = self.selected.and_then(|id| {
            self.editor
                .document
                .model()
                .curtain_systems
                .get(&id)
                .cloned()
        }) {
            let id = curtain.id();
            if ui
                .add_enabled(
                    self.can_edit_curtain_properties(id),
                    egui::Button::new("Edit curtain properties…"),
                )
                .clicked()
            {
                self.begin_curtain_properties(id);
            }
            ui.label("Native curtain assembly");
            ui.label(&curtain.parameters.name);
            ui.label(format!(
                "Height: {} · Base offset: {}",
                units.length(curtain.parameters.height),
                units.length(curtain.parameters.base_offset)
            ));
            ui.label(format!(
                "{} panels · {} mullions",
                curtain.parameters.panels.len(),
                curtain.parameters.mullions.len()
            ));
            return;
        }
        if self.project_opening_selection
            && !self.selected_ids.is_empty()
            && ui.button("Renumber marks across project…").clicked()
        {
            self.begin_renumber_openings();
        }
        self.joined_wall_selection_control(ui);
        if self.wall_batch_properties(ui) {
            return;
        }
        if let Some(type_id) = self.selected.and_then(|id| {
            let model = self.editor.document.model();
            model
                .walls
                .get(&id)
                .filter(|w| w.header.type_id == os_walls::WALL_TYPE)?;
            model.wall_type_assignments.get(&id).map(|a| a.type_id)
        }) {
            self.wall_instance_selection_menu(ui, type_id);
        }
        self.batch_lifecycle_properties(ui);
        if self.opening_batch_properties(ui) {
            return;
        }
        self.lifecycle_properties(ui);
        if self.ceiling_properties(ui) {
            return;
        }
        if self.roof_properties(ui) {
            return;
        }
        if self.railing_properties(ui) {
            return;
        }
        if self.stair_properties(ui) {
            return;
        }
        if self.ramp_properties(ui) {
            return;
        }
        if self.column_properties(ui) {
            return;
        }
        if self.casework_properties(ui) {
            return;
        }
        if let Some(ty) = self
            .selected
            .and_then(|id| self.editor.document.model().opening_types.get(&id).cloned())
        {
            let id = ty.id();
            let resolved = self
                .editor
                .document
                .model()
                .resolve_opening_type(id)
                .expect("validated opening type");
            let p = &resolved.parameters;
            let instances = self
                .editor
                .document
                .model()
                .openings
                .values()
                .filter(|opening| opening.parameters.type_id() == Some(id))
                .count();
            ui.label(format!("{:?} type: {}", p.kind, p.name));
            self.opening_instance_selection_menu(ui, id);
            ui.label(format!(
                "Width: {} · Height: {} · Sill: {}",
                units.length(p.width),
                units.length(p.height),
                units.length(p.sill)
            ));
            ui.label(format!("Placed instances: {instances}"));
            if ui.button("Manage opening type…").clicked() {
                self.begin_edit_opening_type(id);
            }
            if ui.button("Export type package…").clicked() {
                self.begin_export_opening_type_package(id);
            }
            return;
        }
        if let Some(floor) = self
            .selected
            .and_then(|id| self.editor.document.model().floors.get(&id).cloned())
        {
            let id = floor.id();
            if ui
                .add_enabled(
                    self.can_edit_floor_properties(id),
                    egui::Button::new("Edit floor properties…"),
                )
                .clicked()
            {
                self.begin_floor_properties(id);
            }
            let model = self.editor.document.model();
            let level_name = model
                .levels
                .get(&floor.parameters.level)
                .map_or("Missing level", |level| level.parameters.name.as_str());
            ui.label("Native floor / slab");
            ui.label(&floor.parameters.name);
            ui.label(format!("Level: {level_name}"));
            ui.label(format!("Area: {}", units.area(floor.parameters.area())));
            ui.label(format!(
                "Thickness: {} · top offset: {}",
                units.length(floor.parameters.thickness),
                units.signed(floor.parameters.top_offset)
            ));
            ui.label(format!("Slab openings: {}", floor.parameters.holes.len()));
            if let Some(view) = self.plans.active
                && ui.button("Add slab opening…").clicked()
            {
                self.begin_floor_hole_sketch(view, id);
            }
            for index in 0..floor.parameters.holes.len() {
                if ui.button(format!("Remove opening {}", index + 1)).clicked() {
                    self.remove_floor_hole(id, index);
                    break;
                }
            }
            if ui.button("Delete floor").clicked() {
                let result = self
                    .editor
                    .command("Delete floor", Command::RemoveFloor(id));
                if result.is_ok() {
                    self.select(None);
                }
                self.report(result, "Floor deleted.");
            }
            ui.label(format!("Stable ID: {id}"));
            return;
        }
        if let Some(opening) = self
            .selected
            .and_then(|id| self.editor.document.model().openings.get(&id).cloned())
        {
            let p = &opening.parameters;
            let resolved = match self.editor.document.model().resolve_opening(p) {
                Ok(resolved) => resolved,
                Err(error) => {
                    ui.colored_label(theme::ERROR, error.to_string());
                    return;
                }
            };
            ui.label(format!("{:?}: {}", resolved.kind, p.name));
            if self.project_opening_selection
                && ui.button("Edit instances across project…").clicked()
            {
                self.begin_opening_batch_edit();
            }
            if let Some(type_id) = resolved.type_id {
                self.opening_instance_selection_menu(ui, type_id);
            }
            if self.project_opening_selection && ui.button("Change type across project…").clicked()
            {
                self.begin_opening_type_assignment();
            }
            ui.horizontal(|ui| {
                let label = ui.label("Mark");
                ui.add(
                    egui::TextEdit::singleline(&mut self.opening_mark_draft)
                        .id_salt(("opening_mark", opening.id()))
                        .desired_width(90.0)
                        .char_limit(64),
                )
                .labelled_by(label.id);
                let mark = (!self.opening_mark_draft.is_empty())
                    .then_some(self.opening_mark_draft.as_str());
                if ui
                    .add_enabled(
                        mark != self.editor.document.model().opening_mark(opening.id()),
                        egui::Button::new("Apply mark"),
                    )
                    .clicked()
                {
                    let result = self.editor.command(
                        "Set opening mark",
                        Command::SetOpeningMark {
                            id: opening.id(),
                            mark: mark.map(str::to_owned),
                        },
                    );
                    self.report(result, "Opening mark updated.");
                }
            });
            ui.label(format!(
                "Host: {}",
                self.editor.document.model().walls[&p.host].parameters.name
            ));
            ui.label(format!("Offset: {}", units.length(p.offset)));
            if let Some(lock) = self
                .editor
                .document
                .model()
                .opening_clearances
                .get(&opening.id())
            {
                if let Some(reference) = lock.alignment_rule() {
                    ui.label(crate::opening_tools::alignment_label(
                        self.editor.document.model(),
                        reference,
                    ))
                    .on_hover_text("Unlock alignment in Edit opening");
                } else if let Some(member) = lock.gap_member() {
                    ui.label(format!(
                        "EQ · opening {} of {} · release in opening properties",
                        member.index + 1,
                        member.count
                    ));
                } else if lock.end == os_model::ClearanceEnd::Equal {
                    ui.label(format!(
                        "EQ · {} at each wall end · unlock in opening properties",
                        units.length(p.offset)
                    ));
                } else {
                    ui.label(format!(
                        "Locked to host {:?}: {} · edit/unlock in opening properties",
                        lock.end,
                        units.length(lock.distance)
                    ));
                }
            }
            let followers = self
                .editor
                .document
                .model()
                .opening_clearances
                .values()
                .filter(|lock| lock.alignment() == Some(opening.id()))
                .count();
            if followers > 0 {
                ui.label(format!("Openings following this reference · {followers}"));
            }
            if resolved.kind == os_model::OpeningKind::Door {
                ui.label(format!(
                    "Hinge: wall {:?} · Swing: {:?} of wall",
                    p.hinge, p.swing
                ));
            }
            ui.label(format!(
                "{} · {} · sill {}",
                resolved.type_name.as_deref().unwrap_or("Legacy dimensions"),
                units.pair(resolved.width, resolved.height),
                units.length(resolved.sill)
            ));
            ui.horizontal(|ui| {
                if ui.button("Copy opening").clicked() {
                    self.begin_opening_copy(opening.id());
                } else if ui.button("Edit opening properties").clicked() {
                    self.begin_opening(None);
                }
            });
            if let Some(type_id) = resolved.type_id {
                if ui.button("Edit assigned type").clicked() {
                    self.begin_edit_opening_type(type_id);
                }
            } else if ui.button("Create reusable type from opening").clicked() {
                self.begin_type_from_opening(opening.id());
            }
            return;
        }
        if let Some(dimension) = self
            .selected
            .and_then(|id| self.editor.document.model().dimensions.get(&id).cloned())
        {
            let id = dimension.id();
            let parameters = &dimension.parameters;
            ui.add(
                egui::Label::new(format!(
                    "{:?} dimension · live references",
                    parameters.layout
                ))
                .wrap(),
            );
            for (index, reference) in parameters.references().enumerate() {
                let target = match reference {
                    os_model::DimensionReference::SectionWall { feature, .. } => {
                        format!("Wall {feature:?} (section)")
                    }
                    os_model::DimensionReference::SectionOpening { feature, .. } => {
                        format!("Opening {feature:?} (section)")
                    }
                    os_model::DimensionReference::ElevationWall { feature, .. } => {
                        format!("Wall {feature:?} (elevation)")
                    }
                    os_model::DimensionReference::ElevationOpening { feature, .. } => {
                        format!("Opening {feature:?} (nominal extent)")
                    }
                    os_model::DimensionReference::WallFace {
                        side, station_m, ..
                    } => {
                        format!("Wall {side:?} face at {}", units.length(station_m))
                    }
                    os_model::DimensionReference::WallEndpoint { endpoint, .. } => {
                        format!("Wall endpoint {endpoint:?}")
                    }
                    os_model::DimensionReference::OpeningJamb { jamb, .. } => {
                        format!("Opening {jamb:?} jamb")
                    }
                };
                ui.add(egui::Label::new(format!("{}: {target}", index + 1)).wrap());
                if parameters.layout == os_model::DimensionLayout::ArcLength {
                    if index == 0
                        && ui
                            .add_enabled(
                                self.plans.active == Some(parameters.view),
                                egui::Button::new("Replace curve"),
                            )
                            .clicked()
                    {
                        self.begin_dimension_repair(0);
                    }
                } else if ui
                    .add_enabled(
                        self.plans.active == Some(parameters.view),
                        egui::Button::new(format!("Replace anchor {}", index + 1)),
                    )
                    .clicked()
                {
                    self.begin_dimension_repair(index);
                }
            }
            if parameters.layout == os_model::DimensionLayout::ArcLength {
                match parameters.resolve_arc_length(self.editor.document.model()) {
                    Ok(arc) => {
                        ui.label(format!(
                            "Full wall axis: {}",
                            units.length(arc.length_metres)
                        ));
                    }
                    Err(reason) => {
                        ui.colored_label(theme::ERROR, format!("Broken reference: {reason:?}"));
                    }
                }
            } else if parameters.layout.is_elevation() || parameters.layout.is_section() {
                match parameters.resolve(self.editor.document.model()) {
                    Ok(r) => {
                        ui.label(units.length(r.length_metres));
                    }
                    Err(reason) => {
                        ui.colored_label(theme::ERROR, format!("Broken reference: {reason:?}"));
                    }
                }
            } else if parameters.layout == os_model::DimensionLayout::Angular {
                match parameters.resolve_angular(self.editor.document.model()) {
                    Ok(angle) => {
                        ui.label(format!("{:.2}°", angle.degrees()));
                    }
                    Err(reason) => {
                        ui.colored_label(theme::ERROR, format!("Broken reference: {reason:?}"));
                    }
                }
            } else {
                match parameters.resolve_points(self.editor.document.model()) {
                    Ok(points) => {
                        for i in 1..points.len() {
                            let from = if parameters.layout == os_model::DimensionLayout::Chain {
                                i - 1
                            } else {
                                0
                            };
                            ui.label(format!(
                                "{}–{}: {}",
                                from + 1,
                                i + 1,
                                units.length(points[from].distance(points[i]))
                            ));
                        }
                    }
                    Err(reason) => {
                        ui.colored_label(theme::ERROR, format!("Broken reference: {reason:?}"));
                    }
                }
            }
            if let Some(view) = self.editor.document.model().views.get(&parameters.view) {
                ui.label(format!("Plan: {}", view.parameters.name));
                if self.plans.active != Some(parameters.view)
                    && ui.button("Open owning plan").clicked()
                {
                    self.focus_plan(Some(parameters.view));
                }
            }
            ui.horizontal(|ui| {
                ui.label(
                    if parameters.layout == os_model::DimensionLayout::ArcLength {
                        "Outward offset (m)"
                    } else if parameters.layout == os_model::DimensionLayout::Angular {
                        "Arc radius (m)"
                    } else {
                        "Offset (m)"
                    },
                );
                ui.add(
                    crate::length_input::drag(&mut self.dimension_offset_draft)
                        .speed(0.01)
                        .range(-1_000_000.0..=1_000_000.0),
                );
            });
            if parameters.layout == os_model::DimensionLayout::Baseline {
                ui.horizontal(|ui| {
                    ui.label("Baseline spacing (model m)");
                    ui.add(
                        crate::length_input::drag(&mut self.dimension_spacing_draft)
                            .speed(0.01)
                            .range(0.000001..=1_000_000.0),
                    );
                });
            }
            ui.small(
                "Values follow current endpoints; spacing is in model metres, not paper scale.",
            );
            if ui.button("Apply dimension offset").clicked() {
                self.apply_dimension_properties();
            }
            if ui.button("Delete dimension").clicked() {
                self.delete_selected_dimension();
            }
            ui.label(format!("Stable ID: {id}"));
            return;
        }
        if let Some(line) = self
            .selected
            .and_then(|id| self.editor.document.model().room_separation_lines.get(&id))
            .cloned()
        {
            ui.label("Room separator · level-owned room boundary");
            ui.label(format!(
                "Length: {}",
                units.length(line.parameters.start.distance(line.parameters.end))
            ));
            ui.label("Same-level plans · no thickness or 3D geometry");
            ui.small("Drag the selected line to move; drag an endpoint to resize.");
            if ui.button("Delete room separator").clicked() {
                let result = self.editor.command(
                    "Delete room separator",
                    Command::RemoveRoomSeparationLine(line.id()),
                );
                if result.is_ok() {
                    self.select(None);
                }
                self.report(result, "Room separator deleted.");
            }
            ui.label(format!("ID: {}", line.id()));
            return;
        }
        if let Some(note) = self
            .selected
            .and_then(|id| self.editor.document.model().text_notes.get(&id))
            .cloned()
        {
            ui.label("Text note · independent view annotation");
            ui.label(&note.parameters.text);
            ui.label(format!(
                "{} mm text · {} mm wrapping width",
                note.parameters.text_height_mm, note.parameters.width_mm
            ));
            if ui.button("Edit text note").clicked() {
                self.begin_text_note(Some(note.id()));
            }
            ui.label(format!("ID: {}", note.id()));
            return;
        }
        if let Some(line) = self
            .selected
            .and_then(|id| self.editor.document.model().detail_lines.get(&id))
            .cloned()
        {
            ui.label("Detail line · independent view drafting");
            ui.label(format!(
                "Length: {}",
                units.length(line.parameters.start.distance(line.parameters.end))
            ));
            ui.label("Solid black · 0.25 mm on paper");
            ui.small("Drag the selected line to move; drag an endpoint to resize.");
            if ui.button("Delete detail line").clicked() {
                let result = self
                    .editor
                    .command("Delete detail line", Command::RemoveDetailLine(line.id()));
                if result.is_ok() {
                    self.select(None);
                }
                self.report(result, "Detail line deleted.");
            }
            ui.label(format!("ID: {}", line.id()));
            return;
        }
        if let Some(tag) = self
            .selected
            .and_then(|id| self.editor.document.model().opening_tags.get(&id))
            .cloned()
        {
            egui::ScrollArea::vertical()
                .id_salt("opening_tag_properties")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.label("Opening tag · live label");
                    ui.label(format!("Opening: {}", tag.parameters.opening));
                    ui.horizontal(|ui| {
                        opening_tag_preset(
                            ui,
                            "opening_tag_label_preset",
                            "",
                            &mut self.opening_tag_label_preset,
                        );
                        if self.can_tag_by_example(&tag) && ui.button("Tag by Example…").clicked()
                        {
                            self.begin_tag_by_example(&tag);
                        }
                    });
                    let mut preview = tag.parameters.clone();
                    preview.label_preset = self.opening_tag_label_preset;
                    let (label, diagnostic) = preview.label(self.editor.document.model());
                    ui.label("Label preview");
                    ui.label(label);
                    if ui
                        .add_enabled(
                            preview.label_preset != tag.parameters.label_preset,
                            egui::Button::new("Apply tag label"),
                        )
                        .clicked()
                    {
                        let result = self.editor.command(
                            "Change opening tag label",
                            Command::UpdateOpeningTag {
                                id: tag.id(),
                                parameters: preview,
                            },
                        );
                        self.report(result, "Opening tag label updated.");
                    }
                    if let Some(reason) = diagnostic {
                        ui.colored_label(theme::ERROR, reason);
                    }
                    ui.horizontal(|ui| {
                        ui.label("X (m)");
                        ui.add(egui::DragValue::new(&mut self.opening_tag_position.x).speed(0.05));
                        ui.label("Y (m)");
                        ui.add(egui::DragValue::new(&mut self.opening_tag_position.y).speed(0.05));
                    });
                    if ui.button("Apply tag position").clicked() {
                        self.apply_opening_tag_properties();
                    }
                    let mut style = tag.leader_style();
                    opening_leader_controls(ui, &mut style);
                    if style != tag.leader_style() {
                        let result = self
                            .editor
                            .document
                            .set_opening_tag_leader(tag.id(), style)
                            .and_then(|()| self.editor.regenerate());
                        self.report(result, "Opening tag leader updated.");
                    }
                    if ui.button("Delete opening tag").clicked() {
                        let result = self
                            .editor
                            .command("Delete opening tag", Command::RemoveOpeningTag(tag.id()));
                        if result.is_ok() {
                            self.select(None);
                        }
                        self.report(result, "Opening tag deleted.");
                    }
                    ui.label(format!("ID: {}", tag.id()));
                });
            return;
        }
        if let Some(tag) = self
            .selected
            .and_then(|id| self.editor.document.model().room_tags.get(&id))
            .cloned()
        {
            ui.label("Room tag · live room number and name");
            ui.label(format!("Room: {}", tag.parameters.room));
            match tag.parameters.resolve(self.editor.document.model()) {
                Ok(room) => {
                    ui.label(format!(
                        "{} · {}",
                        room.parameters.number, room.parameters.name
                    ));
                }
                Err(reason) => {
                    ui.colored_label(theme::ERROR, reason);
                }
            }
            ui.horizontal(|ui| {
                ui.label("X (m)");
                ui.add(egui::DragValue::new(&mut self.room_tag_position.x).speed(0.05));
                ui.label("Y (m)");
                ui.add(egui::DragValue::new(&mut self.room_tag_position.y).speed(0.05));
            });
            if ui.button("Apply tag position").clicked() {
                self.apply_room_tag_properties();
            }
            let mut show_area = tag.shows_area();
            if ui
                .checkbox(&mut show_area, "Show area")
                .on_hover_text("Use the room boundary in this plan and the saved project units.")
                .changed()
            {
                let result = self
                    .editor
                    .document
                    .set_room_tag_area(tag.id(), show_area)
                    .and_then(|()| self.editor.regenerate());
                self.report(result, "Room tag display updated.");
            }
            if ui.button("Delete room tag").clicked() {
                let result = self
                    .editor
                    .command("Delete room tag", Command::RemoveRoomTag(tag.id()));
                if result.is_ok() {
                    self.select(None);
                }
                self.report(result, "Room tag deleted.");
            }
            ui.label(format!("ID: {}", tag.id()));
            return;
        }
        if let Some(room) = self
            .selected
            .and_then(|id| self.editor.document.model().rooms.get(&id))
        {
            let room_id = room.id();
            let level = room.parameters.level;
            egui::ScrollArea::vertical()
                .id_salt("room_properties")
                .show(ui, |ui| {
                    ui.label("Native room · area derived from wall boundaries");
                    if let Some(view) = self.plans.active.filter(|view| {
                        self.editor
                            .document
                            .model()
                            .views
                            .get(view)
                            .is_some_and(|view| view.parameters.level == Some(level))
                    }) {
                        let derived =
                            self.editor
                                .native_plan_context(view)
                                .ok()
                                .and_then(|context| {
                                    self.plans
                                        .drawing
                                        .as_ref()?
                                        .rooms(context)
                                        .ok()?
                                        .iter()
                                        .find(|item| item.entity == room_id)
                                        .cloned()
                                });
                        match derived {
                            Some(item) if item.diagnostic.is_none() => {
                                ui.label(format!("Area: {}", units.area(item.area_m2)));
                                if let Some(perimeter) = item.perimeter_m {
                                    ui.label(format!("Perimeter: {}", units.length(perimeter)));
                                }
                            }
                            Some(item) => {
                                ui.colored_label(
                                    theme::ERROR,
                                    item.diagnostic
                                        .as_deref()
                                        .unwrap_or("Room boundary unavailable"),
                                );
                                if self.editor.document.model().is_native_floor_plan(view)
                                    && ui.button("Repair room boundary").clicked()
                                {
                                    self.begin_room_repair();
                                }
                            }
                            None => {
                                ui.label("Room area is updating in the floor plan…");
                            }
                        }
                    } else {
                        ui.label("Open a floor plan on this room’s level to inspect its area.");
                    }
                    ui.separator();
                    ui.label("Number");
                    ui.text_edit_singleline(&mut self.room_number_draft);
                    ui.label("Name");
                    ui.text_edit_singleline(&mut self.room_name_draft);
                    if ui.button("Apply room properties").clicked() {
                        self.apply_room_properties();
                    }
                    if ui.button("Delete room").clicked() {
                        self.delete_selected_room();
                    }
                    ui.label("Finish codes and materials (optional)");
                    for (index, label) in ["Floor Finish", "Wall Finish", "Ceiling Finish"]
                        .into_iter()
                        .enumerate()
                    {
                        ui.label(label);
                        ui.text_edit_singleline(&mut self.room_finish_draft[index]);
                        let materials = &self.editor.document.model().materials;
                        egui::ComboBox::from_id_salt(("room_material", index))
                            .selected_text(
                                self.room_material_draft[index]
                                    .and_then(|id| materials.get(&id))
                                    .map_or("Unassigned", |material| {
                                        material.parameters.name.as_str()
                                    }),
                            )
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.room_material_draft[index],
                                    None,
                                    "Unassigned",
                                );
                                for material in materials.values() {
                                    ui.selectable_value(
                                        &mut self.room_material_draft[index],
                                        Some(material.id()),
                                        &material.parameters.name,
                                    );
                                }
                            });
                    }
                    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        self.select(Some(room_id));
                    }
                });
            return;
        }
        if let Some(grid) = self
            .selected
            .and_then(|id| self.editor.document.model().grids.get(&id))
        {
            ui.label(format!("Architectural grid {}", grid.parameters.name));
            ui.label(format!(
                "Building: {}",
                self.editor.document.model().buildings[&grid.parameters.building]
                    .parameters
                    .name
            ));
            ui.label(format!(
                "Start: {}, {} m",
                grid.parameters.start.x, grid.parameters.start.y
            ));
            ui.label(format!(
                "End: {}, {} m",
                grid.parameters.end.x, grid.parameters.end.y
            ));
            let id = grid.id();
            if ui.button("Edit grid").clicked() {
                self.begin_grid_form(Some(id));
            }
            return;
        }
        #[cfg(feature = "external-plugins")]
        if self
            .editor
            .host
            .catalog(os_plugin_api::wall::OWNER)
            .is_some()
            && self
                .selected
                .is_none_or(|id| self.editor.document.model().walls.contains_key(&id))
        {
            ui.label("External Wall provider");
            self.wall_join_controls(ui);
            self.wall_room_bounding_properties(ui);
            ui.label("Wall parameters come from the registered Plugin tools form.");
            if ui.button("Review Wall parameters").clicked() {
                self.apply_wall();
            }
            ui.separator();
            ui.label("Next pointer wall (metres)");
            ui.add_enabled_ui(
                self.wall_gesture.is_none() && !self.editor.plugin_work_pending(),
                |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Height");
                        ui.add(crate::length_input::drag(&mut self.draft.height).speed(0.01));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Thickness");
                        ui.add(crate::length_input::drag(&mut self.draft.thickness).speed(0.01));
                    });
                },
            );
            ui.small("Creation uses provider naming and no material assignment. Guest bounds are checked before submission.");
            return;
        }
        if let Some(entity) = self
            .selected
            .and_then(|id| self.editor.document.model().extensions.get(&id))
        {
            ui.label(&entity.name);
            ui.label(&entity.type_id);
            if self.editor.host.catalog(&entity.owner).is_some() {
                ui.label("Use the registered command in Plugin tools to edit this element.");
            } else {
                ui.label("Plugin unavailable. Preserved data is read-only here.");
            }
            if ui.button("Inspect selected plugin data").clicked() {
                self.extension_inspection = Some(entity.id);
                self.show_details = true;
            }
            return;
        }
        ui.label(
            egui::RichText::new(if self.selected.is_some() {
                "Wall · Instance"
            } else {
                "Create wall · Between points"
            })
            .color(theme::MUTED),
        );
        ui.separator();
        let available = ui.available_rect_before_wrap();
        let footer = egui::Rect::from_min_max(
            egui::pos2(available.left(), available.bottom() - 54.0),
            available.max,
        );
        let fields = egui::Rect::from_min_max(
            available.min,
            egui::pos2(available.right(), footer.top() - 4.0),
        );
        let mut body = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("wall_property_body")
                .max_rect(fields),
        );
        body.set_clip_rect(fields);
        egui::ScrollArea::vertical()
            .id_salt("wall_property_scroll")
            .auto_shrink([false, false])
            .max_height(fields.height())
            .show(&mut body, |ui| self.wall_fields(ui));
        let mut actions = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("wall_property_footer")
                .max_rect(footer),
        );
        actions.set_clip_rect(footer);
        actions.separator();
        let (volume, phase) = match self
            .selected
            .filter(|id| self.editor.document.model().walls.contains_key(id))
        {
            Some(id) => {
                let quantities = self.selected_wall_quantities(id);
                (quantities.net_label(), quantities.phase.as_deref())
            }
            None => (
                format!(
                    "Draft gross volume: {:.3} m³",
                    self.draft.length() * self.draft.height * self.draft.thickness
                ),
                None,
            ),
        };
        let label = actions.label(egui::RichText::new(volume).size(12.0).color(theme::MUTED));
        if let Some(phase) = phase {
            label.on_hover_text(format!("Physical wall quantity in phase {phase}"));
        }
        if actions
            .add_sized(
                [actions.available_width(), 24.0],
                egui::Button::new(
                    egui::RichText::new(if self.selected.is_some() {
                        "Apply changes"
                    } else {
                        "Create wall"
                    })
                    .color(theme::ACCENT),
                )
                .fill(theme::SELECTED),
            )
            .on_hover_text(
                "Commit these parameters to the model. Field edits remain a draft until applied.",
            )
            .clicked()
        {
            self.apply_wall();
        }
    }

    pub(super) fn wall_room_bounding_properties(&mut self, ui: &mut egui::Ui) {
        let ids = &self.selected_ids;
        let model = self.editor.document.model();
        if ids.is_empty() || !ids.iter().all(|id| model.walls.contains_key(id)) {
            return;
        }
        let bounding = ids
            .iter()
            .filter(|id| model.wall_is_room_bounding(**id))
            .count();
        let enabled = !self.editor.plugin_work_pending();
        let selected = if bounding == 0 || bounding == ids.len() {
            let mut value = bounding != 0;
            ui.add_enabled(enabled, egui::Checkbox::new(&mut value, "Room Bounding"))
                .on_hover_text("Include the wall centerline when enclosing rooms.")
                .changed()
                .then_some(value)
        } else {
            ui.add_enabled_ui(enabled, |ui| {
                ui.menu_button("Room Bounding · Mixed", |ui| {
                    if ui.button("Make all room bounding").clicked() {
                        ui.close();
                        Some(true)
                    } else if ui.button("Make all non-room-bounding").clicked() {
                        ui.close();
                        Some(false)
                    } else {
                        None
                    }
                })
                .inner
                .flatten()
            })
            .inner
        };
        if let Some(enabled) = selected {
            let commands = ids
                .iter()
                .copied()
                .map(|id| Command::SetWallRoomBounding { id, enabled })
                .collect();
            let result = self.editor.commands("Change wall Room Bounding", commands);
            self.report(result, "Room Bounding updated.");
        }
    }

    fn wall_fields(&mut self, ui: &mut egui::Ui) {
        self.wall_join_controls(ui);
        self.wall_room_bounding_properties(ui);
        self.wall_type_controls(ui);
        if self.selected.is_none() {
            ui.add_enabled(
                self.wall_gesture.is_none(),
                egui::Checkbox::new(&mut self.new_wall_room_bounding, "Room Bounding"),
            )
            .on_hover_text("Include new walls when enclosing rooms.");
        }
        theme::section(ui, "Identity");
        ui.horizontal(|ui| {
            ui.add_sized([78.0, 24.0], egui::Label::new("Name"));
            ui.add(
                egui::TextEdit::singleline(&mut self.draft.name)
                    .desired_width(ui.available_width()),
            );
        });
        theme::section(ui, "Constraints");
        egui::Grid::new("wall_constraints")
            .num_columns(2)
            .min_col_width(78.0)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                ui.label("Level");
                let model = self.editor.document.model();
                egui::ComboBox::from_id_salt("wall_level")
                    .width((ui.available_width() - 8.0).clamp(80.0, 200.0))
                    .selected_text(
                        model
                            .levels
                            .get(&self.draft.level)
                            .map(|l| l.parameters.name.as_str())
                            .unwrap_or("Choose level"),
                    )
                    .show_ui(ui, |ui| {
                        for (id, level) in &model.levels {
                            ui.selectable_value(&mut self.draft.level, *id, &level.parameters.name);
                        }
                    });
                ui.end_row();
                ui.label("Height");
                ui.add(
                    crate::length_input::drag(&mut self.draft.height)
                        .speed(0.1)
                        .range(0.001..=100000.0)
                        .suffix(" m"),
                );
                ui.end_row();
            });
        theme::section(ui, "Dimensions");
        egui::Grid::new("wall_dimensions")
            .num_columns(2)
            .min_col_width(78.0)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                ui.label("Length");
                self.draft_length = self.draft.length();
                if ui
                    .add(
                        crate::length_input::drag(&mut self.draft_length)
                            .speed(0.1)
                            .range(0.001..=100000.0)
                            .suffix(" m"),
                    )
                    .changed()
                {
                    match self.draft.with_length(self.draft_length) {
                        Ok(parameters) => self.draft = parameters,
                        Err(error) => self.report(Err(error), ""),
                    }
                }
                ui.end_row();
                ui.label("Thickness");
                ui.add_enabled(
                    self.selected.is_none_or(|id| {
                        !self
                            .editor
                            .document
                            .model()
                            .wall_type_assignments
                            .contains_key(&id)
                    }),
                    crate::length_input::drag(&mut self.draft.thickness)
                        .speed(0.01)
                        .range(0.001..=1000.0)
                        .suffix(" m"),
                );
                ui.end_row();
            });
        theme::section(ui, "Wall path");
        egui::Grid::new("wall_endpoints")
            .num_columns(2)
            .min_col_width(78.0)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                let fields: Vec<(&str, egui::DragValue<'_>)> = match &mut self.draft.path {
                    os_model::WallPath::Straight { start, end } => vec![
                        ("Start X", crate::length_input::drag(&mut start.x)),
                        ("Start Y", crate::length_input::drag(&mut start.y)),
                        ("End X", crate::length_input::drag(&mut end.x)),
                        ("End Y", crate::length_input::drag(&mut end.y)),
                    ],
                    os_model::WallPath::CircularArc {
                        center,
                        radius,
                        start_angle_rad,
                        signed_sweep_rad,
                    } => vec![
                        ("Center X (m)", crate::length_input::drag(&mut center.x)),
                        ("Center Y (m)", crate::length_input::drag(&mut center.y)),
                        ("Radius (m)", crate::length_input::drag(radius)),
                        ("Start (rad)", egui::DragValue::new(start_angle_rad)),
                        ("Sweep (rad)", egui::DragValue::new(signed_sweep_rad)),
                    ],
                };
                for (label, value) in fields {
                    ui.label(label);
                    ui.add(value.speed(0.01));
                    ui.end_row();
                }
            });
        if let Some(id) = self.selected {
            theme::section(ui, "Element information");
            ui.label(
                egui::RichText::new("Stable ID")
                    .size(12.0)
                    .color(theme::MUTED),
            );
            ui.add(egui::Label::new(egui::RichText::new(id.to_string()).size(11.0)).wrap());
        }
        ui.add_space(8.0);
    }

    fn browser_contents(&mut self, ui: &mut egui::Ui) {
        if self.browser_search(ui) {
            return;
        }
        let model = self.editor.document.model().clone();
        egui::ScrollArea::vertical().id_salt("project_browser_scroll").auto_shrink([false,false]).show(ui, |ui| {
            // A fixed ID preserves expansion when the project is renamed.
            egui::CollapsingHeader::new(&model.project.parameters.name).id_salt("project_root").default_open(true).show(ui, |ui| {
                self.browser_views(ui, &model);
                egui::CollapsingHeader::new("Levels").id_salt("levels").default_open(true).show(ui, |ui| {
                    for (id,level) in &model.levels {
                        ui.push_id(id, |ui| {
                            let label=format!("{} · {:.2} m",level.parameters.name,level.parameters.elevation);
                            if ui.add(egui::Button::selectable(self.active_level==*id, label).wrap_mode(egui::TextWrapMode::Truncate))
                                .on_hover_text("Set the active level. Edit its elevation in Manage.").clicked() { self.set_active_level(*id); }
                        });
                    }
                });
                egui::CollapsingHeader::new(format!("Walls ({})", model.walls.len())).id_salt("walls").default_open(true).show(ui, |ui| {
                    if model.walls.is_empty() { ui.label(egui::RichText::new("No walls yet").color(theme::MUTED)); }
                    for (id,wall) in &model.walls {
                        ui.push_id(id, |ui| {
                            if ui.add(egui::Button::selectable(self.selected==Some(*id), &wall.parameters.name).wrap_mode(egui::TextWrapMode::Truncate))
                                .on_hover_text(&wall.parameters.name).clicked() { self.select(Some(*id)); }
                        });
                    }
                });
                if !model.stairs.is_empty() {
                    egui::CollapsingHeader::new(format!("Stairs ({})", model.stairs.len())).id_salt("native_stairs").default_open(true).show(ui, |ui| {
                        for (id, stair) in &model.stairs {
                            ui.push_id(id, |ui| {
                                if ui.selectable_label(self.selected == Some(*id), &stair.parameters.name).clicked() { self.select(Some(*id)); }
                            });
                        }
                    });
                }
                if !model.columns.is_empty() {
                    egui::CollapsingHeader::new(format!("Columns ({})", model.columns.len())).id_salt("native_columns").default_open(true).show(ui, |ui| {
                        for (id, column) in &model.columns {
                            if ui.selectable_label(self.selected == Some(*id), &column.parameters.name).clicked() { self.select(Some(*id)); }
                        }
                    });
                }
                if !model.casework.is_empty() {
                    egui::CollapsingHeader::new(format!("Casework ({})", model.casework.len())).id_salt("native_casework").default_open(true).show(ui, |ui| {
                        for (id, item) in &model.casework {
                            if ui.selectable_label(self.selected == Some(*id), &item.parameters.name).clicked() { self.select(Some(*id)); }
                        }
                    });
                }
                if !model.floors.is_empty() {
                    egui::CollapsingHeader::new(format!("Floors / Slabs ({})", model.floors.len()))
                        .id_salt("floors")
                        .default_open(true)
                        .show(ui, |ui| {
                            for (id, floor) in &model.floors {
                                ui.push_id(id, |ui| {
                                    if ui
                                        .selectable_label(self.selected == Some(*id), &floor.parameters.name)
                                        .clicked()
                                    {
                                        self.select(Some(*id));
                                    }
                                });
                            }
                        });
                }
                if !model.ceilings.is_empty() {
                    let mut ceiling_resolver =
                        crate::project_links::LinkedCeilingResolver::default();
                    egui::CollapsingHeader::new(format!("Ceilings ({})", model.ceilings.len()))
                        .id_salt("ceilings")
                        .default_open(true)
                        .show(ui, |ui| {
                            for (id, ceiling) in &model.ceilings {
                                ui.push_id(id, |ui| {
                                    let label = if let Some(room_id) =
                                        ceiling.parameters.boundary_room
                                    {
                                        let room = model.rooms.get(&room_id);
                                        let resolved = ceiling_resolver
                                            .effective_parameters(&self.editor, &ceiling.parameters)
                                            .ok()
                                            .flatten()
                                            .is_some();
                                        format!(
                                            "{} · {}{}",
                                            ceiling.parameters.name,
                                            room.map_or("missing room", |room| {
                                                room.parameters.name.as_str()
                                            }),
                                            if resolved { "" } else { " · unresolved" }
                                        )
                                    } else {
                                        ceiling.parameters.name.clone()
                                    };
                                    if ui
                                        .selectable_label(self.selected == Some(*id), label)
                                        .clicked()
                                    {
                                        self.select(Some(*id));
                                    }
                                });
                            }
                        });
                }
                if !model.openings.is_empty() {
                    egui::CollapsingHeader::new(format!("Doors / Windows ({})", model.openings.len())).id_salt("openings").default_open(true).show(ui, |ui| {
                        for (id, opening) in &model.openings {
                            ui.push_id(id, |ui| {
                                let label = model.resolve_opening(&opening.parameters).map_or_else(
                                    |_| format!("Opening: {} (invalid type)", opening.parameters.name),
                                    |resolved| format!("{:?}: {}", resolved.kind, opening.parameters.name),
                                );
                                if ui.selectable_label(self.selected == Some(*id), label).clicked() { self.select(Some(*id)); }
                            });
                        }
                    });
                }
                if !model.opening_types.is_empty() {
                    egui::CollapsingHeader::new(format!("Door / Window Types ({})", model.opening_types.len()))
                        .id_salt("opening_types").default_open(true).show(ui, |ui| {
                            for (id, ty) in &model.opening_types {
                                let resolved = model.resolve_opening_type(*id).expect("validated opening type");
                                ui.push_id(id, |ui| {
                                    if ui.selectable_label(self.selected == Some(*id),
                                        format!("{:?}: {} · {:.2} × {:.2} m", ty.parameters.kind,
                                            ty.parameters.name, resolved.parameters.width, resolved.parameters.height))
                                        .clicked() { self.select(Some(*id)); }
                                });
                            }
                        });
                }
                if !model.rooms.is_empty() {
                    egui::CollapsingHeader::new(format!("Rooms ({})", model.rooms.len()))
                        .id_salt("rooms")
                        .default_open(true)
                        .show(ui, |ui| {
                            for (id, room) in &model.rooms {
                                ui.push_id(id, |ui| {
                                    let label = format!(
                                        "{} · {}",
                                        room.parameters.number, room.parameters.name
                                    );
                                    if ui
                                        .selectable_label(self.selected == Some(*id), label)
                                        .clicked()
                                    {
                                        self.select(Some(*id));
                                    }
                                });
                            }
                        });
                }
                if !model.opening_tags.is_empty() {
                    egui::CollapsingHeader::new("Opening Tags").id_salt("opening_tags").default_open(true).show(ui,|ui| {
                        for view in model.views.values().filter(|view|model.opening_tags.values().any(|tag|tag.parameters.view == view.id())) {
                            egui::CollapsingHeader::new(&view.parameters.name).id_salt(("opening_tag_view",view.id())).default_open(true).show(ui,|ui| {
                                for tag in model.opening_tags.values().filter(|tag|tag.parameters.view == view.id()) {
                                    let label = tag.parameters.label(&model).0;
                                    ui.push_id(tag.id(),|ui| {
                                        if ui.selectable_label(self.selected == Some(tag.id()),label).clicked() { self.select(Some(tag.id())); }
                                    });
                                }
                            });
                        }
                    });
                }
                if !model.room_tags.is_empty() {
                    egui::CollapsingHeader::new("Room Tags").id_salt("room_tags").default_open(true).show(ui,|ui| {
                        for view in model.views.values().filter(|view|model.room_tags.values().any(|tag|tag.parameters.view == view.id())) {
                            egui::CollapsingHeader::new(&view.parameters.name).id_salt(("tag_view",view.id())).default_open(true).show(ui,|ui| {
                                for tag in model.room_tags.values().filter(|tag|tag.parameters.view == view.id()) {
                                    let label = tag.parameters.resolve(&model).map_or_else(|reason| format!("Room tag · {reason}"), |room| format!("Tag: {} · {}",room.parameters.number,room.parameters.name));
                                    ui.push_id(tag.id(),|ui| {
                                        if ui.selectable_label(self.selected == Some(tag.id()),label).clicked() { self.select(Some(tag.id())); }
                                    });
                                }
                            });
                        }
                    });
                }
                if !model.dimensions.is_empty() {
                    egui::CollapsingHeader::new(format!(
                        "Dimensions ({})",
                        model.dimensions.len()
                    ))
                    .id_salt("aligned_dimensions")
                    .default_open(true)
                    .show(ui, |ui| {
                        for (id, dimension) in &model.dimensions {
                            let anchor_label = |reference: os_model::DimensionReference| {
                                    match reference {
                                        os_model::DimensionReference::ElevationWall { feature, .. } => format!("Wall {feature:?} (elevation)"),
                                        os_model::DimensionReference::SectionWall { feature, .. } => format!("Wall {feature:?} (section)"),
                                        os_model::DimensionReference::SectionOpening { feature, .. } => format!("Opening {feature:?} (section)"),
                                        os_model::DimensionReference::ElevationOpening { feature, .. } => format!("Opening {feature:?} (nominal extent)"),
                                    os_model::DimensionReference::WallFace { wall, side, station_m } =>
                                        format!("{} {side:?} face at {station_m:.3} m", model.walls.get(&wall).map_or("Missing wall", |w| w.parameters.name.as_str())),
                                    os_model::DimensionReference::WallEndpoint { wall, endpoint } =>
                                        format!("{} {endpoint:?}", model.walls.get(&wall).map_or("Missing wall", |w| w.parameters.name.as_str())),
                                    os_model::DimensionReference::OpeningJamb { opening, jamb } =>
                                        format!("{} {jamb:?} jamb", model.openings.get(&opening).map_or("Missing opening", |o| o.parameters.name.as_str())),
                                }
                            };
                            let label = format!(
                                "{:?}: {}",
                                dimension.parameters.layout,
                                dimension.parameters.references().map(anchor_label).collect::<Vec<_>>().join(" → ")
                            );
                            ui.push_id(id, |ui| {
                                if ui
                                    .selectable_label(self.selected == Some(*id), label)
                                    .clicked()
                                {
                                    self.focus_plan(Some(dimension.parameters.view));
                                    self.select(Some(*id));
                                }
                            });
                        }
                    });
                }
                if !model.grids.is_empty() {
                    egui::CollapsingHeader::new(format!("Grids ({})", model.grids.len())).id_salt("architectural_grids").default_open(true).show(ui, |ui| {
                        for (id, grid) in &model.grids {
                            ui.push_id(id, |ui| {
                                if ui.add(egui::Button::selectable(self.selected == Some(*id), &grid.parameters.name).wrap_mode(egui::TextWrapMode::Truncate)).clicked() {
                                    self.select(Some(*id));
                                }
                            });
                        }
                    });
                }
                if !model.extensions.is_empty() {
                    egui::CollapsingHeader::new(format!("Plugin elements ({})", model.extensions.len())).id_salt("plugin_elements").default_open(true).show(ui, |ui| {
                        for (id, entity) in &model.extensions {
                            ui.push_id(id, |ui| {
                                if ui.selectable_label(self.selected == Some(*id), &entity.name).clicked() { self.select(Some(*id)); }
                            });
                        }
                    });
                }
            });
        });
    }
}

#[cfg(test)]
mod wall_room_bounding_tests {
    use super::*;

    #[test]
    fn wall_room_bounding_controls_recompute_enclosures_and_keep_wall_geometry() {
        for (size, scale) in [
            (egui::vec2(1280., 800.), 1.),
            (egui::vec2(1000., 650.), 1.5),
        ] {
            let mut app = DesktopApp::new().unwrap();
            let level = app.active_level;
            let phase = app.editor.document.model().latest_phase().unwrap();
            let params = |start, end| {
                let mut p = default_wall(level);
                p.path = os_model::WallPath::Straight { start, end };
                p
            };
            let corners = [
                Point2::new(0., 0.),
                Point2::new(8., 0.),
                Point2::new(8., 4.),
                Point2::new(0., 4.),
            ];
            let commands = corners
                .iter()
                .zip(corners.iter().cycle().skip(1))
                .map(|(&start, &end)| {
                    Command::AddWall(os_model::Wall::new(os_walls::WALL_TYPE, params(start, end)))
                })
                .collect();
            app.editor.commands("Room envelope", commands).unwrap();
            let before = app.editor.document.model().clone();
            app.editor
                .create_wall_with_room_bounding(
                    "Create non-room-bounding divider",
                    params(Point2::new(4., 0.), Point2::new(4., 4.)),
                    false,
                )
                .unwrap();
            let divider = *app
                .editor
                .document
                .model()
                .non_room_bounding_walls
                .iter()
                .next()
                .unwrap();
            app.editor.undo().unwrap();
            assert_eq!(app.editor.document.model(), &before);
            app.editor.redo().unwrap();

            let probe = |app: &DesktopApp| {
                let paths = app
                    .editor
                    .room_boundary_inputs(level, Some(phase))
                    .unwrap()
                    .paths;
                let faces = os_geometry::rooms::derive_qualified_path_faces(&paths).unwrap();
                [
                    faces
                        .faces
                        .assign_seed(Point2::new(2., 2.))
                        .unwrap()
                        .area_m2,
                    faces
                        .faces
                        .assign_seed(Point2::new(6., 2.))
                        .unwrap()
                        .area_m2,
                ]
            };
            assert_eq!(probe(&app), [32., 32.]);
            let mesh = app.editor.scene[&divider].clone();

            app.select(Some(divider));
            let ctx = egui::Context::default();
            let frame = |app: &mut DesktopApp, events| {
                let mut input = egui::RawInput {
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                };
                input
                    .viewports
                    .get_mut(&egui::ViewportId::ROOT)
                    .unwrap()
                    .native_pixels_per_point = Some(scale);
                ctx.run(input, |ctx| {
                    egui::CentralPanel::default()
                        .show(ctx, |ui| app.wall_room_bounding_properties(ui));
                })
            };
            let output = frame(&mut app, vec![]);
            let pos = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == "Room Bounding" => {
                        Some(text.pos + text.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .expect("selected wall Room Bounding");
            let history = app.editor.document.history_stats();
            for pressed in [true, false] {
                frame(
                    &mut app,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                );
            }
            assert_eq!(
                app.editor.document.history_stats().undo_entries,
                history.undo_entries + 1
            );
            assert_eq!(probe(&app), [16., 16.]);
            assert_eq!(app.editor.scene[&divider], mesh);
            app.editor.undo().unwrap();
            assert_eq!(probe(&app), [32., 32.]);
            app.editor.redo().unwrap();
            assert_eq!(probe(&app), [16., 16.]);
        }
    }
}
