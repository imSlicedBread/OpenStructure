//! Aligned copies into an existing floor plan; preview owns an isolated editor.
use super::*;
use os_core::ensure;
use std::rc::Rc;
#[path = "wall_assembly_clipboard.rs"]
mod clipboard;

const EXCLUSIONS: &str = "Copies include source-plan opening tags and dimensions whose witnesses all belong to the assembly. Room-linked ceilings can be included with enclosed rooms.";

pub(super) struct Draft {
    moving: bool,
    include_rooms: bool,
    include_ceilings: bool,
    guard: Rc<wall_set_move::Draft>,
    paste: Option<clipboard::PasteGuard>,
    source: Id,
    destination: Option<Id>,
    additional: BTreeSet<Id>,
    initial_copy: Option<Id>,
    copies: BTreeMap<Id, wall_set_copy::Identities>,
    pub(super) preview: Result<Preview>,
}

pub(super) struct Preview {
    staged: Editor,
    commands: Vec<Command>,
    drawing: PlanDrawing,
    context: PlanContext,
    camera: PlanCamera,
    primary_camera: PlanCamera,
}

fn floor_level(model: &Model, id: Id) -> Result<Id> {
    let view = model
        .views
        .get(&id)
        .ok_or_else(|| Error::Invalid("Copy plan is missing".into()))?;
    view.parameters.validate_edit()?;
    ensure(
        view.parameters.kind == os_model::ViewKind::Plan
            && view
                .parameters
                .plan
                .is_some_and(|p| p.view_type == os_model::PlanViewType::FloorPlan),
        "Choose an existing floor plan",
    )?;
    let level = view
        .parameters
        .level
        .ok_or_else(|| Error::Invalid("Plan level is missing".into()))?;
    ensure(model.levels.contains_key(&level), "Plan level is missing")?;
    Ok(level)
}

pub(super) fn destination_level(model: &Model, source: Id, destination: Id) -> Result<Id> {
    let source = floor_level(model, source)?;
    let destination = floor_level(model, destination)?;
    ensure(
        source != destination,
        "Choose a floor plan on a different level",
    )?;
    ensure(
        model.levels[&source].parameters.building == model.levels[&destination].parameters.building,
        "Destination must be in the same building",
    )?;
    Ok(destination)
}

fn separator_id(command: &Command) -> Option<Id> {
    match command {
        Command::AddRoomSeparationLine(line) => Some(line.id()),
        Command::UpdateRoomSeparationLine { id, .. } => Some(*id),
        _ => None,
    }
}

fn transferred_room(command: &Command) -> Option<Id> {
    match command {
        Command::AddRoom(r) => Some(r.id()),
        Command::UpdateRoom { id, .. } => Some(*id),
        _ => None,
    }
}

