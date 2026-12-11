//! A disposable phase-specific native layer; the committed scene stays authoritative.
use super::*;
use std::collections::BTreeSet;

#[derive(PartialEq, Eq)]
struct Key {
    session: Id,
    revision: u64,
    view: Option<Id>,
    target: Id,
    room_link_stamp: Option<Id>,
    // Native reconstruction depends on semantic revision and source availability.
    available_native: Vec<Id>,
    pending_linked_ceilings: Vec<Id>,
}

pub(crate) struct SplitPhaseScene {
    key: Key,
    reused_native: Vec<Id>,
    pub(crate) identity: Id,
    pub(crate) scene: Scene,
    pub(crate) diagnostics: Vec<String>,
}

impl DesktopApp {
    pub(crate) fn pinned_plan_phase(&self) -> Option<(Id, Id)> {
        self.plans
            .active
            .filter(|_| self.plans.active_sheet.is_none())
            .and_then(|view| {
                let parameters = &self.editor.document.model().views.get(&view)?.parameters;
                if parameters.kind != os_model::ViewKind::Plan {
                    return None;
                }
                parameters
                    .plan
                    .as_ref()?
                    .target_phase
                    .map(|target| (view, target))
            })
    }

    pub(crate) fn refresh_split_phase_scene(&mut self) {
        let source = if self.plans.active.is_none() && self.plans.active_sheet.is_none() {
            self.standalone_phase_target().map(|target| (None, target))
        } else {
            self.pinned_plan_phase()
                .filter(|_| self.plans.split)
                .map(|(view, target)| (Some(view), target))
        };
        let Some((view, target)) = source else {
            self.split_phase_scene = None;
            return;
        };
        let key = Key {
            session: self.editor.document.session_id(),
            revision: self.editor.document.revision(),
            view,
            target,
            room_link_stamp: self.editor.room_link_stamp(),
            pending_linked_ceilings: self
                .editor
                .document
                .model()
                .ceilings
                .values()
                .filter(|ceiling| {
                    ceiling.parameters.boundary_room.is_some()
                        && !self.editor.scene.contains_key(&ceiling.id())
                        && self.editor.pending_geometry.contains(&ceiling.id())
                })
                .map(|ceiling| ceiling.id())
                .collect(),
            available_native: self
                .editor
                .scene
                .keys()
                .filter(|id| {
                    let model = self.editor.document.model();
                    native_category(model, **id).is_some()
                })
                .copied()
                .collect(),
        };
        if self
            .split_phase_scene
            .as_ref()
            .is_some_and(|cache| cache.key == key && passthrough_matches(&self.editor, cache))
        {
            return;
        }
        let (scene, diagnostics, reused_native) = derive(&self.editor, target);
        self.split_phase_scene = Some(SplitPhaseScene {
            key,
            reused_native,
            identity: Id::new(),
            scene,
            diagnostics,
        });
    }
}

fn native_category(model: &Model, id: Id) -> Option<&'static str> {
    if model.walls.contains_key(&id) {
        Some("Wall")
    } else if model.openings.contains_key(&id) {
        Some("Opening")
    } else if model.floors.contains_key(&id) {
        Some("Floor")
    } else if model.columns.contains_key(&id) {
        Some("Column")
    } else if model.casework.contains_key(&id) {
        Some("Casework")
    } else if model.stairs.contains_key(&id) {
        Some("Stair")
    } else if model.ramps.contains_key(&id) {
        Some("Ramp")
    } else if model.roofs.contains_key(&id) {
        Some("Roof")
    } else if model.curtain_systems.contains_key(&id) {
        Some("Curtain system")
    } else if model.ceilings.contains_key(&id) {
        Some("Ceiling")
    } else if model.railings.contains_key(&id) {
        Some("Railing")
    } else {
        None
    }
}

