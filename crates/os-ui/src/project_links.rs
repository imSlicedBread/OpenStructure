//! Source documents and link picks are session-owned. Only descriptors enter host history.
use super::*;
use os_model::{ProjectLink, ProjectLinkParams};
use std::{
    collections::{BTreeMap, VecDeque},
    rc::Rc,
    thread::JoinHandle,
};

#[path = "project_link_ceilings.rs"]
mod ceilings;
#[path = "project_link_graphics.rs"]
mod graphics;
#[path = "project_link_nested.rs"]
mod nested;
#[path = "project_link_plan.rs"]
mod plan;
pub(crate) use nested::{PlacedLink, ScheduleLinkChoice};
#[path = "project_link_rooms.rs"]
mod rooms;
pub(crate) use ceilings::LinkedCeilingResolver;
pub(super) use graphics::Layer;
pub(crate) use plan::LinkDrawingLayer;
pub(crate) use rooms::{LinkSources, RoomInputs};
#[cfg(test)]
#[path = "project_link_tests.rs"]
mod tests;

struct Snapshot {
    editor: Editor,
    locator: String,
    digest: String,
    /// Only propagating child attachments; failures do not discard siblings.
    nested: BTreeMap<Id, std::result::Result<Rc<Snapshot>, String>>,
}

struct ReadSource {
    document: Document,
    scene: Scene,
    locator: String,
    digest: String,
    // Keep the worker result Send: Rc snapshots are constructed after joining.
    nested: BTreeMap<Id, std::result::Result<ReadSource, String>>,
}

const MAX_LINK_TREE_DEPTH: usize = 4;
const MAX_LINK_TREE_INSTANCES: usize = 64;
const MAX_LINK_TREE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_LINK_TREE_RETAINED_BYTES: usize = 512 * 1024 * 1024;

#[derive(Default)]
struct LinkTreeRead {
    instances: usize,
    remaining_bytes: u64,
    retained_bytes: usize,
    ancestors: Vec<(Id, PathBuf)>,
}

impl ReadSource {
    fn read(
        host_path: &Path,
        locator: &str,
        host_project: Id,
        expected: Option<(Id, Option<&str>)>,
    ) -> Result<Self> {
        let mut tree = LinkTreeRead {
            remaining_bytes: MAX_LINK_TREE_BYTES,
            ..Default::default()
        };
        // The host may be saved at a not-yet-created locator during review.
        // Its UUID remains an ancestor even when canonicalization is unavailable.
        tree.ancestors.push((
            host_project,
            std::fs::canonicalize(host_path).unwrap_or_else(|_| host_path.to_path_buf()),
        ));
        Self::read_tree(host_path, locator, expected, 1, &mut tree)
    }

