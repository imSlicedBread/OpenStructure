//! Stable identities and disposable, atomic previews for bounded native wall copies.
use super::wall_set_move::Candidate;
use os_core::{Error, Id, Point2, Result, ensure};
use os_document::{Command, Document};
use os_model::{Header, Model, WallEndpoint, WallJoinParams, WallPath};
use std::collections::{BTreeMap, BTreeSet};

#[path = "wall_level_copy_rooms.rs"]
pub(super) mod enclosed_rooms;
use enclosed_rooms::RoomCopies;

const MAX_DEPENDENTS: usize = 4096;
const MAX_COORDINATE: f64 = 1e6;
const MAX_COLLISION_CELLS: usize = 65_536;
const MAX_COLLISION_COMPARISONS: usize = 1_000_000;
const CONTACT_TOLERANCE: f64 = 1e-9;

pub(super) struct Identities {
    pub(super) walls: BTreeMap<Id, Id>,
    openings: BTreeMap<Id, Id>,
    joins: BTreeMap<Id, Id>,
    pub(super) tags: BTreeMap<Id, Id>,
    pub(super) dimensions: BTreeMap<Id, Id>,
    source_view: Id,
    positioned_view: Option<Id>,
    room_copies: std::cell::OnceCell<std::result::Result<RoomCopies, String>>,
    clearances: usize,
}

impl Identities {
    pub(super) fn new(model: &Model, ids: &BTreeSet<Id>, view: Id) -> Result<Self> {
        Self::build(model, ids, view, false, None)
    }

    pub(super) fn for_positioned_paste(
        model: &Model,
        ids: &BTreeSet<Id>,
        source: Id,
        destination: Id,
    ) -> Result<Self> {
        Self::build(model, ids, source, false, Some(destination))
    }

    pub(super) fn for_level_copy(model: &Model, ids: &BTreeSet<Id>, view: Id) -> Result<Self> {
        Self::build(model, ids, view, true, None)
    }

    fn build(
        model: &Model,
        ids: &BTreeSet<Id>,
        view: Id,
        cross_level: bool,
        positioned_view: Option<Id>,
    ) -> Result<Self> {
        ensure(
            (1..=64).contains(&ids.len()),
            "Copy walls requires 1–64 native walls",
        )?;
        let plan = model
            .views
            .get(&view)
            .ok_or_else(|| Error::Invalid("Copy plan is missing".into()))?;
        ensure(
            plan.parameters.kind == os_model::ViewKind::Plan
                && plan
                    .parameters
                    .plan
                    .is_some_and(|p| p.view_type == os_model::PlanViewType::FloorPlan),
            "Copy walls requires a floor plan",
        )?;
        for id in ids {
            let wall = model
                .walls
                .get(id)
                .ok_or_else(|| Error::Invalid("Copy source wall is missing".into()))?;
            ensure(
                wall.header.type_id == os_walls::WALL_TYPE
                    && Some(wall.parameters.level) == plan.parameters.level,
                "Copy walls requires native walls on the active plan level",
            )?;
        }

        // Count before allocating: neither a hidden opening nor a hidden tag in
        // this view may be silently dropped to fit the operation's budget.
        let openings: BTreeSet<_> = model
            .openings
            .values()
            .filter(|o| ids.contains(&o.parameters.host))
            .take(MAX_DEPENDENTS + 1)
            .map(|o| o.id())
            .collect();
        let mut joins = BTreeSet::new();
        for join in model.wall_joins.values() {
            let members = join.parameters.members();
            if members.iter().any(|id| ids.contains(id)) {
                ensure(
                    members.iter().all(|id| ids.contains(id)),
                    "Copy walls requires complete wall-join membership",
                )?;
                joins.insert(join.id());
                ensure(
                    openings.len() + joins.len() <= MAX_DEPENDENTS,
                    "Copy walls exceeds the 4096 dependent limit",
                )?;
            }
        }
        let tags: BTreeSet<_> = model
            .opening_tags
            .values()
            .filter(|t| {
                t.parameters.view == view
                    && openings.contains(&t.parameters.opening)
                    && (!cross_level || model.group_instance_for_member(t.id()).is_none())
            })
            .take(MAX_DEPENDENTS + 1)
            .map(|t| t.id())
            .collect();
        let dimensions: BTreeSet<_> = if cross_level || positioned_view.is_some() {
            model
                .dimensions
                .values()
                .filter(|d| {
                    d.parameters.view == view
                        && d.parameters
                            .references()
                            .all(|r| ids.contains(&r.entity()) || openings.contains(&r.entity()))
                })
                .take(MAX_DEPENDENTS + 1)
                .map(|d| d.id())
                .collect()
        } else {
            BTreeSet::new()
        };
        let clearances = openings
            .iter()
            .filter(|id| model.opening_clearances.contains_key(id))
            .count();
        let dependents = openings.len() + joins.len() + tags.len() + dimensions.len();
        ensure(
            dependents <= MAX_DEPENDENTS,
            "Copy walls exceeds the 4096 dependent limit",
        )?;
        let allocate = |source: &BTreeSet<Id>| source.iter().map(|id| (*id, Id::new())).collect();
        Ok(Self {
            positioned_view,
            walls: allocate(ids),
            openings: allocate(&openings),
            joins: allocate(&joins),
            tags: allocate(&tags),
            room_copies: Default::default(),
            source_view: view,
            dimensions: allocate(&dimensions),
            clearances,
        })
    }

