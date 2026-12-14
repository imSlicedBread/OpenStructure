//! Explicit project-local navigation snapshots, independent of model transactions.
use super::*;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};

const LIMIT: usize = 2 * 1024 * 1024;
type Fallible<T> = std::result::Result<T, String>;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    #[serde(default)]
    organization: super::organization::Organization,
    pages: Vec<Page>,
    active: Page,
    split: bool,
    plans: BTreeMap<Id, [f64; 3]>,
    model: Option<[f64; 6]>,
    // Missing in older workspace files. An explicit empty list restores
    // unboxed tabs, whereas legacy workspaces leave session boxes alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sections: Option<Vec<(Option<Id>, crate::viewport::SavedBox)>>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Library {
    version: u8,
    project: Id,
    workspaces: BTreeMap<String, Snapshot>,
}

pub(super) struct Manager {
    path: PathBuf,
    original: Option<Vec<u8>>,
    library: Library,
    name: String,
    remove: Option<String>,
    error: Option<String>,
}

fn read(path: &Path) -> Fallible<Option<Vec<u8>>> {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let mut bytes = Vec::new();
    file.take((LIMIT + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > LIMIT {
        return Err("Workspace file exceeds 2 MiB.".into());
    }
    Ok(Some(bytes))
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.trim() == name
        && name.chars().count() <= 64
        && !name.chars().any(char::is_control)
}

impl Page {
    fn box_key(self) -> Option<Option<Id>> {
        match self {
            Self::Model => Some(None),
            Self::View(id) => Some(Some(id)),
            Self::Sheet(_) => None,
        }
    }
}

impl Snapshot {
    fn valid(&self) -> bool {
        let scale = |v: f64| (0.001..=1_000_000.).contains(&v);
        self.organization.valid()
            && self.pages.contains(&self.active)
            && self.pages.len() <= 256
            && self
                .pages
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len()
                == self.pages.len()
            && self.sections.as_ref().is_none_or(|boxes| {
                let mut keys = BTreeSet::new();
                boxes.len() <= self.pages.len()
                    && boxes.iter().all(|(key, b)| {
                        keys.insert(*key)
                            && self.pages.iter().any(|page| page.box_key() == Some(*key))
                            && b.valid()
                    })
            })
            && self.plans.len() <= self.pages.len()
            && self.plans.iter().all(|(id, [x, y, z])| {
                self.pages.contains(&Page::View(*id))
                    && x.abs() <= 1e9
                    && y.abs() <= 1e9
                    && scale(*z)
            })
            && self.model.is_none_or(|[x, y, z, yaw, pitch, zoom]| {
                [x, y, z, yaw].iter().all(|v| v.abs() <= 1e9)
                    && (0.0..=std::f64::consts::FRAC_PI_2).contains(&pitch)
                    && scale(zoom)
            })
    }
}

impl Manager {
    fn open(app: &DesktopApp) -> Fallible<Self> {
        let mut file = app
            .opened_path
            .as_ref()
            .ok_or("Save the project before saving a workspace.")?
            .as_os_str()
            .to_owned();
        file.push(".views.json");
        let path = PathBuf::from(file);
        let original = read(&path)?;
        let project = app.editor.document.model().project.id();
        let library: Library = match &original {
            Some(data) => {
                serde_json::from_slice(data).map_err(|e| format!("Invalid workspace file. {e}"))?
            }
            None => Library {
                version: 1,
                project,
                workspaces: BTreeMap::new(),
            },
        };
        if library.project != project
            || library.version != 1
            || library.workspaces.len() > 128
            || !library
                .workspaces
                .iter()
                .all(|(name, s)| valid_name(name) && s.valid())
        {
            return Err(
                "Invalid workspace data or different project. The file was left unchanged.".into(),
            );
        }
        Ok(Self {
            path,
            original,
            library,
            name: String::new(),
            remove: None,
            error: None,
        })
    }

    fn write(&mut self, name: &str, snapshot: Option<Snapshot>) -> Fallible<()> {
        if !valid_name(name) {
            return Err("Enter a name of up to 64 characters.".into());
        }
        let mut list = self.library.workspaces.clone();
        if let Some(s) = snapshot {
            if !s.valid() {
                return Err("Check the camera limits and keep at most 256 tabs open.".into());
            }
            list.insert(name.to_owned(), s);
        } else {
            list.remove(name);
        }
        if list.len() > 128 {
            return Err("Keep at most 128 workspaces per project.".into());
        }
        let next = Library {
            version: 1,
            project: self.library.project,
            workspaces: list,
        };
        let data = serde_json::to_vec_pretty(&next).map_err(|e| e.to_string())?;
        if data.len() > LIMIT {
            return Err("Workspace file would exceed 2 MiB.".into());
        }
        let mut temp = tempfile::NamedTempFile::new_in(self.path.parent().unwrap())
            .map_err(|e| e.to_string())?;
        temp.write_all(&data)
            .and_then(|_| temp.as_file().sync_all())
            .map_err(|e| e.to_string())?;
        if read(&self.path)? != self.original {
            return Err("Workspace file changed. Reopen Saved workspaces.".into());
        }
        if self.original.is_some() {
            temp.persist(&self.path)
        } else {
            temp.persist_noclobber(&self.path)
        }
        .map_err(|e| e.to_string())?;
        self.library = next;
        self.original = Some(data);
        Ok(())
    }
}

impl DesktopApp {
    fn capture_workspace(&self) -> Snapshot {
        let pages = self.plans.navigation.pages.clone();
        let active = self.current_page();
        let plans = pages
            .iter()
            .filter_map(|page| {
                let Page::View(id) = page else { return None };
                let c = self.plans.cameras.get(id)?;
                Some((*id, [c.center.x, c.center.y, c.pixels_per_metre]))
            })
            .collect();
        let model = (self.plans.active_sheet.is_none()
            && (self.plans.active.is_none() || self.plans.split))
            .then(|| {
                let c = self
                    .model_visibility
                    .workspace_camera(self.plans.active.or_else(|| self.standalone_view_id()))
                    .unwrap_or(self.camera);
                [
                    c.target.x,
                    c.target.y,
                    c.target.z,
                    c.yaw,
                    c.pitch,
                    c.pixels_per_metre,
                ]
            });
        let sections = pages
            .iter()
            .filter_map(|page| {
                let key = page.box_key()?;
                Some((key, self.model_visibility.saved_box(key)?))
            })
            .collect();
        Snapshot {
            organization: self.plans.navigation.org.clone(),
            sections: Some(sections),
            pages,
            active,
            plans,
            split: self.plans.split,
            model,
        }
    }

    fn restore_workspace(&mut self, s: &Snapshot) -> Fallible<()> {
        let model = self.editor.document.model();
        if !s.active.exists(model) {
            return Err("The active view was deleted. Choose another workspace.".into());
        }
        let pages: Vec<_> = s
            .pages
            .iter()
            .copied()
            .filter(|p| p.exists(model))
            .collect();
        let skipped = s.pages.len() - pages.len();
        if !self.activate_page(s.active) {
            return Err("Finish the current sheet layout first.".into());
        }
        self.cancel_plan_authoring_for_modal();
        if let Some(boxes) = &s.sections {
            for key in pages.iter().filter_map(|page| page.box_key()) {
                let saved = boxes.iter().find(|(id, _)| *id == key).map(|(_, b)| b);
                self.model_visibility
                    .restore_box(&self.editor.document, key, saved);
            }
        }
        self.plans.navigation.pages = pages;
        self.plans.navigation.org = s.organization.clone();
        self.plans.navigation.search = Default::default();
        self.plans.split = s.split && self.active_drafting_view().is_none();
        for (&id, &[x, y, pixels_per_metre]) in &s.plans {
            if self.editor.document.model().views.contains_key(&id) {
                self.plans.cameras.insert(
                    id,
                    PlanCamera {
                        center: Point2::new(x, y),
                        pixels_per_metre,
                    },
                );
            }
        }
        if let Some([x, y, z, yaw, pitch, pixels_per_metre]) = s.model {
            let key = self.plans.active.or_else(|| self.standalone_view_id());
            let camera = Camera {
                target: Vec3::new(x, y, z),
                yaw,
                pitch,
                pixels_per_metre,
            };
            if !self.model_visibility.restore_workspace_camera(key, camera) {
                self.camera = camera;
            }
            self.fit_requested = false;
        }
        self.report(
            Ok(()),
            &format!("Workspace restored. {skipped} unavailable tabs skipped."),
        );
        Ok(())
    }

    pub(super) fn manage_workspaces(&mut self) {
        if !self.can_navigate() {
            return;
        }
        match Manager::open(self) {
            Ok(manager) => self.plans.navigation.manager = Some(manager),
            Err(e) => self.report(Err(Error::Invalid(e)), ""),
        }
    }

    pub(crate) fn workspace_dialog(&mut self, ctx: &egui::Context) -> bool {
        let Some(mut manager) = self.plans.navigation.manager.take() else {
            return false;
        };
        if self.plans.navigation.session != Some(self.editor.document.session_id())
            || ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            return true;
        }
        let mut close = false;
        let mut save = false;
        let mut delete = None;
        let mut open = None;
        egui::Modal::new(egui::Id::new("saved_workspaces")).show(ctx, |ui| {
            ui.set_width(390.);
            ui.heading("Saved workspaces");
            ui.label(
                "Save open tabs, plan positions and the visible 3D camera beside this project.",
            );
            ui.weak("Includes section boxes and linked cutaways. Hide and isolate filters stay in this session.");
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut manager.name)
                        .hint_text("Workspace name")
                        .char_limit(64)
                        .desired_width(225.),
                );
                let name = manager.name.trim();
                let label = if manager.library.workspaces.contains_key(name) {
                    "Update workspace"
                } else {
                    "Save workspace"
                };
                save = ui
                    .add_enabled(valid_name(name), egui::Button::new(label))
                    .clicked();
            });
            ui.separator();
            egui::ScrollArea::vertical()
                .max_height(260.)
                .show(ui, |ui| {
                    for (name, s) in &manager.library.workspaces {
                        ui.push_id(name, |ui| {
                            ui.horizontal(|ui| {
                                let title = if s.active.exists(self.editor.document.model()) {
                                    s.active.title(self.editor.document.model())
                                } else {
                                    "Missing view".into()
                                };
                                if ui
                                    .add_sized([196., 24.], egui::Button::new(name).truncate())
                                    .on_hover_text(format!(
                                        "{name} · {title} · {} tabs",
                                        s.pages.len()
                                    ))
                                    .clicked()
                                {
                                    open = Some(s.clone());
                                }
                                if ui
                                    .button("Use name")
                                    .on_hover_text("Copy this name to update the workspace")
                                    .clicked()
                                {
                                    manager.name = name.clone();
                                }
                                if manager.remove.as_ref() == Some(name) {
                                    if ui.button("Confirm").clicked() {
                                        delete = Some(name.clone());
                                    }
                                } else if ui.button("Remove").clicked() {
                                    manager.remove = Some(name.clone());
                                }
                            })
                        });
                    }
                });
            if let Some(error) = &manager.error {
                ui.colored_label(theme::ERROR, error);
            }
            close = ui.button("Close").clicked();
        });
        if let Some(s) = open {
            match self.restore_workspace(&s) {
                Ok(()) => close = true,
                Err(e) => manager.error = Some(e),
            }
        } else if save || delete.is_some() {
            let name = delete.unwrap_or_else(|| manager.name.trim().to_owned());
            match manager.write(&name, save.then(|| self.capture_workspace())) {
                Ok(()) => {
                    manager.remove = None;
                    manager.name.clear();
                    manager.error = None;
                    self.report(
                        Ok(()),
                        if save {
                            "Workspace saved."
                        } else {
                            "Workspace removed."
                        },
                    );
                }
                Err(e) => manager.error = Some(e),
            }
        }
        if !close {
            self.plans.navigation.manager = Some(manager);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_workspace_checks_conflicts_identity_camera_and_missing_pages() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = DesktopApp::new().unwrap();
        app.opened_path = Some(tmp.path().join("Study.osb"));
        let mut first = Manager::open(&app).unwrap();
        let mut other = Manager::open(&app).unwrap();
        let mut s = app.capture_workspace();
        s.pages = vec![s.active];
        first.write("Working", Some(s.clone())).unwrap();
        assert!(other.write("Other", Some(s.clone())).is_err());
        let original = std::fs::read(&first.path).unwrap();
        let mut foreign = DesktopApp::new().unwrap();
        foreign.opened_path = app.opened_path.clone();
        assert!(Manager::open(&foreign).is_err());
        let mut legacy = serde_json::to_value(&s).unwrap();
        legacy.as_object_mut().unwrap().remove("sections");
        let old: Snapshot = serde_json::from_value(legacy).unwrap();
        assert!(old.sections.is_none() && old.valid());
        let mut invalid = serde_json::to_value(&s).unwrap();
        invalid["sections"] = serde_json::json!([[null,{"center":[0,0,0],"size":[0,1,1],"yaw":0,"grips":true,"edges":true,"opening":null,"follow":false,"camera":[0,0,0,0,0,65]}]]);
        let mut malformed: Snapshot = serde_json::from_value(invalid).unwrap();
        malformed.active = Page::Model;
        malformed.pages = vec![Page::Model];
        assert!(!malformed.valid());
        let mut bad = s.clone();
        bad.model = Some([0.; 6]);
        assert!(first.write("Invalid", Some(bad)).is_err());
        let missing = Page::View(Id::new());
        s.pages.push(missing);
        app.restore_workspace(&s).unwrap();
        assert!(!app.plans.navigation.pages.contains(&missing));
        let before = app.current_page();
        s.active = missing;
        assert!(app.restore_workspace(&s).is_err());
        assert_eq!(app.current_page(), before);
        assert_eq!(std::fs::read(&first.path).unwrap(), original);
        std::fs::write(&first.path, b"unrelated").unwrap();
        assert!(Manager::open(&app).is_err());
        assert!(first.write("Working", None).is_err());
        assert_eq!(std::fs::read(&first.path).unwrap(), b"unrelated");
    }
}
