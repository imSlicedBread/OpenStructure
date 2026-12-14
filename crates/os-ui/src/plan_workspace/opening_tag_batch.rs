//! Read-only floor-plan tag proposals, committed together after review.
use super::*;
use os_core::ensure;
use os_model::{OpeningTag, OpeningTagParams};
use os_render::plan::PlanOpeningTag;
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
#[path = "leader_layout_tests.rs"]
mod leader_layout_tests;

pub(super) struct Batch {
    context: PlanContext,
    drawing: Id,
    providers: Vec<(String, Id)>,
    selected_only: bool,
    doors: bool,
    windows: bool,
    leader_style: os_model::OpeningTagLeader,
    door_label: os_model::OpeningTagLabelPreset,
    window_label: os_model::OpeningTagLabelPreset,
    rooms: bool,
    show_area: bool,
    pub(super) room_graphics: Vec<os_render::plan::PlanRoomTag>,
    example: Option<Example>,
    commands: Vec<Command>,
    pub(super) replaced: BTreeSet<Id>,
    pub(super) graphics: Vec<PlanOpeningTag>,
    skipped: usize,
}

struct Example {
    source_tag: Id,
    source_opening: Id,
    preset: os_model::OpeningTagLabelPreset,
    kind: OpeningKind,
    targets: Vec<(Id, String)>,
    excluded: BTreeSet<Id>,
    update_existing: bool,
}

impl Example {
    fn controls(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = ui
            .checkbox(&mut self.update_existing, "Update existing tags")
            .changed();
        ui.horizontal(|ui| {
            if ui.button("Select all").clicked() {
                self.excluded.clear();
                changed = true;
            }
            if ui.button("Clear selection").clicked() {
                self.excluded.extend(self.targets.iter().map(|(id, _)| *id));
                changed = true;
            }
        });
        let row = ui.spacing().interact_size.y;
        egui::ScrollArea::vertical().max_height(180.).show_rows(
            ui,
            row,
            self.targets.len(),
            |ui, rows| {
                for (id, label) in &self.targets[rows] {
                    let mut checked = !self.excluded.contains(id);
                    if ui
                        .push_id(id, |ui| ui.checkbox(&mut checked, label.as_str()))
                        .inner
                        .changed()
                    {
                        if checked {
                            self.excluded.remove(id);
                        } else {
                            self.excluded.insert(*id);
                        }
                        changed = true;
                    }
                }
            },
        );
        changed
    }
}

#[derive(Clone, Copy)]
struct Badge {
    center: Point2,
    half: Point2,
    legs: [Option<(Point2, Point2)>; 2],
}

impl Badge {
    fn room(tag: &os_render::plan::PlanRoomTag, context: PlanContext) -> Self {
        // Paper text extends right of its anchor. Reserve the centered badge too.
        let unit = context.scale_denominator / 1000.;
        let n = tag.label.chars().count() as f64;
        let left = (n * 4.5 + 10.).clamp(24., 160.) * 2.5 / 12.;
        let right = left.max(n * 1.45);
        Self {
            center: Point2::new(tag.anchor.x + (right - left) * 0.5 * unit, tag.anchor.y),
            half: Point2::new((left + right) * 0.5 * unit, 2.5 * unit),
            legs: [None; 2],
        }
    }

    fn for_tag(tag: &PlanOpeningTag, context: PlanContext) -> Self {
        // Match native annotation marks and the legacy printed badge respectively.
        let unit = context.scale_denominator / 1000.;
        let width = os_render::sheet::opening_tag_half_width_mm(
            &tag.label,
            context.annotation_crop.is_some(),
        );
        let mut badge = Self {
            center: tag.anchor,
            half: Point2::new(width * unit, 2.5 * unit),
            legs: [None; 2],
        };
        if let Some(source) = tag.leader_source.filter(|_| tag.diagnostic.is_none()) {
            let mut bounds = badge.bounds();
            if context.annotation_crop.is_none()
                && let Some(crop) = context.crop
            {
                if !point_in_plan_crop(context, tag.anchor) {
                    return badge;
                }
                bounds[0].x = bounds[0].x.max(crop.min.x);
                bounds[0].y = bounds[0].y.max(crop.min.y);
                bounds[1].x = bounds[1].x.min(crop.max.x);
                bounds[1].y = bounds[1].y.min(crop.max.y);
            }
            badge.legs = tag.leader_path(source, bounds, 0.1 * unit).map(|line| {
                line.and_then(|(a, b)| {
                    os_render::plan::clip_detail_line(context, a, b)
                        .ok()
                        .flatten()
                })
            });
        }
        badge
    }