fn move_commands(
    model: &Model,
    walls: &BTreeSet<Id>,
    level: Id,
    source: Id,
    destination: Id,
    include_rooms: bool,
) -> Result<Vec<Command>> {
    let openings: BTreeSet<_> = model
        .openings
        .values()
        .filter(|o| walls.contains(&o.parameters.host))
        .map(|o| o.id())
        .collect();
    let affected = |id: &Id| walls.contains(id) || openings.contains(id);
    ensure(
        openings
            .iter()
            .all(|id| model.group_instance_for_member(*id).is_none()),
        "A hosted opening belongs to a group",
    )?;
    let tags: Vec<_> = model
        .opening_tags
        .values()
        .filter(|tag| openings.contains(&tag.parameters.opening))
        .collect();
    ensure(
        tags.iter().all(|tag| tag.parameters.view == source),
        "A hosted opening has a tag in another view",
    )?;
    ensure(
        tags.iter()
            .all(|tag| model.group_instance_for_member(tag.id()).is_none()),
        "An opening tag belongs to a group",
    )?;
    let dimensions = model
        .dimensions
        .values()
        .filter(|d| d.parameters.references().any(|r| affected(&r.entity())));
    let mut commands: Vec<_> = walls
        .iter()
        .map(|id| {
            let mut parameters = model.walls[id].parameters.clone();
            parameters.level = level;
            Command::UpdateWall {
                id: *id,
                parameters,
            }
        })
        .collect();
    let mut rooms = BTreeSet::new();
    let mut separators = BTreeSet::new();
    let source_level = model.views[&source].parameters.level;
    for room in model.rooms.values().filter(|r| {
        r.parameters
            .boundary_signature
            .iter()
            .any(|side| side.0.host_id().is_some_and(|id| walls.contains(&id)))
    }) {
        ensure(
            include_rooms,
            "An authored room boundary uses a selected wall",
        )?;
        ensure(
            Some(room.parameters.level) == source_level
                && room.parameters.boundary_signature.iter().all(|side| {
                    side.0.host_id().is_some_and(|id| {
                        walls.contains(&id) || model.room_separation_lines.contains_key(&id)
                    })
                }),
            "Select the entire authored room boundary",
        )?;
        ensure(
            room.header.type_id == "core.room"
                && model.group_instance_for_member(room.id()).is_none(),
            "Only independently authored native rooms can move",
        )?;
        separators.extend(
            room.parameters
                .boundary_signature
                .iter()
                .filter_map(|side| side.0.host_id())
                .filter(|id| model.room_separation_lines.contains_key(id)),
        );
        let mut parameters = room.parameters.clone();
        parameters.level = level;
        commands.push(Command::UpdateRoom {
            id: room.id(),
            parameters,
        });
        rooms.insert(room.id());
    }
    ensure(
        !model.rooms.values().any(|room| {
            !rooms.contains(&room.id())
                && room
                    .parameters
                    .boundary_signature
                    .iter()
                    .any(|side| side.0.host_id().is_some_and(|id| separators.contains(&id)))
        }),
        "A room sharing a moved separator needs its entire wall boundary selected",
    )?;
    for id in separators {
        let line = &model.room_separation_lines[&id];
        ensure(
            line.header.type_id == "core.room_separation_line"
                && Some(line.parameters.level) == source_level
                && model.group_instance_for_member(id).is_none(),
            "Room separator must be native, independent and on the source level",
        )?;
        let mut parameters = line.parameters.clone();
        parameters.level = level;
        commands.push(Command::UpdateRoomSeparationLine { id, parameters });
    }
    for tag in model
        .room_tags
        .values()
        .filter(|t| rooms.contains(&t.parameters.room))
    {
        ensure(
            tag.parameters.view == source,
            "A moved room has a tag in another view",
        )?;
        ensure(
            model.group_instance_for_member(tag.id()).is_none(),
            "A room tag belongs to a group",
        )?;
        let mut moved = tag.clone();
        moved.parameters.view = destination;
        remap_owner_view(&mut moved.header, source, destination);
        commands.push(Command::RemoveRoomTag(tag.id()));
        commands.push(Command::AddRoomTag(moved));
    }
    for ceiling in model.ceilings.values().filter(|c| {
        c.parameters
            .boundary_room
            .is_some_and(|id| rooms.contains(&id))
    }) {
        ensure(
            ceiling.header.type_id == "core.ceiling"
                && Some(ceiling.parameters.level) == source_level
                && model.group_instance_for_member(ceiling.id()).is_none(),
            "Linked ceiling must be an independent native ceiling on the source level",
        )?;
        let mut parameters = ceiling.parameters.clone();
        parameters.level = level;
        commands.push(Command::UpdateCeiling {
            id: ceiling.id(),
            parameters,
        });
    }
    for tag in tags {
        let mut moved = tag.clone();
        moved.parameters.view = destination;
        remap_owner_view(&mut moved.header, source, destination);
        commands.push(Command::RemoveOpeningTag(tag.id()));
        commands.push(Command::AddOpeningTag(moved));
    }
    for dimension in dimensions {
        ensure(
            dimension.parameters.view == source,
            "A dimension in another view references the selected assembly",
        )?;
        ensure(
            dimension
                .parameters
                .references()
                .all(|r| affected(&r.entity())),
            "Select every dimension witness before moving to another level",
        )?;
        ensure(
            model.group_instance_for_member(dimension.id()).is_none(),
            "A dimension belongs to a group",
        )?;
        let mut moved = dimension.clone();
        moved.parameters.view = destination;
        remap_owner_view(&mut moved.header, source, destination);
        commands.push(Command::RemoveDimension(dimension.id()));
        commands.push(Command::AddDimension(moved));
    }
    Ok(commands)
}

