use super::*;
use os_geometry::plan::{HorizontalBasis, PlanRole};
use os_render::plan::{
    MAX_PLAN_ELEMENTS, PlanContext, PlanDrawing, PlanWallContact, clip_detail_line,
};
use os_render::sheet::PlanReferenceLine;

pub(crate) struct LinkPlanLayer {
    pub(crate) lines: Vec<PlanReferenceLine>,
    pub(crate) diagnostics: Vec<String>,
}

pub(super) struct Cache {
    context: PlanContext,
    // Restore can finish or fail without changing the host revision.
    sources: Vec<(Id, Option<Id>, Option<String>)>,
    layer: Rc<LinkPlanLayer>,
}

impl DesktopApp {
    pub(crate) fn project_link_plan(
        &self,
        context: PlanContext,
    ) -> Result<Option<Rc<super::LinkPlanLayer>>> {
        let doc = &self.editor.document;
        let model = doc.model();
        if model.project_links.is_empty() {
            return Ok(None);
        }
        os_core::ensure(
            context.session_id == doc.session_id() && context.model_revision == doc.revision(),
            "Linked plan context is stale",
        )?;
        let Some(view) = model.views.get(&context.view_id) else {
            return Err(Error::Invalid("Linked plan view missing".into()));
        };
        if view.parameters.kind != os_model::ViewKind::Plan {
            return Ok(None);
        }
        let settings = view
            .parameters
            .plan
            .ok_or_else(|| Error::Invalid("Plan settings missing".into()))?;
        os_core::ensure(
            self.editor.native_plan_context(context.view_id)? == context,
            "Linked plan settings are stale",
        )?;
        if !context.show_walls {
            return Ok(Some(Rc::new(LinkPlanLayer {
                lines: Vec::new(),
                diagnostics: Vec::new(),
            })));
        }
        let target = settings
            .target_phase
            .or_else(|| model.latest_phase())
            .ok_or_else(|| Error::Invalid("Host plan phase missing".into()))?;
        let accepted = |id: &Id, p: &ProjectLinkParams| {
            self.links.loaded.get(id).filter(|s| {
                self.links.owner.as_ref().is_some_and(|(session, path)| {
                    *session == context.session_id && path == &self.opened_path
                }) && s.editor.document.model().project.id() == p.source_project
                    && s.digest.eq_ignore_ascii_case(&p.source_sha256)
                    && s.locator == p.relative_path
            })
        };
        let sources = model
            .project_links
            .iter()
            .map(|(id, link)| {
                (
                    *id,
                    accepted(id, &link.parameters).map(|s| s.editor.document.session_id()),
                    self.links.issues.get(id).cloned(),
                )
            })
            .collect::<Vec<_>>();
        if let Some(cache) = self
            .links
            .plan_cache
            .borrow()
            .iter()
            .find(|cache| cache.context == context && cache.sources == sources)
        {
            return Ok(Some(cache.layer.clone()));
        }
        let mut layer = LinkPlanLayer {
            lines: Vec::new(),
            diagnostics: Vec::new(),
        };
        for (id, link) in &model.project_links {
            let p = &link.parameters;
            let begin = layer.lines.len();
            let result = (|| {
                let snapshot = accepted(id, p).ok_or_else(|| {
                    Error::Invalid(
                        self.links
                            .issues
                            .get(id)
                            .cloned()
                            .unwrap_or_else(|| "Source unavailable".into()),
                    )
                })?;
                let source = snapshot.editor.document.model();
                os_model::validate_project_link_phase_map(model, source, &p.phase_map)?;
                let phase = p
                    .phase_map
                    .get(&target)
                    .filter(|phase| source.phases.contains_key(*phase))
                    .ok_or_else(|| {
                        Error::Invalid("No valid source mapping for the host plan phase".into())
                    })?;
                capture(
                    source,
                    *phase,
                    p,
                    context,
                    settings.visibility,
                    &mut layer.lines,
                )?;
                Ok::<_, Error>(())
            })();
            if let Err(error) = result {
                layer.lines.truncate(begin);
                layer
                    .diagnostics
                    .push(format!("{} ({id}): {error}", p.relative_path));
            }
        }
        let layer = Rc::new(layer);
        let mut cache = self.links.plan_cache.borrow_mut();
        cache.retain(|entry| {
            entry.context.session_id == context.session_id
                && entry.context.model_revision == context.model_revision
                && entry.sources == sources
        });
        let mut retained_lines = cache.iter().map(|e| e.layer.lines.len()).sum::<usize>();
        while cache.len() >= 8 || retained_lines + layer.lines.len() > 4 * MAX_PLAN_ELEMENTS {
            if let Some(old) = cache.pop_front() {
                retained_lines -= old.layer.lines.len();
            } else {
                break;
            }
        }
        cache.push_back(Cache {
            context,
            sources,
            layer: layer.clone(),
        });
        Ok(Some(layer))
    }
}