    fn place(
        self,
        context: PlanContext,
        source: Point2,
        normal: Point2,
        style: os_model::OpeningTagLeader,
        occupied: &Layout,
    ) -> Option<Self> {
        let gap = 5. * context.scale_denominator / 1000.;
        let edge = (self.half.x / normal.x.abs()).min(self.half.y / normal.y.abs());
        for distance in [
            edge + gap,
            edge + 2. * gap,
            edge + 4. * gap,
            edge + 0.25 * gap,
        ] {
            for side in [1., -1.] {
                for along in [
                    0.,
                    gap,
                    -gap,
                    3. * gap,
                    -3. * gap,
                    self.half.x,
                    -self.half.x,
                ] {
                    let center = Point2::new(
                        source.x + normal.x * distance * side - normal.y * along,
                        source.y + normal.y * distance * side + normal.x * along,
                    );
                    let mut badge = Self { center, ..self };
                    badge.legs =
                        PlanOpeningTag::route_leader(style, source, badge.bounds(), 0.02 * gap);
                    if badge.inside_crop(context)
                        && (style == os_model::OpeningTagLeader::Hidden || badge.legs[0].is_some())
                        && occupied.fits(badge, None)
                    {
                        return Some(badge);
                    }
                }
            }
        }
        None
    }

    fn bounds(self) -> [Point2; 2] {
        [
            Point2::new(self.center.x - self.half.x, self.center.y - self.half.y),
            Point2::new(self.center.x + self.half.x, self.center.y + self.half.y),
        ]
    }

    fn inside_crop(self, context: PlanContext) -> bool {
        self.bounds()
            .into_iter()
            .all(|p| point_in_annotation_crop(context, p))
    }

    fn conflicts(self, other: Self) -> bool {
        if (self.center.x - other.center.x).abs() < self.half.x + other.half.x
            && (self.center.y - other.center.y).abs() < self.half.y + other.half.y
        {
            return true;
        }
        self.legs.into_iter().flatten().any(|a| {
            other.intersects(a)
                || other
                    .legs
                    .into_iter()
                    .flatten()
                    .any(|b| leaders_intersect(a, b))
        }) || other.legs.into_iter().flatten().any(|b| self.intersects(b))
    }

    fn intersects(self, (a, b): (Point2, Point2)) -> bool {
        // Separating axes of a rectangle and a segment are X, Y and
        // the normal to the segment. Include tangency at a label corner.
        let [min, max] = self.bounds();
        if a.x.max(b.x) < min.x
            || a.x.min(b.x) > max.x
            || a.y.max(b.y) < min.y
            || a.y.min(b.y) > max.y
        {
            return false;
        }
        let nx = a.y - b.y;
        let ny = b.x - a.x;
        (nx * (a.x - self.center.x) + ny * (a.y - self.center.y)).abs()
            <= nx.abs() * self.half.x + ny.abs() * self.half.y
    }
}

fn leaders_intersect((a, b): (Point2, Point2), (c, d): (Point2, Point2)) -> bool {
    if a.x.max(b.x) < c.x.min(d.x)
        || c.x.max(d.x) < a.x.min(b.x)
        || a.y.max(b.y) < c.y.min(d.y)
        || c.y.max(d.y) < a.y.min(b.y)
    {
        return false;
    }
    let straddles = |p: Point2, q: Point2, r: Point2, s: Point2| {
        let side = |x: Point2| (q.x - p.x) * (x.y - p.y) - (q.y - p.y) * (x.x - p.x);
        let (r, s) = (side(r), side(s));
        (r <= 0. && s >= 0.) || (s <= 0. && r >= 0.)
    };
    straddles(a, b, c, d) && straddles(c, d, a, b)
}

fn tag_parameters(context: PlanContext, opening: Id) -> OpeningTagParams {
    OpeningTagParams {
        view: context.view_id,
        opening,
        position: Point2::default(),
        label_preset: Default::default(),
    }
}