    fn read_tree(
        owner_path: &Path,
        locator: &str,
        expected: Option<(Id, Option<&str>)>,
        depth: usize,
        tree: &mut LinkTreeRead,
    ) -> Result<Self> {
        os_core::ensure(
            depth <= MAX_LINK_TREE_DEPTH,
            "Nested project link depth exceeds 4",
        )?;
        os_core::ensure(
            tree.instances < MAX_LINK_TREE_INSTANCES,
            "Project link tree exceeds 64 instances",
        )?;
        // Failed attempts consume work budget too; repeated siblings cannot reset it.
        tree.instances += 1;
        os_model::validate_project_link_path(locator)?;
        if let Some((project, _)) = expected {
            os_core::ensure(
                !tree.ancestors.iter().any(|(id, _)| *id == project),
                "Project link ancestor UUID cycle",
            )?;
        }
        let path = owner_path.parent().unwrap_or(Path::new(".")).join(locator);
        let canonical = std::fs::canonicalize(&path)
            .map_err(|e| Error::Invalid(format!("Cannot resolve project link archive: {e}")))?;
        os_core::ensure(
            !tree.ancestors.iter().any(|(_, p)| *p == canonical),
            "Project link ancestor archive path cycle",
        )?;
        let (document, digest) = os_storage::read_project_link_source_against_budget(
            &canonical,
            &mut tree.remaining_bytes,
        )?;
        let model = document.model();
        os_core::ensure(
            !tree
                .ancestors
                .iter()
                .any(|(id, _)| *id == model.project.id()),
            "Cannot attach an ancestor project to itself",
        )?;
        if let Some((project, accepted)) = expected {
            os_core::ensure(
                model.project.id() == project,
                "Source project UUID differs from the saved link",
            )?;
            os_core::ensure(
                accepted.is_none_or(|hash| hash.eq_ignore_ascii_case(&digest)),
                "Source digest changed; review Reload and Apply",
            )?;
        }
        // Charge the model before deriving its scene. This is owned-data
        // retention accounting, not an allocator/RSS or transient peak limit.
        charge_link_tree_memory(tree, model.estimated_memory_bytes())?;
        let scene = Editor::native_scene(&document)?;
        charge_link_tree_memory(tree, retained_link_scene_bytes(&scene))?;
        tree.ancestors.push((model.project.id(), canonical.clone()));
        let mut nested = BTreeMap::new();
        for id in &model.project_link_attachments {
            let child = (|| {
                let link = model
                    .project_links
                    .get(id)
                    .ok_or_else(|| Error::Invalid("Propagating project link is missing".into()))?;
                let params = &link.parameters;
                let source = Self::read_tree(
                    &canonical,
                    &params.relative_path,
                    Some((params.source_project, Some(&params.source_sha256))),
                    depth + 1,
                    tree,
                )?;
                validate_link_mapping(model, source.document.model(), params)?;
                Ok(source)
            })()
            .map_err(|e: Error| format!("Nested project link {id}: {e}"));
            nested.insert(*id, child);
        }
        tree.ancestors.pop();
        Ok(Self {
            document,
            scene,
            digest,
            locator: locator.to_owned(),
            nested,
        })
    }

    fn snapshot(self) -> Rc<Snapshot> {
        let nested = self
            .nested
            .into_iter()
            .map(|(id, child)| (id, child.map(Self::snapshot)))
            .collect();
        let link_sources =
            LinkSources::for_attachment_snapshot(self.document.session_id(), &nested);
        let editor = Editor {
            document: self.document,
            scene: self.scene,
            host: PluginHost::default(),
            pending_geometry: Default::default(),
            saved_model: None,
            link_sources,
            #[cfg(feature = "external-plugins")]
            plugin_jobs: Default::default(),
            #[cfg(feature = "external-plugins")]
            staged_open: None,
        };
        Rc::new(Snapshot {
            editor,
            digest: self.digest,
            locator: self.locator,
            nested,
        })
    }
}

// Match the model estimator's conservative full-node-per-entry tree policy.
fn retained_link_scene_bytes(scene: &Scene) -> usize {
    use std::mem::size_of;
    let node = size_of::<(Id, os_geometry::Mesh)>()
        .saturating_mul(16)
        .saturating_add(16 * size_of::<usize>() + 64);
    scene.values().fold(
        size_of::<Scene>().saturating_add(scene.len().saturating_mul(node)),
        |bytes, mesh| {
            bytes
                .saturating_add(
                    mesh.vertices
                        .capacity()
                        .saturating_mul(size_of::<os_geometry::Vec3>()),
                )
                .saturating_add(
                    mesh.triangles
                        .capacity()
                        .saturating_mul(size_of::<[u32; 3]>()),
                )
                .saturating_add(
                    mesh.surfaces
                        .capacity()
                        .saturating_mul(size_of::<os_geometry::SurfaceIdentity>()),
                )
        },
    )
}

fn charge_link_tree_memory(tree: &mut LinkTreeRead, bytes: usize) -> Result<()> {
    os_core::ensure(
        bytes <= MAX_LINK_TREE_RETAINED_BYTES.saturating_sub(tree.retained_bytes),
        "Project link tree exceeds 512 MiB of retained model and scene memory",
    )?;
    // Keep charges for rejected branches: failures must not reset root budgets.
    tree.retained_bytes += bytes;
    Ok(())
}

