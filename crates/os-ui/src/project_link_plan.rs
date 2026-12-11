use super::*;
use os_geometry::plan::{HorizontalBasis, PlanRole};
use os_render::plan::{
    MAX_PLAN_ELEMENTS, PlanContext, PlanDrawing, PlanWallContact, clip_detail_line,
};
use os_render::sheet::PlanReferenceLine;

pub(crate) struct LinkDrawingLayer {
    pub(crate) lines: Vec<PlanReferenceLine>,
    pub(crate) diagnostics: Vec<String>,
}

impl LinkDrawingLayer {
    fn capture_category(
        &mut self,
        label: &str,
        capture: impl FnOnce(&mut Vec<PlanReferenceLine>) -> Result<()>,
    ) {
        let begin = self.lines.len();
        if let Err(error) = capture(&mut self.lines) {
            self.lines.truncate(begin);
            self.diagnostics.push(format!("{label}: {error}"));
        }
    }
}

pub(super) struct Cache {
    context: PlanContext,
    // Restore can finish or fail without changing the host revision.
    sources: Vec<(Id, Option<Id>, Option<String>)>,
    layer: Rc<LinkDrawingLayer>,
}

impl DesktopApp {
    pub(crate) fn project_link_drawing(
        &self,
        context: PlanContext,
    ) -> Result<Option<Rc<super::LinkDrawingLayer>>> {
        let doc = &self.editor.document;
        let model = doc.model();
        if model.project_links.is_empty() {
            return Ok(None);
        }
        os_core::ensure(
            context.session_id == doc.session_id() && context.model_revision == doc.revision(),
            "Linked drawing context is stale",
        )?;
        let Some(view) = model.views.get(&context.view_id) else {
            return Err(Error::Invalid("Linked drawing view missing".into()));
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
        let target = settings
            .target_phase
            .or_else(|| model.latest_phase())
            .ok_or_else(|| Error::Invalid("Host plan phase missing".into()))?;
        let hidden = model.plan_hidden_project_links.get(&context.view_id);
        let visible_links = model
            .project_links
            .iter()
            .filter(|(id, _)| hidden.is_none_or(|links| !links.contains(*id)));
        if visible_links.clone().next().is_none() {
            return Ok(None);
        }
        let floor_plan = settings.view_type == os_model::PlanViewType::FloorPlan;
        let show_ceilings = settings.view_type == os_model::PlanViewType::ReflectedCeilingPlan
            && settings.visibility.ceilings;
        if !floor_plan
            && !show_ceilings
            && !context.show_walls
            && !visible_links
                .clone()
                .any(|(_, link)| link.parameters.room_bounding)
        {
            return Ok(Some(Rc::new(LinkDrawingLayer {
                lines: Vec::new(),
                diagnostics: Vec::new(),
            })));
        }
        let accepted = |id: &Id, p: &ProjectLinkParams| {
            self.links.loaded.get(id).filter(|s| {
                self.links.owner.as_ref().is_some_and(|(session, path)| {
                    *session == context.session_id && path == &self.opened_path
                }) && s.editor.document.model().project.id() == p.source_project
                    && s.digest.eq_ignore_ascii_case(&p.source_sha256)
                    && s.locator == p.relative_path
            })
        };
        let sources = visible_links
            .clone()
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
        let mut layer = LinkDrawingLayer {
            lines: Vec::new(),
            diagnostics: Vec::new(),
        };
        let level = view
            .parameters
            .level
            .ok_or_else(|| Error::Invalid("Host plan level missing".into()))?;
        let mut placements = super::nested::Placements::new(model);
        for (id, link) in visible_links {
            let p = &link.parameters;
            let separators = p.room_bounding && p.room_level_map.get(&level) != Some(&None);
            if !floor_plan && !show_ceilings && !context.show_walls && !separators {
                continue;
            }
            if let Some(snapshot) = accepted(id, p) {
                placements.add(*id, p, snapshot);
                if separators {
                    layer.capture_category(&p.relative_path, |lines| {
                        use super::rooms::{RoomLinkContext, visit_room_link};
                        visit_room_link(
                            snapshot,
                            model,
                            p,
                            *id,
                            RoomLinkContext::new(level, target),
                            &mut |source, resolved| {
                                capture_separators(source, resolved, context, lines)
                            },
                        )
                    });
                }
            } else {
                let issue = self
                    .links
                    .issues
                    .get(id)
                    .map_or("Source unavailable", String::as_str);
                layer
                    .diagnostics
                    .push(format!("{} ({id}): {issue}", p.relative_path));
            }
        }
        layer.diagnostics.extend(placements.diagnostics);
        for placement in placements.links {
            let p = &placement.params;
            let label = &placement.label;
            let result = (|| {
                let source = placement.editor.document.model();
                let columns = floor_plan
                    && source
                        .columns
                        .values()
                        .any(|c| c.header.type_id == "core.column");
                let floors = floor_plan
                    && source
                        .floors
                        .values()
                        .any(|floor| floor.header.type_id == "core.floor");
                let stairs = floor_plan
                    && source
                        .stairs
                        .values()
                        .any(|stair| stair.header.type_id == "core.stair");
                let curtains = floor_plan
                    && source
                        .curtain_systems
                        .values()
                        .any(|curtain| curtain.header.type_id == "core.curtain_system");
                let roofs = floor_plan
                    && source
                        .roofs
                        .values()
                        .any(|roof| roof.header.type_id == "core.roof");
                let casework = floor_plan
                    && source
                        .casework
                        .values()
                        .any(|item| item.header.type_id == "core.casework");
                let ramps = floor_plan
                    && source
                        .ramps
                        .values()
                        .any(|ramp| ramp.header.type_id == "core.ramp");
                let railings = stairs
                    && source
                        .railings
                        .values()
                        .any(|railing| railing.header.type_id == "core.railing");
                let ceilings = show_ceilings
                    && source
                        .ceilings
                        .values()
                        .any(|ceiling| ceiling.header.type_id == "core.ceiling");
                if !context.show_walls
                    && !stairs
                    && !ramps
                    && !curtains
                    && !roofs
                    && !casework
                    && !ceilings
                    && !floors
                    && !columns
                {
                    return Ok(());
                }
                let phase = mapped_source_phase(model, source, p, target)?;
                if context.show_walls {
                    layer.capture_category(label, |lines| {
                        capture(source, phase, p, context, settings.visibility, lines)
                    });
                }
                if columns {
                    layer.capture_category(label, |lines| {
                        capture_columns(source, phase, settings.phase_filter, p, context, lines)
                    });
                }

                if floors {
                    layer.capture_category(label, |lines| {
                        capture_floors(source, phase, settings.phase_filter, p, context, lines)
                    });
                }
                if ceilings {
                    layer.capture_category(label, |lines| {
                        capture_ceilings(
                            placement.editor,
                            phase,
                            settings.phase_filter,
                            p,
                            context,
                            lines,
                        )
                    });
                }
                if stairs {
                    layer.capture_category(label, |lines| {
                        capture_stairs(source, phase, settings.phase_filter, p, context, lines)
                    });
                }
                if railings {
                    layer.capture_category(label, |lines| {
                        capture_railings(source, phase, settings.phase_filter, p, context, lines)
                    });
                }
                if ramps {
                    layer.capture_category(label, |lines| {
                        capture_ramps(source, phase, settings.phase_filter, p, context, lines)
                    });
                }
                if roofs {
                    layer.capture_category(label, |lines| {
                        capture_roofs(source, phase, settings.phase_filter, p, context, lines)
                    });
                }
                if casework {
                    layer.capture_category(label, |lines| {
                        capture_casework(source, phase, settings.phase_filter, p, context, lines)
                    });
                }
                if curtains {
                    layer.capture_category(label, |lines| {
                        capture_curtains(source, phase, settings.phase_filter, p, context, lines)
                    });
                }
                Ok::<_, Error>(())
            })();
            if let Err(error) = result {
                layer.diagnostics.push(format!("{label}: {error}"));
            }
        }
        let layer = Rc::new(layer);
        let mut cache = self.links.plan_cache.borrow_mut();
        cache.retain(|entry| {
            entry.context.session_id == context.session_id
                && entry.context.model_revision == context.model_revision
                && (entry.context.view_id != context.view_id || entry.sources == sources)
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

fn mapped_source_phase(
    host: &Model,
    source: &Model,
    placement: &ProjectLinkParams,
    target: Id,
) -> Result<Id> {
    os_model::validate_project_link_phase_map(host, source, &placement.phase_map)?;
    placement
        .phase_map
        .get(&target)
        .copied()
        .ok_or_else(|| Error::Invalid("No valid source mapping for the host drawing phase".into()))
}

fn source_plan_context(
    mut context: PlanContext,
    placement: &ProjectLinkParams,
) -> Result<PlanContext> {
    let [x, y, _] = placement.translation;
    let placement_basis = HorizontalBasis {
        origin: Point2::new(x, y),
        rotation: placement.yaw,
    };
    context.basis = HorizontalBasis {
        origin: placement_basis.world_to_plane(context.basis.origin)?,
        rotation: context.basis.rotation - placement.yaw,
    };

    context.annotation_crop = None;
    Ok(context)
}

fn push_outline_edge(
    context: PlanContext,
    a: Point2,
    b: Point2,
    role: PlanRole,
    lines: &mut Vec<PlanReferenceLine>,
) -> Result<()> {
    if let Some((start, end)) = clip_detail_line(context, a, b)? {
        os_core::ensure(
            lines.len() < MAX_PLAN_ELEMENTS,
            "Linked plan stroke limit exceeded",
        )?;
        lines.push(PlanReferenceLine {
            start,
            end,
            role,
            room_separator: false,
        });
    }
    Ok(())
}

fn placed_plan_context(context: PlanContext, placement: &ProjectLinkParams) -> Result<PlanContext> {
    let mut context = source_plan_context(context, placement)?;
    context.range = context.range.at_level(-placement.translation[2])?;
    Ok(context)
}

fn capture_stairs(
    source: &Model,
    phase: Id,
    filter: os_model::PhaseFilter,
    placement: &ProjectLinkParams,
    context: PlanContext,
    lines: &mut Vec<PlanReferenceLine>,
) -> Result<()> {
    os_core::ensure(
        source.stairs.len() <= MAX_PLAN_ELEMENTS,
        "Linked plan stair limit exceeded",
    )?;
    let context = placed_plan_context(context, placement)?;
    for stair in source
        .stairs
        .values()
        .filter(|stair| stair.header.type_id == "core.stair")
    {
        if !filter.includes(source.phase_status(stair.id(), phase)?) {
            continue;
        }
        let parameters = &stair.parameters;
        let elevation = |level: Id| {
            source
                .levels
                .get(&level)
                .map(|level| level.parameters.elevation)
                .ok_or_else(|| Error::Invalid("Linked stair level missing".into()))
        };
        let item = crate::plan::project_stair_for_plan(
            stair.id(),
            parameters,
            elevation(parameters.lower_level)?,
            elevation(parameters.upper_level)?,
            context,
        )?;
        for line in item.visible_strokes() {
            push_outline_edge(context, line.start, line.end, line.role, lines)?;
        }
    }
    Ok(())
}

fn capture_ramps(
    source: &Model,
    phase: Id,
    filter: os_model::PhaseFilter,
    placement: &ProjectLinkParams,
    context: PlanContext,
    lines: &mut Vec<PlanReferenceLine>,
) -> Result<()> {
    os_core::ensure(
        source.ramps.len() <= MAX_PLAN_ELEMENTS,
        "Linked plan ramp limit exceeded",
    )?;
    let context = placed_plan_context(context, placement)?;
    let elevation = |level: Id| {
        source
            .levels
            .get(&level)
            .map(|level| level.parameters.elevation)
            .ok_or_else(|| Error::Invalid("Linked ramp level missing".into()))
    };
    for ramp in source
        .ramps
        .values()
        .filter(|ramp| ramp.header.type_id == "core.ramp")
    {
        if !filter.includes(source.phase_status(ramp.id(), phase)?) {
            continue;
        }
        let parameters = &ramp.parameters;
        let Some(item) = os_render::plan::PlanRampItem::from_plan_data(
            ramp.id(),
            parameters,
            elevation(parameters.lower_level)?,
            elevation(parameters.upper_level)?,
            context,
        )?
        else {
            continue;
        };
        for line in item.visible_strokes() {
            push_outline_edge(context, line.start, line.end, line.role, lines)?;
        }
    }
    Ok(())
}

fn capture_railings(
    source: &Model,
    phase: Id,
    filter: os_model::PhaseFilter,
    placement: &ProjectLinkParams,
    context: PlanContext,
    lines: &mut Vec<PlanReferenceLine>,
) -> Result<()> {
    os_core::ensure(
        source.railings.len() <= MAX_PLAN_ELEMENTS,
        "Linked plan railing limit exceeded",
    )?;
    let context = placed_plan_context(context, placement)?;
    let mut segment_count = 0usize;
    for railing in source
        .railings
        .values()
        .filter(|railing| railing.header.type_id == "core.railing")
    {
        if !filter.includes(source.phase_status(railing.id(), phase)?) {
            continue;
        }
        let host = source
            .stairs
            .get(&railing.parameters.stair)
            .ok_or_else(|| Error::Invalid("Linked railing stair missing".into()))?;
        if host.header.type_id != "core.stair"
            || !filter.includes(source.phase_status(host.id(), phase)?)
        {
            continue;
        }
        let geometry = os_geometry::railings::railing_geometry(&railing.parameters, source)?;
        let features = crate::plan::railing_plan_lines(railing.id(), &geometry.members, context)?;
        segment_count = segment_count.saturating_add(features.len());
        os_core::ensure(
            segment_count <= MAX_PLAN_ELEMENTS,
            "Linked railing plan segment limit exceeded",
        )?;
        for line in features {
            push_outline_edge(context, line.start, line.end, line.role, lines)?;
        }
    }
    Ok(())
}

fn capture_columns(
    source: &Model,
    phase: Id,
    filter: os_model::PhaseFilter,
    placement: &ProjectLinkParams,
    context: PlanContext,
    lines: &mut Vec<PlanReferenceLine>,
) -> Result<()> {
    os_core::ensure(
        source.columns.len() <= MAX_PLAN_ELEMENTS,
        "Linked plan column limit exceeded",
    )?;
    let context = placed_plan_context(context, placement)?;
    for column in source
        .columns
        .values()
        .filter(|column| column.header.type_id == "core.column")
    {
        if !filter.includes(source.phase_status(column.id(), phase)?) {
            continue;
        }
        let parameters = &column.parameters;
        let level = source
            .levels
            .get(&parameters.level)
            .ok_or_else(|| Error::Invalid("Linked column level missing".into()))?;
        let solid = os_geometry::columns::column_solid(parameters, level.parameters.elevation)?;
        push_rectangular_outline(context, &solid, lines)?;
    }
    Ok(())
}

fn push_rectangular_outline(
    context: PlanContext,
    solid: &os_geometry::Solid,
    lines: &mut Vec<PlanReferenceLine>,
) -> Result<()> {
    // Clip the four projected edges separately to avoid outlining the crop boundary.
    if let Some(footprint) =
        os_geometry::plan::rectangular_plan(solid, context.range, context.basis, None)?
    {
        let vertices = footprint.vertices();
        for (&a, &b) in vertices.iter().zip(vertices.iter().cycle().skip(1)) {
            push_outline_edge(context, a, b, footprint.role, lines)?;
        }
    }
    Ok(())
}

fn capture_casework(
    source: &Model,
    phase: Id,
    filter: os_model::PhaseFilter,
    placement: &ProjectLinkParams,
    context: PlanContext,
    lines: &mut Vec<PlanReferenceLine>,
) -> Result<()> {
    os_core::ensure(
        source.casework.len() <= MAX_PLAN_ELEMENTS,
        "Linked plan casework limit exceeded",
    )?;
    let context = placed_plan_context(context, placement)?;
    for item in source
        .casework
        .values()
        .filter(|item| item.header.type_id == "core.casework")
    {
        if !filter.includes(source.phase_status(item.id(), phase)?) {
            continue;
        }
        let parameters = &item.parameters;
        let level = source
            .levels
            .get(&parameters.level)
            .ok_or_else(|| Error::Invalid("Linked casework level missing".into()))?;
        let casework_type = source
            .casework_types
            .get(&parameters.type_id)
            .ok_or_else(|| Error::Invalid("Linked casework type missing".into()))?;
        let solid = os_geometry::casework::casework_solid(
            parameters,
            &casework_type.parameters,
            level.parameters.elevation,
        )?;
        push_rectangular_outline(context, &solid, lines)?;
    }
    Ok(())
}

fn capture_curtains(
    source: &Model,
    phase: Id,
    filter: os_model::PhaseFilter,
    placement: &ProjectLinkParams,
    context: PlanContext,
    lines: &mut Vec<PlanReferenceLine>,
) -> Result<()> {
    os_core::ensure(
        source.curtain_systems.len() <= os_model::MAX_CURTAIN_SYSTEMS,
        "Linked plan curtain system limit exceeded",
    )?;
    let context = placed_plan_context(context, placement)?;
    let mut segment_count = 0usize;
    for curtain in source
        .curtain_systems
        .values()
        .filter(|curtain| curtain.header.type_id == "core.curtain_system")
    {
        if !filter.includes(source.phase_status(curtain.id(), phase)?) {
            continue;
        }
        let parameters = &curtain.parameters;
        let components = parameters.resolve(source)?;
        segment_count = segment_count.saturating_add(components.len().saturating_mul(4));
        os_core::ensure(
            segment_count <= MAX_PLAN_ELEMENTS,
            "Linked curtain plan segment limit exceeded",
        )?;
        let level = source
            .levels
            .get(&parameters.level)
            .ok_or_else(|| Error::Invalid("Linked curtain level missing".into()))?;
        for line in crate::plan::curtain_plan_lines(
            curtain.id(),
            parameters,
            &components,
            level.parameters.elevation,
            context,
        )? {
            push_outline_edge(context, line.start, line.end, line.role, lines)?;
        }
    }
    Ok(())
}

fn capture_roofs(
    source: &Model,
    phase: Id,
    filter: os_model::PhaseFilter,
    placement: &ProjectLinkParams,
    context: PlanContext,
    lines: &mut Vec<PlanReferenceLine>,
) -> Result<()> {
    os_core::ensure(
        source.roofs.len() <= MAX_PLAN_ELEMENTS,
        "Linked plan roof limit exceeded",
    )?;
    let context = placed_plan_context(context, placement)?;
    let mut uncut = context;
    uncut.crop = None;
    let mut triangles = 0usize;
    let mut cells = 0usize;
    for roof in source
        .roofs
        .values()
        .filter(|roof| roof.header.type_id == "core.roof")
    {
        if !filter.includes(source.phase_status(roof.id(), phase)?) {
            continue;
        }
        let parameters = &roof.parameters;
        let level = source
            .levels
            .get(&parameters.level)
            .ok_or_else(|| Error::Invalid("Linked roof level missing".into()))?;
        // Bridging each hole adds two vertices; each cap triangle can span four range bands.
        let vertices = parameters
            .holes
            .iter()
            .fold(parameters.boundary.len(), |n, hole| {
                n.saturating_add(hole.len()).saturating_add(2)
            });
        let cap_triangles = vertices.saturating_sub(2);
        triangles = triangles.saturating_add(cap_triangles);
        os_core::ensure(
            cap_triangles.saturating_mul(4) <= MAX_PLAN_ELEMENTS
                && triangles <= os_render::plan::MAX_PLAN_FLOOR_TRIANGLES,
            "Linked roof projection budget exceeded",
        )?;
        let plan = os_geometry::roofs::roof_plan(
            parameters,
            level.parameters.elevation,
            uncut.range,
            uncut.basis,
            None,
        )?;
        cells = cells.saturating_add(plan.footprints.len());
        os_core::ensure(
            cells <= MAX_PLAN_ELEMENTS,
            "Linked roof footprint limit exceeded",
        )?;
        let surface = os_geometry::SurfaceIdentity {
            layer: None,
            material: parameters.material,
        };
        let footprints = plan.footprints.into_iter().map(|f| (surface, f)).collect();
        let drawing = PlanDrawing::from_layered_footprints(
            uncut,
            &BTreeMap::from([(roof.id(), footprints)]),
            vec![],
        )?
        .without_wall_seams(&BTreeMap::from([(roof.id(), plan.seams)]))?;
        for item in drawing.items(uncut)? {
            for (a, b) in item.outline() {
                push_outline_edge(context, a, b, item.footprint.role, lines)?;
            }
        }
    }
    Ok(())
}

fn capture_floors(
    source: &Model,
    phase: Id,
    filter: os_model::PhaseFilter,
    placement: &ProjectLinkParams,
    context: PlanContext,
    lines: &mut Vec<PlanReferenceLine>,
) -> Result<()> {
    os_core::ensure(
        source.floors.len() <= MAX_PLAN_ELEMENTS,
        "Linked plan floor limit exceeded",
    )?;
    let context = source_plan_context(context, placement)?;
    let range = context.range.at_level(-placement.translation[2])?;
    for floor in source
        .floors
        .values()
        .filter(|floor| floor.header.type_id == "core.floor")
    {
        if !filter.includes(source.phase_status(floor.id(), phase)?) {
            continue;
        }
        let parameters = &floor.parameters;
        let level = source
            .levels
            .get(&parameters.level)
            .ok_or_else(|| Error::Invalid("Linked floor level missing".into()))?;
        let top = level.parameters.elevation + parameters.top_offset;
        let role =
            match os_geometry::plan::vertical_span_role(top - parameters.thickness, top, range)? {
                None => continue,
                Some(PlanRole::Overhead) => PlanRole::Overhead,
                Some(_) => PlanRole::Projected,
            };
        push_outline_rings(
            context,
            &parameters.boundary,
            &parameters.holes,
            role,
            lines,
        )?;
    }
    Ok(())
}

fn capture_ceilings(
    editor: &Editor,
    phase: Id,
    filter: os_model::PhaseFilter,
    placement: &ProjectLinkParams,
    context: PlanContext,
    lines: &mut Vec<PlanReferenceLine>,
) -> Result<()> {
    let source = editor.document.model();
    os_core::ensure(
        source.ceilings.len() <= MAX_PLAN_ELEMENTS,
        "Linked plan ceiling limit exceeded",
    )?;
    let context = source_plan_context(context, placement)?;
    let range = context.range.at_level(-placement.translation[2])?;
    let mut resolver = super::LinkedCeilingResolver::default();
    for ceiling in source
        .ceilings
        .values()
        .filter(|ceiling| ceiling.header.type_id == "core.ceiling")
    {
        if !filter.includes(source.phase_status(ceiling.id(), phase)?) {
            continue;
        }
        let Some(parameters) =
            resolver.effective_parameters_at_phase(editor, &ceiling.parameters, phase)?
        else {
            continue;
        };
        let level = source
            .levels
            .get(&parameters.level)
            .ok_or_else(|| Error::Invalid("Linked ceiling level missing".into()))?;
        let underside = level.parameters.elevation + parameters.elevation_offset;
        let top = underside + parameters.thickness;
        os_core::ensure(
            underside.is_finite() && top.is_finite(),
            "Linked ceiling projection elevation overflow",
        )?;
        if top > range.depth && underside <= range.top {
            push_outline_rings(
                context,
                &parameters.boundary,
                &parameters.holes,
                PlanRole::Projected,
                lines,
            )?;
        }
    }
    Ok(())
}

fn push_outline_rings(
    context: PlanContext,
    boundary: &[Point2],
    holes: &[Vec<Point2>],
    role: PlanRole,
    lines: &mut Vec<PlanReferenceLine>,
) -> Result<()> {
    for ring in std::iter::once(boundary).chain(holes.iter().map(Vec::as_slice)) {
        for (&a, &b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
            push_outline_edge(
                context,
                context.basis.world_to_plane(a)?,
                context.basis.world_to_plane(b)?,
                role,
                lines,
            )?;
        }
    }
    Ok(())
}

fn capture_separators(
    source: &Model,
    placement: super::rooms::RoomLinkContext,
    context: PlanContext,
    lines: &mut Vec<PlanReferenceLine>,
) -> Result<()> {
    for line in source
        .room_separation_lines
        .values()
        .filter(|line| line.parameters.level == placement.level)
    {
        use os_model::PhaseStatus::{Existing, New, Temporary};
        if !matches!(
            source.phase_status(line.id(), placement.phase)?,
            Existing | New | Temporary
        ) {
            continue;
        }
        let start = context
            .basis
            .world_to_plane(placement.basis.plane_to_world(line.parameters.start)?)?;
        let end = context
            .basis
            .world_to_plane(placement.basis.plane_to_world(line.parameters.end)?)?;
        if let Some((start, end)) = clip_detail_line(context, start, end)? {
            os_core::ensure(
                lines.len() < MAX_PLAN_ELEMENTS,
                "Linked plan stroke limit exceeded",
            )?;
            lines.push(PlanReferenceLine {
                start,
                end,
                role: PlanRole::Projected,
                room_separator: true,
            });
        }
    }
    Ok(())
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
    context = source_plan_context(context, placement)?;
    context.range = context.range.at_level(-placement.translation[2])?;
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
    let mut stroke = |a, b, role| push_outline_edge(context, a, b, role, lines);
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
        assert!(app.project_link_drawing(context).unwrap().is_none());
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
        assert!(app.project_link_drawing(forged).is_err());
        let available = app.project_link_drawing(context).unwrap().unwrap();
        assert!(!available.lines.is_empty());
        assert_eq!(available.diagnostics.len(), 1);
        assert!(available.diagnostics[0].contains("mapping"));
        let second = app
            .project_link_drawing(app.editor.native_plan_context(other).unwrap())
            .unwrap()
            .unwrap();
        assert!(second.lines.is_empty());
        assert!(Rc::ptr_eq(
            &available,
            &app.project_link_drawing(context).unwrap().unwrap()
        ));
        let snapshot = app.links.loaded.remove(&instances[0]).unwrap();
        let missing = app.project_link_drawing(context).unwrap().unwrap();
        assert!(missing.lines.is_empty());
        assert_eq!(missing.diagnostics.len(), 2);
        app.links.loaded.insert(instances[0], snapshot);
        let restored = app.project_link_drawing(context).unwrap().unwrap();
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
        let invalid = app.project_link_drawing(context).unwrap().unwrap();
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
            .project_link_drawing(app.editor.native_plan_context(view).unwrap())
            .unwrap()
            .unwrap();
        assert!(hidden.lines.is_empty() && hidden.diagnostics.is_empty());
    }
}