#[derive(Default)]
struct Layout {
    badges: Vec<Badge>,
    // Keep a new badge from covering the start of a later leader.
    sources: Vec<Point2>,
}

impl Layout {
    fn fits(&self, badge: Badge, replacing: Option<usize>) -> bool {
        let [min, max] = badge.bounds();
        let first = self.sources.partition_point(|p| p.x < min.x);
        !self.sources[first..]
            .iter()
            .take_while(|p| p.x <= max.x)
            .any(|p| p.y >= min.y && p.y <= max.y)
            && !self
                .badges
                .iter()
                .enumerate()
                .any(|(i, other)| Some(i) != replacing && badge.conflicts(*other))
    }
}

fn occupied_badges(drawing: &PlanDrawing, context: PlanContext) -> Result<Layout> {
    let badges = drawing
        .opening_tags(context)?
        .iter()
        .map(|tag| Badge::for_tag(tag, context))
        .chain(
            drawing
                .room_tags(context)?
                .iter()
                .map(|tag| Badge::room(tag, context)),
        )
        .collect();
    Ok(Layout {
        badges,
        ..Default::default()
    })
}

fn propose_tag(
    model: &Model,
    context: PlanContext,
    mut params: OpeningTagParams,
    opening: &ResolvedOpening,
    style: os_model::OpeningTagLeader,
    occupied: &Layout,
) -> Result<Option<(OpeningTagParams, PlanOpeningTag)>> {
    let mut graphic = crate::plan::opening_tag_graphic(model, params.opening, &params, context)?;
    graphic.leader_style = style;
    let Some(source) = graphic.leader_source else {
        return Ok(None);
    };
    if context.annotation_crop.is_some() && !point_in_plan_crop(context, source) {
        return Ok(None);
    }
    let host = &model.walls[&opening.host].parameters;
    let tangent = host.path.tangent(opening.offset + opening.width * 0.5);
    let world = context.basis.plane_to_world(source)?;
    let normal_end = context
        .basis
        .world_to_plane(Point2::new(world.x - tangent.y, world.y + tangent.x))?;
    let normal = Point2::new(normal_end.x - source.x, normal_end.y - source.y);
    let badge = Badge::for_tag(&graphic, context);
    let Some(placed) = badge.place(context, source, normal, style, occupied) else {
        return Ok(None);
    };
    params.position = context.basis.plane_to_world(placed.center)?;
    if params.validate_creation(model).is_err() {
        return Ok(None);
    }
    graphic.anchor = placed.center;
    graphic.validate()?;
    Ok(Some((params, graphic)))
}

impl Batch {
    fn current(&self, app: &DesktopApp) -> bool {
        app.can_tag_all_openings()
            && self
                .example
                .as_ref()
                .is_none_or(|e| app.selected == Some(e.source_tag))
            && app.plans.active == Some(self.context.view_id)
            && app.editor.native_plan_context(self.context.view_id).ok() == Some(self.context)
            && self.providers == plan_provider_signature(&app.editor)
            && app
                .tag_batch_drawing(self.example.is_some())
                .is_some_and(|d| d.identity() == self.drawing)
    }