pub(super) fn remap_owner_view(header: &mut os_model::Header, source: Id, destination: Id) {
    if let Some(views) = header.relationships.get_mut("view") {
        for view in views.iter_mut().filter(|v| **v == source) {
            *view = destination;
        }
    }
}

impl Draft {
    pub(super) fn begin(app: &DesktopApp) -> Result<Self> {
        Self::begin_transfer(app, false)
    }

    fn begin_transfer(app: &DesktopApp, moving: bool) -> Result<Self> {
        let guard = if moving {
            wall_set_move::Draft::begin_level_move(app)?
        } else {
            wall_set_move::Draft::begin_level_copy(app)?
        };
        Ok(Self::with_source(
            Rc::new(guard),
            app.plans.active.unwrap(),
            moving,
        ))
    }

    fn with_source(guard: Rc<wall_set_move::Draft>, source: Id, moving: bool) -> Self {
        Self {
            moving,
            include_rooms: false,
            include_ceilings: false,
            guard,
            paste: None,
            source,
            destination: None,
            additional: BTreeSet::new(),
            initial_copy: None,
            copies: BTreeMap::new(),
            preview: Err(Error::Invalid("Choose a destination floor plan".into())),
        }
    }

    fn current(&self, app: &DesktopApp) -> bool {
        self.paste
            .as_ref()
            .map_or_else(|| self.guard.current(app), |guard| guard.current(app))
            && !app.editor.host.worker_supported(os_walls::PLUGIN_ID)
    }

    pub(super) fn choose(&mut self, app: &DesktopApp, destination: Id) {
        self.destination = Some(destination);
        self.preview = self.prepare(app, destination);
    }