struct Review {
    session: Id,
    revision: u64,
    host_path: PathBuf,
    id: Option<Id>,
    params: ProjectLinkParams,
    attachment: bool,
    source: Rc<Snapshot>,
}

struct Restore {
    id: Id,
    params: ProjectLinkParams,
    job: JoinHandle<Result<ReadSource>>,
}

#[derive(Default)]
pub(super) struct Links {
    pub(super) open: bool,
    owner: Option<(Id, Option<PathBuf>)>,
    loaded: BTreeMap<Id, Rc<Snapshot>>,
    issues: BTreeMap<Id, String>,
    queue: VecDeque<Id>,
    known: BTreeMap<Id, ProjectLinkParams>,
    observed_revision: Option<u64>,
    restoring: Option<Restore>,
    selected: Option<Id>,
    path: String,
    review: Option<Review>,
    error: Option<String>,
    pub(super) layer: Option<Layer>,
    plan_cache: std::cell::RefCell<VecDeque<plan::Cache>>,
}

fn validate_link_mapping(host: &Model, source: &Model, params: &ProjectLinkParams) -> Result<()> {
    os_model::validate_project_link_phase_map(host, source, &params.phase_map)?;
    os_model::validate_project_link_room_levels(source, &params.room_level_map)
}

fn nested_review_tree(ui: &mut egui::Ui, source: &Snapshot) {
    let model = source.editor.document.model();
    for (id, child) in &source.nested {
        let path = &model.project_links[id].parameters.relative_path;
        ui.push_id(id, |ui| match child {
            Ok(snapshot) => {
                ui.label(path);
                if !snapshot.nested.is_empty() {
                    ui.indent("nested", |ui| nested_review_tree(ui, snapshot));
                }
            }
            Err(error) => {
                ui.colored_label(theme::ERROR, format!("{path}: {error}"));
            }
        });
    }
}

fn room_level_controls(
    ui: &mut egui::Ui,
    host: &Model,
    source: &Model,
    params: &mut ProjectLinkParams,
) {
    ui.checkbox(&mut params.room_bounding, "Room Bounding")
        .on_hover_text(
            "Use linked walls and room separators to enclose host rooms on mapped levels.",
        );
    if !params.room_bounding && params.room_level_map.is_empty() {
        return;
    }
    ui.label("Room level mapping");
    let ordered = |model: &Model| {
        let mut ids: Vec<_> = model.levels.keys().copied().collect();
        ids.sort_by(|a, b| {
            let left = &model.levels[a].parameters;
            let right = &model.levels[b].parameters;
            left.elevation
                .total_cmp(&right.elevation)
                .then_with(|| left.name.cmp(&right.name))
                .then_with(|| a.cmp(b))
        });
        ids
    };
    let label = |level: &Level| {
        format!(
            "{} ({:.3} m)",
            level.parameters.name, level.parameters.elevation
        )
    };
    let hosts = ordered(host);
    let sources = ordered(source);
    let row_height = ui.spacing().interact_size.y;
    egui::ScrollArea::vertical()
        .id_salt("link_host_levels")
        .max_height(4. * (row_height + ui.spacing().item_spacing.y))
        .show_rows(ui, row_height, hosts.len(), |ui, rows| {
            for &id in &hosts[rows] {
                let mut selected = params.room_level_map.get(&id).copied();
                let current = match selected {
                    None => "Automatic by elevation".into(),
                    Some(None) => "Exclude this host level".into(),
                    Some(Some(level)) => source
                        .levels
                        .get(&level)
                        .map(&label)
                        .unwrap_or_else(|| format!("Missing source level ({level})")),
                };
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt(("link_room_level", id))
                        .selected_text(current)
                        .width(190.)
                        .height(200.)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut selected, None, "Automatic by elevation");
                            ui.selectable_value(
                                &mut selected,
                                Some(None),
                                "Exclude this host level",
                            );
                            for &source_id in &sources {
                                ui.selectable_value(
                                    &mut selected,
                                    Some(Some(source_id)),
                                    label(&source.levels[&source_id]),
                                )
                                .on_hover_text(source_id.to_string());
                            }
                        });
                    ui.add(
                        egui::Label::new(format!("Host {}", label(&host.levels[&id]))).truncate(),
                    )
                    .on_hover_text(id.to_string());
                });
                if let Some(value) = selected {
                    params.room_level_map.insert(id, value);
                } else {
                    params.room_level_map.remove(&id);
                }
            }
        });
}