    pub(super) fn summary(&self) -> String {
        format!(
            "{} walls, {} openings, {} joins, {} active-plan tags, {} clearance locks{}",
            self.walls.len(),
            self.openings.len(),
            self.joins.len(),
            self.tags.len(),
            self.clearances,
            if self.dimensions.is_empty() {
                String::new()
            } else {
                format!(", {} active-plan dimensions", self.dimensions.len())
            },
        )
    }

    pub(super) fn summary_repeated(&self, repeats: usize) -> String {
        format!(
            "{} walls, {} openings, {} joins, {} active-plan tags, {} clearance locks",
            self.walls.len() * repeats,
            self.openings.len() * repeats,
            self.joins.len() * repeats,
            self.tags.len() * repeats,
            self.clearances * repeats,
        )
    }

    pub(super) fn dependent_count(&self) -> usize {
        self.openings.len()
            + self.joins.len()
            + self.tags.len()
            + self.dimensions.len()
            + self.clearances
    }

    fn header(&self, header: &mut Header, id: Id) {
        header.id = id;
        for target in header.relationships.values_mut().flatten() {
            if let Some(copy) = self
                .walls
                .get(target)
                .or_else(|| self.openings.get(target))
                .or_else(|| self.joins.get(target))
                .or_else(|| self.tags.get(target))
                .or_else(|| self.dimensions.get(target))
            {
                *target = *copy;
            }
        }
    }

    pub(super) fn candidate(&self, original: &Model, delta: Point2) -> Result<Candidate> {
        ensure(
            delta.x != 0.0 || delta.y != 0.0,
            "Copy walls requires a nonzero displacement",
        )?;
        check_point(delta)?;
        self.build_candidate(
            original,
            |p| Point2::new(p.x + delta.x, p.y + delta.y),
            0.0,
            None,
            None,
        )
    }

    pub(super) fn candidate_rotated(
        &self,
        original: &Model,
        pivot: Point2,
        degrees: f64,
    ) -> Result<Candidate> {
        check_point(pivot)?;
        ensure(degrees.is_finite(), "Array angle must be finite")?;
        let rotation = degrees.to_radians();
        let (sin, cos) = rotation.sin_cos();
        self.build_candidate(
            original,
            |p| {
                let (x, y) = (p.x - pivot.x, p.y - pivot.y);
                Point2::new(pivot.x + cos * x - sin * y, pivot.y + sin * x + cos * y)
            },
            rotation,
            None,
            None,
        )
    }

    pub(super) fn candidate_on_level(
        &self,
        original: &Model,
        level: Id,
        destination: Id,
        include_rooms: bool,
        include_ceilings: bool,
    ) -> Result<Candidate> {
        let rooms = if include_rooms {
            let rooms = self
                .room_copies
                .get_or_init(|| RoomCopies::new(original, self).map_err(|e| e.to_string()))
                .as_ref()
                .map_err(|e| Error::Invalid(e.clone()))?;
            let ceilings = if include_ceilings {
                Some(rooms.ceiling_ids(original, self)?)
            } else {
                None
            };
            Some((rooms, ceilings))
        } else {
            None
        };
        self.build_candidate(original, |p| p, 0.0, Some((level, destination)), rooms)
    }