    fn prepare(&mut self, app: &DesktopApp, destination: Id) -> Result<Preview> {
        ensure(self.current(app), "Level transfer context changed")?;
        let level = destination_level(app.editor.document.model(), self.source, destination)?;
        let before = app.editor.document.model();
        let targets: Vec<_> = std::iter::once(destination)
            .chain(self.additional.iter().copied())
            .collect();
        let mut levels = BTreeSet::new();
        for &view in &targets {
            ensure(
                levels.insert(destination_level(before, self.source, view)?),
                "Choose only one floor plan per destination level",
            )?;
        }
        let commands = if self.moving {
            move_commands(
                before,
                &app.selected_ids,
                level,
                self.source,
                destination,
                self.include_rooms,
            )?
        } else {
            let count = targets.len();
            ensure(
                // Array counts include the original assembly.
                count == 1 || count < self.guard.max_array_count(),
                "Multi-level copy exceeds 31 destinations, 64 added walls or 4096 dependents",
            )?;
            let first = *self.initial_copy.get_or_insert(destination);
            let mut combined = Vec::new();
            let mut model = None;
            for &view in &targets {
                let ids = if self.paste.is_none() && view == first {
                    self.guard.level_copy_ids()
                } else {
                    match self.copies.entry(view) {
                        std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
                        std::collections::btree_map::Entry::Vacant(entry) => {
                            entry.insert(wall_set_copy::Identities::for_level_copy(
                                before,
                                self.guard.captured_source().3,
                                self.source,
                            )?)
                        }
                    }
                };
                let candidate = ids
                    .candidate_on_level(
                        model.as_ref().unwrap_or(before),
                        before.views[&view].parameters.level.unwrap(),
                        view,
                        self.include_rooms,
                        self.include_ceilings,
                    )
                    .map_err(|error| {
                        if count > 1 {
                            Error::Invalid(format!(
                                "{}: {error}",
                                before.views[&view].parameters.name
                            ))
                        } else {
                            error
                        }
                    })?;
                if count > 1 && combined.is_empty() {
                    let extras = candidate
                        .commands
                        .iter()
                        .filter(|c| {
                            matches!(
                                c,
                                Command::AddRoom(_)
                                    | Command::AddRoomTag(_)
                                    | Command::AddCeiling(_)
                                    | Command::AddRoomSeparationLine(_)
                            )
                        })
                        .count();
                    ensure(
                        (ids.dependent_count() + extras) * count <= 4096,
                        "Multi-level copy exceeds 4096 added dependents",
                    )?;
                }
                combined.extend(candidate.commands);
                model = Some(candidate.model);
            }
            combined
        };
        let ids = self.result_ids(app);
        let mut staged = Editor::new()?;
        staged.document = Document::from_model(app.editor.document.model().clone())?;
        staged.scene = app.editor.scene.clone();
        staged.pending_geometry = app.editor.pending_geometry.clone();
        staged.document.execute(self.label(), commands.clone())?;
        if self.moving {
            let after = staged.document.model();
            ensure(
                before.plan_hidden_openings == after.plan_hidden_openings,
                "Move would discard a view-owned hidden opening",
            )?;
            ensure(
                before.plan_element_graphics_overrides == after.plan_element_graphics_overrides,
                "Move would discard a view-owned graphics override",
            )?;
            wall_set_copy::validate_collisions(after, &ids)?;
            let sources: Vec<_> = ids
                .iter()
                .copied()
                .chain(commands.iter().filter_map(separator_id))
                .collect();
            wall_set_copy::enclosed_rooms::validate_moved_rooms(
                before,
                after,
                before.views[&self.source].parameters.level.unwrap(),
                level,
                &commands,
            )?;
            for affected in [before.views[&self.source].parameters.level.unwrap(), level] {
                transforms::room_checks::validate_level_rooms(before, after, affected, &sources)?;
            }
        }
        staged.regenerate()?;
        if self.moving {
            staged.native_drawing(self.source)?;
        }
        if targets.len() > 1
            || commands
                .iter()
                .any(|c| matches!(c, Command::AddCeiling(_) | Command::UpdateCeiling { .. }))
        {
            for rcp in before.views.values().filter(|v| {
                (v.parameters.level.is_some_and(|l| levels.contains(&l))
                    || (self.moving
                        && v.parameters.level == before.views[&self.source].parameters.level))
                    && v.parameters.plan.is_some_and(|p| {
                        p.view_type == os_model::PlanViewType::ReflectedCeilingPlan
                    })
            }) {
                staged.native_drawing(rcp.id())?;
            }
        }
        let copied_rooms: BTreeSet<_> = commands.iter().filter_map(transferred_room).collect();
        let prepare_drawing = |view| -> Result<_> {
            let context = staged.native_plan_context(view)?;
            let drawing = staged.native_drawing(view)?;
            if self.include_rooms {
                ensure(
                    drawing
                        .rooms(context)?
                        .iter()
                        .filter(|room| copied_rooms.contains(&room.entity))
                        .all(|room| room.diagnostic.is_none()),
                    "Copied room does not resolve in the destination plan phase",
                )?;
            }
            Ok((context, drawing))
        };
        for &view in &self.additional {
            prepare_drawing(view)?;
        }
        let (context, drawing) = prepare_drawing(destination)?;
        let camera = preview_camera(&staged, &commands, context, level, &ids)?;
        Ok(Preview {
            staged,
            commands,
            drawing,
            context,
            camera,
            primary_camera: camera,
        })
    }

