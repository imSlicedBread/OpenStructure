//! Runtime-only placements of verified native link snapshots.
use super::*;

const MAX_PLACEMENTS: usize = 256;

pub(crate) struct PlacedLink<'a> {
    pub(crate) instance: Id,
    pub(crate) label: String,
    pub(crate) editor: &'a Editor,
    pub(crate) params: ProjectLinkParams,
}

pub(crate) struct ScheduleLinkChoice {
    pub(crate) path: Vec<Id>,
    pub(crate) label: String,
    pub(crate) unavailable: bool,
}

pub(super) struct ScheduleLink<'a> {
    pub(super) path: Vec<Id>,
    pub(super) label: String,
    pub(super) params: &'a ProjectLinkParams,
    pub(super) source: std::result::Result<&'a Snapshot, String>,
}

pub(super) fn numbered_schedule_links<'a>(
    links: impl Iterator<Item = (Id, &'a ProjectLinkParams)>,
) -> impl Iterator<Item = (Id, &'a ProjectLinkParams, String)> {
    let mut path_counts = BTreeMap::new();
    links.map(move |(id, params)| {
        let ordinal = path_counts.entry(&params.relative_path).or_insert(0usize);
        *ordinal += 1;
        (id, params, format!("{} #{ordinal}", params.relative_path))
    })
}

impl<'a> ScheduleLink<'a> {
    fn children(&self) -> impl Iterator<Item = ScheduleLink<'a>> + '_ {
        self.source.iter().flat_map(move |&source| {
            let model = source.editor.document.model();
            numbered_schedule_links(
                model
                    .project_link_attachments
                    .iter()
                    .map(|&id| (id, &model.project_links[&id].parameters)),
            )
            .map(move |(id, params, label)| {
                let mut path = self.path.clone();
                path.push(id);
                ScheduleLink {
                    path,
                    // Source labels also print in WinAnsi schedule PDF text.
                    label: format!("{} > {label}", self.label),
                    params,
                    source: match source.nested.get(&id) {
                        Some(Ok(snapshot)) => Ok(snapshot.as_ref()),
                        Some(Err(error)) => Err(error.clone()),
                        None => Err("source is unavailable".into()),
                    },
                }
            })
        })
    }

    pub(super) fn collect_choices(&self, choices: &mut Vec<ScheduleLinkChoice>) {
        choices.push(ScheduleLinkChoice {
            path: self.path.clone(),
            label: self.label.clone(),
            unavailable: self.source.is_err(),
        });
        for child in self.children() {
            child.collect_choices(choices);
        }
    }
}

pub(super) struct Placements<'a> {
    pub(super) links: Vec<PlacedLink<'a>>,
    pub(super) diagnostics: Vec<String>,
    used: BTreeSet<Id>,
}

impl<'a> Placements<'a> {
    pub(super) fn new(model: &Model) -> Self {
        Self {
            links: Vec::new(),
            diagnostics: Vec::new(),
            used: model.project_links.keys().copied().collect(),
        }
    }

    pub(super) fn add(&mut self, root: Id, params: &ProjectLinkParams, source: &'a Snapshot) {
        self.push(
            root,
            format!("{} ({root})", params.relative_path),
            params.clone(),
            source,
        );
    }

    /// Schedules share placement identities with graphics but only compose phases.
    pub(super) fn add_schedule(
        &mut self,
        link: &ScheduleLink<'a>,
        parent: Option<(Id, &ProjectLinkParams)>,
        excluded: &BTreeSet<Vec<Id>>,
    ) -> Result<()> {
        if excluded.contains(&link.path) {
            return Ok(());
        }
        let label = &link.label;
        os_core::ensure(
            self.links.len() < MAX_PLACEMENTS,
            format!("Schedule link {label}: linked placement budget exceeded"),
        )?;
        let source = link
            .source
            .as_ref()
            .map_err(|error| Error::Invalid(format!("Schedule link {label}: {error}")))?;
        let id = *link.path.last().expect("schedule link paths are nonempty");
        let mut params = link.params.clone();
        let instance = match parent {
            Some((parent_id, parent_params)) => {
                params.phase_map = composed_phase_map(parent_params, link.params);
                self.instance_id(parent_id, id)?
            }
            None => id,
        };
        self.links.push(PlacedLink {
            instance,
            label: label.clone(),
            editor: &source.editor,
            params: params.clone(),
        });
        for child in link.children() {
            self.add_schedule(&child, Some((instance, &params)), excluded)?;
        }
        Ok(())
    }

