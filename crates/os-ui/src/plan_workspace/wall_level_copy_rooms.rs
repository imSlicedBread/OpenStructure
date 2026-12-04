//! Optional room identities and physical topology checks for aligned level copies.
use super::*;
use os_geometry::rooms::{FaceKey, RoomFace, derive_path_faces};
use os_model::PhaseStatus;

pub(super) struct RoomCopies {
    rooms: BTreeMap<Id, Id>,
    separators: BTreeMap<Id, Id>,
    tags: BTreeMap<Id, Id>,
    ceilings: std::cell::OnceCell<std::result::Result<BTreeMap<Id, Id>, String>>,
}

impl RoomCopies {
    pub(super) fn new(model: &Model, assembly: &Identities) -> Result<Self> {
        let source_level = model.views[&assembly.source_view].parameters.level;
        let eligible: BTreeSet<_> = model
            .rooms
            .values()
            .filter(|r| {
                Some(r.parameters.level) == source_level
                    && r.parameters.boundary_signature.iter().any(|s| {
                        s.0.host_id()
                            .is_some_and(|id| assembly.walls.contains_key(&id))
                    })
                    && r.parameters.boundary_signature.iter().all(|s| {
                        s.0.host_id().is_some_and(|id| {
                            assembly.walls.contains_key(&id)
                                || model.room_separation_lines.contains_key(&id)
                        })
                    })
            })
            .take(MAX_DEPENDENTS + 1)
            .map(|r| r.id())
            .collect();
        let mut separators = BTreeMap::new();
        for id in &eligible {
            for (member, _) in &model.rooms[id].parameters.boundary_signature {
                if let Some(member) = member.host_id()
                    && let Some(line) = model.room_separation_lines.get(&member)
                {
                    ensure(
                        line.header.type_id == "core.room_separation_line"
                            && Some(line.parameters.level) == source_level
                            && model.group_instance_for_member(member).is_none(),
                        "Room separator must be native, independent and on the source level",
                    )?;
                    separators.entry(member).or_insert_with(Id::new);
                }
            }
        }
        let tags: Vec<_> = model
            .room_tags
            .values()
            .filter(|t| {
                t.parameters.view == assembly.source_view && eligible.contains(&t.parameters.room)
            })
            .take(MAX_DEPENDENTS + 1)
            .map(|t| t.id())
            .collect();
        ensure(
            assembly.dependent_count() - assembly.clearances
                + eligible.len()
                + separators.len()
                + tags.len()
                <= MAX_DEPENDENTS,
            "Enclosed rooms and tags exceed the 4096 dependent limit",
        )?;
        Ok(Self {
            separators,
            ceilings: Default::default(),
            rooms: eligible.into_iter().map(|id| (id, Id::new())).collect(),
            tags: tags.into_iter().map(|id| (id, Id::new())).collect(),
        })
    }

    pub(super) fn ceiling_ids(
        &self,
        model: &Model,
        assembly: &Identities,
    ) -> Result<&BTreeMap<Id, Id>> {
        self.ceilings
            .get_or_init(|| {
                let level = model.views[&assembly.source_view].parameters.level;
                let ids: Vec<_> = model
                    .ceilings
                    .values()
                    .filter(|c| {
                        c.header.type_id == "core.ceiling"
                            && Some(c.parameters.level) == level
                            && c.parameters
                                .boundary_room
                                .is_some_and(|r| self.rooms.contains_key(&r))
                    })
                    .take(MAX_DEPENDENTS + 1)
                    .map(|c| c.id())
                    .collect();
                if assembly.dependent_count() - assembly.clearances
                    + self.rooms.len()
                    + self.separators.len()
                    + self.tags.len()
                    + ids.len()
                    > MAX_DEPENDENTS
                {
                    return Err("Room-linked ceilings exceed the 4096 dependent limit".into());
                }
                Ok(ids.into_iter().map(|id| (id, Id::new())).collect())
            })
            .as_ref()
            .map_err(|e| Error::Invalid(e.clone()))
    }

    pub(super) fn append_separators(
        &self,
        original: &Model,
        level: Id,
        commands: &mut Vec<Command>,
        remap: impl Fn(&mut Header, Id),
    ) {
        for (&source, &id) in &self.separators {
            let mut line = original.room_separation_lines[&source].clone();
            remap(&mut line.header, id);
            line.parameters.level = level;
            commands.push(Command::AddRoomSeparationLine(line));
            copy_lifecycle(original, source, id, commands);
        }
    }

