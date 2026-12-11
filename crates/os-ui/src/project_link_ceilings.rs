//! Host ceiling geometry resolved from the same accepted room inputs as plans.
use super::*;
use os_geometry::ceilings::{CeilingResolver, ceiling_mesh};
use os_model::CeilingParams;

#[derive(Default)]
pub(crate) struct LinkedCeilingResolver {
    native: CeilingResolver,
}

impl LinkedCeilingResolver {
    fn capture(
        &mut self,
        editor: &Editor,
        parameters: &CeilingParams,
        target: Option<Id>,
    ) -> Result<()> {
        if parameters.boundary_room.is_some()
            && editor
                .document
                .model()
                .project_links
                .values()
                .any(|link| link.parameters.room_bounding)
            && !self
                .native
                .has_qualified_room_inputs(parameters.level, target)
        {
            let inputs = editor.room_boundary_inputs(parameters.level, target)?;
            let paths = inputs
                .diagnostic
                .is_none()
                .then_some(inputs.paths.as_slice());
            self.native
                .set_qualified_room_inputs(parameters.level, target, paths);
        }
        Ok(())
    }

    pub(crate) fn effective_parameters(
        &mut self,
        editor: &Editor,
        parameters: &CeilingParams,
    ) -> Result<Option<CeilingParams>> {
        self.capture(editor, parameters, None)?;
        self.native
            .effective_parameters(editor.document.model(), parameters)
    }

    pub(crate) fn effective_parameters_at_phase(
        &mut self,
        editor: &Editor,
        parameters: &CeilingParams,
        target: Id,
    ) -> Result<Option<CeilingParams>> {
        self.capture(editor, parameters, Some(target))?;
        self.native
            .effective_parameters_at_phase(editor.document.model(), parameters, target)
    }

    pub(crate) fn resolved_room_boundary_at_phase(
        &mut self,
        editor: &Editor,
        parameters: &CeilingParams,
        target: Id,
    ) -> Result<Option<Vec<Point2>>> {
        self.capture(editor, parameters, Some(target))?;
        self.native
            .resolved_room_boundary_at_phase(editor.document.model(), parameters, target)
    }

    pub(crate) fn mesh(
        &mut self,
        editor: &Editor,
        parameters: &CeilingParams,
    ) -> Result<Option<os_geometry::Mesh>> {
        self.effective_parameters(editor, parameters)?
            .map(|effective| {
                let level = &editor.document.model().levels[&effective.level];
                ceiling_mesh(&effective, level.parameters.elevation)
            })
            .transpose()
    }
}

impl Editor {
    pub(super) fn refresh_room_source_ceilings(&mut self) {
        let mut resolver = LinkedCeilingResolver::default();
        for ceiling in self
            .document
            .model()
            .ceilings
            .values()
            .filter(|c| c.parameters.boundary_room.is_some())
        {
            let id = ceiling.id();
            self.scene.remove(&id);
            match resolver.mesh(self, &ceiling.parameters) {
                Ok(mesh) => {
                    if let Some(mesh) = mesh {
                        self.scene.insert(id, mesh);
                    }
                    self.pending_geometry.remove(&id);
                }
                Err(_) => {
                    self.pending_geometry.insert(id);
                }
            }
        }
    }
}