    fn build_candidate(
        &self,
        original: &Model,
        transform: impl Fn(Point2) -> Point2,
        rotation: f64,
        transfer: Option<(Id, Id)>,
        rooms: Option<(&RoomCopies, Option<&BTreeMap<Id, Id>>)>,
    ) -> Result<Candidate> {
        let level = transfer.map(|(level, _)| level);
        let remap_header = |header: &mut Header, id: Id| {
            self.header(header, id);
            if let Some((rooms, ceilings)) = rooms {
                rooms.remap(header, ceilings);
            }
            if let Some(view) = transfer.map(|(_, view)| view).or(self.positioned_view) {
                super::wall_level_copy::remap_owner_view(header, self.source_view, view);
            }
            if let Some((destination, _)) = transfer {
                let source = original.walls[self.walls.keys().next().unwrap()]
                    .parameters
                    .level;
                for target in header.relationships.values_mut().flatten() {
                    if *target == source {
                        *target = destination;
                    }
                }
            }
        };
        let shift = |point: Point2| -> Result<Point2> {
            let point = transform(point);
            check_point(point)?;
            Ok(point)
        };
        let mut commands = Vec::new();
        for (&source, &id) in &self.walls {
            let mut wall = original
                .walls
                .get(&source)
                .ok_or_else(|| Error::Invalid("Copy source wall is missing".into()))?
                .clone();
            remap_header(&mut wall.header, id);
            if let Some(level) = level {
                wall.parameters.level = level;
            } else {
                let source_path = wall.parameters.path;
                let path = match source_path {
                    WallPath::Straight { start, end } => WallPath::Straight {
                        start: transform(start),
                        end: transform(end),
                    },
                    WallPath::CircularArc {
                        center,
                        radius,
                        start_angle_rad,
                        signed_sweep_rad,
                    } => WallPath::CircularArc {
                        center: transform(center),
                        radius,
                        start_angle_rad: if rotation == 0.0 {
                            start_angle_rad
                        } else {
                            (start_angle_rad + rotation).rem_euclid(std::f64::consts::TAU)
                        },
                        signed_sweep_rad,
                    },
                };
                ensure(
                    path != source_path,
                    "Copy displacement is below coordinate precision",
                )?;
                wall.parameters.path = path;
            }
            check_path(wall.parameters.path)?;
            commands.push(Command::AddWall(wall));
            if !original.wall_is_room_bounding(source) {
                commands.push(Command::SetWallRoomBounding { id, enabled: false });
            }
            if let Some(assignment) = original.wall_type_assignments.get(&source) {
                commands.push(Command::AssignWallType {
                    wall: id,
                    assignment: Some(*assignment),
                });
            }
            copy_lifecycle(original, source, id, &mut commands);
        }
        // As in rigid assembly transforms, derive Tee contacts from the transformed
        // host's stored station; independent endpoint arithmetic can differ by a bit.
        let mut translated: BTreeMap<_, _> = commands
            .iter()
            .filter_map(|command| {
                if let Command::AddWall(wall) = command {
                    Some((wall.id(), wall.parameters.clone()))
                } else {
                    None
                }
            })
            .collect();
        for source in self.joins.keys() {
            if let WallJoinParams::Tee {
                host,
                branch,
                station,
                ..
            } = original.wall_joins[source].parameters
            {
                let contact = translated[&self.walls[&host]].path.point(station);
                let wall = translated.get_mut(&self.walls[&branch.wall]).unwrap();
                match branch.endpoint {
                    WallEndpoint::Start => *wall.path.straight_start_mut()? = contact,
                    WallEndpoint::End => *wall.path.straight_end_mut()? = contact,
                }
            }
        }
        for command in &mut commands {
            if let Command::AddWall(wall) = command {
                wall.parameters = translated[&wall.id()].clone();
            }
        }
        for (&source, &id) in &self.openings {
            let mut opening = original
                .openings
                .get(&source)
                .ok_or_else(|| Error::Invalid("Copy source opening is missing".into()))?
                .clone();
            remap_header(&mut opening.header, id);
            opening.parameters.host = copied_wall(&self.walls, opening.parameters.host)?;
            commands.push(Command::AddOpeningCopy { source, opening });
        }
        for (&source, &id) in &self.openings {
            if let Some(clearance) = original.opening_clearances.get(&source) {
                let copied = match clearance.alignment_rule().map(|rule| rule.target) {
                    // A same-position level copy shares the building's original grid.
                    Some(os_model::AlignmentTarget::Grid) if transfer.is_some() => *clearance,
                    Some(target) if target.is_wall() => clearance.remap(&self.walls)?,
                    _ => clearance.remap(&self.openings)?,
                };
                commands.push(Command::SetOpeningClearance {
                    id,
                    clearance: Some(copied),
                });
            }
        }
        for (&source, &id) in &self.joins {
            let mut join = original
                .wall_joins
                .get(&source)
                .ok_or_else(|| Error::Invalid("Copy source join is missing".into()))?
                .clone();
            remap_header(&mut join.header, id);
            match &mut join.parameters {
                WallJoinParams::Butt { a, b } => {
                    a.wall = copied_wall(&self.walls, a.wall)?;
                    b.wall = copied_wall(&self.walls, b.wall)?;
                }
                WallJoinParams::Corner { a, b, owner } => {
                    a.wall = copied_wall(&self.walls, a.wall)?;
                    b.wall = copied_wall(&self.walls, b.wall)?;
                    *owner = copied_wall(&self.walls, *owner)?;
                }
                WallJoinParams::Tee { host, branch, .. } => {
                    *host = copied_wall(&self.walls, *host)?;
                    branch.wall = copied_wall(&self.walls, branch.wall)?;
                }
            }
            commands.push(Command::AddWallJoin(join));
        }
        for (&source, &id) in &self.tags {
            let mut tag = original
                .opening_tags
                .get(&source)
                .ok_or_else(|| Error::Invalid("Copy source tag is missing".into()))?
                .clone();
            remap_header(&mut tag.header, id);
            if let Some(view) = transfer.map(|(_, view)| view).or(self.positioned_view) {
                tag.parameters.view = view;
            }
            tag.parameters.opening = *self
                .openings
                .get(&tag.parameters.opening)
                .ok_or_else(|| Error::Invalid("Copy tag opening is missing".into()))?;
            tag.parameters.position = shift(tag.parameters.position)?;
            commands.push(Command::AddOpeningTag(tag));
        }

        if let Some(view) = transfer.map(|(_, view)| view).or(self.positioned_view) {
            for (&source, &id) in &self.dimensions {
                let mut dimension = original.dimensions[&source].clone();
                remap_header(&mut dimension.header, id);
                let p = &mut dimension.parameters;
                p.view = view;
                if self.positioned_view.is_some() {
                    p.orphan_hint = shift(p.orphan_hint)?;
                }
                for reference in [&mut p.first, &mut p.second]
                    .into_iter()
                    .chain(&mut p.additional)
                {
                    use os_model::DimensionReference::*;
                    match reference {
                        WallEndpoint { wall, .. }
                        | WallFace { wall, .. }
                        | SectionWall { wall, .. }
                        | ElevationWall { wall, .. } => *wall = copied_wall(&self.walls, *wall)?,
                        OpeningJamb { opening, .. }
                        | SectionOpening { opening, .. }
                        | ElevationOpening { opening, .. } => {
                            *opening = *self.openings.get(opening).ok_or_else(|| {
                                Error::Invalid("Copy dimension opening is missing".into())
                            })?
                        }
                    }
                }
                commands.push(Command::AddDimension(dimension));
            }
        }

        if let (Some((rooms, _)), Some(destination)) = (rooms, level) {
            rooms.append_separators(original, destination, &mut commands, remap_header);
        }
        let document = Document::from_model(original.clone())?;
        let model = document.preview_commands(commands.clone())?;
        ensure(model != *original, "Copy walls made no change")?;
        for id in self.walls.values() {
            crate::opening_tools::validate_host_mesh(&model, *id)?;
        }
        for id in self.openings.values() {
            crate::opening_tools::panel_mesh(&model, *id)?;
        }
        validate_collisions(&model, &self.walls.values().copied().collect())?;
        ensure(
            model.dimensions.len() == original.dimensions.len() + self.dimensions.len()
                && self
                    .dimensions
                    .values()
                    .all(|id| model.dimensions.contains_key(id))
                && original
                    .dimensions
                    .iter()
                    .all(|(id, d)| model.dimensions.get(id) == Some(d)),
            "Copy would change source dimensions",
        )?;
        validate_room_boundaries(original, &model)?;
        if let (Some((rooms, ceilings)), Some((level, view))) = (rooms, transfer)
            && !rooms.is_empty()
        {
            let extras = rooms.commands(original, &model, self, level, view, remap_header)?;
            commands.extend(extras);
            if let Some(ids) = ceilings {
                rooms.append_ceilings(original, ids, level, &mut commands, |header, id| {
                    self.header(header, id);
                    rooms.remap(header, Some(ids));
                    let old_level = original.views[&self.source_view].parameters.level.unwrap();
                    for target in header.relationships.values_mut().flatten() {
                        if *target == old_level {
                            *target = level;
                        }
                    }
                });
            }
            let model = document.preview_commands(commands.clone())?;
            if let Some(ids) = ceilings {
                enclosed_rooms::validate_ceiling_shells(original, &model, ids)?;
            }
            return Ok(Candidate { model, commands });
        }
        Ok(Candidate { model, commands })
    }
}