impl DesktopApp {
    pub(super) fn project_links_dialog(&mut self, ctx: &egui::Context) {
        let mut read = None;
        let mut detach = None;
        let mut apply = false;
        let mut can_apply = false;
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if close {
            self.links.open = false;
            self.links.review = None;
            return;
        }
        egui::Modal::new(egui::Id::new("project_links")).show(ctx, |ui| {
            ui.set_width(440.);
            ui.heading("Project links");
            let review_height = (ctx.content_rect().height() - 110.).clamp(96., 340.);
            egui::ScrollArea::vertical()
                .max_height(review_height)
                .min_scrolled_height(review_height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let model = self.editor.document.model();
                    if self.opened_path.is_none() {
                        ui.label("Save the host project to choose a relative source path.");
                    }
                    for (&id, link) in &model.project_links {
                        let loaded = self.links.loaded.contains_key(&id);
                        let label = format!(
                            "{} · {}",
                            link.parameters.relative_path,
                            if loaded { "Loaded" } else { "Unloaded" }
                        );
                        if ui
                            .push_id(id, |ui| {
                                ui.selectable_label(self.links.selected == Some(id), label)
                            })
                            .inner
                            .clicked()
                        {
                            self.links.selected = Some(id);
                            self.links.path = link.parameters.relative_path.clone();
                            self.links.review = None;
                            self.links.error = None;
                        }
                        if let Some(message) = self.links.issues.get(&id) {
                            ui.colored_label(theme::ERROR, message);
                        }
                    }
                    if self.links.selected.is_some() && ui.button("New attachment").clicked() {
                        self.links.selected = None;
                        self.links.review = None;
                        self.links.path.clear();
                        self.links.error = None;
                    }
                    ui.label("Source path relative to host project");
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut self.links.path)
                                .hint_text("Relative .osb path"),
                        )
                        .changed()
                    {
                        self.links.review = None;
                        self.links.error = None;
                    }
                    ui.horizontal_wrapped(|ui| {
                        let selected = self.links.selected;
                        if ui
                            .add_enabled(
                                self.opened_path.is_some() && !self.links.path.trim().is_empty(),
                                egui::Button::new(if selected.is_some() {
                                    "Review reload"
                                } else {
                                    "Review attachment"
                                }),
                            )
                            .clicked()
                        {
                            read = Some(false);
                        }
                        if let Some(id) = selected {
                            if ui
                                .add_enabled(
                                    self.links.loaded.contains_key(&id),
                                    egui::Button::new("Edit mapped phases and placement"),
                                )
                                .clicked()
                            {
                                self.links.path =
                                    model.project_links[&id].parameters.relative_path.clone();
                                read = Some(true);
                            }
                            if ui
                                .push_id(
                                    (
                                        self.editor.document.session_id(),
                                        self.editor.document.revision(),
                                        id,
                                    ),
                                    |ui| ui.button("Detach link"),
                                )
                                .inner
                                .clicked()
                            {
                                detach = Some(id);
                            }
                        }
                    });
                    if let Some(review) = self.links.review.as_mut() {
                        let source = review.source.editor.document.model();
                        ui.separator();
                        room_level_controls(ui, model, source, &mut review.params);
                        ui.horizontal(|ui| {
                            ui.label("Reference type");
                            egui::ComboBox::from_id_salt("project_link_reference_type")
                                .selected_text(if review.attachment { "Attachment" } else { "Overlay" })
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut review.attachment, false, "Overlay");
                                    ui.selectable_value(&mut review.attachment, true, "Attachment");
                                })
                                .response
                                .on_hover_text("An Attachment also displays when this project is linked into another project.");
                        });
                        if !review.source.nested.is_empty() {
                            ui.collapsing("Nested attachments", |ui| {
                                nested_review_tree(ui, &review.source);
                            });
                        }
                        ui.label(format!(
                            "Source: {} · {}",
                            source.project.parameters.name,
                            source.project.id()
                        ));
                        if let Some(id) = review.id
                            && let Some(saved) = model.project_links.get(&id)
                            && !saved
                                .parameters
                                .source_sha256
                                .eq_ignore_ascii_case(&review.params.source_sha256)
                        {
                            ui.label(format!(
                                "Source changed. Apply to replace accepted SHA-256 {}",
                                saved.parameters.source_sha256
                            ));
                        }
                        ui.label(format!("Reviewed SHA-256 {}", review.params.source_sha256));
                        ui.label("Host phase → source phase");
                        for phase in model.ordered_phases() {
                            let host = phase.id();
                            let mut mapped = review.params.phase_map.get(&host).copied();
                            ui.horizontal(|ui| {
                                ui.label(&phase.parameters.name);
                                let label = mapped.map_or("Unmapped", |id| {
                                    source.phases.get(&id).map_or("Missing source phase", |p| {
                                        p.parameters.name.as_str()
                                    })
                                });
                                egui::ComboBox::from_id_salt(("link_phase", host))
                                    .selected_text(label)
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut mapped, None, "Unmapped");
                                        for p in source.ordered_phases() {
                                            ui.selectable_value(
                                                &mut mapped,
                                                Some(p.id()),
                                                &p.parameters.name,
                                            );
                                        }
                                    });
                            });
                            if let Some(id) = mapped {
                                review.params.phase_map.insert(host, id);
                            } else {
                                review.params.phase_map.remove(&host);
                            }
                        }
                        ui.label("Placement in host coordinates");
                        ui.horizontal_wrapped(|ui| {
                            for (value, label) in review
                                .params
                                .translation
                                .iter_mut()
                                .zip(["X (m)", "Y (m)", "Z (m)"])
                            {
                                ui.label(label);
                                ui.add(egui::DragValue::new(value).speed(0.1));
                            }
                            let mut degrees = review.params.yaw.to_degrees();
                            ui.label("Yaw (°)");
                            if ui
                                .add(egui::DragValue::new(&mut degrees).speed(1.))
                                .changed()
                            {
                                review.params.yaw = degrees.to_radians();
                            }
                        });
                        let valid = validate_link_mapping(model, source, &review.params);
                        if let Err(error) = &valid {
                            ui.colored_label(theme::ERROR, error.to_string());
                        }
                        can_apply = valid.is_ok();
                    }
                    if let Some(error) = &self.links.error {
                        ui.colored_label(theme::ERROR, error);
                    }
                });
            ui.horizontal(|ui| {
                if self.links.review.is_some() {
                    apply = ui
                        .add_enabled(can_apply, egui::Button::new("Apply link"))
                        .clicked();
                }
                close |= ui.button("Close").clicked();
            });
        });
        let result = if let Some(edit) = read {
            self.review_project_link(edit)
        } else if apply {
            self.apply_project_link()
        } else if let Some(id) = detach {
            let affects_room_ceilings = self
                .editor
                .document
                .model()
                .project_links
                .get(&id)
                .is_some_and(|link| link.parameters.room_bounding);
            self.editor
                .document
                .execute(
                    "Detach project link",
                    vec![Command::RemoveProjectLink { id }],
                )
                .map(|_| {
                    self.links.review = None;
                    self.links.selected = None;
                    self.links.path.clear();
                    self.links.loaded.remove(&id);
                    self.links.layer = None;
                    let refreshed = self.sync_link_sources();
                    if affects_room_ceilings && !refreshed {
                        self.editor.refresh_room_source_ceilings();
                        self.viewport_cache = None;
                    }
                })
        } else {
            if close {
                self.links.open = false;
                self.links.review = None;
            }
            return;
        };
        self.links.error = result.err().map(|e| e.to_string());
    }
}