    fn push(
        &mut self,
        instance: Id,
        label: String,
        params: ProjectLinkParams,
        source: &'a Snapshot,
    ) {
        if self.links.len() >= MAX_PLACEMENTS {
            self.diagnostics
                .push(format!("{label}: linked placement budget exceeded"));
            return;
        }
        self.links.push(PlacedLink {
            instance,
            label: label.clone(),
            editor: &source.editor,
            params: params.clone(),
        });
        for (child_id, result) in &source.nested {
            let child = &source.editor.document.model().project_links[child_id].parameters;
            let child_label = format!("{label} → {}", child.relative_path);
            let snapshot = match result {
                Ok(snapshot) => snapshot,
                Err(error) => {
                    self.diagnostics.push(format!("{child_label}: {error}"));
                    continue;
                }
            };
            let composed = compose(&params, child)
                .and_then(|params| self.instance_id(instance, *child_id).map(|id| (id, params)));
            match composed {
                Ok((id, params)) => self.push(id, child_label, params, snapshot),
                Err(error) => self.diagnostics.push(format!("{child_label}: {error}")),
            }
        }
    }

    fn instance_id(&mut self, parent: Id, child: Id) -> Result<Id> {
        let mut key = [0u8; 36];
        key[..16].copy_from_slice(parent.0.as_bytes());
        key[16..32].copy_from_slice(child.0.as_bytes());
        for nonce in 0u32..=u32::MAX {
            key[32..].copy_from_slice(&nonce.to_be_bytes());
            let digest = os_model::sha256(&key);
            let id = Id(digest[..32]
                .parse()
                .map_err(|_| Error::Invalid("Invalid nested placement UUID digest".into()))?);
            if !id.0.is_nil() && self.used.insert(id) {
                return Ok(id);
            }
        }
        Err(Error::Invalid("Nested placement identity exhausted".into()))
    }
}

fn compose(parent: &ProjectLinkParams, child: &ProjectLinkParams) -> Result<ProjectLinkParams> {
    let [x, y, z] = parent.translation;
    let [cx, cy, cz] = child.translation;
    let basis = os_geometry::plan::HorizontalBasis {
        origin: Point2::new(x, y),
        rotation: parent.yaw,
    };
    let xy = basis.plane_to_world(Point2::new(cx, cy))?;
    let translation = [xy.x, xy.y, z + cz];
    os_core::ensure(
        translation
            .iter()
            .all(|v| v.is_finite() && v.abs() <= os_model::MAX_PROJECT_LINK_TRANSFORM),
        "Nested link placement exceeds coordinate bounds",
    )?;
    Ok(ProjectLinkParams {
        translation,
        yaw: (parent.yaw + child.yaw).rem_euclid(std::f64::consts::TAU),
        phase_map: composed_phase_map(parent, child),
        room_bounding: false,
        room_level_map: BTreeMap::new(),
        ..child.clone()
    })
}

fn composed_phase_map(parent: &ProjectLinkParams, child: &ProjectLinkParams) -> BTreeMap<Id, Id> {
    parent
        .phase_map
        .iter()
        .filter_map(|(&host, intermediate)| {
            child
                .phase_map
                .get(intermediate)
                .map(|&source| (host, source))
        })
        .collect()
}