fn include_at_phase(model: &Model, id: Id, target: Id, diagnostics: &mut Vec<String>) -> bool {
    match physically_present(model, id, target) {
        Ok(present) => present,
        Err(error) => {
            diagnostics.push(format!(
                "{} {id}: {error}",
                native_category(model, id).unwrap_or("Element")
            ));
            false
        }
    }
}

fn reuse_mesh(
    editor: &Editor,
    id: Id,
    scene: &mut Scene,
    reused: &mut Vec<Id>,
    diagnostics: &mut Vec<String>,
) {
    if let Some(mesh) = editor.scene.get(&id) {
        scene.insert(id, mesh.clone());
        reused.push(id);
    } else {
        diagnostics.push(format!(
            "{} {id}: native geometry unavailable",
            native_category(editor.document.model(), id).unwrap_or("Element")
        ));
    }
}

fn passthrough_matches(editor: &Editor, cache: &SplitPhaseScene) -> bool {
    let model = editor.document.model();
    let native = |id: &Id| native_category(model, *id).is_some();
    editor
        .scene
        .iter()
        .filter(|(id, _)| !native(id))
        .eq(cache.scene.iter().filter(|(id, _)| !native(id)))
        && cache
            .reused_native
            .iter()
            .all(|id| editor.scene.get(id) == cache.scene.get(id))
}

fn walls_to_rebuild(model: &Model, included: &BTreeSet<Id>) -> BTreeSet<Id> {
    let mut walls: BTreeSet<_> = model
        .openings
        .values()
        .filter(|opening| !included.contains(&opening.id()))
        .map(|opening| opening.parameters.host)
        .collect();
    for join in model.wall_joins.values() {
        let members = join.parameters.members();
        if members.iter().any(|id| !included.contains(id)) {
            walls.extend(members);
        }
    }
    walls
}

pub(crate) fn physically_present(model: &Model, id: Id, target: Id) -> Result<bool> {
    Ok(matches!(
        model.phase_status(id, target)?,
        os_model::PhaseStatus::Existing
            | os_model::PhaseStatus::New
            | os_model::PhaseStatus::Temporary
    ))
}

pub(crate) fn physical_wall_membership(model: &Model, target: Id) -> (BTreeSet<Id>, Vec<String>) {
    let mut diagnostics = Vec::new();
    let mut included = BTreeSet::new();
    for &id in model.walls.keys() {
        match physically_present(model, id, target) {
            Ok(true) => {
                included.insert(id);
            }
            Ok(false) => {}
            Err(error) => diagnostics.push(format!("Wall {id}: {error}")),
        }
    }
    for opening in model.openings.values() {
        if !included.contains(&opening.parameters.host) {
            continue;
        }
        match physically_present(model, opening.id(), target) {
            Ok(true) => {
                included.insert(opening.id());
            }
            Ok(false) => {}
            Err(error) => diagnostics.push(format!("Opening {}: {error}", opening.id())),
        }
    }
    (included, diagnostics)
}