fn capture(
    model: &Model,
    phase: Id,
    placement: &ProjectLinkParams,
    mut context: PlanContext,
    visibility: os_model::PlanVisibility,
    lines: &mut Vec<PlanReferenceLine>,
) -> Result<()> {
    os_core::ensure(
        model
            .walls
            .len()
            .saturating_add(model.openings.len())
            .saturating_add(model.wall_joins.len())
            <= MAX_PLAN_ELEMENTS,
        "Linked plan source exceeds element limit",
    )?;
    let (included, issues) = crate::viewport::physical_wall_membership(model, phase);
    if let Some(issue) = issues.into_iter().next() {
        return Err(Error::Invalid(issue));
    }
    let [x, y, z] = placement.translation;
    let placement_basis = HorizontalBasis {
        origin: Point2::new(x, y),
        rotation: placement.yaw,
    };
    context.basis = HorizontalBasis {
        origin: placement_basis.world_to_plane(context.basis.origin)?,
        rotation: context.basis.rotation - placement.yaw,
    };
    context.range = context.range.at_level(-z)?;
    context.annotation_crop = None;
    // Clip real edges after contact cleanup. Cropping a solid here would draw a false end cap.
    let mut uncut = context;
    uncut.crop = None;
    let mut cells = BTreeMap::new();
    let mut seams = BTreeMap::new();
    let mut cell_count = 0usize;
    for &id in model.walls.keys().filter(|id| included.contains(*id)) {
        let wall = os_geometry::walls::NativeWall::from_model_scoped(model, id, &included)?;
        if !wall.parameters.path.is_straight() {
            seams.insert(
                id,
                wall.seams()
                    .into_iter()
                    .map(|(a, b)| {
                        Ok((
                            context.basis.world_to_plane(a)?,
                            context.basis.world_to_plane(b)?,
                        ))
                    })
                    .collect::<Result<Vec<_>>>()?,
            );
        }
        let mut parts = Vec::new();
        for (layer, footprints) in wall.layer_plan_footprints(context.range, context.basis, None)? {
            cell_count = cell_count.saturating_add(footprints.len());
            os_core::ensure(
                cell_count <= MAX_PLAN_ELEMENTS,
                "Linked plan wall footprint limit exceeded",
            )?;
            let surface = os_geometry::SurfaceIdentity {
                layer: layer.id,
                material: layer.material,
            };
            parts.extend(footprints.into_iter().map(|f| (surface, f)));
        }
        cells.insert(id, parts);
    }
    let mut contacts = Vec::new();
    for join in model.wall_joins.values() {
        let p = &join.parameters;
        let members = p.members();
        if !members.iter().all(|id| included.contains(id)) {
            continue;
        }
        let owner = match *p {
            os_model::WallJoinParams::Butt { .. } => members[0].min(members[1]),
            os_model::WallJoinParams::Corner { owner, .. } => {
                if members[0] == owner {
                    members[1]
                } else {
                    members[0]
                }
            }
            os_model::WallJoinParams::Tee { branch, .. } => branch.wall,
        };
        let (a, b) = os_model::wall_join_trace_in_scope(model, p, Some(&included))?;
        contacts.push(PlanWallContact {
            members,
            owner,
            trace: (
                context.basis.world_to_plane(a)?,
                context.basis.world_to_plane(b)?,
            ),
        });
    }
    let drawing = PlanDrawing::from_layered_footprints(uncut, &cells, vec![])?
        .without_wall_seams(&seams)?
        .with_wall_join_graphics(&contacts, &cells)?;
    let mut stroke = |a: Point2, b: Point2, role: PlanRole| -> Result<()> {
        if let Some((start, end)) = clip_detail_line(context, a, b)? {
            os_core::ensure(
                lines.len() < MAX_PLAN_ELEMENTS,
                "Linked plan stroke limit exceeded",
            )?;
            lines.push(PlanReferenceLine { start, end, role });
        }
        Ok(())
    };
    for item in drawing.items(uncut)? {
        let vertices = item.footprint.vertices();
        for (i, &a) in vertices.iter().enumerate() {
            if !item.hidden_edges.contains(&i) {
                stroke(a, vertices[(i + 1) % vertices.len()], item.footprint.role)?;
            }
        }
        for &(a, b) in &item.split_edges {
            stroke(a, b, item.footprint.role)?;
        }
    }
    for opening in model
        .openings
        .values()
        .filter(|o| included.contains(&o.id()))
    {
        let p = model.resolve_opening(&opening.parameters)?;
        if !visibility.shows_opening(p.kind) {
            continue;
        }
        let wall = model.resolve_wall(p.host)?.parameters;
        let elevation = model.levels[&wall.level].parameters.elevation;
        for line in crate::opening_tools::plan_symbol(opening.id(), &p, &wall, elevation, uncut)? {
            stroke(line.start, line.end, line.role)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use os_geometry::plan::PlanCrop;

    #[test]
    fn mapped_apertures_rotate_translate_and_clip_in_host_plan_space() {
        let (editor, view, _, phases, _) = crate::viewport::split_phase_fixture();
        let model = editor.document.model();
        let mut context = editor.native_plan_context(view).unwrap();
        context.basis = HorizontalBasis::default();
        context.range = os_geometry::plan::PlanRange::default()
            .at_level(3.)
            .unwrap();
        context.crop = Some(PlanCrop {
            min: Point2::new(9.6, 20.2),
            max: Point2::new(10.4, 25.8),
        });
        let placement = ProjectLinkParams {
            relative_path: "linked.osb".into(),
            source_project: model.project.id(),
            source_sha256: "0".repeat(64),
            phase_map: Default::default(),
            translation: [10., 20., 3.],
            yaw: std::f64::consts::FRAC_PI_2,
            room_bounding: false,
            room_level_map: Default::default(),
        };
        let mut visibility = model.views[&view].parameters.plan.unwrap().visibility;
        visibility.windows = false;
        for (phase, expected) in [(phases[0], 4.8), (phases[1], 4.0)] {
            let mut lines = Vec::new();
            capture(model, phase, &placement, context, visibility, &mut lines).unwrap();
            let face = lines
                .iter()
                .filter(|l| {
                    l.role == PlanRole::Cut
                        && (l.start.x - 9.9).abs() < 1e-8
                        && (l.end.x - 9.9).abs() < 1e-8
                })
                .map(|l| l.start.distance(l.end))
                .sum::<f64>();
            assert!(
                (face - expected).abs() < 1e-7,
                "cut face {face}, expected {expected}"
            );
            let count = lines.len();
            visibility.windows = true;
            lines.clear();
            capture(model, phase, &placement, context, visibility, &mut lines).unwrap();
            assert!(lines.len() > count);
            for point in lines.iter().flat_map(|l| [l.start, l.end]) {
                assert!((9.6..=10.4).contains(&point.x) && (20.2..=25.8).contains(&point.y));
            }
            visibility.windows = false;
        }
        context.range = os_geometry::plan::PlanRange::default()
            .at_level(-5.)
            .unwrap();
        let mut lines = Vec::new();
        capture(
            model, phases[0], &placement, context, visibility, &mut lines,
        )
        .unwrap();
        assert!(lines.is_empty());
    }

    #[test]
    fn linked_plan_cache_tracks_restore_and_preserves_available_instances() {
        let temp = tempfile::tempdir().unwrap();
        let (mut source, _, _, source_phases, _) = crate::viewport::split_phase_fixture();
        source.save(&temp.path().join("source.osb")).unwrap();
        let (host, view, _, host_phases) = crate::plan::phase_tests::fixture();
        let mut app = DesktopApp::new().unwrap();
        app.editor = host;
        let path = temp.path().join("host.osb");
        app.editor.save(&path).unwrap();
        app.opened_path = Some(path);
        app.sync_project_links();
        let context = app.editor.native_plan_context(view).unwrap();
        assert!(app.project_link_plan(context).unwrap().is_none());
        let mut instances = Vec::new();
        for mapped in [true, false] {
            app.links.selected = None;
            app.links.path = "source.osb".into();
            app.review_project_link(false).unwrap();
            let review = app.links.review.as_mut().unwrap();
            review.params.phase_map.clear();
            if mapped {
                review
                    .params
                    .phase_map
                    .insert(host_phases[1], source_phases[0]);
            }
            app.apply_project_link().unwrap();
            instances.push(app.links.selected.unwrap());
        }
        let level = app.editor.document.model().views[&view]
            .parameters
            .level
            .unwrap();
        let other = app
            .editor
            .create_floor_plan("Alternate phase", level)
            .unwrap();
        crate::plan::phase_tests::set_phase(
            &mut app.editor,
            other,
            host_phases[0],
            os_model::PhaseFilter::ShowAll,
        );
        let context = app.editor.native_plan_context(view).unwrap();
        let mut forged = context;
        forged.basis.rotation += 0.5;
        assert!(app.project_link_plan(forged).is_err());
        let available = app.project_link_plan(context).unwrap().unwrap();
        assert!(!available.lines.is_empty());
        assert_eq!(available.diagnostics.len(), 1);
        assert!(available.diagnostics[0].contains("mapping"));
        let second = app
            .project_link_plan(app.editor.native_plan_context(other).unwrap())
            .unwrap()
            .unwrap();
        assert!(second.lines.is_empty());
        assert!(Rc::ptr_eq(
            &available,
            &app.project_link_plan(context).unwrap().unwrap()
        ));
        let snapshot = app.links.loaded.remove(&instances[0]).unwrap();
        let missing = app.project_link_plan(context).unwrap().unwrap();
        assert!(missing.lines.is_empty());
        assert_eq!(missing.diagnostics.len(), 2);
        app.links.loaded.insert(instances[0], snapshot);
        let restored = app.project_link_plan(context).unwrap().unwrap();
        assert_eq!(restored.lines.len(), available.lines.len());
        assert_eq!(restored.diagnostics, available.diagnostics);

        let id = instances[0];
        let mut parameters = app.editor.document.model().project_links[&id]
            .parameters
            .clone();
        parameters
            .phase_map
            .insert(host_phases[0], source_phases[2]);
        app.editor
            .document
            .execute(
                "Reverse chronology",
                vec![Command::UpdateProjectLink { id, parameters }],
            )
            .unwrap();
        let context = app.editor.native_plan_context(view).unwrap();
        let invalid = app.project_link_plan(context).unwrap().unwrap();
        assert!(invalid.lines.is_empty());
        assert!(
            invalid
                .diagnostics
                .iter()
                .any(|d| d.contains("chronological"))
        );
        let mut parameters = app.editor.document.model().views[&view].parameters.clone();
        parameters.plan.as_mut().unwrap().visibility.walls = false;
        app.editor
            .command(
                "Hide walls",
                Command::UpdateView {
                    id: view,
                    parameters,
                },
            )
            .unwrap();
        let hidden = app
            .project_link_plan(app.editor.native_plan_context(view).unwrap())
            .unwrap()
            .unwrap();
        assert!(hidden.lines.is_empty() && hidden.diagnostics.is_empty());
    }
}