    pub(super) fn append_ceilings(
        &self,
        original: &Model,
        ids: &BTreeMap<Id, Id>,
        level: Id,
        commands: &mut Vec<Command>,
        remap: impl Fn(&mut Header, Id),
    ) {
        for (&source, &id) in ids {
            let mut ceiling = original.ceilings[&source].clone();
            remap(&mut ceiling.header, id);
            ceiling.parameters.level = level;
            ceiling.parameters.boundary_room = ceiling
                .parameters
                .boundary_room
                .map(|room| self.rooms[&room]);
            commands.push(Command::AddCeiling(ceiling));
            copy_lifecycle(original, source, id, commands);
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.rooms.is_empty()
    }

    pub(super) fn remap(&self, header: &mut Header, ceilings: Option<&BTreeMap<Id, Id>>) {
        for target in header.relationships.values_mut().flatten() {
            if let Some(id) = self
                .rooms
                .get(target)
                .or_else(|| self.tags.get(target))
                .or_else(|| self.separators.get(target))
                .or_else(|| ceilings.and_then(|ids| ids.get(target)))
            {
                *target = *id;
            }
        }
    }

    pub(super) fn commands(
        &self,
        original: &Model,
        assembly_model: &Model,
        assembly: &Identities,
        level: Id,
        view: Id,
        remap: impl Fn(&mut Header, Id),
    ) -> Result<Vec<Command>> {
        let source_level = original.views[&assembly.source_view]
            .parameters
            .level
            .unwrap();
        let mut keys = BTreeMap::new();
        for &id in self.rooms.keys() {
            let signature = &original.rooms[&id].parameters.boundary_signature;
            let old = FaceKey::from_host_signature(signature).ok_or_else(|| {
                Error::Invalid("Cannot copy a room with linked boundaries".into())
            })?;
            let mapped: Vec<_> = old
                .as_signature()
                .iter()
                .map(|&(wall, forward)| {
                    (
                        *assembly
                            .walls
                            .get(&wall)
                            .unwrap_or_else(|| &self.separators[&wall]),
                        forward,
                    )
                })
                .collect();
            let new = FaceKey::from_signature(&mapped)
                .ok_or_else(|| Error::Invalid("Invalid copied room signature".into()))?;
            keys.insert(id, (old, new));
        }
        let sources: Vec<_> = assembly
            .walls
            .keys()
            .chain(self.separators.keys())
            .copied()
            .collect();
        super::super::transforms::room_checks::validate_level_rooms(
            original,
            assembly_model,
            level,
            &sources,
        )?;
        let accepted = validate_enclosures(original, assembly_model, source_level, level, &keys)?;
        let mut commands = Vec::new();
        for (&source, &id) in &self.rooms {
            let mut room = original.rooms[&source].clone();
            remap(&mut room.header, id);
            room.parameters.level = level;
            room.parameters.boundary_signature = accepted
                .get(&source)
                .ok_or_else(|| Error::Invalid("No physical phase resolves the copied room".into()))?
                .host_signature();
            commands.push(Command::AddRoom(room));
            copy_lifecycle(original, source, id, &mut commands);
        }
        for (&source, &id) in &self.tags {
            let mut tag = original.room_tags[&source].clone();
            remap(&mut tag.header, id);
            tag.parameters.room = self.rooms[&tag.parameters.room];
            tag.parameters.view = view;
            commands.push(Command::AddRoomTag(tag));
        }
        Ok(commands)
    }
}

pub(in crate::plan_workspace) fn validate_moved_rooms(
    before: &Model,
    after: &Model,
    source: Id,
    level: Id,
    commands: &[Command],
) -> Result<()> {
    let mut keys = BTreeMap::new();
    let mut ceilings = BTreeMap::new();
    for command in commands {
        match command {
            Command::UpdateRoom { id, parameters } => {
                let key = FaceKey::from_host_signature(&parameters.boundary_signature)
                    .ok_or_else(|| Error::Invalid("Invalid moved room signature".into()))?;
                keys.insert(*id, (key.clone(), key));
            }
            Command::UpdateCeiling { id, .. } => {
                ceilings.insert(*id, *id);
            }
            _ => {}
        }
    }
    if !keys.is_empty() {
        let accepted = validate_enclosures(before, after, source, level, &keys)?;
        ensure(
            accepted.len() == keys.len(),
            "No physical phase resolves a moved room",
        )?;
    }
    validate_ceiling_shells(before, after, &ceilings)
}

fn validate_enclosures(
    original: &Model,
    assembly_model: &Model,
    source_level: Id,
    level: Id,
    keys: &BTreeMap<Id, (FaceKey, FaceKey)>,
) -> Result<BTreeMap<Id, FaceKey>> {
    let mut accepted = BTreeMap::new();
    for &phase in original.phases.keys() {
        let mut present = Vec::new();
        for &room in keys.keys() {
            if matches!(
                original.phase_status(room, phase)?,
                PhaseStatus::Existing | PhaseStatus::New | PhaseStatus::Temporary
            ) {
                present.push(room);
            }
        }
        if present.is_empty() {
            continue;
        }
        let faces = |model: &Model, level| {
            derive_path_faces(&model.room_boundary_paths_at_phase(level, phase)?)
                .map_err(|e| Error::Invalid(format!("Cannot derive room faces: {e:?}")))
        };
        let old = faces(original, source_level)?;
        let new = faces(assembly_model, level)?;
        for id in present {
            let p = &original.rooms[&id].parameters;
            let (source_key, target_key) = &keys[&id];
            let source = old.resolve_seed(p.seed, source_key).map_err(|e| {
                Error::Invalid(format!(
                    "Source room {} cannot resolve in phase {phase}: {e:?}",
                    p.number
                ))
            })?;
            let target = new.resolve_seed(p.seed, target_key).map_err(|e| {
                Error::Invalid(format!(
                    "Destination enclosure for room {} differs in phase {phase}: {e:?}",
                    p.number
                ))
            })?;
            ensure(
                same_shape(source, target),
                "Destination room geometry differs from its source enclosure",
            )?;
            ensure(
                crate::room_tools::room_in_face(
                    original,
                    source_level,
                    phase,
                    &source_key.host_signature(),
                    Some(id),
                )
                .is_none(),
                "Source room enclosure has conflicting assignments",
            )?;
            ensure(
                crate::room_tools::room_in_face(
                    assembly_model,
                    level,
                    phase,
                    &target_key.host_signature(),
                    Some(id),
                )
                .is_none(),
                "Destination enclosure already has an authored room",
            )?;
            accepted.insert(id, target.key.clone());
        }
    }
    Ok(accepted)
}

fn same_shape(a: &RoomFace, b: &RoomFace) -> bool {
    (a.area_m2 - b.area_m2).abs() <= 1e-8 * a.area_m2.max(1.) && same_ring(&a.boundary, &b.boundary)
}

fn same_ring(a: &[Point2], b: &[Point2]) -> bool {
    if a.is_empty() || a.len() != b.len() {
        return false;
    }
    let Some(start) = b.iter().position(|p| p.distance(a[0]) <= 1e-8) else {
        return false;
    };
    a.iter()
        .zip(b.iter().cycle().skip(start))
        .all(|(p, q)| p.distance(*q) <= 1e-8)
}

pub(super) fn validate_ceiling_shells(
    before: &Model,
    after: &Model,
    ids: &BTreeMap<Id, Id>,
) -> Result<()> {
    use os_geometry::ceilings::{CeilingResolver, ceiling_mesh};
    let mut old = CeilingResolver::default();
    let mut new = CeilingResolver::default();
    let present = |model: &Model, id, phase| -> Result<bool> {
        Ok(matches!(
            model.phase_status(id, phase)?,
            PhaseStatus::Existing | PhaseStatus::New | PhaseStatus::Temporary
        ))
    };
    for (&source, &copy) in ids {
        let a = &before.ceilings[&source].parameters;
        let b = &after.ceilings[&copy].parameters;
        for phase in before.phases.keys().copied().map(Some).chain([None]) {
            let (a, b) = if let Some(phase) = phase {
                if !present(before, source, phase)? {
                    continue;
                }
                ensure(
                    present(after, copy, phase)?
                        && present(before, a.boundary_room.unwrap(), phase)?
                        && present(after, b.boundary_room.unwrap(), phase)?,
                    format!(
                        "Room must be present with ceiling {} in phase {phase}",
                        a.name
                    ),
                )?;
                (
                    old.effective_parameters_at_phase(before, a, phase)?,
                    new.effective_parameters_at_phase(after, b, phase)?,
                )
            } else {
                (
                    old.effective_parameters(before, a)?,
                    new.effective_parameters(after, b)?,
                )
            };
            let (Some(a), Some(b)) = (a, b) else {
                return Err(Error::Invalid(match phase {
                    Some(phase) => format!(
                        "Room-linked ceiling {source} or its holes cannot resolve in phase {phase}"
                    ),
                    None => format!(
                        "Room-linked ceiling {source} cannot resolve in the unphased 3D scene"
                    ),
                }));
            };
            ensure(
                same_ring(&a.boundary, &b.boundary) && a.holes == b.holes,
                "Copied ceiling live shell differs from its source",
            )?;
            ceiling_mesh(&a, before.levels[&a.level].parameters.elevation)?;
            ceiling_mesh(&b, after.levels[&b.level].parameters.elevation)?;
        }
    }
    Ok(())
}
