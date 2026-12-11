//! Checked source snapshots shared by schedule and room derivation.
use super::*;
use os_geometry::{plan::HorizontalBasis, rooms::ROOM_TOLERANCE};
use os_model::{RoomBoundarySource, WallPath};

#[derive(Default, Clone)]
pub(crate) struct LinkSources {
    session: Option<Id>,
    stamp: Option<Id>,
    room_stamp: Option<Id>,
    attachment_snapshot: bool,
    sources: BTreeMap<Id, (Option<Rc<Snapshot>>, Option<String>)>,
}

impl LinkSources {
    pub(super) fn for_attachment_snapshot(
        session: Id,
        nested: &BTreeMap<Id, std::result::Result<Rc<Snapshot>, String>>,
    ) -> Self {
        let sources = nested
            .iter()
            .map(|(&id, entry)| {
                let source = match entry {
                    Ok(snapshot) => (Some(Rc::clone(snapshot)), None),
                    Err(error) => (None, Some(error.clone())),
                };
                (id, source)
            })
            .collect();
        Self {
            session: Some(session),
            attachment_snapshot: true,
            sources,
            ..Self::default()
        }
    }

    pub(crate) fn is_attachment_snapshot(&self) -> bool {
        self.attachment_snapshot
    }
    pub(crate) fn for_session(&self, session: Id) -> Self {
        Self {
            session: Some(session),
            ..self.clone()
        }
    }
}

pub(crate) struct RoomInputs {
    pub paths: Vec<(RoomBoundarySource, WallPath)>,
    pub diagnostic: Option<String>,
}

impl RoomInputs {
    pub(crate) fn native(model: &Model, level: Id, phase: Option<Id>) -> Result<Self> {
        let paths = match phase {
            Some(phase) => model.room_boundary_paths_at_phase(level, phase)?,
            None => model.room_boundary_paths(level)?,
        };
        Ok(Self {
            paths: paths
                .into_iter()
                .map(|(id, path)| (id.into(), path))
                .collect(),
            diagnostic: None,
        })
    }
}

impl DesktopApp {
    pub(super) fn sync_link_sources(&mut self) -> bool {
        let doc = &self.editor.document;
        let session = doc.session_id();
        let current = &self.editor.link_sources;
        let sources: BTreeMap<_, _> = doc
            .model()
            .project_links
            .iter()
            .map(|(&id, _)| {
                (
                    id,
                    (
                        self.links.loaded.get(&id).cloned(),
                        self.links.issues.get(&id).cloned(),
                    ),
                )
            })
            .collect();
        let same_entry = |id, (snapshot, issue): &(Option<Rc<Snapshot>>, Option<String>)| {
            current.sources.get(id).is_some_and(|(old, old_issue)| {
                old_issue == issue
                    && match (old, snapshot) {
                        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                        (None, None) => true,
                        _ => false,
                    }
            })
        };
        let same_session = current.session == Some(session);
        let unchanged = same_session
            && current.sources.len() == sources.len()
            && sources.iter().all(|(id, entry)| same_entry(id, entry));
        if !unchanged {
            let mut room_links = doc
                .model()
                .project_links
                .iter()
                .filter(|(_, link)| link.parameters.room_bounding);
            let mut room_stamp = current.room_stamp;
            if !same_session
                || room_links
                    .clone()
                    .any(|(id, _)| !same_entry(id, &sources[id]))
            {
                room_stamp = room_links.next().is_some().then(Id::new);
            }
            let changed_room_sources = current.room_stamp != room_stamp;
            self.editor.link_sources = LinkSources {
                session: Some(session),
                stamp: (!sources.is_empty()).then(Id::new),
                room_stamp,
                sources,
                attachment_snapshot: false,
            };
            if changed_room_sources {
                self.editor.refresh_room_source_ceilings();
                self.viewport_cache = None;
            }
            return changed_room_sources;
        }
        false
    }
}

pub(super) fn linked_room_source_level(
    host: &Model,
    source: &Model,
    params: &ProjectLinkParams,
    level: Id,
) -> Result<Option<Id>> {
    if !params.room_bounding {
        return Ok(None);
    }
    if let Some(source_level) = params.room_level_map.get(&level).copied() {
        if let Some(id) = source_level {
            os_core::ensure(
                source.levels.contains_key(&id),
                "mapped source level is missing; use Review reload to repair the room level mapping",
            )?;
        }
        return Ok(source_level);
    }
    let elevation = host
        .levels
        .get(&level)
        .ok_or_else(|| Error::Invalid("host room level is missing".into()))?
        .parameters
        .elevation;
    let mut matches = source.levels.values().filter(|source_level| {
        (source_level.parameters.elevation + params.translation[2] - elevation).abs()
            <= ROOM_TOLERANCE
    });
    let source_level = matches.next().map(|level| level.id());
    os_core::ensure(
        matches.next().is_none(),
        "multiple source levels align with this room level; choose a source in Room level mapping",
    )?;
    Ok(source_level)
}

