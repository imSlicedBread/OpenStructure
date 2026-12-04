//! Room topology and linked-ceiling checks for native wall transforms.
use super::*;
use os_geometry::rooms::{FaceKey, RoomFaces, derive_path_faces};
use os_model::PhaseStatus;

fn present(model: &Model, id: Id, phase: Id) -> Result<bool> {
    Ok(matches!(
        model.phase_status(id, phase)?,
        PhaseStatus::Existing | PhaseStatus::New | PhaseStatus::Temporary
    ))
}

fn faces(model: &Model, level: Id, phase: Option<Id>) -> Result<RoomFaces> {
    let paths = match phase {
        Some(id) => model.room_boundary_paths_at_phase(level, id)?,
        None => model.room_boundary_paths(level)?,
    };
    derive_path_faces(&paths)
        .map_err(|e| Error::Invalid(format!("Cannot resolve room topology: {e:?}")))
}

fn original_cycle(key: &FaceKey, walls: [Id; 2], arc: Id) -> Result<FaceKey> {
    let sides = key.as_signature();
    let Some(i) = sides.iter().position(|side| side.0 == arc) else {
        return Ok(key.clone());
    };
    let n = sides.len();
    let neighbors = [sides[(i + n - 1) % n].0, sides[(i + 1) % n].0];
    ensure(
        neighbors == walls || neighbors == [walls[1], walls[0]],
        "Fillet arc is not between the selected room boundary walls",
    )?;
    let mut stripped = sides.to_vec();
    stripped.remove(i);
    ensure(
        !stripped.iter().any(|side| side.0 == arc),
        "Fillet arc repeats in a room cycle",
    )?;
    FaceKey::from_signature(&stripped)
        .ok_or_else(|| Error::Invalid("Invalid filleted room cycle".into()))
}

struct RoomCheck {
    replacements: BTreeMap<Id, FaceKey>,
    ceilings: Vec<(Id, Option<Id>)>,
}

fn check_faces(
    before: &Model,
    after: &Model,
    level: Id,
    sources: &[Id],
    affected: &[&os_model::Room],
    fillet: Option<([Id; 2], Id)>,
) -> Result<RoomCheck> {
    let normalize = |key: &FaceKey| match fillet {
        Some((walls, arc)) => original_cycle(key, walls, arc),
        None => Ok(key.clone()),
    };
    let mut replacements = BTreeMap::new();
    let mut ceiling_checks = Vec::new();
    for phase in before.phases.keys().copied().map(Some).chain([None]) {
        if let Some(phase) = phase {
            let mut relevant = false;
            for &id in sources {
                if present(before, id, phase)? {
                    relevant = true;
                    break;
                }
            }
            if !relevant {
                continue;
            }
        }
        let old = match faces(before, level, phase) {
            // The unphased union can contain overlapping historical alternatives.
            Err(_) if phase.is_none() => continue,
            other => other?,
        };
        let new = faces(after, level, phase)?;
        if fillet.is_some() {
            let mut old_cycles: Vec<_> = old.faces.iter().map(|f| f.key.clone()).collect();
            let mut new_cycles = new
                .faces
                .iter()
                .map(|f| normalize(&f.key))
                .collect::<Result<Vec<_>>>()?;
            old_cycles.sort_unstable();
            new_cycles.sort_unstable();
            ensure(
                old_cycles == new_cycles,
                "Wall edit would change the room boundary cycles on this level",
            )?;
        }
        for room in affected {
            let id = room.id();
            if let Some(phase) = phase
                && !present(before, id, phase)?
            {
                continue;
            }
            let params = &room.parameters;
            let old_key = FaceKey::from_host_signature(&params.boundary_signature)
                .ok_or_else(|| Error::Invalid("Invalid authored room signature".into()))?;
            if let Err(reason) = old.resolve_seed(params.seed, &old_key) {
                let Some(phase) = phase else {
                    continue;
                };
                return Err(Error::Invalid(format!(
                    "Room {id} is unresolved before wall edit in phase {phase}: {reason:?}"
                )));
            }
            let face = new.assign_seed(params.seed).map_err(|e| {
                Error::Invalid(format!(
                    "Wall edit would change an authored room boundary at room {id}'s seed: {e:?}"
                ))
            })?;
            ensure(
                normalize(&face.key)? == old_key,
                format!("Wall edit would change an authored room boundary at room {id}'s seed"),
            )?;
            let key = replacements.entry(id).or_insert_with(|| face.key.clone());
            ensure(
                *key == face.key,
                "Wall edit would require different room signatures across phases",
            )?;
            ceiling_checks.push((id, phase));
        }
    }

    Ok(RoomCheck {
        replacements,
        ceilings: ceiling_checks,
    })
}