    fn propose_rooms(
        &mut self,
        app: &DesktopApp,
        drawing: &PlanDrawing,
        occupied: &mut Layout,
    ) -> Result<()> {
        use os_model::{RoomTag, RoomTagParams};
        use os_render::plan::PlanRoomTag;
        let context = self.context;
        let model = app.editor.document.model();
        let capacity = drawing
            .available_opening_tags(context)?
            .min(os_model::MAX_ROOM_TAGS.saturating_sub(model.room_tags.len()));
        let tagged: BTreeSet<_> = model
            .room_tags
            .values()
            .filter(|tag| tag.parameters.view == context.view_id)
            .map(|tag| tag.parameters.room)
            .collect();
        for room in drawing.rooms(context)? {
            if self.selected_only && !app.selected_ids.contains(&room.entity) {
                continue;
            }
            if room.diagnostic.is_some()
                || tagged.contains(&room.entity)
                || self.room_graphics.len() >= capacity
                || !point_in_plan_crop(context, room.seed)
            {
                self.skipped += 1;
                continue;
            }
            let mut label = format!("{} · {}", room.number, room.name);
            if self.show_area {
                label.push_str(" · ");
                label.push_str(&model.project.length_display().area(room.area_m2));
            }
            let mut graphic = PlanRoomTag {
                // Replaced by the new tag identity once a position is accepted.
                entity: room.entity,
                view: context.view_id,
                room: room.entity,
                anchor: room.seed,
                label,
                shows_area: self.show_area,
                diagnostic: None,
            };
            let step = 7. * context.scale_denominator / 1000.;
            // Preserve the room seed when possible. Search a bounded set of nearby
            // interior positions when the badge crosses a crop or another label.
            let mut placed = None;
            for (dx, dy) in [
                (0., 0.),
                (0., 1.),
                (0., -1.),
                (-1., 0.),
                (1., 0.),
                (-2., 0.),
                (2., 0.),
                (0., 2.),
                (0., -2.),
            ] {
                // With a number/name tag, leave room for the automatic area at the seed.
                if !self.show_area && dy == 0. {
                    continue;
                }
                let anchor = Point2::new(room.seed.x + dx * step, room.seed.y + dy * step);
                if !room.contains(anchor) {
                    continue;
                }
                graphic.anchor = anchor;
                let badge = Badge::room(&graphic, context);
                if badge
                    .bounds()
                    .into_iter()
                    .all(|p| point_in_plan_crop(context, p))
                    && occupied.fits(badge, None)
                {
                    placed = Some(badge);
                    break;
                }
            }
            let Some(badge) = placed else {
                self.skipped += 1;
                continue;
            };
            let params = RoomTagParams {
                view: context.view_id,
                room: room.entity,
                position: context.basis.plane_to_world(graphic.anchor)?,
            };
            params.validate_creation(model)?;
            let mut tag = RoomTag::new("core.room_tag", params);
            tag.set_show_area(self.show_area)?;
            graphic.entity = tag.id();
            graphic.validate()?;
            occupied.badges.push(badge);
            self.room_graphics.push(graphic);
            self.commands.push(Command::AddRoomTag(tag));
        }
        Ok(())
    }

