//! Atomic native wall subdivision, including references that model validation
//! deliberately permits to remain unresolved during ordinary editing.
use super::*;
use os_geometry::rooms::{FaceKey, ROOM_TOLERANCE, RoomFace, derive_path_faces};
use os_model::{
    DimensionEndpoint, DimensionLayout, DimensionParams, WallAnchor, WallEndpoint, WallJoin,
    WallJoinParams, WallParams,
};

impl Draft {
    pub(super) fn split_candidate(&self, point: Point2) -> Result<Candidate> {
        let inside_wall = |point| {
            self.align_targets
                .iter()
                .any(|item| item.entity == self.id && item.footprint.contains(point))
        };
        ensure(
            self.context.show_walls
                && point_in_plan_crop(self.context, point)
                && inside_wall(point),
            "Pick inside the selected visible wall",
        )?;
        let source = &self.original.walls[&self.id];
        let original = &source.parameters;
        let input = self.exact_length.trim();
        let station = if input.is_empty() {
            // Project only onto this wall's centerline, including signed major arcs.
            original
                .path
                .project(self.context.basis.plane_to_world(point)?)
        } else {
            crate::length_input::metres(input)
                .map_err(|_| Error::Invalid("Enter a split station in metres".into()))?
        };
        let (start_path, end_path) = original.path.split_at(station)?;
        let cut = start_path.end();
        let cut_in_plan = self.context.basis.world_to_plane(cut)?;
        ensure(
            point_in_plan_crop(self.context, cut_in_plan),
            "Split station is outside the plan crop",
        )?;
        // Straight wall footprints can be trimmed by joins. Arc footprints are
        // tessellated and can deviate from the analytic centerline on thin walls.
        if !input.is_empty() && original.path.is_straight() {
            ensure(
                inside_wall(cut_in_plan),
                "Split station is outside the visible wall",
            )?;
        }
        let mut start = original.clone();
        start.path = start_path;
        let mut end = source.clone();
        end.header.id = self.split_id;
        end.parameters.path = end_path;
        start.validate()?;
        end.parameters.validate()?;
        let end_length = end.parameters.length();
        if !original.path.is_straight() {
            ensure(
                !self.original.dimensions.values().any(|d| {
                    d.parameters.references().any(|reference| {
                        reference.entity() == self.id
                            && (d.parameters.layout == DimensionLayout::ArcLength
                                || reference.wall_endpoint().is_none())
                    })
                }),
                "Remove the whole-arc or wall-face dimension before splitting this arc",
            )?;
        }
        let lifecycle = self
            .original
            .element_lifecycle(self.id)
            .ok_or_else(|| Error::Invalid("wall phase is missing".into()))?;
        let mut commands = vec![
            Command::UpdateWall {
                id: self.id,
                parameters: start,
            },
            Command::AddWall(end),
            Command::SetElementLifecycle {
                element: self.split_id,
                lifecycle,
            },
        ];
        if !self.original.wall_is_room_bounding(self.id) {
            commands.push(Command::SetWallRoomBounding {
                id: self.split_id,
                enabled: false,
            });
        }
        if let Some(assignment) = self.original.wall_type_assignments.get(&self.id) {
            commands.push(Command::AssignWallType {
                wall: self.split_id,
                assignment: Some(*assignment),
            });
        }
        let source_joins: Vec<_> = self
            .original
            .wall_joins
            .values()
            .filter(|join| join.parameters.members().contains(&self.id))
            .collect();
        let joined = !source_joins.is_empty();
        if joined {
            ensure(
                original.path.is_straight(),
                "Joined splits require a straight wall",
            )?;
            let mut start_wall = original.clone();
            start_wall.path = start_path;
            let mut end_wall = original.clone();
            end_wall.path = end_path;
            let remap = |mut anchor: WallAnchor| {
                if anchor.wall == self.id && anchor.endpoint == WallEndpoint::End {
                    anchor.wall = self.split_id;
                }
                anchor
            };
            for join in &source_joins {
                let parameters = match join.parameters {
                    WallJoinParams::Butt { a, b } => WallJoinParams::Butt {
                        a: remap(a),
                        b: remap(b),
                    },
                    WallJoinParams::Corner { a, b, owner } => {
                        let moved_owner = (a.wall == owner && remap(a).wall != a.wall)
                            || (b.wall == owner && remap(b).wall != b.wall);
                        WallJoinParams::Corner {
                            a: remap(a),
                            b: remap(b),
                            owner: if moved_owner { self.split_id } else { owner },
                        }
                    }
                    WallJoinParams::Tee {
                        host,
                        station: old_station,
                        branch,
                    } => {
                        let (host, local_station) = if host == self.id {
                            let node = branch
                                .endpoint
                                .point(&self.original.walls[&branch.wall].parameters);
                            let (host, wall, guess) = if old_station > station {
                                (self.split_id, &end_wall, old_station - station)
                            } else {
                                (self.id, &start_wall, old_station)
                            };
                            (host, exact_tee_station(wall, node, guess)?)
                        } else {
                            (host, old_station)
                        };
                        WallJoinParams::Tee {
                            host,
                            station: local_station,
                            branch: remap(branch),
                        }
                    }
                };
                if parameters != join.parameters {
                    commands.push(Command::UpdateWallJoin {
                        id: join.id(),
                        parameters,
                    });
                }
            }
            let mut seam = WallJoin::new(
                "core.wall_join",
                WallJoinParams::Butt {
                    a: WallAnchor {
                        wall: self.id,
                        endpoint: WallEndpoint::End,
                    },
                    b: WallAnchor {
                        wall: self.split_id,
                        endpoint: WallEndpoint::Start,
                    },
                },
            );
            seam.header.id = self.split_join_id;
            commands.push(Command::AddWallJoin(seam));
        }
        for opening in self
            .original
            .openings
            .values()
            .filter(|o| o.parameters.host == self.id)
        {
            let resolved = self.original.resolve_opening(&opening.parameters)?;
            let lock = self.original.opening_clearances.get(&opening.id());
            ensure(
                lock.is_none_or(|lock| lock.alignment().is_none()),
                "Unlock alignment before splitting this wall",
            )?;
            ensure(
                lock.is_none_or(|lock| lock.gap_member().is_none()),
                "Release equal spacing before splitting this wall",
            )?;
            ensure(
                lock.is_none_or(|lock| lock.end != os_model::ClearanceEnd::Equal),
                "Unlock equal end clearances before splitting this wall",
            )?;
            if resolved.offset + resolved.width <= station - 0.001 {
                ensure(
                    lock.is_none_or(|lock| lock.end == os_model::ClearanceEnd::Start),
                    format!(
                        "Split would separate opening {} from its locked End",
                        opening.id()
                    ),
                )?;
                continue;
            }
            ensure(
                resolved.offset >= station + 0.001,
                "Split crosses an opening or its 1 mm end clearance",
            )?;
            ensure(
                lock.is_none_or(|lock| lock.end == os_model::ClearanceEnd::End),
                format!(
                    "Split would separate opening {} from its locked Start",
                    opening.id()
                ),
            )?;
            let mut parameters = opening.parameters.clone();
            parameters.host = self.split_id;
            parameters.offset = if let Some(lock) = lock {
                lock.offset(end_length, resolved.width)?
            } else {
                parameters.offset - station
            };
            commands.push(Command::UpdateOpening {
                id: opening.id(),
                parameters,
            });
        }
        for dimension in self.original.dimensions.values().filter(|d| {
            d.parameters.layout != DimensionLayout::ArcLength
                && d.parameters
                    .references()
                    .any(|r| r.wall_endpoint().is_some_and(|(wall, _)| wall == self.id))
        }) {
            dimension.parameters.validate_creation(&self.original)?;
            let mut parameters = dimension.parameters.clone();
            for reference in [&mut parameters.first, &mut parameters.second]
                .into_iter()
                .chain(parameters.additional.iter_mut())
            {
                if let os_model::DimensionReference::WallEndpoint {
                    wall,
                    endpoint: DimensionEndpoint::End,
                } = reference
                    && *wall == self.id
                {
                    *wall = self.split_id;
                }
            }
            commands.push(Command::UpdateDimension {
                id: dimension.id(),
                parameters,
            });
        }
        let mut candidate = Document::from_model(self.original.clone())?;
        candidate.execute("Validate split dependencies", commands.clone())?;
        for dimension in self.original.dimensions.values().filter(|d| {
            d.parameters.layout != DimensionLayout::ArcLength
                && d.parameters
                    .references()
                    .any(|r| r.wall_endpoint().is_some_and(|(wall, _)| wall == self.id))
        }) {
            verify_dimension(
                &dimension.parameters,
                &candidate.model().dimensions[&dimension.id()].parameters,
                &self.original,
                candidate.model(),
            )?;
        }
        // FaceKey directions refer to sorted quantized endpoints, not wall direction.
        let quantized = |p: Point2| {
            (
                (p.x / ROOM_TOLERANCE).round() as i64,
                (p.y / ROOM_TOLERANCE).round() as i64,
            )
        };
        let forward = |path: os_model::WallPath| quantized(path.start()) < quantized(path.end());
        let source_forward = forward(original.path);
        let start_forward = forward(start_path);
        let end_forward = forward(end_path);
        let source_key = |sides: &[(Id, bool)]| {
            let mut collapsed: Vec<_> = sides
                .iter()
                .map(|&(id, direction)| {
                    let fragment = if id == self.id {
                        start_forward
                    } else if id == self.split_id {
                        end_forward
                    } else {
                        return (id, direction);
                    };
                    (self.id, (direction == fragment) == source_forward)
                })
                .collect();
            collapsed.dedup();
            if collapsed.len() > 1 && collapsed.first() == collapsed.last() {
                collapsed.pop();
            }
            FaceKey::from_signature(&collapsed)
        };
        let affected: Vec<_> = self
            .original
            .rooms
            .values()
            .filter(|room| {
                room.parameters
                    .boundary_signature
                    .iter()
                    .all(|(source, _)| source.host_id().is_some())
                    && room
                        .parameters
                        .boundary_signature
                        .iter()
                        .any(|(source, _)| source.host_id() == Some(self.id))
            })
            .collect();
        let mut faces = BTreeMap::new();
        let curved = !original.path.is_straight();
        let active_phase = self.original.views[&self.context.view_id]
            .parameters
            .plan
            .and_then(|settings| settings.target_phase)
            .or_else(|| self.original.latest_phase());
        let mut rooms_in_active_phase = Vec::new();
        let tolerance = if curved {
            // Each fragment samples the same analytic circle independently.
            2.0 * (os_model::WALL_DISPLAY_SAGITTA + ROOM_TOLERANCE)
        } else {
            ROOM_TOLERANCE
        };
        for room in affected {
            let p = &room.parameters;
            ensure(
                p.level == original.level,
                "Split room boundary is on another level",
            )?;
            let old_key = FaceKey::from_host_signature(&p.boundary_signature)
                .ok_or_else(|| Error::Invalid("Invalid room boundary signature".into()))?;
            ensure(
                old_key
                    .as_signature()
                    .iter()
                    .filter(|(id, _)| *id == self.id)
                    .count()
                    == 1,
                "Split requires one directed source edge in each room",
            )?;
            let mut contexts = BTreeSet::from([None]);
            if curved {
                contexts.extend(active_phase.map(Some));
                contexts.extend(
                    self.original
                        .element_lifecycle(room.id())
                        .map(|lifecycle| Some(lifecycle.created_in)),
                );
            }
            let mut replacement = None;
            for phase in contexts {
                if let Some(phase) = phase
                    && !matches!(
                        self.original.phase_status(room.id(), phase)?,
                        os_model::PhaseStatus::Existing
                            | os_model::PhaseStatus::New
                            | os_model::PhaseStatus::Temporary
                    )
                {
                    continue;
                }
                let (before, after) = match faces.entry(phase) {
                    std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
                    std::collections::btree_map::Entry::Vacant(entry) => {
                        let paths = |model: &Model| match phase {
                            Some(phase) => model.room_boundary_paths_at_phase(p.level, phase),
                            None => model.room_boundary_paths(p.level),
                        };
                        entry.insert((
                            derive_path_faces(&paths(&self.original)?),
                            derive_path_faces(&paths(candidate.model())?),
                        ))
                    }
                };
                let Ok(before) = before else { continue };
                let Ok(old_face) = before.resolve_seed(p.seed, &old_key) else {
                    continue;
                };
                let after = after.as_ref().map_err(|error| {
                    Error::Invalid(format!("Cannot resolve room after split: {error:?}"))
                })?;
                ensure(
                    before.faces.len() == after.faces.len(),
                    "Split changed room topology",
                )?;
                if curved {
                    let mut source_cycles: Vec<_> =
                        before.faces.iter().map(|face| face.key.clone()).collect();
                    let mut split_cycles = after
                        .faces
                        .iter()
                        .map(|face| source_key(face.key.as_signature()))
                        .collect::<Option<Vec<_>>>()
                        .ok_or_else(|| {
                            Error::Invalid("Split produced an unsupported boundary cycle".into())
                        })?;
                    source_cycles.sort_unstable();
                    split_cycles.sort_unstable();
                    ensure(
                        source_cycles == split_cycles,
                        "Split changed boundary cycles on this level",
                    )?;
                }
                let new_face = after
                    .assign_seed(p.seed)
                    .map_err(|e| Error::Invalid(format!("Split changed room enclosure: {e:?}")))?;
                let new_sides = new_face.key.as_signature();
                ensure(
                    source_key(new_sides).as_ref() == Some(&old_key),
                    "Split changed the room boundary cycle",
                )?;
                ensure(
                    same_face(old_face, new_face, tolerance),
                    "Split changed room geometry or area",
                )?;
                ensure(
                    replacement.as_ref().is_none_or(|key| key == &new_face.key),
                    "Split would require different room boundaries across phases",
                )?;
                replacement = Some(new_face.key.clone());
                if phase.is_some() && phase == active_phase {
                    rooms_in_active_phase.push(room.id());
                }
            }
            let mut parameters = p.clone();
            parameters.boundary_signature = replacement
                .ok_or_else(|| Error::Invalid("Cannot resolve room before split".into()))?
                .host_signature();
            commands.push(Command::UpdateRoom {
                id: room.id(),
                parameters,
            });
        }
        // Validate the complete, final batch using exactly the commit path.
        let mut candidate = Document::from_model(self.original.clone())?;
        candidate.execute("Validate wall split", commands.clone())?;
        if let Some(phase) = active_phase {
            for room in rooms_in_active_phase {
                crate::room_tools::preflight_linked_ceilings(candidate.model(), room, phase)?;
            }
        }
        if joined {
            let model = candidate.model();
            let mut hosts: BTreeSet<_> = [self.id, self.split_id].into();
            for join in &source_joins {
                hosts.extend(join.parameters.members());
                let old_trace = os_model::wall_join_trace(&self.original, &join.parameters)?;
                let new_trace =
                    os_model::wall_join_trace(model, &model.wall_joins[&join.id()].parameters)?;
                for (old, new) in [(old_trace.0, new_trace.0), (old_trace.1, new_trace.1)] {
                    let tolerance = (8. * f64::EPSILON * old.x.abs().max(old.y.abs())).max(1e-9);
                    ensure(
                        old.distance(new) <= tolerance,
                        "Split moved an existing join contact face",
                    )?;
                }
            }
            for host in hosts {
                crate::opening_tools::validate_host_mesh(model, host)?;
            }
        }
        if !original.path.is_straight() {
            let model = candidate.model();
            for host in [self.id, self.split_id] {
                crate::opening_tools::validate_host_mesh(model, host)?;
            }
            for opening in model
                .openings
                .values()
                .filter(|opening| [self.id, self.split_id].contains(&opening.parameters.host))
            {
                crate::opening_tools::panel_mesh(model, opening.id())?;
            }
        }
        Ok(Candidate {
            model: candidate.model().clone(),
            commands,
        })
    }
}

