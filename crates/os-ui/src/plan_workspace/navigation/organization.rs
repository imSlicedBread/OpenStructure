//! Project Browser organization belongs to the workspace. Folder membership
//! uses view IDs so renames, sheet moves and undo never depend on a title.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash)]
enum Group {
    #[default]
    Standard,
    Kind,
    Level,
    Sheet,
    Folder,
    Scale,
    Phase,
}

const OPTIONS: [(Group, &str); 7] = [
    (Group::Standard, "Default"),
    (Group::Kind, "View type"),
    (Group::Level, "Level"),
    (Group::Sheet, "Sheet"),
    (Group::Folder, "Folders"),
    (Group::Scale, "Scale"),
    (Group::Phase, "Phase"),
];

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Organization {
    group: Group,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    secondary: Option<Group>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    parents: BTreeMap<String, String>,
    pub(super) reverse: bool,
    pub(super) unplaced: bool,
    folders: BTreeMap<String, BTreeSet<Id>>,
}

fn name_ok(s: &str) -> bool {
    !s.is_empty() && s.trim() == s && s.chars().count() <= 64 && !s.chars().any(char::is_control)
}

#[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Hash)]
enum Bucket {
    Type(&'static str),
    Level(usize, Id),
    Sheet(String, Id),
    Folder(String),
    Scale(u64),
    Phase(u32, Id),
    Other(&'static str),
}

#[derive(Default)]
struct Node {
    count: usize,
    views: Vec<Id>,
    children: BTreeMap<Bucket, Node>,
}

pub(super) struct Branch {
    key: Bucket,
    label: String,
    views: Vec<Id>,
    children: Vec<Branch>,
}

impl Node {
    fn finish(self, model: &Model, reverse: bool) -> Vec<Branch> {
        self.children
            .into_iter()
            .map(|(key, mut node)| {
                node.views
                    .sort_by_cached_key(|id| model.views[id].parameters.name.to_lowercase());
                if reverse {
                    node.views.reverse();
                }
                let name = match &key {
                    Bucket::Level(_, id) => model.levels[id].parameters.name.clone(),
                    Bucket::Phase(_, id) => model.phases[id].parameters.name.clone(),
                    Bucket::Scale(bits) => format!("1:{}", f64::from_bits(*bits)),
                    Bucket::Type(s) | Bucket::Other(s) => s.to_string(),
                    Bucket::Sheet(number, id) => {
                        format!("{number} · {}", model.sheets[id].parameters.name)
                    }
                    Bucket::Folder(name) => name.clone(),
                };
                Branch {
                    key,
                    label: format!("{name} ({})", node.count),
                    views: std::mem::take(&mut node.views),
                    children: node.finish(model, reverse),
                }
            })
            .collect()
    }
}

impl Branch {
    pub(super) fn show(
        &self,
        ui: &mut egui::Ui,
        model: &Model,
        group: &mut impl FnMut(&mut egui::Ui, Page, &str),
    ) {
        egui::CollapsingHeader::new(&self.label)
            .id_salt(("organized", &self.key))
            .default_open(true)
            .show(ui, |ui| {
                if let Bucket::Sheet(_, sheet) = self.key {
                    group(ui, Page::Sheet(sheet), "Open sheet");
                }
                for child in &self.children {
                    child.show(ui, model, group);
                }
                for &id in &self.views {
                    group(ui, Page::View(id), &model.views[&id].parameters.name);
                }
            });
    }
}

fn property(
    group: Group,
    model: &Model,
    id: Id,
    order: &BTreeMap<Id, usize>,
    latest: Option<Id>,
) -> Bucket {
    use os_model::SectionPhase;
    let p = &model.views[&id].parameters;
    match group {
        Group::Level => p
            .level
            .and_then(|l| order.get(&l).map(|&i| Bucket::Level(i, l)))
            .unwrap_or(Bucket::Other("No associated level")),
        Group::Scale => p
            .plan
            .as_ref()
            .map(|s| s.scale_denominator)
            .or_else(|| p.section.as_ref().map(|s| s.scale_denominator))
            .or_else(|| p.drafting.as_ref().map(|s| s.scale_denominator))
            // Positive finite denominators have the same bit order as their numeric order.
            .map(|n| Bucket::Scale(n.to_bits()))
            .unwrap_or(Bucket::Other("No view scale")),
        Group::Phase => {
            let phase = if let Some(plan) = &p.plan {
                plan.target_phase.or(latest)
            } else {
                match p
                    .section
                    .as_ref()
                    .map(|s| s.phase)
                    .or_else(|| p.perspective.as_ref().map(|s| s.phase))
                    .or_else(|| p.elevation.as_ref().map(|s| s.phase))
                    .or_else(|| p.facade.as_ref().map(|s| s.phase))
                {
                    Some(SectionPhase::Pinned { phase }) => Some(phase),
                    Some(SectionPhase::Latest) => latest,
                    _ => None,
                }
            };
            phase
                .and_then(|id| {
                    model
                        .phases
                        .get(&id)
                        .map(|p| Bucket::Phase(p.parameters.order, id))
                })
                .unwrap_or(Bucket::Other("Unphased"))
        }
        Group::Kind | Group::Standard => Bucket::Type(view_kind(model, id)),
        Group::Folder | Group::Sheet => unreachable!("primary grouping only"),
    }
}

impl Organization {
    fn hierarchy_ok(&self, parents: &BTreeMap<String, String>) -> bool {
        parents.keys().all(|child| {
            let mut current = child;
            for _ in 0..5 {
                if !self.folders.contains_key(current) {
                    return false;
                }
                let Some(parent) = parents.get(current) else {
                    return true;
                };
                current = parent;
            }
            false
        })
    }

    fn allows_secondary(&self, g: Group) -> bool {
        self.group != Group::Standard
            && self.group != g
            && matches!(g, Group::Kind | Group::Level | Group::Scale | Group::Phase)
    }

    fn change_folder(&mut self, old: &str, new: Option<String>) {
        let Some(ids) = self.folders.remove(old) else {
            return;
        };
        let parent = self.parents.remove(old);
        if let Some(name) = &new {
            self.folders.insert(name.clone(), ids);
            if let Some(p) = &parent {
                self.parents.insert(name.clone(), p.clone());
            }
        }
        let replacement = new.or(parent);
        self.parents.retain(|_, p| {
            if p == old {
                let Some(name) = &replacement else {
                    return false;
                };
                p.clone_from(name);
            }
            true
        });
    }

    pub(super) fn valid(&self) -> bool {
        let mut names = BTreeSet::new();
        let mut seen = BTreeSet::new();
        self.folders.len() <= 128
            && self.parents.len() <= self.folders.len()
            && self.hierarchy_ok(&self.parents)
            && self.secondary.is_none_or(|g| self.allows_secondary(g))
            && self.folders.iter().all(|(name, ids)| {
                name_ok(name)
                    && names.insert(name.to_lowercase())
                    && ids.iter().all(|id| seen.insert(*id))
            })
    }

    pub(super) fn custom(&self) -> bool {
        self.group != Group::Standard || self.unplaced
    }

    fn assign(&mut self, folder: &str, id: Id, value: bool) {
        for (name, ids) in &mut self.folders {
            if name == folder && value {
                ids.insert(id);
            } else {
                ids.remove(&id);
            }
        }
    }

    pub(super) fn branches(&self, model: &Model) -> Vec<Branch> {
        let mut groups = BTreeMap::<Bucket, Vec<Id>>::new();
        let mut placed = BTreeSet::new();
        if self.group == Group::Sheet || self.unplaced {
            for (&id, s) in &model.sheets {
                let mut seen = BTreeSet::new();
                for vp in &s.parameters.viewports {
                    placed.insert(vp.view);
                    if self.group == Group::Sheet
                        && !self.unplaced
                        && seen.insert(vp.view)
                        && model.views.contains_key(&vp.view)
                    {
                        groups
                            .entry(Bucket::Sheet(s.parameters.number.clone(), id))
                            .or_default()
                            .push(vp.view);
                    }
                }
            }
        }
        let mut levels: Vec<_> = model.levels.keys().copied().collect();
        levels.sort_by(|a, b| {
            model.levels[a]
                .parameters
                .elevation
                .total_cmp(&model.levels[b].parameters.elevation)
        });
        let order: BTreeMap<_, _> = levels
            .into_iter()
            .enumerate()
            .map(|(i, id)| (id, i))
            .collect();
        let mut folders = BTreeMap::new();
        if self.group == Group::Folder {
            for (folder, ids) in &self.folders {
                for &id in ids {
                    folders.insert(id, folder);
                }
            }
        }
        let latest = model.latest_phase();
        for (&id, v) in &model.views {
            let perspective = v.parameters.kind == ViewKind::Perspective;
            if self.unplaced && (placed.contains(&id) || perspective) {
                continue;
            }
            let key = match self.group {
                Group::Sheet if placed.contains(&id) => continue,
                Group::Sheet if perspective => Bucket::Other("3D views"),
                Group::Sheet => Bucket::Other("Unplaced"),
                Group::Folder => folders
                    .get(&id)
                    .map(|f| Bucket::Folder((*f).clone()))
                    .unwrap_or(Bucket::Other("Unfiled")),
                g => property(g, model, id, &order, latest),
            };
            groups.entry(key).or_default().push(id);
        }
        let mut root = Node::default();
        for (key, views) in groups {
            let mut path = vec![key];
            while let Some(Bucket::Folder(name)) = path.last() {
                let Some(parent) = self.parents.get(name) else {
                    break;
                };
                path.push(Bucket::Folder(parent.clone()));
            }
            let mut node = &mut root;
            for k in path.into_iter().rev() {
                node = node.children.entry(k).or_default();
                node.count += views.len();
            }
            if let Some(g) = self.secondary {
                for id in views {
                    let child = node
                        .children
                        .entry(property(g, model, id, &order, latest))
                        .or_default();
                    child.count += 1;
                    child.views.push(id);
                }
            } else {
                node.views = views;
            }
        }
        root.finish(model, self.reverse)
    }
}

pub(super) struct Draft {
    org: Organization,
    selected: String,
    name: String,
    query: String,
    session: Id,
}

impl DesktopApp {
    pub(super) fn begin_organization(&mut self) {
        let org = self.plans.navigation.org.clone();
        let selected = org.folders.keys().next().cloned().unwrap_or_default();
        self.plans.navigation.organizing = Some(Draft {
            org,
            selected,
            name: String::new(),
            query: String::new(),
            session: self.editor.document.session_id(),
        });
    }

    pub(crate) fn organization_dialog(&mut self, ctx: &egui::Context) -> bool {
        let Some(mut draft) = self.plans.navigation.organizing.take() else {
            return false;
        };
        if draft.session != self.editor.document.session_id()
            || ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            return true;
        }
        let mut apply = false;
        let mut cancel = false;
        egui::Modal::new(egui::Id::new("organize_views")).show(ctx, |ui| {
            ui.set_width(435.);
            ui.heading("Organize views");
            ui.horizontal_wrapped(|ui| {
                for (choice, label) in OPTIONS {
                    ui.selectable_value(&mut draft.org.group, choice, label);
                }
            });
            ui.horizontal(|ui| {
                if draft.org.group != Group::Standard {
                    ui.label("Then by");
                    if draft
                        .org
                        .secondary
                        .is_some_and(|g| !draft.org.allows_secondary(g))
                    {
                        draft.org.secondary = None;
                    }
                    let label = OPTIONS
                        .iter()
                        .find(|(g, _)| Some(*g) == draft.org.secondary)
                        .map_or("None", |(_, s)| *s);
                    egui::ComboBox::from_id_salt("secondary_group")
                        .selected_text(label)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut draft.org.secondary, None, "None");
                            for (choice, label) in OPTIONS {
                                if draft.org.allows_secondary(choice) {
                                    ui.selectable_value(
                                        &mut draft.org.secondary,
                                        Some(choice),
                                        format!("By {}", label.to_lowercase()),
                                    );
                                }
                            }
                        });
                } else {
                    draft.org.secondary = None;
                }
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut draft.org.reverse, "Reverse name order");
                ui.checkbox(&mut draft.org.unplaced, "Only unplaced drawings");
            });
            if draft.org.group == Group::Folder {
                ui.separator();
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("browser_folder")
                        .width(190.)
                        .selected_text(if draft.selected.is_empty() {
                            "Create a folder"
                        } else {
                            &draft.selected
                        })
                        .truncate()
                        .show_ui(ui, |ui| {
                            for folder in draft.org.folders.keys() {
                                ui.selectable_value(&mut draft.selected, folder.clone(), folder);
                            }
                        });
                    if ui
                        .add_enabled(
                            !draft.selected.is_empty(),
                            egui::Button::new("Remove folder"),
                        )
                        .on_hover_text(
                            "Direct members move to Unfiled. Subfolders move up one level.",
                        )
                        .clicked()
                    {
                        draft.org.change_folder(&draft.selected, None);
                        draft.selected =
                            draft.org.folders.keys().next().cloned().unwrap_or_default();
                    }
                });
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut draft.name)
                            .hint_text("Folder name")
                            .char_limit(64)
                            .desired_width(180.),
                    );
                    let name = draft.name.trim().to_owned();
                    let unique = name_ok(&name)
                        && !draft
                            .org
                            .folders
                            .keys()
                            .any(|f| f.to_lowercase() == name.to_lowercase());
                    if ui
                        .add_enabled(
                            unique && draft.org.folders.len() < 128,
                            egui::Button::new("Add folder"),
                        )
                        .clicked()
                    {
                        draft.org.folders.insert(name.clone(), BTreeSet::new());
                        draft.selected = name.clone();
                        draft.name.clear();
                    }
                    if ui
                        .add_enabled(
                            unique && !draft.selected.is_empty(),
                            egui::Button::new("Rename folder"),
                        )
                        .clicked()
                    {
                        draft.org.change_folder(&draft.selected, Some(name.clone()));
                        draft.selected = name;
                        draft.name.clear();
                    }
                });
                if !draft.selected.is_empty() {
                    ui.horizontal(|ui| {
                        ui.label("Parent folder");
                        let current = draft.org.parents.get(&draft.selected).cloned();
                        let mut selected = current.clone();
                        egui::ComboBox::from_id_salt("folder_parent")
                            .width(220.)
                            .selected_text(current.as_deref().unwrap_or("Top level"))
                            .truncate()
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut selected, None, "Top level");
                                let mut parents = draft.org.parents.clone();
                                for name in draft.org.folders.keys() {
                                    parents.insert(draft.selected.clone(), name.clone());
                                    if draft.org.hierarchy_ok(&parents) {
                                        ui.selectable_value(
                                            &mut selected,
                                            Some(name.clone()),
                                            name,
                                        );
                                    }
                                }
                            });
                        if selected != current {
                            if let Some(p) = selected {
                                draft.org.parents.insert(draft.selected.clone(), p);
                            } else {
                                draft.org.parents.remove(&draft.selected);
                            }
                        }
                    });
                    ui.weak("Check views to move them here. Uncheck to return to Unfiled.");
                    ui.add(
                        egui::TextEdit::singleline(&mut draft.query)
                            .hint_text("Find a view")
                            .desired_width(410.)
                            .char_limit(100),
                    );
                    let model = self.editor.document.model();
                    let query = draft.query.trim().to_lowercase();
                    let mut items: Vec<_> = model
                        .views
                        .keys()
                        .map(|&id| (Page::View(id).title(model), id))
                        .filter(|(title, _)| title.to_lowercase().contains(&query))
                        .collect();
                    items.sort();
                    egui::ScrollArea::vertical()
                        .id_salt("folder_members")
                        .max_height(190.)
                        .show_rows(
                            ui,
                            ui.spacing().interact_size.y,
                            items.len(),
                            |ui, range| {
                                for (title, id) in &items[range] {
                                    let mut checked =
                                        draft.org.folders[&draft.selected].contains(id);
                                    if ui
                                        .push_id(id, |ui| {
                                            ui.style_mut().wrap_mode =
                                                Some(egui::TextWrapMode::Truncate);
                                            ui.add(egui::Checkbox::new(
                                                &mut checked,
                                                title.as_str(),
                                            ))
                                            .on_hover_text(title)
                                        })
                                        .inner
                                        .changed()
                                    {
                                        draft.org.assign(&draft.selected, *id, checked);
                                    }
                                }
                            },
                        );
                }
            }
            ui.separator();
            ui.weak("Save a workspace to keep this organization across restarts.");
            ui.horizontal(|ui| {
                apply = ui.button("Apply organization").clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
        if apply {
            self.plans.navigation.org = draft.org;
            self.plans.navigation.search = Default::default();
        } else if !cancel {
            self.plans.navigation.organizing = Some(draft);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_organization_tree_validation_and_promotion() {
        let mut org:Organization=serde_json::from_str(r#"{"group":"Folder","reverse":false,"unplaced":false,"folders":{"A":[],"B":[],"C":[],"D":[],"E":[],"F":[]}}"#).unwrap();
        assert!(org.valid());
        for (child, parent) in [("B", "A"), ("C", "B"), ("D", "C"), ("E", "D")] {
            org.parents.insert(child.into(), parent.into());
        }
        assert!(org.valid());
        for (child, parent) in [
            ("F", "E"),
            ("A", "B"),
            ("F", "F"),
            ("F", "missing"),
            ("missing", "A"),
        ] {
            org.parents.insert(child.into(), parent.into());
            assert!(!org.valid());
            org.parents.remove(child);
        }
        org.change_folder("B", Some("Issue".into()));
        assert_eq!(org.parents["Issue"], "A");
        assert_eq!(org.parents["C"], "Issue");
        org.change_folder("Issue", None);
        assert_eq!(org.parents["C"], "A");
        org.change_folder("A", None);
        assert!(!org.parents.contains_key("C"));
        assert!(org.valid());
        for g in [Group::Sheet, Group::Folder, Group::Standard] {
            org.secondary = Some(g);
            assert!(!org.valid());
        }
    }

    #[test]
    fn browser_organization_phase_and_scale_track_changes_and_undo() {
        let mut app = DesktopApp::new().unwrap();
        let level = app.active_level;
        let a = app.editor.create_floor_plan("A", level).unwrap();
        let b = app.editor.create_floor_plan("B", level).unwrap();
        let model = app.editor.document.model();
        let mut params = model.views[&b].parameters.clone();
        let existing = model.existing_phase().unwrap();
        let latest = model.latest_phase().unwrap();
        let org = Organization {
            group: Group::Phase,
            secondary: Some(Group::Scale),
            ..Default::default()
        };
        let rows = org.branches(model);
        let latest_name = &model.phases[&latest].parameters.name;
        assert!(
            rows.iter()
                .any(|r| r.label == format!("{latest_name} (2)") && r.children[0].views == [a, b])
        );
        let plan = params.plan.as_mut().unwrap();
        plan.target_phase = Some(existing);
        plan.scale_denominator = 50.;
        app.editor
            .command(
                "Change drawing",
                os_document::Command::UpdateView {
                    id: b,
                    parameters: params,
                },
            )
            .unwrap();
        let rows = org.branches(app.editor.document.model());
        assert!(matches!(rows[0].key,Bucket::Phase(_,id) if id==existing));
        assert_eq!(rows[0].children[0].label, "1:50 (1)");
        let scales = Organization {
            group: Group::Scale,
            ..Default::default()
        };
        let rows = scales.branches(app.editor.document.model());
        assert_eq!(rows[0].views, [b]);
        assert_eq!(rows[1].views, [a]);
        app.editor.undo().unwrap();
        assert_eq!(
            scales.branches(app.editor.document.model())[0].views,
            [a, b]
        );
    }

    #[test]
    fn browser_organization_level_sort_and_exclusive_membership() {
        let mut app = DesktopApp::new().unwrap();
        let lower = app.active_level;
        let z = app.editor.create_floor_plan("Zulu", lower).unwrap();
        let a = app.editor.create_floor_plan("Alpha", lower).unwrap();
        app.add_level();
        let upper = app.active_level;
        let b = app.editor.create_floor_plan("Beta", upper).unwrap();
        let model = app.editor.document.model();
        let mut org = Organization {
            group: Group::Level,
            ..Default::default()
        };
        let rows = org.branches(model);
        assert_eq!(rows[0].views, vec![a, z]);
        assert_eq!(rows[1].views, vec![b]);
        org.reverse = true;
        assert_eq!(org.branches(model)[0].views, vec![z, a]);
        org.group = Group::Kind;
        assert!(org.branches(model).iter().any(|r| r.views == [z, b, a]));
        org.folders.insert("Permit".into(), [a].into());
        org.folders.insert("Review".into(), [a, b].into());
        assert!(!org.valid());
        org.assign("Review", a, true);
        assert!(org.valid());
        assert!(org.folders["Permit"].is_empty());
        org.folders.insert("review".into(), BTreeSet::new());
        assert!(!org.valid());
    }
}