    fn refresh(&mut self, app: &DesktopApp) -> Result<()> {
        let context = self.context;
        let model = app.editor.document.model();
        let drawing = app
            .tag_batch_drawing(self.example.is_some())
            .ok_or_else(|| Error::Invalid("Wait for the floor plan drawing".into()))?;
        let capacity = drawing
            .available_opening_tags(context)?
            .min(os_model::MAX_OPENING_TAGS.saturating_sub(model.opening_tags.len()));
        let visible: BTreeSet<_> = drawing
            .provider_lines(context)?
            .iter()
            .map(|line| line.entity)
            .filter(|id| drawing.is_native_line(*id) && model.openings.contains_key(id))
            .collect();
        let tagged: BTreeMap<_, _> = model
            .opening_tags
            .values()
            .filter(|tag| tag.parameters.view == context.view_id)
            .map(|tag| (tag.parameters.opening, tag))
            .collect();
        let mut occupied = occupied_badges(drawing, context)?;
        let indices: BTreeMap<_, _> = drawing
            .opening_tags(context)?
            .iter()
            .enumerate()
            .map(|(index, tag)| (tag.entity, index))
            .collect();
        if let Some(example) = &mut self.example {
            example.targets.clear();
        }
        let mut added = 0;
        self.commands.clear();
        self.replaced.clear();
        self.graphics.clear();
        self.room_graphics.clear();
        self.skipped = 0;
        let mut targets = Vec::new();
        // Settle resized badges at their fixed anchors before placing new labels.
        let mut visible: Vec<_> = visible.into_iter().collect();
        if self.example.as_ref().is_some_and(|e| e.update_existing) {
            visible.sort_by_key(|id| !tagged.contains_key(id));
        }
        for id in visible {
            if self.selected_only && !app.selected_ids.contains(&id) {
                continue;
            }
            let mut params = tag_parameters(context, id);
            let Ok(opening) = params.resolve(model) else {
                self.skipped += 1;
                continue;
            };
            params.label_preset = match opening.kind {
                OpeningKind::Door if self.doors => self.door_label,
                OpeningKind::Window if self.windows => self.window_label,
                _ => continue,
            };
            if !tagged.contains_key(&id)
                && self
                    .example
                    .as_ref()
                    .is_none_or(|e| opening.kind == e.kind && !e.excluded.contains(&id))
                && let Some(p) = crate::plan::opening_tag_source(model, &opening, context)
                && point_in_plan_crop(context, p)
            {
                occupied.sources.push(p);
            }
            targets.push((id, params, opening));
        }
        occupied.sources.sort_by(|a, b| a.x.total_cmp(&b.x));
        if self.rooms {
            self.propose_rooms(app, drawing, &mut occupied)?;
        }
        let capacity = capacity.min(
            drawing
                .available_opening_tags(context)?
                .saturating_sub(self.room_graphics.len()),
        );
        for (id, mut params, opening) in targets {
            if let Some(example) = &mut self.example {
                if id == example.source_opening || opening.kind != example.kind {
                    continue;
                }
                example.targets.push((
                    id,
                    format!(
                        "{} · {} · {:.3} m",
                        opening.name, model.walls[&opening.host].parameters.name, opening.offset
                    ),
                ));
                if example.excluded.contains(&id) {
                    continue;
                }
                params.label_preset = example.preset;
                if let Some(tag) = tagged.get(&id) {
                    if !example.update_existing || tag.parameters.label_preset == example.preset {
                        self.skipped += 1;
                        continue;
                    }
                    let Some(&index) = indices.get(&tag.id()) else {
                        self.skipped += 1;
                        continue;
                    };
                    params.position = tag.parameters.position;
                    let graphic =
                        crate::plan::opening_tag_graphic(model, tag.id(), &params, context)?;
                    let badge = Badge::for_tag(&graphic, context);
                    if !graphic.leader_source.is_some_and(|p| {
                        context.annotation_crop.is_none() || point_in_plan_crop(context, p)
                    }) || !badge.inside_crop(context)
                        || !occupied.fits(badge, Some(index))
                    {
                        self.skipped += 1;
                        continue;
                    }
                    graphic.validate()?;
                    occupied.badges[index] = badge;
                    self.replaced.insert(tag.id());
                    self.graphics.push(graphic);
                    self.commands.push(Command::UpdateOpeningTag {
                        id: tag.id(),
                        parameters: params,
                    });
                    continue;
                }
            }
            if tagged.contains_key(&id) || added >= capacity {
                self.skipped += 1;
                continue;
            }
            let Some((params, mut graphic)) = propose_tag(
                model,
                context,
                params,
                &opening,
                self.leader_style,
                &occupied,
            )?
            else {
                self.skipped += 1;
                continue;
            };
            occupied.badges.push(Badge::for_tag(&graphic, context));
            let mut tag = OpeningTag::new("core.opening_tag", params);
            tag.set_leader_style(self.leader_style)?;
            graphic.entity = tag.id();
            self.graphics.push(graphic);
            self.commands.push(Command::AddOpeningTag(tag));
            added += 1;
        }
        if let Some(example) = &mut self.example {
            example
                .targets
                .sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
        }
        Ok(())
    }
}

impl DesktopApp {
    pub(super) fn placement_opening_tag(
        &self,
        model: &Model,
        context: PlanContext,
        id: Id,
    ) -> Result<OpeningTag> {
        ensure(
            self.can_tag_all_openings(),
            "Open a native floor plan to place a tag",
        )?;
        let drawing = self
            .plans
            .drawing
            .as_ref()
            .ok_or_else(|| Error::Invalid("Wait for the floor plan drawing".into()))?;
        #[cfg(feature = "external-plugins")]
        let drawing = self
            .plans
            .providers
            .drawing(&self.editor, context.view_id)
            .unwrap_or(drawing);
        let mut params = tag_parameters(context, id);
        if model.opening_mark(id).is_some() {
            params.label_preset = os_model::OpeningTagLabelPreset::Mark;
        }
        let opening = params
            .resolve(model)
            .map_err(|reason| Error::Invalid(reason.into()))?;
        let wall = model.resolve_wall(opening.host)?.parameters;
        let elevation = model.levels[&wall.level].parameters.elevation;
        let lines = crate::opening_tools::plan_symbol(id, &opening, &wall, elevation, context)?;
        ensure(
            !lines.is_empty(),
            "The opening has no visible symbol in this plan",
        )?;
        ensure(
            drawing.available_opening_tags(context)? > lines.len(),
            "Plan graphics limit reached",
        )?;
        ensure(
            model.opening_tags.len() < os_model::MAX_OPENING_TAGS,
            "Opening tag limit reached",
        )?;
        let occupied = occupied_badges(drawing, context)?;
        let (params, _) = propose_tag(
            model,
            context,
            params,
            &opening,
            Default::default(),
            &occupied,
        )?
        .ok_or_else(|| Error::Invalid("No opening tag fits here".into()))?;
        Ok(OpeningTag::new("core.opening_tag", params))
    }