#[derive(Clone, Copy)]
pub(super) struct RoomLinkContext {
    pub(super) level: Id,
    pub(super) phase: Id,
    pub(super) basis: HorizontalBasis,
    path: [Option<Id>; 4],
}

impl RoomLinkContext {
    pub(super) fn new(level: Id, phase: Id) -> Self {
        Self {
            level,
            phase,
            basis: HorizontalBasis {
                origin: Point2::new(0., 0.),
                rotation: 0.,
            },
            path: [None; 4],
        }
    }

    fn source(self, source_project: Id, source_entity: Id) -> RoomBoundarySource {
        let root = self.path[0].expect("linked boundary paths have a root");
        if self.path[1].is_some() {
            RoomBoundarySource::NestedLinked {
                link_path: self.path,
                source_project,
                source_entity,
            }
        } else {
            RoomBoundarySource::Linked {
                link: root,
                source_project,
                source_entity,
            }
        }
    }

    fn host_path(self, path: WallPath) -> Result<WallPath> {
        Ok(match path {
            WallPath::Straight { start, end } => WallPath::Straight {
                start: self.basis.plane_to_world(start)?,
                end: self.basis.plane_to_world(end)?,
            },
            WallPath::CircularArc {
                center,
                radius,
                start_angle_rad,
                signed_sweep_rad,
            } => WallPath::CircularArc {
                center: self.basis.plane_to_world(center)?,
                radius,
                start_angle_rad: (start_angle_rad + self.basis.rotation)
                    .rem_euclid(std::f64::consts::TAU),
                signed_sweep_rad,
            },
        })
    }
}

pub(super) fn visit_room_link(
    source: &Snapshot,
    owner: &Model,
    params: &ProjectLinkParams,
    id: Id,
    mut context: RoomLinkContext,
    visit: &mut impl FnMut(&Model, RoomLinkContext) -> Result<()>,
) -> Result<()> {
    let model = source.editor.document.model();
    let Some(level) = linked_room_source_level(owner, model, params, context.level)? else {
        return Ok(());
    };
    os_model::validate_project_link_phase_map(owner, model, &params.phase_map)?;
    let phase = params
        .phase_map
        .get(&context.phase)
        .copied()
        .ok_or_else(|| Error::Invalid("no source phase is mapped for this room view".into()))?;
    let slot = context
        .path
        .iter_mut()
        .find(|slot| slot.is_none())
        .ok_or_else(|| Error::Invalid("Room boundary link exceeds the placement depth".into()))?;
    *slot = Some(id);
    context.level = level;
    context.phase = phase;
    let [x, y, _] = params.translation;
    context.basis = HorizontalBasis {
        origin: context.basis.plane_to_world(Point2::new(x, y))?,
        rotation: context.basis.rotation + params.yaw,
    };
    visit(model, context)?;
    for (&child_id, child) in &source.nested {
        let child_params = &model.project_links[&child_id].parameters;
        if !child_params.room_bounding
            || child_params.room_level_map.get(&context.level) == Some(&None)
        {
            continue;
        }
        let result = child
            .as_ref()
            .map_err(|error| Error::Invalid(error.clone()))
            .and_then(|child| {
                visit_room_link(child, model, child_params, child_id, context, visit)
            });
        result.map_err(|error| {
            Error::Invalid(format!(
                "Room boundary link {}: {error}",
                child_params.relative_path
            ))
        })?;
    }
    Ok(())
}

impl Editor {
    pub(crate) fn room_link_stamp(&self) -> Option<Id> {
        let has_room_links = self
            .document
            .model()
            .project_links
            .values()
            .any(|link| link.parameters.room_bounding);
        (has_room_links && self.link_sources.session == Some(self.document.session_id()))
            .then_some(self.link_sources.room_stamp)
            .flatten()
    }

    pub(crate) fn schedule_link_stamp(&self) -> Option<Id> {
        (self.link_sources.session == Some(self.document.session_id()))
            .then_some(self.link_sources.stamp)
            .flatten()
    }