impl DesktopApp {
    pub(super) fn sync_project_links(&mut self) {
        let doc = &self.editor.document;
        let owner = (doc.session_id(), self.opened_path.clone());
        if self.links.owner.as_ref() != Some(&owner) {
            let moved = self.links.owner.as_ref().is_some_and(|(session, path)| {
                *session == owner.0
                    && path.is_some()
                    && path.as_ref().and_then(|p| p.parent())
                        != self.opened_path.as_ref().and_then(|p| p.parent())
            });
            self.links = Links {
                owner: Some(owner),
                ..Default::default()
            };
            if moved {
                for (&id, record) in &doc.model().project_links {
                    self.links.issues.insert(
                        id,
                        "Host location changed. Review the source relative to the new host folder."
                            .into(),
                    );
                    self.links.known.insert(id, record.parameters.clone());
                }
            }
        }
        let records = &doc.model().project_links;
        if self.links.observed_revision != Some(doc.revision()) {
            self.links.observed_revision = Some(doc.revision());
            self.links.loaded.retain(|id, source| {
                records.get(id).is_some_and(|r| {
                    r.parameters.source_project == source.editor.document.model().project.id()
                        && r.parameters
                            .source_sha256
                            .eq_ignore_ascii_case(&source.digest)
                        && r.parameters.relative_path == source.locator
                })
            });
            self.links.known.retain(|id, _| records.contains_key(id));
            self.links.queue.retain(|id| records.contains_key(id));
            for (&id, record) in records {
                if self.links.known.get(&id) != Some(&record.parameters) {
                    self.links.known.insert(id, record.parameters.clone());
                    if self.opened_path.is_some()
                        && !self.links.loaded.contains_key(&id)
                        && !self.links.queue.contains(&id)
                    {
                        self.links.queue.push_back(id);
                    }
                }
            }
        }
        self.links.issues.retain(|id, _| records.contains_key(id));
        if self
            .links
            .selected
            .is_some_and(|id| !records.contains_key(&id))
        {
            self.links.selected = None;
        }
        if self
            .links
            .review
            .as_ref()
            .is_some_and(|r| r.revision != doc.revision())
        {
            self.links.review = None;
            self.links.error = Some("Host document changed. Review the link again.".into());
        }

        if self
            .links
            .restoring
            .as_ref()
            .is_some_and(|r| r.job.is_finished())
        {
            let restore = self.links.restoring.take().unwrap();
            let result = restore
                .job
                .join()
                .unwrap_or_else(|_| Err(Error::Invalid("Link source reader stopped".into())));
            if records
                .get(&restore.id)
                .is_some_and(|r| r.parameters == restore.params)
                && !self.links.loaded.contains_key(&restore.id)
            {
                match result.and_then(|source| {
                    validate_link_mapping(doc.model(), source.document.model(), &restore.params)?;
                    Ok(source.snapshot())
                }) {
                    Ok(snapshot) => {
                        self.links.loaded.insert(restore.id, snapshot);
                        self.links.issues.remove(&restore.id);
                    }
                    Err(e) => {
                        self.links.issues.insert(restore.id, e.to_string());
                    }
                }
                self.links.layer = None;
            }
        }
        if self.links.restoring.is_none()
            && let Some(id) = self.links.queue.pop_front()
            && !self.links.loaded.contains_key(&id)
            && let Some(record) = records.get(&id)
            && let Some(path) = self.opened_path.clone()
        {
            let params = record.parameters.clone();
            let saved = params.clone();
            let project = doc.model().project.id();
            let job = std::thread::Builder::new()
                .name("restore-project-link".into())
                .spawn(move || {
                    ReadSource::read(
                        &path,
                        &saved.relative_path,
                        project,
                        Some((saved.source_project, Some(&saved.source_sha256))),
                    )
                });
            match job {
                Ok(job) => self.links.restoring = Some(Restore { id, params, job }),
                Err(e) => {
                    self.links.issues.insert(id, e.to_string());
                }
            }
        }
        self.sync_link_sources();
    }