pub(super) fn validate_trim(before: &Model, after: &Model, commands: &[Command]) -> Result<()> {
    let sources: Vec<_> = commands
        .iter()
        .filter_map(|c| match c {
            Command::UpdateWall { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    let first = sources
        .first()
        .ok_or_else(|| Error::Invalid("No trim sources".into()))?;
    let level = before.walls[first].parameters.level;
    validate_level_rooms(before, after, level, &sources)
}

pub(in crate::plan_workspace) fn validate_level_rooms(
    before: &Model,
    after: &Model,
    level: Id,
    sources: &[Id],
) -> Result<()> {
    let rooms = before
        .rooms
        .values()
        .filter(|r| {
            r.parameters.level == level
                && r.parameters
                    .boundary_signature
                    .iter()
                    .all(|(source, _)| source.host_id().is_some())
                && after
                    .rooms
                    .get(&r.id())
                    .is_none_or(|remaining| remaining.parameters.level == level)
        })
        .collect::<Vec<_>>();
    if rooms.is_empty() {
        return Ok(());
    }
    let checks = check_faces(before, after, level, sources, &rooms, None)?;
    preflight_ceilings(after, level, checks.ceilings)
}

pub(super) fn preserve_fillet(
    before: &Model,
    staged: &mut Document,
    commands: &mut Vec<Command>,
    walls: [Id; 2],
    arc: Id,
) -> Result<()> {
    let level = before.walls[&walls[0]].parameters.level;
    let affected: Vec<_> = before
        .rooms
        .values()
        .filter(|r| {
            r.parameters.level == level
                && r.parameters
                    .boundary_signature
                    .iter()
                    .all(|(source, _)| source.host_id().is_some())
                && r.parameters
                    .boundary_signature
                    .iter()
                    .any(|side| side.0.host_id().is_some_and(|id| walls.contains(&id)))
        })
        .collect();
    if affected.is_empty() {
        return Ok(());
    }
    let checks = check_faces(
        before,
        staged.model(),
        level,
        &walls,
        &affected,
        Some((walls, arc)),
    )?;
    let mut edits = Vec::new();
    for room in affected {
        let key = checks
            .replacements
            .get(&room.id())
            .ok_or_else(|| Error::Invalid("Cannot resolve authored room before fillet".into()))?;
        if room.parameters.boundary_signature != key.host_signature() {
            let mut parameters = room.parameters.clone();
            parameters.boundary_signature = key.host_signature();
            edits.push(Command::UpdateRoom {
                id: room.id(),
                parameters,
            });
        }
    }
    if !edits.is_empty() {
        staged.execute("Validate filleted rooms", edits.clone())?;
        commands.extend(edits);
    }
    preflight_ceilings(staged.model(), level, checks.ceilings)
}

fn preflight_ceilings(
    model: &Model,
    level: Id,
    ceiling_checks: Vec<(Id, Option<Id>)>,
) -> Result<()> {
    let mut resolver = os_geometry::ceilings::CeilingResolver::default();
    for (room, phase) in ceiling_checks {
        if let Some(phase) = phase {
            crate::room_tools::preflight_linked_ceilings(model, room, phase)?;
        } else {
            for ceiling in model
                .ceilings
                .values()
                .filter(|c| c.parameters.boundary_room == Some(room))
            {
                let effective = resolver
                    .effective_parameters(model, &ceiling.parameters)?
                    .ok_or_else(|| {
                        Error::Invalid("Linked ceiling does not fit the edited room".into())
                    })?;
                os_geometry::ceilings::ceiling_mesh(
                    &effective,
                    model.levels[&level].parameters.elevation,
                )?;
            }
        }
    }
    Ok(())
}
