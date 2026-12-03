//! Native room placement and single-transaction property edits.
use crate::Editor;
use os_core::{Error, Id, Point2, Result, ensure};
use os_document::{Command, Document};
use os_geometry::rooms::FaceKey;
use os_model::{Model, Room, RoomParams};

fn present_in_phase(model: &Model, id: Id, phase: Id) -> bool {
    matches!(
        model.phase_status(id, phase),
        Ok(os_model::PhaseStatus::Existing
            | os_model::PhaseStatus::New
            | os_model::PhaseStatus::Temporary)
    )
}

pub(super) fn room_in_face(
    model: &Model,
    level: Id,
    phase: Id,
    signature: &[(Id, bool)],
    except: Option<Id>,
) -> Option<Id> {
    model
        .rooms
        .values()
        .find(|room| {
            Some(room.id()) != except
                && room.parameters.level == level
                && room.parameters.boundary_signature == signature
                && present_in_phase(model, room.id(), phase)
        })
        .map(|room| room.id())
}

pub(super) fn repair_boundary(
    editor: &mut Editor,
    id: Id,
    view: Id,
    phase: Id,
    seed: Point2,
    signature: Vec<(Id, bool)>,
) -> Result<()> {
    let model = editor.document.model();
    let room = model
        .rooms
        .get(&id)
        .ok_or_else(|| Error::Invalid("Room is missing".into()))?;
    let level = room.parameters.level;
    ensure(
        present_in_phase(model, id, phase),
        "Room is unavailable in this plan phase",
    )?;
    ensure(
        room_in_face(model, level, phase, &signature, Some(id)).is_none(),
        "This space already has a room",
    )?;
    let paths = model.room_boundary_paths_at_phase(level, phase)?;
    let key = FaceKey::from_signature(&signature)
        .ok_or_else(|| Error::Invalid("Room face has an invalid boundary signature".into()))?;
    os_geometry::rooms::derive_path_faces(&paths)
        .map_err(|error| Error::Invalid(format!("Room boundaries are unresolved: {error:?}")))?
        .resolve_seed(seed, &key)
        .map_err(|error| Error::Invalid(format!("Choose a point inside the room: {error:?}")))?;
    let mut parameters = room.parameters.clone();
    parameters.seed = seed;
    parameters.boundary_signature = signature;
    let command = Command::UpdateRoom { id, parameters };
    let mut staged = Editor::new()?;
    staged.document = Document::from_model(model.clone())?;
    staged.scene = editor.scene.clone();
    staged.pending_geometry = editor.pending_geometry.clone();
    staged
        .document
        .execute("Repair room boundary", vec![command.clone()])?;
    preflight_linked_ceilings(staged.document.model(), id, phase)?;
    staged.regenerate()?;
    staged.native_drawing(view)?;
    editor
        .document
        .execute("Repair room boundary", vec![command])?;
    editor.scene = staged.scene;
    editor.pending_geometry = staged.pending_geometry;
    Ok(())
}

pub(super) fn preflight_linked_ceilings(candidate: &Model, id: Id, phase: Id) -> Result<()> {
    let mut resolver = os_geometry::ceilings::CeilingResolver::default();
    for ceiling in candidate.ceilings.values().filter(|ceiling| {
        ceiling.parameters.boundary_room == Some(id)
            && present_in_phase(candidate, ceiling.id(), phase)
    }) {
        let effective = resolver
            .effective_parameters_at_phase(candidate, &ceiling.parameters, phase)?
            .ok_or_else(|| {
                Error::Invalid(
                    "Linked ceiling or its openings do not fit the new room boundary".into(),
                )
            })?;
        os_geometry::ceilings::ceiling_mesh(
            &effective,
            candidate.levels[&effective.level].parameters.elevation,
        )?;
    }
    Ok(())
}

#[cfg(test)]
pub(super) fn create_at(
    editor: &mut Editor,
    level: Id,
    seed: Point2,
    boundary_signature: Vec<(Id, bool)>,
) -> Result<Id> {
    create_at_in_phase(editor, level, seed, boundary_signature, None)
}

pub(super) fn create_at_in_phase(
    editor: &mut Editor,
    level: Id,
    seed: Point2,
    boundary_signature: Vec<(Id, bool)>,
    created_in: Option<Id>,
) -> Result<Id> {
    let key = FaceKey::from_signature(&boundary_signature)
        .filter(|key| key.as_signature() == boundary_signature)
        .ok_or_else(|| Error::Invalid("Room face has an invalid boundary signature".into()))?;
    if let Some(phase) = created_in {
        let paths = editor
            .document
            .model()
            .room_boundary_paths_at_phase(level, phase)?;
        if paths.iter().any(|(_, path)| !path.is_straight()) {
            os_geometry::rooms::derive_path_faces(&paths)
                .map_err(|reason| {
                    Error::Invalid(format!("Room boundaries are unresolved: {reason:?}"))
                })?
                .resolve_seed(seed, &key)
                .map_err(|reason| {
                    Error::Invalid(format!("Choose a point inside the room: {reason:?}"))
                })?;
        }
    }
    let number = next_number(editor, level);
    let room = Room::new(
        "core.room",
        RoomParams {
            floor_material: None,
            wall_material: None,
            ceiling_material: None,
            floor_finish: None,
            wall_finish: None,
            ceiling_finish: None,
            number: number.to_string(),
            name: format!("Room {number}"),
            level,
            seed,
            boundary_signature,
        },
    );
    let id = room.id();
    room.parameters.validate()?;
    let mut commands = vec![Command::AddRoom(room)];
    if let Some(created_in) = created_in {
        commands.push(Command::SetElementLifecycle {
            element: id,
            lifecycle: os_model::ElementLifecycle {
                created_in,
                demolished_in: None,
            },
        });
    }
    editor.commands("Place room", commands)?;
    Ok(id)
}

fn next_number(editor: &Editor, level: Id) -> u32 {
    let used: std::collections::BTreeSet<_> = editor
        .document
        .model()
        .rooms
        .values()
        .filter(|room| room.parameters.level == level)
        .filter_map(|room| room.parameters.number.parse::<u32>().ok())
        .collect();
    (1..=used.len() as u32 + 1)
        .find(|number| !used.contains(number))
        .unwrap_or(1)
}

pub(super) fn apply_properties(
    editor: &mut Editor,
    id: Id,
    number: &str,
    name: &str,
    finishes: &[String; 3],
    materials: &[Option<Id>; 3],
) -> Result<()> {
    let mut parameters = editor
        .document
        .model()
        .rooms
        .get(&id)
        .ok_or_else(|| Error::Invalid("room missing".into()))?
        .parameters
        .clone();
    parameters.number = number.into();
    parameters.name = name.into();
    [
        parameters.floor_material,
        parameters.wall_material,
        parameters.ceiling_material,
    ] = *materials;
    [
        parameters.floor_finish,
        parameters.wall_finish,
        parameters.ceiling_finish,
    ] = finishes
        .each_ref()
        .map(|s| if s.is_empty() { None } else { Some(s.clone()) });
    editor.command(
        "Edit room properties",
        Command::UpdateRoom { id, parameters },
    )
}

pub(super) fn delete(editor: &mut Editor, id: Id) -> Result<()> {
    editor.command("Delete room", Command::RemoveRoom(id))
}