    pub(super) fn restoring_project_links(&self) -> bool {
        self.links.restoring.is_some() || !self.links.queue.is_empty()
    }

    fn review_project_link(&mut self, edit_loaded: bool) -> Result<()> {
        self.links.review = None;
        let path = self.opened_path.as_ref().ok_or_else(|| {
            Error::Invalid("Save the host project before attaching a link".into())
        })?;
        let doc = &self.editor.document;
        let id = self.links.selected;
        let saved = id
            .map(|id| {
                doc.model()
                    .project_links
                    .get(&id)
                    .ok_or_else(|| Error::Invalid("Link no longer exists".into()))
            })
            .transpose()?;
        let locator = self.links.path.clone();
        let source = if edit_loaded {
            self.links
                .loaded
                .get(&id.ok_or_else(|| Error::Invalid("Choose a loaded link".into()))?)
                .cloned()
                .ok_or_else(|| Error::Invalid("Load the link before editing its mapping".into()))?
        } else {
            ReadSource::read(
                path,
                &locator,
                doc.model().project.id(),
                saved.map(|s| (s.parameters.source_project, None)),
            )?
            .snapshot()
        };
        let mut params = saved
            .map(|s| s.parameters.clone())
            .unwrap_or_else(|| ProjectLinkParams {
                relative_path: locator.clone(),
                source_project: source.editor.document.model().project.id(),
                source_sha256: source.digest.clone(),
                translation: [0.; 3],
                yaw: 0.,
                room_bounding: false,
                room_level_map: BTreeMap::new(),
                phase_map: os_model::suggest_project_link_phase_map(
                    doc.model(),
                    source.editor.document.model(),
                ),
            });
        if !edit_loaded {
            params.relative_path = locator;
            if !params.source_sha256.eq_ignore_ascii_case(&source.digest) {
                params.source_sha256 = source.digest.clone();
            }
        }
        self.links.review = Some(Review {
            session: doc.session_id(),
            revision: doc.revision(),
            host_path: path.clone(),
            id,
            params,
            attachment: id.is_some_and(|id| doc.model().project_link_attachments.contains(&id)),
            source,
        });
        Ok(())
    }