fn verify_dimension(
    before: &DimensionParams,
    after: &DimensionParams,
    old: &Model,
    new: &Model,
) -> Result<()> {
    before.validate_creation(old)?;
    after.validate_creation(new)?;
    // Check physical endpoints even for angular layouts, whose resolver uses axes.
    for (a, b) in before.references().zip(after.references()) {
        let endpoint = |model: &Model, r: os_model::DimensionReference| -> Result<Point2> {
            let level = model.views[&before.view]
                .parameters
                .level
                .ok_or_else(|| Error::Invalid("Unresolved split dimension level".into()))?;
            r.resolve(model, level).map_err(|reason| {
                Error::Invalid(format!("Unresolved split dimension anchor: {reason:?}"))
            })
        };
        ensure(
            endpoint(old, a)?.distance(endpoint(new, b)?) <= 1e-9,
            "Split moved a dimension anchor",
        )?;
    }
    if before.layout == DimensionLayout::Angular {
        let a = before
            .resolve_angular(old)
            .map_err(|e| Error::Invalid(format!("Invalid angle: {e:?}")))?;
        let b = after
            .resolve_angular(new)
            .map_err(|e| Error::Invalid(format!("Invalid angle: {e:?}")))?;
        ensure(
            a.center.distance(b.center) <= 1e-6
                && (a.start_radians - b.start_radians).abs() <= 1e-9
                && (a.sweep_radians - b.sweep_radians).abs() <= 1e-9
                && a.radius == b.radius,
            "Split changed angular dimension layout",
        )?;
    }
    Ok(())
}

