//! Edit an ordered equal-gap series stored in the opening clearances.
use super::*;
use os_model::GapMember;

pub(super) struct Series {
    anchors: Option<[Id; 2]>,
    members: Vec<Id>,
}

impl Series {
    fn total(&self) -> usize {
        self.members.len() + self.anchors.map_or(0, |_| 2)
    }
    fn all(&self) -> impl Iterator<Item = Id> + '_ {
        self.members
            .iter()
            .copied()
            .chain(self.anchors.into_iter().flatten())
    }
}

pub(super) fn series(model: &Model, id: Id) -> Vec<Series> {
    let mut sets = std::collections::BTreeMap::<_, Vec<_>>::new();
    let host = model.openings[&id].parameters.host;
    for (&other, lock) in &model.opening_clearances {
        if let Some(m) = lock.gap_member()
            && model.openings[&other].parameters.host == host
        {
            sets.entry(m.anchors).or_default().push((m.index, other));
        }
    }
    sets.into_iter()
        .filter_map(|(anchors, mut members)| {
            members.sort_unstable();
            let s = Series {
                anchors,
                members: members.into_iter().map(|(_, o)| o).collect(),
            };
            let selected = s.all().any(|o| o == id);
            selected.then_some(s)
        })
        .collect()
}

#[derive(PartialEq, Eq, Copy, Clone)]
struct Request {
    index: usize,
    total: usize,
    at_end: bool,
    tag: bool,
}

pub(super) struct Edit {
    request: Request,
    cache: Option<(Request, Result<Change>)>,
    confirmed: bool,
}

pub(super) struct Change {
    pub(super) commands: Vec<Command>,
    pub(super) proposed: Vec<Opening>,
    pub(super) removed: Vec<Opening>,
    pub(super) tags: Vec<OpeningTag>,
    pub(super) focus: Id,
    removed_tags: usize,
    gap: f64,
}

impl Edit {
    pub(super) fn new(series: &Series) -> Self {
        Self {
            request: Request {
                index: 0,
                total: series.total(),
                at_end: true,
                tag: false,
            },
            cache: None,
            confirmed: false,
        }
    }
    pub(super) fn preview(&self) -> Option<&Change> {
        self.cache.as_ref().and_then(|(key, res)| {
            if *key == self.request {
                res.as_ref().ok()
            } else {
                None
            }
        })
    }
    pub(super) fn checked(&self, draft: &Draft, app: &DesktopApp) -> Result<Change> {
        let change = self.request.build(draft, app)?;
        ensure(
            change.removed.is_empty() || (self.confirmed && self.preview().is_some()),
            "Confirm the listed removals",
        )?;
        Ok(change)
    }

    pub(super) fn controls(&mut self, draft: &Draft, app: &DesktopApp, ui: &mut egui::Ui) -> bool {
        let model = app.editor.document.model();
        let r = &mut self.request;
        if draft.series.len() > 1 {
            for (i, s) in draft.series.iter().enumerate() {
                let label = if let Some([a, b]) = s.anchors {
                    format!(
                        "Jambs at {:.3} – {:.3} m ({} openings)",
                        model.openings[&a].parameters.offset,
                        model.openings[&b].parameters.offset,
                        s.total()
                    )
                } else {
                    format!("Wall ends ({} openings)", s.total())
                };
                if ui.selectable_value(&mut r.index, i, label).changed() {
                    r.total = s.total();
                }
            }
        }
        let series = &draft.series[r.index];
        ui.label(if series.anchors.is_some() {
            "Keep both outer openings fixed."
        } else {
            "Keep equal gaps to both wall ends."
        });
        ui.horizontal(|ui| {
            ui.label(format!("Current count {}", series.total()));
            if ui.button("−").clicked() {
                r.total = r.total.saturating_sub(1).max(2);
            }
            ui.add(egui::DragValue::new(&mut r.total).range(2..=256));
            if ui.button("+").clicked() {
                r.total = (r.total + 1).min(256);
            }
        });
        if r.total == series.total() {
            self.cache = None;
            self.confirmed = false;
            ui.weak("Choose a different count to preview the layout.");
            return false;
        }
        let adding = r.total > series.total();
        ui.horizontal(|ui| {
            ui.label(if adding {
                "Add toward host"
            } else {
                "Remove toward host"
            });
            ui.selectable_value(&mut r.at_end, false, "Start");
            ui.selectable_value(&mut r.at_end, true, "End");
        });
        if adding {
            ui.label("New openings copy the selected instance.");
            if draft.source_tag(model).is_some() {
                ui.checkbox(&mut r.tag, "Copy tag in this plan");
            }
        }
        if self.cache.as_ref().map(|(key, _)| key) != Some(&*r) {
            self.confirmed = false;
            self.cache = Some((*r, r.build(draft, app)));
        }
        match &self.cache.as_ref().unwrap().1 {
            Err(e) => {
                ui.colored_label(theme::ERROR, e.to_string());
                false
            }
            Ok(change) => {
                ui.label(format!("Clear gap: {:.3} m", change.gap));
                if change.removed.is_empty() {
                    return true;
                }
                if r.total == 2 && series.anchors.is_some() {
                    ui.label("Only the anchors remain. Equal spacing will end.");
                }
                ui.label(format!(
                    "Remove {} opening(s) and {} tag(s) across all plans",
                    change.removed.len(),
                    change.removed_tags
                ));
                egui::ScrollArea::vertical().max_height(90.).show(ui, |ui| {
                    for o in &change.removed {
                        ui.label(format!(
                            "{} · {} · {:.3} m",
                            model.opening_mark(o.id()).unwrap_or("Unmarked"),
                            o.parameters.name,
                            o.parameters.offset
                        ));
                    }
                });
                ui.checkbox(&mut self.confirmed, "Confirm listed removals");
                self.confirmed
            }
        }
    }
}