    fn apply_project_link(&mut self) -> Result<()> {
        let review = self
            .links
            .review
            .as_ref()
            .ok_or_else(|| Error::Invalid("Review a link source first".into()))?;
        let doc = &self.editor.document;
        os_core::ensure(
            doc.session_id() == review.session
                && doc.revision() == review.revision
                && self.opened_path.as_ref() == Some(&review.host_path),
            "Link review is stale; review the source again",
        )?;
        validate_link_mapping(
            doc.model(),
            review.source.editor.document.model(),
            &review.params,
        )?;
        let params = review.params.clone();
        let affects_room_ceilings = params.room_bounding
            || review
                .id
                .and_then(|id| doc.model().project_links.get(&id))
                .is_some_and(|link| link.parameters.room_bounding);
        let mut commands = Vec::new();
        let id = if let Some(id) = review.id {
            let saved = doc
                .model()
                .project_links
                .get(&id)
                .ok_or_else(|| Error::Invalid("Link was removed".into()))?;
            if saved.parameters != params {
                commands.push(Command::UpdateProjectLink {
                    id,
                    parameters: params,
                });
            }
            id
        } else {
            let link = ProjectLink::new("core.project_link", params);
            let id = link.id();
            commands.push(Command::AddProjectLink(link));
            id
        };
        if doc.model().project_link_attachments.contains(&id) != review.attachment {
            commands.push(Command::SetProjectLinkAttachment {
                id,
                attachment: review.attachment,
            });
        }
        if !commands.is_empty() {
            self.editor.document.execute(
                if review.id.is_some() {
                    "Update project link"
                } else {
                    "Attach project link"
                },
                commands,
            )?;
        }
        let review = self.links.review.take().unwrap();
        self.links.loaded.insert(id, review.source);
        self.links.issues.remove(&id);
        self.links.selected = Some(id);
        self.links.layer = None;
        self.fit_requested = true;
        let refreshed = self.sync_link_sources();
        if affects_room_ceilings && !refreshed {
            self.editor.refresh_room_source_ceilings();
            self.viewport_cache = None;
        }
        Ok(())
    }
}