fn same_face(a: &RoomFace, b: &RoomFace, tolerance: f64) -> bool {
    let perimeter: f64 = a
        .boundary
        .iter()
        .zip(a.boundary.iter().cycle().skip(1))
        .map(|(a, b)| a.distance(*b))
        .sum();
    if (a.area_m2 - b.area_m2).abs() > tolerance * perimeter.max(1.0) {
        return false;
    }
    // The expected directed key checks topology. Bidirectional boundary distance
    // also checks geometry, allowing the inserted collinear station and lattice rounding.
    let on_boundary = |points: &[Point2], ring: &[Point2]| {
        points.iter().all(|p| {
            ring.iter().zip(ring.iter().cycle().skip(1)).any(|(a, b)| {
                let dx = b.x - a.x;
                let dy = b.y - a.y;
                let t =
                    (((p.x - a.x) * dx + (p.y - a.y) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                p.distance(Point2::new(a.x + t * dx, a.y + t * dy)) <= tolerance
            })
        })
    };
    on_boundary(&a.boundary, &b.boundary) && on_boundary(&b.boundary, &a.boundary)
}

/// Keep the branch endpoint exact: moving it to absorb projection roundoff
/// would change an existing junction. Search only a bounded local f64 window.
fn exact_tee_station(wall: &WallParams, node: Point2, guess: f64) -> Result<f64> {
    let projected = wall.path.project(node);
    let tolerance = (32. * f64::EPSILON * wall.length().max(guess.abs())).max(1e-9);
    for seed in [guess, projected] {
        let (mut lower, mut upper) = (seed, seed);
        for _ in 0..=32 {
            for station in [lower, upper] {
                if station.is_finite()
                    && station >= 0.
                    && station <= wall.length()
                    && (station - guess).abs() <= tolerance
                    && os_model::wall_point(wall, station, 0.) == node
                {
                    return Ok(station);
                }
            }
            lower = lower.next_down();
            upper = upper.next_up();
        }
    }
    Err(Error::Invalid(
        "Split cannot preserve the exact tee branch point".into(),
    ))
}