    pub(crate) fn can_tag_all_openings(&self) -> bool {
        self.plans.active_sheet.is_none()
            && self
                .plans
                .active
                .and_then(|id| self.editor.document.model().views.get(&id))
                .is_some_and(|v| {
                    v.parameters.kind == os_model::ViewKind::Plan
                        && v.parameters
                            .plan
                            .is_some_and(|p| p.view_type == os_model::PlanViewType::FloorPlan)
                })
    }

    fn tag_batch_drawing(&self, _example: bool) -> Option<&PlanDrawing> {
        let native = self.plans.drawing.as_ref()?;
        #[cfg(feature = "external-plugins")]
        if _example
            && let Some(drawing) = self
                .plans
                .providers
                .drawing(&self.editor, self.plans.active?)
        {
            return Some(drawing);
        }
        Some(native)
    }

    pub(crate) fn begin_opening_tag_batch(&mut self) {
        self.start_tag_batch(None);
    }

    pub(crate) fn can_tag_by_example(&self, tag: &OpeningTag) -> bool {
        if !self.can_tag_all_openings()
            || self.selected != Some(tag.id())
            || self.plans.active != Some(tag.parameters.view)
        {
            return false;
        }
        let Ok(context) = self.editor.native_plan_context(tag.parameters.view) else {
            return false;
        };
        let Some(drawing) = self.tag_batch_drawing(true) else {
            return false;
        };
        drawing.opening_tags(context).is_ok_and(|tags| {
            tags.iter().any(|g| {
                g.entity == tag.id()
                    && g.diagnostic.is_none()
                    && point_in_annotation_crop(context, g.anchor)
                    && g.leader_source.is_some_and(|p| {
                        context.annotation_crop.is_none() || point_in_plan_crop(context, p)
                    })
            })
        }) && drawing.is_native_line(tag.parameters.opening)
            && drawing
                .provider_lines(context)
                .is_ok_and(|lines| lines.iter().any(|l| l.entity == tag.parameters.opening))
    }

    pub(crate) fn begin_tag_by_example(&mut self, tag: &OpeningTag) {
        if !self.can_tag_by_example(tag) {
            return;
        }
        let Ok(opening) = tag.parameters.resolve(self.editor.document.model()) else {
            return;
        };
        self.start_tag_batch(Some(Example {
            source_tag: tag.id(),
            source_opening: tag.parameters.opening,
            preset: tag.parameters.label_preset,
            kind: opening.kind,
            targets: Vec::new(),
            excluded: BTreeSet::new(),
            update_existing: false,
        }));
    }

    fn start_tag_batch(&mut self, example: Option<Example>) {
        let result = (|| {
            ensure(
                self.can_tag_all_openings(),
                "Open a native floor plan first",
            )?;
            let context = self
                .editor
                .native_plan_context(self.plans.active.unwrap())?;
            let drawing = self
                .tag_batch_drawing(example.is_some())
                .ok_or_else(|| Error::Invalid("Wait for the floor plan drawing".into()))?;
            let mut batch = Batch {
                context,
                drawing: drawing.identity(),
                providers: plan_provider_signature(&self.editor),
                selected_only: false,
                doors: true,
                windows: true,
                rooms: false,
                show_area: true,
                leader_style: example
                    .as_ref()
                    .and_then(|e| self.editor.document.model().opening_tags.get(&e.source_tag))
                    .map(|t| t.leader_style())
                    .unwrap_or_default(),
                door_label: Default::default(),
                window_label: Default::default(),
                room_graphics: Vec::new(),
                example,
                replaced: BTreeSet::new(),
                commands: Vec::new(),
                graphics: Vec::new(),
                skipped: 0,
            };
            batch.refresh(self)?;
            Ok(batch)
        })();
        match result {
            Ok(batch) => {
                self.cancel_plan_wall();
                self.cancel_opening_placement();
                self.cancel_opening_controls();
                self.cancel_aligned_dimension();
                self.plans.floor_sketch = None;
                self.plans.room_placement_active = false;
                self.grid_draft = None;
                self.opening_draft = None;
                self.plan_draft = None;
                self.plans.room_tag_draft = None;
                self.plans.opening_tag_draft = None;
                self.plans.opening_tag_batch = Some(batch);
            }
            Err(e) => self.report(Err(e), ""),
        }
    }