impl Request {
    fn build(self, draft: &Draft, app: &DesktopApp) -> Result<Change> {
        let document = &app.editor.document;
        let model = document.model();
        let source = draft.guard.id;
        let series = &draft.series[self.index];
        ensure(
            (2..=256).contains(&self.total) && self.total != series.total(),
            "Choose a different count from 2 to 256",
        )?;
        let drawing = app
            .plans
            .drawing
            .as_ref()
            .ok_or_else(|| Error::Invalid("Wait for the plan drawing".into()))?;
        let visible: BTreeSet<_> = drawing
            .provider_lines(draft.context)?
            .iter()
            .map(|line| line.entity)
            .collect();
        ensure(
            series.all().all(|id| visible.contains(&id)),
            "Show all array openings in this plan before editing the count",
        )?;
        ensure(
            series
                .all()
                .all(|id| model.group_instance_for_member(id).is_none()),
            "Edit the group before changing the count",
        )?;
        let mut ids = series.members.clone();
        if !self.at_end {
            ids.reverse();
        }
        let count = self.total - series.anchors.map_or(0, |_| 2);
        let mut commands = Vec::new();
        let mut added = Vec::new();
        let mut removed = Vec::new();
        let mut removed_tags = 0;
        if count < ids.len() {
            let deleting: BTreeSet<_> = ids.drain(count..).collect();
            ensure(
                !model.dimensions.values().any(|d| {
                    d.parameters
                        .references()
                        .any(|w| deleting.contains(&w.entity()))
                }),
                "A listed opening has a dimension. Change the removal side or resolve the dimension first.",
            )?;
            for tag in model
                .opening_tags
                .values()
                .filter(|tag| deleting.contains(&tag.parameters.opening))
            {
                commands.push(Command::RemoveOpeningTag(tag.id()));
                removed_tags += 1;
            }
            for id in deleting {
                commands.push(Command::RemoveOpening(id));
                removed.push(model.openings[&id].clone());
            }
            removed.sort_by(|a, b| a.parameters.offset.total_cmp(&b.parameters.offset));
        }
        while ids.len() < count {
            let opening = Opening::new("core.opening", model.openings[&source].parameters.clone());
            ids.push(opening.id());
            added.push(opening.id());
            commands.push(Command::AddOpeningCopy { source, opening });
        }
        if !self.at_end {
            ids.reverse();
        }
        for (index, &id) in ids.iter().enumerate() {
            let lock = GapMember {
                anchors: series.anchors,
                index: index as u16,
                count: count as u16,
            }
            .clearance();
            commands.push(Command::SetOpeningClearance {
                id,
                clearance: Some(lock),
            });
        }
        // Solve first. New copies start at the template station and only acquire
        // their actual positions once the entire ordered series is known.
        let candidate = document.preview_commands(commands.clone())?;
        let mut tags = Vec::new();
        if self.tag && !added.is_empty() {
            let template = draft
                .source_tag(model)
                .ok_or_else(|| Error::Invalid("Source tag is missing".into()))?;
            let path = model.walls[&draft.guard.host()].parameters.path;
            let p = &model.openings[&source].parameters;
            let width = model.resolve_opening(p)?.width;
            for id in added {
                let o = &candidate.openings[&id];
                let parameters = copy_tag(template, path, p.offset, width, o);
                parameters.validate_creation(&candidate)?;
                let tag = OpeningTag::new("core.opening_tag", parameters);
                commands.push(Command::AddOpeningTag(tag.clone()));
                tags.push(tag);
            }
            document.preview_commands(commands.clone())?;
        }
        let host = draft.guard.host();
        crate::opening_tools::validate_host_mesh(&candidate, host)?;
        let mut proposed = Vec::new();
        for &id in &ids {
            crate::opening_tools::panel_mesh(&candidate, id)?;
            proposed.push(candidate.openings[&id].clone());
        }
        let first = series
            .anchors
            .map(|a| a[0])
            .or_else(|| ids.first().copied())
            .unwrap();
        let gap = if let Some([a, b]) = series.anchors {
            let start = &candidate.openings[&a].parameters;
            candidate.openings[ids.first().unwrap_or(&b)]
                .parameters
                .offset
                - start.offset
                - candidate.resolve_opening(start)?.width
        } else {
            candidate.openings[&first].parameters.offset
        };
        let focus = if candidate.openings.contains_key(&source) {
            source
        } else {
            first
        };
        Ok(Change {
            commands,
            proposed,
            removed,
            tags,
            focus,
            removed_tags,
            gap,
        })
    }
}
