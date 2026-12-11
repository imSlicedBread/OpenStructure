use super::*;

#[derive(PartialEq, Eq)]
struct Key {
    session: Id,
    revision: u64,
    target: Option<Id>,
    host_ids: Vec<Id>,
    selected: Option<Id>,
}

pub(crate) struct Layer {
    key: Key,
    pub(crate) identity: Id,
    pub(crate) scene: Scene,
    pub(crate) picks: Rc<BTreeMap<Id, (Id, Id)>>,
    pub(crate) colors: BTreeMap<Id, [u8; 3]>,
    pub(crate) diagnostics: Vec<String>,
}

fn render_id(used: &mut BTreeSet<Id>) -> Id {
    loop {
        let id = Id::new();
        if used.insert(id) {
            return id;
        }
    }
}

impl DesktopApp {
    pub(crate) fn refresh_project_link_layer(&mut self) {
        let model = self.editor.document.model();
        if model.project_links.is_empty() {
            self.links.layer = None;
            return;
        }
        let target = if self.plans.active.is_none() && self.plans.active_sheet.is_none() {
            self.standalone_phase_target()
        } else {
            self.pinned_plan_phase()
                .filter(|_| self.plans.split)
                .map(|(_, phase)| phase)
        };
        let host = self
            .split_phase_scene
            .as_ref()
            .map_or(&self.editor.scene, |s| &s.scene);
        let key = Key {
            session: self.editor.document.session_id(),
            revision: self.editor.document.revision(),
            target,
            host_ids: host.keys().copied().collect(),
            selected: self.selected,
        };
        if self
            .links
            .layer
            .as_ref()
            .is_some_and(|layer| layer.key == key)
        {
            return;
        }
        let mut used = host
            .keys()
            .copied()
            .chain(self.selected)
            .chain(model.materials.keys().copied())
            .collect::<BTreeSet<_>>();
        let mut scene = Scene::new();
        let mut picks = BTreeMap::new();
        let mut colors = BTreeMap::new();
        let mut swatches = BTreeMap::new();
        let mut diagnostics = Vec::new();
        let mut remaining_triangles = 2_000_000usize;
        let mut remaining_vertices = 2_000_000usize;
        let mut placements = super::nested::Placements::new(model);
        for (&instance, record) in &model.project_links {
            let params = &record.parameters;
            if let Some(source) = self.links.loaded.get(&instance).filter(|s| {
                s.digest.eq_ignore_ascii_case(&params.source_sha256)
                    && s.locator == params.relative_path
                    && s.editor.document.model().project.id() == params.source_project
            }) {
                placements.add(instance, params, source);
            } else {
                diagnostics.push(format!(
                    "{}: {}",
                    params.relative_path,
                    self.links
                        .issues
                        .get(&instance)
                        .map_or("source not loaded", String::as_str)
                ));
            }
        }
        diagnostics.extend(placements.diagnostics);
        'placements: for placement in placements.links {
            let params = &placement.params;
            let label = &placement.label;
            let source = placement.editor;
            let source_model = source.document.model();
            let scoped;
            let mut aggregate_ceilings = Scene::new();
            let mut replace_room_ceilings = false;
            let source_scene = if let Some(host_phase) = target {
                if let Err(error) = os_model::validate_project_link_phase_map(
                    model,
                    source_model,
                    &params.phase_map,
                ) {
                    diagnostics.push(format!("{}: {error}", label));
                    continue;
                }
                let Some(&mapped) = params
                    .phase_map
                    .get(&host_phase)
                    .filter(|p| source_model.phases.contains_key(*p))
                else {
                    diagnostics.push(format!(
                        "{}: no valid source mapping for the active phase",
                        label
                    ));
                    continue;
                };
                let (meshes, issues, _) = crate::viewport::derive_link_phase(source, mapped);
                diagnostics.extend(
                    issues
                        .into_iter()
                        .map(|issue| format!("{}: {issue}", label)),
                );
                scoped = meshes;
                &scoped
            } else {
                replace_room_ceilings = source_model
                    .project_link_attachments
                    .iter()
                    .any(|id| source_model.project_links[id].parameters.room_bounding);
                if replace_room_ceilings {
                    let mut resolver = super::LinkedCeilingResolver::default();
                    let mut room_triangles = remaining_triangles;
                    let mut room_vertices = remaining_vertices;
                    for ceiling in source_model
                        .ceilings
                        .values()
                        .filter(|ceiling| ceiling.parameters.boundary_room.is_some())
                    {
                        let id = ceiling.id();
                        match resolver.mesh(source, &ceiling.parameters) {
                            Ok(Some(mesh)) => {
                                if mesh.triangles.len() > room_triangles
                                    || mesh.vertices.len() > room_vertices
                                {
                                    diagnostics.push(format!(
                                        "{label}: linked room ceiling geometry limit exceeded"
                                    ));
                                    continue 'placements;
                                }
                                room_triangles -= mesh.triangles.len();
                                room_vertices -= mesh.vertices.len();
                                aggregate_ceilings.insert(id, mesh);
                            }
                            Ok(None) => {}
                            Err(error) => {
                                diagnostics.push(format!("{label}: Ceiling {id}: {error}"))
                            }
                        }
                    }
                }
                &source.scene
            };
            if !source_model.extensions.is_empty() {
                diagnostics.push(format!(
                    "{}: source extension geometry is unavailable",
                    label
                ));
            }
            if target.is_none()
                && source_model
                    .walls
                    .keys()
                    .any(|id| !source_scene.contains_key(id))
            {
                diagnostics.push(format!(
                    "{}: ambiguous wall geometry; choose a mapped phase",
                    label
                ));
            }
            let meshes = source_scene
                .iter()
                .filter(|(id, _)| {
                    !replace_room_ceilings
                        || source_model
                            .ceilings
                            .get(id)
                            .is_none_or(|ceiling| ceiling.parameters.boundary_room.is_none())
                })
                .chain(&aggregate_ceilings);
            let (triangles, vertices) =
                meshes.clone().fold((0usize, 0usize), |(t, v), (_, mesh)| {
                    (
                        t.saturating_add(mesh.triangles.len()),
                        v.saturating_add(mesh.vertices.len()),
                    )
                });
            if triangles > remaining_triangles || vertices > remaining_vertices {
                diagnostics.push(format!(
                    "{}: linked viewport geometry limit exceeded",
                    label
                ));
                continue;
            }
            remaining_triangles -= triangles;
            remaining_vertices -= vertices;
            let (sin, cos) = params.yaw.sin_cos();
            let [x, y, z] = params.translation;
            for (&entity, mesh) in meshes {
                if source_model
                    .openings
                    .get(&entity)
                    .is_some_and(|o| !source_scene.contains_key(&o.parameters.host))
                {
                    continue;
                }
                let mut mesh = mesh.clone();
                for vertex in &mut mesh.vertices {
                    *vertex = Vec3::new(
                        x + cos * vertex.x - sin * vertex.y,
                        y + sin * vertex.x + cos * vertex.y,
                        z + vertex.z,
                    );
                }
                for surface in &mut mesh.surfaces {
                    if let Some(color) = surface.color_in(source_model) {
                        let token = *swatches
                            .entry(color)
                            .or_insert_with(|| render_id(&mut used));
                        colors.insert(token, color);
                        surface.layer = None;
                        surface.material = Some(token);
                    }
                }
                let token = render_id(&mut used);
                picks.insert(token, (placement.instance, entity));
                scene.insert(token, mesh);
            }
        }
        self.links.layer = Some(Layer {
            key,
            identity: Id::new(),
            scene,
            colors,
            picks: Rc::new(picks),
            diagnostics,
        });
    }
}