fn copied_wall(walls: &BTreeMap<Id, Id>, source: Id) -> Result<Id> {
    walls
        .get(&source)
        .copied()
        .ok_or_else(|| Error::Invalid("Copy dependency refers to an unselected wall".into()))
}

fn copy_lifecycle(original: &Model, source: Id, id: Id, commands: &mut Vec<Command>) {
    // A newly created document element defaults to the latest phase. Copying
    // an unassigned legacy element must instead retain its effective Existing
    // lifecycle, so carry the resolved lifecycle even when it was implicit.
    if let Some(lifecycle) = original.element_lifecycle(source) {
        commands.push(Command::SetElementLifecycle {
            element: id,
            lifecycle,
        });
    }
}

fn check_point(point: Point2) -> Result<()> {
    ensure(
        point.is_finite() && point.x.abs() <= MAX_COORDINATE && point.y.abs() <= MAX_COORDINATE,
        "Wall operation coordinates must be finite and within +/- 1000000 metres",
    )
}

pub(super) fn check_path(path: WallPath) -> Result<()> {
    check_point(path.start())?;
    check_point(path.end())?;
    if let WallPath::CircularArc { center, radius, .. } = path {
        for (x, y) in [(-radius, 0.0), (radius, 0.0), (0.0, -radius), (0.0, radius)] {
            let station = path.project(Point2::new(center.x + x, center.y + y));
            check_point(path.point(station))?;
        }
    }
    Ok(())
}

