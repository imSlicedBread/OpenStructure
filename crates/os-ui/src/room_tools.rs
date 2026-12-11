//! Native room placement and single-transaction property edits.
use crate::Editor;
use os_core::{Error, Id, Point2, Result, ensure};
use os_document::{Command, Document};
use os_geometry::rooms::{FaceKey, derive_qualified_path_faces};
use os_model::{Model, Room, RoomBoundarySignature, RoomBoundarySource, RoomParams};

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
    signature: &[(RoomBoundarySource, bool)],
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
    signature: RoomBoundarySignature,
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
    validate_room_face(editor, level, Some(phase), seed, &signature)?;
    let mut parameters = room.parameters.clone();
    parameters.seed = seed;
    parameters.boundary_signature = signature;
    let command = Command::UpdateRoom { id, parameters };
    let mut staged = Editor::new()?;
    staged.document = Document::from_model(model.clone())?;
    staged.link_sources = editor
        .link_sources
        .for_session(staged.document.session_id());
    staged.scene = editor.scene.clone();
    staged.pending_geometry = editor.pending_geometry.clone();
    staged
        .document
        .execute("Repair room boundary", vec![command.clone()])?;
    let mut resolver = crate::project_links::LinkedCeilingResolver::default();
    preflight_room_ceilings(staged.document.model(), id, phase, |parameters| {
        resolver.effective_parameters_at_phase(&staged, parameters, phase)
    })?;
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
    preflight_room_ceilings(candidate, id, phase, |parameters| {
        resolver.effective_parameters_at_phase(candidate, parameters, phase)
    })
}

fn preflight_room_ceilings(
    candidate: &Model,
    id: Id,
    phase: Id,
    mut resolve: impl FnMut(&os_model::CeilingParams) -> Result<Option<os_model::CeilingParams>>,
) -> Result<()> {
    for ceiling in candidate.ceilings.values().filter(|ceiling| {
        ceiling.parameters.boundary_room == Some(id)
            && present_in_phase(candidate, ceiling.id(), phase)
    }) {
        let effective = resolve(&ceiling.parameters)?.ok_or_else(|| {
            Error::Invalid("Linked ceiling or its openings do not fit the new room boundary".into())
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
    boundary_signature: RoomBoundarySignature,
) -> Result<Id> {
    create_at_in_phase(editor, level, seed, boundary_signature, None)
}

pub(super) fn create_at_in_phase(
    editor: &mut Editor,
    level: Id,
    seed: Point2,
    boundary_signature: RoomBoundarySignature,
    created_in: Option<Id>,
) -> Result<Id> {
    if created_in.is_some() {
        validate_room_face(editor, level, created_in, seed, &boundary_signature)?;
    } else {
        FaceKey::from_host_signature(&boundary_signature)
            .filter(|key| key.host_signature() == boundary_signature)
            .ok_or_else(|| Error::Invalid("Room face has an invalid boundary signature".into()))?;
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

fn validate_room_face(
    editor: &Editor,
    level: Id,
    phase: Option<Id>,
    seed: Point2,
    signature: &[(RoomBoundarySource, bool)],
) -> Result<()> {
    let inputs = editor.room_boundary_inputs(level, phase)?;
    if let Some(message) = inputs.diagnostic {
        return Err(Error::Invalid(message));
    }
    let faces = derive_qualified_path_faces(&inputs.paths)
        .map_err(|error| Error::Invalid(format!("Room boundaries are unresolved: {error:?}")))?;
    let key = faces
        .key(signature)
        .filter(|key| faces.signature(key) == signature)
        .ok_or_else(|| Error::Invalid("Room face has an invalid boundary signature".into()))?;
    faces
        .faces
        .resolve_seed(seed, &key)
        .map_err(|error| Error::Invalid(format!("Choose a point inside the room: {error:?}")))?;
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;
    use os_model::{RoomSeparationLine, RoomSeparationLineParams, Wall, WallParams, WallPath};

    #[test]
    fn room_along_both_sides_of_a_recess_resolves_after_reopen() {
        let mut editor = Editor::new().unwrap();
        let level = *editor.document.model().levels.keys().next().unwrap();
        let mut commands = Vec::new();
        let mut add_wall = |name: &str, (x1, y1), (x2, y2)| {
            let wall = Wall::new(
                "org.openstructure.walls.wall",
                WallParams {
                    name: name.into(),
                    path: WallPath::Straight {
                        start: Point2::new(x1, y1),
                        end: Point2::new(x2, y2),
                    },
                    height: 3.0,
                    thickness: 0.2,
                    level,
                    material: None,
                },
            );
            let id = wall.id();
            commands.push(Command::AddWall(wall));
            id
        };
        let west = add_wall("West", (0.0, 13.2), (0.0, 0.0));
        add_wall("South", (0.0, 0.0), (6.4, 0.0));
        add_wall("East", (6.4, 0.0), (6.4, 13.2));
        add_wall("North", (6.4, 13.2), (0.0, 13.2));
        add_wall("WC south", (0.0, 4.45), (2.04, 4.45));
        add_wall("WC east", (2.04, 4.45), (2.04, 7.08));
        add_wall("WC north", (2.04, 7.08), (0.0, 7.08));
        commands.push(Command::AddRoomSeparationLine(RoomSeparationLine::new(
            "core.room_separation_line",
            RoomSeparationLineParams {
                level,
                start: Point2::new(0.0, 8.92),
                end: Point2::new(6.4, 8.92),
            },
        )));
        editor.commands("Add boundaries", commands).unwrap();
        let view = editor.create_floor_plan("Ground floor", level).unwrap();
        let context = editor.native_plan_context(view).unwrap();
        let seed = Point2::new(2.47, 2.66);
        let drawing = editor.native_drawing(view).unwrap();
        let face = drawing
            .room_face_at(context, context.basis.world_to_plane(seed).unwrap())
            .unwrap()
            .unwrap();
        let signature = face.boundary_signature.clone();
        assert_eq!(signature.len(), 8);
        assert_eq!(
            signature
                .iter()
                .filter(|&&side| side == (west.into(), false))
                .count(),
            2
        );
        let room_id = create_at(&mut editor, level, seed, signature.clone()).unwrap();

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("continuous-wall.osb");
        editor.save(&path).unwrap();
        let mut reopened = Editor::new().unwrap();
        reopened.open(&path).unwrap();
        let drawing = reopened.native_drawing(view).unwrap();
        let rooms = drawing
            .rooms(reopened.native_plan_context(view).unwrap())
            .unwrap();
        assert_eq!(rooms.len(), 1);
        assert_eq!(rooms[0].entity, room_id);
        assert_eq!(rooms[0].boundary_signature, signature);
        assert_eq!(rooms[0].boundary, face.boundary);
        assert_eq!(rooms[0].diagnostic, None);
        let expected_area = 6.4 * 8.92 - 2.04 * (7.08 - 4.45);
        assert!((rooms[0].area_m2 - expected_area).abs() < 1e-8);
    }
}