pub(crate) fn derive(editor: &Editor, target: Id) -> (Scene, Vec<String>, Vec<Id>) {
    let mut reused_native = Vec::new();
    let model = editor.document.model();
    // Only non-native/provider meshes pass through without physical filtering.
    let mut scene = editor
        .scene
        .iter()
        .filter(|(id, _)| native_category(model, **id).is_none())
        .map(|(id, mesh)| (*id, mesh.clone()))
        .collect::<Scene>();
    let (included, mut diagnostics) = physical_wall_membership(model, target);
    let rebuild = walls_to_rebuild(model, &included);
    for &id in model.walls.keys().filter(|id| included.contains(*id)) {
        if !rebuild.contains(&id) {
            reuse_mesh(editor, id, &mut scene, &mut reused_native, &mut diagnostics);
            continue;
        }
        match os_geometry::walls::NativeWall::from_model_scoped(model, id, &included)
            .and_then(|wall| wall.mesh())
        {
            Ok(mesh) => {
                scene.insert(id, mesh);
            }
            Err(error) => diagnostics.push(format!("Wall {id}: {error}")),
        }
    }
    for opening in model
        .openings
        .values()
        .filter(|opening| included.contains(&opening.id()))
    {
        if !scene.contains_key(&opening.parameters.host) {
            diagnostics.push(format!(
                "Opening {}: host geometry unavailable",
                opening.id()
            ));
            continue;
        }
        if let Some(mesh) = editor.scene.get(&opening.id()) {
            scene.insert(opening.id(), mesh.clone());
            reused_native.push(opening.id());
        } else {
            diagnostics.push(format!(
                "Opening {}: native geometry unavailable",
                opening.id()
            ));
        }
    }
    for &id in model
        .floors
        .keys()
        .chain(model.columns.keys())
        .chain(model.casework.keys())
        .chain(model.stairs.keys())
        .chain(model.ramps.keys())
        .chain(model.roofs.keys())
        .chain(model.curtain_systems.keys())
    {
        if include_at_phase(model, id, target, &mut diagnostics) {
            reuse_mesh(editor, id, &mut scene, &mut reused_native, &mut diagnostics);
        }
    }
    for railing in model.railings.values() {
        if include_at_phase(model, railing.id(), target, &mut diagnostics)
            && include_at_phase(model, railing.parameters.stair, target, &mut diagnostics)
        {
            if scene.contains_key(&railing.parameters.stair) {
                reuse_mesh(
                    editor,
                    railing.id(),
                    &mut scene,
                    &mut reused_native,
                    &mut diagnostics,
                );
            } else {
                diagnostics.push(format!(
                    "Railing {}: host stair geometry unavailable",
                    railing.id()
                ));
            }
        }
    }
    let mut ceilings = crate::project_links::LinkedCeilingResolver::default();
    for ceiling in model.ceilings.values() {
        let id = ceiling.id();
        if !include_at_phase(model, id, target, &mut diagnostics) {
            continue;
        }
        let Some(room) = ceiling.parameters.boundary_room else {
            reuse_mesh(editor, id, &mut scene, &mut reused_native, &mut diagnostics);
            continue;
        };
        if !include_at_phase(model, room, target, &mut diagnostics) {
            continue;
        }
        // An unresolved global room can resolve in a historical phase. That is
        // different from losing a mesh that should exist in the committed scene.
        if !editor.scene.contains_key(&id) && !editor.link_sources.is_attachment_snapshot() {
            if editor.pending_geometry.contains(&id) {
                diagnostics.push(format!(
                    "Ceiling {id}: native geometry unavailable (generation pending)"
                ));
                continue;
            }
            match ceilings.effective_parameters(editor, &ceiling.parameters) {
                Ok(None) => {}
                Ok(_) => {
                    diagnostics.push(format!("Ceiling {id}: native geometry unavailable"));
                    continue;
                }
                Err(error) => {
                    diagnostics.push(format!("Ceiling {id}: {error}"));
                    continue;
                }
            }
        }
        let mesh = ceilings
            .effective_parameters_at_phase(editor, &ceiling.parameters, target)
            .and_then(|parameters| {
                parameters
                    .map(|parameters| {
                        let level = model
                            .levels
                            .get(&parameters.level)
                            .ok_or_else(|| Error::Invalid("ceiling level missing".into()))?;
                        os_geometry::ceilings::ceiling_mesh(&parameters, level.parameters.elevation)
                    })
                    .transpose()
            });
        match mesh {
            Ok(Some(mesh)) => {
                scene.insert(id, mesh);
            }
            Ok(None) => diagnostics.push(format!(
                "Ceiling {id}: linked room boundary is unresolved at target phase"
            )),
            Err(error) => diagnostics.push(format!("Ceiling {id}: {error}")),
        }
    }
    (scene, diagnostics, reused_native)
}

#[cfg(test)]
pub(crate) mod tests;