pub(super) fn validate_rooms(original: &Model, candidate: &Model) -> Result<()> {
    ensure(
        original.dimensions == candidate.dimensions,
        "Wall move would change dimensions",
    )?;
    validate_room_boundaries(original, candidate)
}

fn validate_room_boundaries(original: &Model, candidate: &Model) -> Result<()> {
    ensure(
        original.rooms == candidate.rooms && original.room_tags == candidate.room_tags,
        "Copy walls must preserve rooms and room tags",
    )?;
    let levels: BTreeSet<_> = original
        .rooms
        .values()
        .filter(|r| {
            r.parameters
                .boundary_signature
                .iter()
                .all(|(source, _)| source.host_id().is_some())
        })
        .map(|r| r.parameters.level)
        .collect();
    for level in levels {
        let faces = |model: &Model| {
            os_geometry::rooms::derive_path_faces(&model.room_boundary_paths(level)?).map_err(|e| {
                Error::Invalid(format!("Copy walls cannot resolve room boundaries: {e:?}"))
            })
        };
        let before = faces(original)?;
        let after = faces(candidate)?;
        for room in original.rooms.values().filter(|r| {
            r.parameters.level == level
                && r.parameters
                    .boundary_signature
                    .iter()
                    .all(|(source, _)| source.host_id().is_some())
        }) {
            let old = before.assign_seed(room.parameters.seed).map_err(|e| {
                Error::Invalid(format!("Source room {} is unresolved: {e:?}", room.id()))
            })?;
            let new = after.assign_seed(room.parameters.seed).map_err(|e| {
                Error::Invalid(format!("Copy would invalidate room {}: {e:?}", room.id()))
            })?;
            ensure(
                old.key.host_signature() == room.parameters.boundary_signature && old == new,
                format!(
                    "Copy would change the accepted boundary of room {}",
                    room.id()
                ),
            )?;
        }
    }
    Ok(())
}

/// Collision envelopes reserve the full host footprint, including its apertures.
/// Explicit joins trim/extend the footprint; boundary-only contact is legal.
struct Footprint {
    points: [Point2; 4],
    bottom: f64,
    top: f64,
}