    fn label(&self) -> &'static str {
        if self.paste.is_some() {
            "Paste aligned to active floor plan"
        } else if self.moving {
            "Move walls to level"
        } else {
            "Copy walls to level"
        }
    }

    fn result_ids(&self, app: &DesktopApp) -> BTreeSet<Id> {
        self.ids_for_view(app, self.destination)
    }

    fn ids_for_view(&self, app: &DesktopApp, view: Option<Id>) -> BTreeSet<Id> {
        if self.moving {
            app.selected_ids.clone()
        } else {
            view.and_then(|id| self.copies.get(&id)).map_or_else(
                || self.guard.copied_ids(),
                |ids| ids.walls.values().copied().collect(),
            )
        }
    }

    pub(super) fn commit(self, app: &mut DesktopApp) -> Result<()> {
        ensure(
            self.current(app),
            "Level transfer canceled: selection, view, document or provider changed",
        )?;
        let destination = self
            .destination
            .ok_or_else(|| Error::Invalid("Choose a destination".into()))?;
        destination_level(app.editor.document.model(), self.source, destination)?;
        let ids = self.result_ids(app);
        let label = self.label();
        let preview = self.preview?;
        // Nothing fallible follows publication. Commands, scene and drawing were
        // validated together, against the source revision guarded above.
        app.editor.document.execute(label, preview.commands)?;
        app.editor.scene = preview.staged.scene;
        app.editor.pending_geometry = preview.staged.pending_geometry;
        app.focus_plan(Some(destination));
        app.plans
            .cameras
            .insert(destination, preview.primary_camera);
        app.select(if self.moving && ids.len() > 1 {
            None
        } else {
            ids.first().copied()
        });
        app.selected_ids = ids;
        Ok(())
    }
}

fn preview_camera(
    staged: &Editor,
    commands: &[Command],
    context: PlanContext,
    level: Id,
    ids: &BTreeSet<Id>,
) -> Result<PlanCamera> {
    // Frame the assembly, not unrelated destination geometry. Basis and crop
    // are those of the destination; no source-view coordinates are reused.
    let mut min = Point2::new(f64::INFINITY, f64::INFINITY);
    let mut max = Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut include_point = |point: Point2| {
        min.x = min.x.min(point.x);
        min.y = min.y.min(point.y);
        max.x = max.x.max(point.x);
        max.y = max.y.max(point.y);
    };
    for id in commands.iter().filter_map(separator_id) {
        let line = &staged.document.model().room_separation_lines[&id].parameters;
        if line.level != level {
            continue;
        }
        include_point(context.basis.world_to_plane(line.start)?);
        include_point(context.basis.world_to_plane(line.end)?);
    }
    for &id in ids {
        let wall = staged.document.model().resolve_wall(id)?.parameters;
        let half = wall.thickness * 0.5;
        let segments = wall.path.display_segments(half)?;
        for i in 0..=segments {
            let station = wall.length() * i as f64 / segments as f64;
            for offset in [-half, half] {
                let point = context
                    .basis
                    .world_to_plane(wall.path.offset_point(station, offset))?;
                include_point(point);
            }
        }
    }
    Ok(PlanCamera {
        center: Point2::new((min.x + max.x) / 2.0, (min.y + max.y) / 2.0),
        pixels_per_metre: (150.0 / (max.x - min.x).max(max.y - min.y).max(1.0)).clamp(0.001, 65.0),
    })
}

impl Preview {
    fn show_view(&mut self, view: Id, ids: &BTreeSet<Id>) -> Result<()> {
        let context = self.staged.native_plan_context(view)?;
        let level = self.staged.document.model().views[&view]
            .parameters
            .level
            .unwrap();
        self.camera = preview_camera(&self.staged, &self.commands, context, level, ids)?;
        self.drawing = self.staged.native_drawing(view)?;
        self.context = context;
        Ok(())
    }

