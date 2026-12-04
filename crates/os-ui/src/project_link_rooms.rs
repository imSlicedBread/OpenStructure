//! Checked linked wall centerlines for native room topology.
use super::*;
use os_geometry::{plan::HorizontalBasis, rooms::ROOM_TOLERANCE};
use os_model::{RoomBoundarySource, WallPath};

#[derive(Default, Clone)]
pub(crate) struct RoomLinkSources {
    session: Option<Id>,
    stamp: Option<Id>,
    sources: BTreeMap<Id, (Option<Rc<Snapshot>>, Option<String>)>,
}

impl RoomLinkSources {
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
    pub(super) fn sync_room_link_sources(&mut self) {
        let doc = &self.editor.document;
        let session = doc.session_id();
        let current = &self.editor.room_link_sources;
        let sources: BTreeMap<_, _> = doc
            .model()
            .project_links
            .iter()
            .filter(|(_, link)| link.parameters.room_bounding)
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
        let unchanged = current.session == Some(session)
            && current.sources.len() == sources.len()
            && sources.iter().all(|(id, (snapshot, issue))| {
                current.sources.get(id).is_some_and(|(old, old_issue)| {
                    old_issue == issue
                        && match (old, snapshot) {
                            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                            (None, None) => true,
                            _ => false,
                        }
                })
            });
        if !unchanged {
            self.editor.room_link_sources = RoomLinkSources {
                session: Some(session),
                stamp: (!sources.is_empty()).then(Id::new),
                sources,
            };
        }
    }
}

impl Editor {
    pub(crate) fn room_link_stamp(&self) -> Option<Id> {
        (self.room_link_sources.session == Some(self.document.session_id()))
            .then_some(self.room_link_sources.stamp)
            .flatten()
    }

    pub(crate) fn room_boundary_inputs(&self, level: Id, phase: Option<Id>) -> Result<RoomInputs> {
        let model = self.document.model();
        let mut inputs = RoomInputs::native(model, level, phase)?;
        for (&id, link) in &model.project_links {
            let parameters = &link.parameters;
            let override_level = parameters.room_level_map.get(&level).copied();
            if !parameters.room_bounding || override_level == Some(None) {
                continue;
            }
            let captured = (|| {
                let (snapshot, issue) = self
                    .room_link_sources
                    .sources
                    .get(&id)
                    .filter(|_| self.room_link_sources.session == Some(self.document.session_id()))
                    .ok_or_else(|| Error::Invalid("source is unavailable".into()))?;
                let snapshot = snapshot
                    .as_ref()
                    .filter(|source| {
                        source.locator == parameters.relative_path
                            && source
                                .digest
                                .eq_ignore_ascii_case(&parameters.source_sha256)
                            && source.editor.document.model().project.id()
                                == parameters.source_project
                    })
                    .ok_or_else(|| {
                        Error::Invalid(
                            issue
                                .clone()
                                .unwrap_or_else(|| "source is unavailable".into()),
                        )
                    })?;
                let source = snapshot.editor.document.model();
                let [x, y, z] = parameters.translation;
                let source_level = if let Some(Some(source_level)) = override_level {
                    os_core::ensure(
                        source.levels.contains_key(&source_level),
                        "mapped source level is missing; use Review reload to repair the room level mapping",
                    )?;
                    source_level
                } else {
                    let elevation = model.levels[&level].parameters.elevation;
                    let mut matches = source.levels.values().filter(|source_level| {
                        (source_level.parameters.elevation + z - elevation).abs() <= ROOM_TOLERANCE
                    });
                    let Some(source_level) = matches.next() else {
                        return Ok(());
                    };
                    os_core::ensure(
                        matches.next().is_none(),
                        "multiple source levels align with this room level; choose a source in Room level mapping",
                    )?;
                    source_level.id()
                };
                os_model::validate_project_link_phase_map(model, source, &parameters.phase_map)?;
                let source_phase = phase
                    .or_else(|| model.latest_phase())
                    .and_then(|target| parameters.phase_map.get(&target).copied())
                    .ok_or_else(|| {
                        Error::Invalid("no source phase is mapped for this room view".into())
                    })?;
                let basis = HorizontalBasis {
                    origin: Point2::new(x, y),
                    rotation: parameters.yaw,
                };
                for (source_entity, path) in
                    source.room_boundary_paths_at_phase(source_level, source_phase)?
                {
                    if !source.walls.contains_key(&source_entity) {
                        continue;
                    }
                    let axis = match path {
                        WallPath::Straight { start, end } => WallPath::Straight {
                            start: basis.plane_to_world(start)?,
                            end: basis.plane_to_world(end)?,
                        },
                        WallPath::CircularArc {
                            center,
                            radius,
                            start_angle_rad,
                            signed_sweep_rad,
                        } => WallPath::CircularArc {
                            center: basis.plane_to_world(center)?,
                            radius,
                            start_angle_rad: (start_angle_rad + parameters.yaw)
                                .rem_euclid(std::f64::consts::TAU),
                            signed_sweep_rad,
                        },
                    };
                    os_core::ensure(
                        inputs.paths.len() < os_geometry::rooms::MAX_ROOM_SEGMENTS,
                        "room-boundary link exceeds the topology limit",
                    )?;
                    inputs.paths.push((
                        RoomBoundarySource::Linked {
                            link: id,
                            source_project: parameters.source_project,
                            source_entity,
                        },
                        axis,
                    ));
                }
                Ok::<_, Error>(())
            })();
            if let Err(error) = captured {
                inputs.diagnostic = Some(format!(
                    "Room boundary link {}: {error}",
                    parameters.relative_path
                ));
                break;
            }
        }
        Ok(inputs)
    }
}