    pub(crate) fn drawing_link_stamp(&self, view: Id) -> Option<Id> {
        let combined_section = self.document.model().views.get(&view).is_some_and(|view| {
            view.parameters
                .section
                .is_some_and(|section| section.phase != os_model::SectionPhase::LegacyUnphased)
        });
        if combined_section {
            self.schedule_link_stamp()
        } else {
            self.room_link_stamp()
        }
    }

    fn schedule_link_roots(&self) -> impl Iterator<Item = super::nested::ScheduleLink<'_>> {
        let links = self
            .document
            .model()
            .project_links
            .iter()
            .map(|(&id, link)| (id, &link.parameters));
        super::nested::numbered_schedule_links(links).map(|(id, params, label)| {
            super::nested::ScheduleLink {
                path: vec![id],
                label,
                params,
                source: self
                    .checked_link_snapshot(id, params)
                    .map_err(|e| e.to_string()),
            }
        })
    }

    pub(crate) fn schedule_link_choices(&self) -> Vec<super::ScheduleLinkChoice> {
        let mut choices = Vec::new();
        for root in self.schedule_link_roots() {
            root.collect_choices(&mut choices);
        }
        choices
    }

    pub(crate) fn schedule_link_sources(
        &self,
        excluded: &BTreeSet<Vec<Id>>,
    ) -> Result<Vec<super::PlacedLink<'_>>> {
        let mut placements = super::nested::Placements::new(self.document.model());
        for root in self.schedule_link_roots() {
            placements.add_schedule(&root, None, excluded)?;
        }
        Ok(placements.links)
    }

    pub(crate) fn checked_section_link_placements(&self) -> Result<Vec<super::PlacedLink<'_>>> {
        let model = self.document.model();
        let mut placements = super::nested::Placements::new(model);
        for (&id, link) in &model.project_links {
            let params = &link.parameters;
            let source = self.checked_link_snapshot(id, params).map_err(|e| {
                Error::Invalid(format!("Section link {} ({id}): {e}", params.relative_path))
            })?;
            placements.add(id, params, source);
        }
        if let Some(message) = placements.diagnostics.into_iter().next() {
            return Err(Error::Invalid(format!("Section link {message}")));
        }
        Ok(placements.links)
    }

    fn checked_link_snapshot(&self, id: Id, params: &ProjectLinkParams) -> Result<&Snapshot> {
        let (source, issue) = self
            .link_sources
            .sources
            .get(&id)
            .filter(|_| self.link_sources.session == Some(self.document.session_id()))
            .ok_or_else(|| Error::Invalid("source is unavailable".into()))?;
        source
            .as_ref()
            .filter(|source| {
                source.locator == params.relative_path
                    && source.digest.eq_ignore_ascii_case(&params.source_sha256)
                    && source.editor.document.model().project.id() == params.source_project
            })
            .map(Rc::as_ref)
            .ok_or_else(|| {
                Error::Invalid(
                    issue
                        .clone()
                        .unwrap_or_else(|| "source is unavailable".into()),
                )
            })
    }

    pub(crate) fn room_boundary_inputs(&self, level: Id, phase: Option<Id>) -> Result<RoomInputs> {
        let model = self.document.model();
        let mut inputs = RoomInputs::native(model, level, phase)?;
        let target = phase
            .or_else(|| model.latest_phase())
            .ok_or_else(|| Error::Invalid("host room phase is unavailable".into()))?;
        for (&id, link) in &model.project_links {
            let parameters = &link.parameters;
            if (self.link_sources.is_attachment_snapshot()
                && !model.project_link_attachments.contains(&id))
                || !parameters.room_bounding
                || parameters.room_level_map.get(&level) == Some(&None)
            {
                continue;
            }
            let captured = self
                .checked_link_snapshot(id, parameters)
                .and_then(|source| {
                    visit_room_link(
                        source,
                        model,
                        parameters,
                        id,
                        RoomLinkContext::new(level, target),
                        &mut |source, resolved| {
                            for (entity, path) in source
                                .room_boundary_paths_at_phase(resolved.level, resolved.phase)?
                            {
                                os_core::ensure(
                                    inputs.paths.len() < os_geometry::rooms::MAX_ROOM_SEGMENTS,
                                    "room-boundary link exceeds the topology limit",
                                )?;
                                inputs.paths.push((
                                    resolved.source(source.project.id(), entity),
                                    resolved.host_path(path)?,
                                ));
                            }
                            Ok(())
                        },
                    )
                });
            if let Err(error) = captured {
                inputs.diagnostic = Some(format!(
                    "Room boundary link {}: {error}",
                    parameters.relative_path,
                ));
                break;
            }
        }
        Ok(inputs)
    }
}