    fn paint(&self, ui: &mut egui::Ui, ids: &BTreeSet<Id>, moving: bool) -> Result<()> {
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), 180.0),
            egui::Sense::hover(),
        );
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, theme::CANVAS);
        let project = |p| -> Result<egui::Pos2> {
            let p = self
                .camera
                .project(p, [rect.width() as f64, rect.height() as f64])?;
            Ok(rect.min + egui::vec2(p.x as f32, p.y as f32))
        };
        let mut visible = BTreeSet::new();
        for item in self.drawing.items(self.context)? {
            let copied = ids.contains(&item.entity);
            if copied {
                visible.insert(item.entity);
            }
            let color = if copied {
                theme::ACCENT
            } else {
                egui::Color32::GRAY
            };
            for (a, b) in item.outline() {
                painter.line_segment([project(a)?, project(b)?], egui::Stroke::new(1.5, color));
            }
        }
        let separators: BTreeSet<_> = self.commands.iter().filter_map(separator_id).collect();
        for line in self.drawing.room_separation_lines(self.context)? {
            if separators.contains(&line.entity) {
                painter.line_segment(
                    [project(line.start)?, project(line.end)?],
                    egui::Stroke::new(1.5, theme::ACCENT),
                );
            }
        }
        for line in self.drawing.provider_lines(self.context)? {
            let copied = self
                .staged
                .document
                .model()
                .openings
                .get(&line.entity)
                .is_some_and(|o| ids.contains(&o.parameters.host));
            painter.line_segment(
                [project(line.start)?, project(line.end)?],
                egui::Stroke::new(
                    1.5,
                    if copied {
                        theme::ACCENT
                    } else {
                        egui::Color32::GRAY
                    },
                ),
            );
        }
        {
            let model = self.staged.document.model();
            let tags: Vec<_> = self
                .drawing
                .opening_tags(self.context)?
                .iter()
                .filter(|t| {
                    model
                        .openings
                        .get(&t.opening)
                        .is_some_and(|o| ids.contains(&o.parameters.host))
                })
                .cloned()
                .collect();
            let copied_rooms: BTreeSet<_> =
                self.commands.iter().filter_map(transferred_room).collect();
            let room_tags: Vec<_> = self
                .drawing
                .room_tags(self.context)?
                .iter()
                .filter(|t| copied_rooms.contains(&t.room))
                .cloned()
                .collect();
            for room in self
                .drawing
                .rooms(self.context)?
                .iter()
                .filter(|r| copied_rooms.contains(&r.entity))
            {
                paint_room_outline(
                    &painter,
                    &room.boundary,
                    self.context,
                    self.camera,
                    rect,
                    egui::Stroke::new(2., theme::ACCENT),
                    None,
                )?;
            }
            let dimensions: BTreeSet<_> = self
                .commands
                .iter()
                .filter_map(|command| match command {
                    Command::AddDimension(dimension) => Some(dimension.id()),
                    _ => None,
                })
                .collect();
            super::room_tags::paint(
                &painter,
                &room_tags,
                &[],
                None,
                &self.staged,
                self.context,
                self.camera,
                rect,
                None,
                None,
            );
            if !tags.is_empty() || !dimensions.is_empty() {
                if self.context.annotation_crop.is_some() {
                    let tag_ids: BTreeSet<_> = tags.iter().map(|t| t.entity).collect();
                    let marks = self
                        .drawing
                        .native_annotation_graphics(self.context, self.camera.center)?
                        .into_iter()
                        .filter(|g| tag_ids.contains(&g.entity) || dimensions.contains(&g.entity))
                        .flat_map(|g| g.marks)
                        .collect::<Vec<_>>();
                    paint_native_annotation_marks(
                        &painter,
                        rect,
                        self.context,
                        self.camera,
                        &marks,
                    )?;
                } else {
                    let size = [f64::from(rect.width()), f64::from(rect.height())];
                    for dimension in self
                        .drawing
                        .dimensions(self.context)?
                        .iter()
                        .filter(|d| dimensions.contains(&d.entity))
                        .flat_map(PlanDimensionItem::graphics)
                    {
                        paint_dimension_graphic(
                            &painter,
                            self.context,
                            self.camera,
                            rect,
                            size,
                            dimension,
                            true,
                        )?;
                    }
                    for dimension in self
                        .drawing
                        .angular_dimensions(self.context)?
                        .iter()
                        .filter(|d| dimensions.contains(&d.entity))
                    {
                        paint_angular_graphic(
                            &painter,
                            self.context,
                            self.camera,
                            rect,
                            dimension,
                            true,
                        )?;
                    }
                    for dimension in self
                        .drawing
                        .arc_length_dimensions(self.context)?
                        .iter()
                        .filter(|d| dimensions.contains(&d.entity))
                    {
                        arc_dimensions::paint(
                            &painter,
                            self.context,
                            self.camera,
                            rect,
                            dimension,
                            true,
                        )?;
                    }
                    opening_tags::paint(
                        &painter,
                        &tags,
                        None,
                        None,
                        &self.staged,
                        self.context,
                        self.camera,
                        rect,
                        None,
                        None,
                    );
                }
            }
        }
        ui.label(format!(
            "Destination preview · {} / {} {} walls visible with this plan's settings",
            visible.len(),
            ids.len(),
            if moving { "moved" } else { "copied" }
        ));
        Ok(())
    }
}