    pub(super) fn opening_tag_batch_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut batch) = self.plans.opening_tag_batch.take() else {
            return;
        };
        if !batch.current(self) {
            self.status =
                "Tag placement canceled because the plan, document or providers changed.".into();
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            return;
        }
        let mut apply = false;
        let mut cancel = false;
        let mut refresh = Ok(());
        egui::Modal::new(egui::Id::new("tag_all_untagged")).show(ctx, |ui| {
            let changed = if let Some(example) = &mut batch.example {
                ui.heading("Tag by Example…");
                example.controls(ui)
            } else {
                ui.heading("Tag All Untagged…");
                let options = |b: &Batch| {
                    (
                        b.selected_only,
                        b.doors,
                        b.windows,
                        b.rooms,
                        b.leader_style,
                        b.door_label,
                        b.window_label,
                        b.show_area,
                    )
                };
                let old = options(&batch);
                ui.radio_value(
                    &mut batch.selected_only,
                    false,
                    if batch.rooms {
                        "All visible elements"
                    } else {
                        "All visible openings"
                    },
                );
                ui.radio_value(
                    &mut batch.selected_only,
                    true,
                    if batch.rooms {
                        "Selected elements"
                    } else {
                        "Selected openings"
                    },
                );
                egui::Grid::new("tag_batch_categories").show(ui, |ui| {
                    ui.checkbox(&mut batch.doors, "Doors");
                    ui.add_enabled_ui(batch.doors, |ui| {
                        crate::palettes::opening_tag_preset(
                            ui,
                            "batch_door_label",
                            "Door · ",
                            &mut batch.door_label,
                        )
                    });
                    ui.end_row();
                    ui.checkbox(&mut batch.windows, "Windows");
                    ui.add_enabled_ui(batch.windows, |ui| {
                        crate::palettes::opening_tag_preset(
                            ui,
                            "batch_window_label",
                            "Window · ",
                            &mut batch.window_label,
                        )
                    });
                    ui.end_row();
                    ui.checkbox(&mut batch.rooms, "Rooms");
                    ui.add_enabled_ui(batch.rooms, |ui| {
                        ui.checkbox(&mut batch.show_area, "Include room area")
                    });
                    ui.end_row();
                });
                ui.add_enabled_ui(batch.doors || batch.windows, |ui| {
                    crate::palettes::opening_leader_controls(ui, &mut batch.leader_style)
                });
                old != options(&batch)
            };
            if changed {
                refresh = batch.refresh(self);
            }
            ui.label(format!(
                "{} proposed · {} skipped",
                batch.commands.len(),
                batch.skipped
            ));
            ui.horizontal(|ui| {
                apply = ui
                    .button(if batch.rooms {
                        "Apply tags"
                    } else {
                        "Apply opening tags"
                    })
                    .clicked();
                cancel = ui
                    .button(if batch.rooms {
                        "Cancel tags"
                    } else {
                        "Cancel opening tags"
                    })
                    .clicked();
            });
        });
        if let Err(e) = refresh {
            self.report(Err(e), "");
            return;
        }
        if cancel {
            return;
        }
        if !apply {
            self.plans.opening_tag_batch = Some(batch);
            return;
        }
        let count = batch.commands.len();
        let result = if count == 0 {
            Ok(())
        } else {
            let label = if batch.example.is_some() {
                "Tag by Example"
            } else {
                "Tag All Untagged"
            };
            self.editor.commands(label, batch.commands)
        };
        self.report(
            result,
            &format!(
                "{} {count} {} · {} skipped.",
                if batch.example.is_some() {
                    "Applied"
                } else {
                    "Placed"
                },
                if batch.rooms { "tags" } else { "opening tags" },
                batch.skipped
            ),
        );
    }
}