fn footprints(model: &Model, id: Id) -> Result<Vec<Footprint>> {
    let wall = model.resolve_wall(id)?.parameters;
    let half = wall.thickness / 2.0;
    let bottom = model.levels[&wall.level].parameters.elevation;
    let top = bottom + wall.height;
    let (start, end) = os_model::wall_station_limits(model, id)?;
    if wall.path.is_straight() {
        return Ok(vec![Footprint {
            points: [
                wall.path.offset_point(start, -half),
                wall.path.offset_point(end, -half),
                wall.path.offset_point(end, half),
                wall.path.offset_point(start, half),
            ],
            bottom,
            top,
        }]);
    }
    // Existing circular walls are obstacles too. Each short annular sector is
    // enclosed in its midpoint tangent rectangle. This is conservative at the
    // native 1 mm display tolerance, without missing the bulge between samples.
    let count = wall.path.display_segments(half)?;
    let mut cells = Vec::with_capacity(count);
    for i in 0..count {
        let a = wall.length() * i as f64 / count as f64;
        let b = wall.length() * (i + 1) as f64 / count as f64;
        let mid = (a + b) / 2.0;
        let origin = wall.path.point(mid);
        let u = wall.path.tangent(mid);
        let v = Point2::new(-u.y, u.x);
        let mut min = Point2::new(f64::INFINITY, f64::INFINITY);
        let mut max = Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for station in [a, mid, b] {
            for offset in [-half, half] {
                let p = wall.path.offset_point(station, offset);
                let x = (p.x - origin.x) * u.x + (p.y - origin.y) * u.y;
                let y = (p.x - origin.x) * v.x + (p.y - origin.y) * v.y;
                min.x = min.x.min(x);
                min.y = min.y.min(y);
                max.x = max.x.max(x);
                max.y = max.y.max(y);
            }
        }
        let world = |x, y| Point2::new(origin.x + u.x * x + v.x * y, origin.y + u.y * x + v.y * y);
        cells.push(Footprint {
            points: [
                world(min.x, min.y),
                world(max.x, min.y),
                world(max.x, max.y),
                world(min.x, max.y),
            ],
            bottom,
            top,
        });
    }
    Ok(cells)
}

fn overlaps_in_plan(a: &Footprint, b: &Footprint) -> bool {
    // Separating-axis test in a local frame keeps large coordinates stable.
    for points in [&a.points, &b.points] {
        for index in [1, 3] {
            let dx = points[index].x - points[0].x;
            let dy = points[index].y - points[0].y;
            let length = dx.hypot(dy);
            let axis = Point2::new(dx / length, dy / length);
            let range = |points: &[Point2; 4]| {
                let projected =
                    points.map(|p| (p.x - a.points[0].x) * axis.x + (p.y - a.points[0].y) * axis.y);
                (
                    projected.into_iter().fold(f64::INFINITY, f64::min),
                    projected.into_iter().fold(f64::NEG_INFINITY, f64::max),
                )
            };
            let (ra, rb) = (range(&a.points), range(&b.points));
            if ra.1.min(rb.1) - ra.0.max(rb.0) <= CONTACT_TOLERANCE {
                return false;
            }
        }
    }
    true
}

pub(super) fn validate_collisions(model: &Model, copied: &BTreeSet<Id>) -> Result<()> {
    let mut cells = BTreeMap::new();
    let mut total = 0;
    for &id in model.walls.keys() {
        let footprint = footprints(model, id)?;
        total += footprint.len();
        ensure(
            total <= MAX_COLLISION_CELLS,
            "Copy wall collision check exceeds 65536 cells",
        )?;
        cells.insert(id, footprint);
    }
    let mut comparisons = 0;
    for &id in copied {
        let copied_cells = &cells[&id];
        for (&other, other_cells) in &cells {
            if other == id || (copied.contains(&other) && other < id) {
                continue;
            }
            // All cells of a wall have the same heights. Skip whole pairs
            // before charging the comparison budget for multi-cell arcs.
            if copied_cells[0].top.min(other_cells[0].top)
                - copied_cells[0].bottom.max(other_cells[0].bottom)
                <= CONTACT_TOLERANCE
            {
                continue;
            }
            for a in copied_cells {
                for b in other_cells {
                    comparisons += 1;
                    ensure(
                        comparisons <= MAX_COLLISION_COMPARISONS,
                        "Copy wall collision check exceeds 1000000 comparisons",
                    )?;
                    ensure(
                        !overlaps_in_plan(a, b),
                        format!("Copied wall {id} overlaps wall {other}"),
                    )?;
                }
            }
        }
    }
    Ok(())
}