impl DesktopApp {
    pub(crate) fn wall_level_copy_active(&self) -> bool {
        self.plans.wall_level_copy.is_some()
    }

    pub(super) fn begin_wall_level_copy(&mut self) {
        let draft = Draft::begin(self);
        self.start_level_transfer(draft);
    }

    pub(super) fn begin_wall_level_move(&mut self) {
        let draft = Draft::begin_transfer(self, true);
        self.start_level_transfer(draft);
    }

    fn start_level_transfer(&mut self, draft: Result<Draft>) {
        match draft {
            Ok(draft) => {
                // Use the established assembly-tool cancellation path.
                self.cancel_wall_set_interactions();
                self.cancel_opening_controls();
                self.plans.wall_level_copy = Some(draft);
            }
            Err(error) => self.report(Err(error), ""),
        }
    }

    pub(crate) fn wall_level_copy_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.plans.wall_level_copy.take() else {
            return;
        };
        self.plans.wall_set_move_claimed = true;
        if !draft.current(self) {
            self.report(Ok(()), "Level transfer canceled: its context changed.");
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.report(Ok(()), "Level transfer canceled.");
            return;
        }
        let model = self.editor.document.model();
        let mut choices: Vec<_> = model
            .views
            .values()
            .filter(|v| destination_level(model, draft.source, v.id()).is_ok())
            .map(|v| {
                (
                    v.id(),
                    format!(
                        "{} · {}",
                        v.parameters.name,
                        model.levels[&v.parameters.level.unwrap()].parameters.name
                    ),
                )
            })
            .collect();
        choices.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
        let mut apply = false;
        let mut cancel = false;
        egui::Modal::new(egui::Id::new("wall_level_copy")).show(ctx, |ui| {
            ui.set_width(420.0_f32.min(ctx.content_rect().width() - 60.0));
            ui.heading(draft.label());
            if let Some(summary) = draft.guard.dependency_summary() {ui.label(summary); }
            ui.label("Aligned at the same XY; wall heights and hosted door/window settings are preserved.");
            if !draft.moving {ui.label(EXCLUSIONS);}
            let rooms_changed = ui.checkbox(&mut draft.include_rooms,"Include enclosed rooms").changed();
            if !draft.include_rooms {draft.include_ceilings=false;}
            let ceilings_changed = !draft.moving && draft.include_rooms && ui.indent("room_ceiling_option",|ui| ui.checkbox(&mut draft.include_ceilings,"Include room-linked ceilings").changed()).inner;
            let previous = draft.destination;
            if draft.paste.is_none() {egui::ComboBox::from_id_salt("copy_destination")
                .selected_text(choices.iter().find(|(id, _)| Some(*id) == draft.destination).map_or("Choose floor plan", |(_, label)| label.as_str()))
                .show_ui(ui, |ui| {
                    for (id, label) in &choices { if draft.additional.iter().any(|v|model.views[v].parameters.level == model.views[id].parameters.level) {continue;} ui.selectable_value(&mut draft.destination, Some(*id), label); }
                });
            } else if let Some(view) = draft.destination {ui.label(&model.views[&view].parameters.name);}
            let mut targets_changed = false;
            if draft.paste.is_none() && !draft.moving && let Some(primary) = draft.destination && choices.iter().any(|(v,_)| model.views[v].parameters.level != model.views[&primary].parameters.level) {
                egui::ComboBox::from_id_salt("extra_level_copy_targets").selected_text(format!("Additional destinations ({})", draft.additional.len())).height(150.).show_ui(ui, |ui| {
                    for (view,label) in &choices {
                        let level = model.views[view].parameters.level;
                        if level == model.views[&primary].parameters.level {continue;}
                        let selected = draft.additional.contains(view);
                        if !selected && draft.additional.iter().any(|v|model.views[v].parameters.level == level) {continue;}
                        if ui.selectable_label(selected,label).clicked() {
                            if selected {draft.additional.remove(view);} else {draft.additional.insert(*view);}
                            targets_changed = true;
                            ui.close();
                        }
                    }
                });
            }
            if choices.is_empty() { ui.label("Create a floor plan on another level in this building first."); }
            if (targets_changed || previous != draft.destination || rooms_changed || ceilings_changed) && let Some(destination) = draft.destination { draft.choose(self, destination); }
            if !draft.additional.is_empty() && let Ok(preview) = &draft.preview {
                let current = preview.context.view_id;
                let mut shown = current;
                egui::ComboBox::from_id_salt("level_copy_preview_view").selected_text(format!("Preview {}", model.views[&current].parameters.name)).height(150.).show_ui(ui, |ui| {
                    for (view, _) in &choices {
                        if Some(*view) == draft.destination || draft.additional.contains(view) {
                            ui.selectable_value(&mut shown, *view, format!("Show {}",model.views[view].parameters.name));
                        }
                    }
                });
                if shown != current {
                    let ids = draft.ids_for_view(self, Some(shown));
                    if let Ok(preview) = &mut draft.preview {
                        let switch = preview.show_view(shown, &ids);
                        if let Err(e) = switch {draft.preview = Err(e);}
                    }
                }
            }
            match &draft.preview {
                Ok(preview) => {
                    if draft.include_rooms {
                        let rooms=preview.commands.iter().filter_map(transferred_room).count();
                        let tags=preview.commands.iter().filter(|c|matches!(c,Command::AddRoomTag(_))).count();
                        ui.label(format!("{rooms} enclosed room(s), {tags} room tag(s)"));
                        let separators=preview.commands.iter().filter_map(separator_id).count();
                        if separators > 0 {ui.label(format!("{separators} room separation line(s)"));}
                        if draft.moving || draft.include_ceilings {
                            let ceilings=preview.commands.iter().filter(|c|matches!(c,Command::AddCeiling(_) | Command::UpdateCeiling { .. })).count();
                            ui.label(format!("{ceilings} room-linked ceiling(s)"));
                        }
                    }
                    if let Err(error) = preview.paint(ui, &draft.ids_for_view(self,Some(preview.context.view_id)),draft.moving) { ui.colored_label(theme::ERROR, error.to_string()); }
                }
                Err(error) => { ui.colored_label(theme::ERROR, error.to_string()); }
            }
            ui.horizontal(|ui| {
                apply = ui.add_enabled(draft.preview.is_ok(), egui::Button::new(if draft.paste.is_some() {"Apply paste"} else if draft.moving {"Apply move to level"} else {"Apply copy to level"})).clicked();
                cancel = ui.button(if draft.paste.is_some() {"Cancel paste"} else if draft.moving {"Cancel move to level"} else {"Cancel copy to level"}).clicked();
            });
        });
        if apply {
            let moving = draft.moving;
            let count = 1 + draft.additional.len();
            let result = draft.commit(self);
            self.report(
                result,
                &if moving {
                    "Wall assembly moved to destination level.".into()
                } else if count > 1 {
                    format!("Wall assembly copied to {count} levels.")
                } else {
                    format!("Wall assembly copied to destination level. {EXCLUSIONS}")
                },
            );
        } else if cancel {
            self.report(Ok(()), "Level transfer canceled.");
        } else {
            self.plans.wall_level_copy = Some(draft);
        }
    }
}
