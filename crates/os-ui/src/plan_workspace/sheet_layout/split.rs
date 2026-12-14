//! Split live schedule rows across independent paper frames.
use super::*;
use os_model::SheetScheduleSegment;
use os_render::sheet::{
    PaperTable, SchedulePage, schedule_height_mm, schedule_line_range, schedule_row_capacity,
};
use std::collections::BTreeMap;

/// Only distinct, surviving orders consume rows. A duplicated sheet can
/// therefore repeat a segment without changing the rest of the set.
#[derive(Default)]
pub(crate) struct Segments(BTreeMap<Id, BTreeMap<u16, Option<u16>>>);

impl Segments {
    pub(crate) fn new<'a>(sheets: impl Iterator<Item = &'a SheetParams>) -> Self {
        let mut index = Self::default();
        for sheet in sheets {
            for segment in sheet.schedule_placements.iter().filter_map(|p| p.segment) {
                index
                    .0
                    .entry(segment.series)
                    .or_default()
                    .insert(segment.order, segment.rows_per_segment);
            }
        }
        index
    }

    pub(crate) fn page<'a>(
        &self,
        table: &'a PaperTable,
        placement: &SheetSchedulePlacement,
    ) -> Result<SchedulePage<'a>> {
        let Some(segment) = placement.segment else {
            return table.segment(0, 1, None);
        };
        let orders = self.orders(segment)?;
        let index = orders.range(..segment.order).count();
        table.segment_with_limits(index, &orders.values().copied().collect::<Vec<_>>())
    }

    pub(super) fn orders(
        &self,
        segment: SheetScheduleSegment,
    ) -> Result<&BTreeMap<u16, Option<u16>>> {
        self.0
            .get(&segment.series)
            .filter(|orders| orders.contains_key(&segment.order))
            .ok_or_else(|| Error::Invalid("Schedule segment is missing from the sheet set".into()))
    }
}

impl Draft {
    pub(super) fn segments(&self, editor: &Editor) -> Segments {
        Segments::new(editor.document.model().sheets.values().map(|sheet| {
            if sheet.id() == self.sheet {
                &self.parameters
            } else {
                self.related.get(&sheet.id()).unwrap_or(&sheet.parameters)
            }
        }))
    }

    pub(super) fn commit_layout(&self, app: &mut DesktopApp) -> Result<()> {
        os_core::ensure(
            self.grip.is_none() && self.current(&app.editor, app.plans.active_sheet),
            "sheet draft is stale or a grip is active",
        )?;
        self.page(app)?;
        if !self.dirty() {
            return Ok(());
        }
        let segments = self.segments(&app.editor);
        let mut commands = vec![Command::UpdateSheet {
            id: self.sheet,
            parameters: self.parameters.clone(),
        }];
        for (&id, params) in &self.related {
            app.sheet_page_with_segments(params, false, &mut Vec::new(), &segments)
                .map_err(|e| Error::Invalid(format!("Sheet {}: {e}", params.number)))?;
            commands.push(Command::UpdateSheet {
                id,
                parameters: params.clone(),
            });
        }
        app.editor.commands("Arrange sheet", commands)
    }

    pub(in crate::plan_workspace) fn peer_sheets(&self) -> Vec<Id> {
        self.related
            .keys()
            .chain(self.split.iter().flat_map(|batch| &batch.targets))
            .copied()
            .filter(|&id| id != self.sheet)
            .collect()
    }

    pub(super) fn page(&self, app: &DesktopApp) -> Result<SheetPage> {
        self.validate(&app.editor)?;
        app.sheet_page_with_segments(
            &self.parameters,
            false,
            &mut Vec::new(),
            &self.segments(&app.editor),
        )
    }
}

pub(super) struct Batch {
    schedule: Id,
    replace: Option<Id>,
    targets: Vec<Id>,
    anchor: Point2,
    custom: bool,
    height: f64,
    spare: u16,
    search: String,
    error: Option<String>,
}

impl Batch {
    pub(super) fn new(sheet: Id, schedule: Id, existing: Option<&SheetSchedulePlacement>) -> Self {
        Self {
            schedule,
            replace: existing.map(|p| p.id),
            targets: vec![sheet],
            anchor: existing.map_or(Point2::new(18., 18.), |p| p.paper_rect_mm.min_mm),
            custom: false,
            height: schedule_height_mm(8),
            spare: 2,
            search: String::new(),
            error: None,
        }
    }

    fn limit(&self) -> Option<u16> {
        self.custom
            .then(|| schedule_row_capacity(self.height) as u16)
    }

    fn dimensions(&self, table: &PaperTable) -> Result<Vec<Point2>> {
        let count = self.targets.len();
        os_core::ensure(
            (2..=os_model::MAX_SHEETS).contains(&count),
            "Choose at least two segments",
        )?;
        let limit = self.limit();
        let width = table.segment(0, count, limit)?.size_mm().x;
        (0..count)
            .map(|i| {
                let lines = schedule_line_range(table.line_count(), i, count, limit)?;
                os_core::ensure(
                    !lines.is_empty(),
                    "Empty segment. Choose fewer segments or reduce the custom height.",
                )?;
                let height = if self.custom {
                    self.height.max(schedule_height_mm(lines.len()))
                } else {
                    schedule_height_mm(lines.len() + usize::from(self.spare))
                };
                Ok(Point2::new(width, height))
            })
            .collect()
    }

    fn layouts(
        &self,
        app: &DesktopApp,
        draft: &Draft,
        table: &PaperTable,
    ) -> Result<BTreeMap<Id, SheetParams>> {
        let model = app.editor.document.model();
        let mut updates = BTreeMap::new();
        let series = Id::new();
        let mut columns = BTreeMap::<Id, usize>::new();
        if let Some(id) = self.replace {
            let mut params = draft.original.clone();
            let position = params
                .schedule_placements
                .iter()
                .position(|p| p.id == id && p.schedule == self.schedule && p.segment.is_none())
                .ok_or_else(|| Error::Invalid("Select a whole schedule to split".into()))?;
            params.schedule_placements.remove(position);
            updates.insert(draft.sheet, params);
        }
        for (order, (&sheet, size)) in self.targets.iter().zip(self.dimensions(table)?).enumerate()
        {
            let source = model
                .sheets
                .get(&sheet)
                .ok_or_else(|| Error::Invalid("A target sheet is missing".into()))?;
            let params = updates
                .entry(sheet)
                .or_insert_with(|| source.parameters.clone());
            let column = columns.entry(sheet).or_default();
            let origin = Point2::new(
                self.anchor.x + *column as f64 * (size.x + 6.),
                self.anchor.y,
            );
            *column += 1;
            params.schedule_placements.push(SheetSchedulePlacement {
                id: self.replace.filter(|_| order == 0).unwrap_or_default(),
                schedule: self.schedule,
                paper_rect_mm: sized_frame(origin, size),
                segment: Some(SheetScheduleSegment {
                    series,
                    order: order as u16,
                    rows_per_segment: self.limit(),
                }),
            });
            params
                .validate(model)
                .map_err(|e| Error::Invalid(format!("Sheet {}: {e}", params.number)))?;
        }
        Ok(updates)
    }

    fn apply(&self, app: &mut DesktopApp, draft: &Draft) -> Result<()> {
        os_core::ensure(
            !draft.dirty() && draft.current(&app.editor, app.plans.active_sheet),
            "Schedule placement draft is stale",
        )?;
        let table = crate::opening_schedule::paper_table_for_editor(&app.editor, self.schedule)?;
        let updates = self.layouts(app, draft, &table)?;
        let model = app.editor.document.model();
        let segments = Segments::new(
            model
                .sheets
                .values()
                .map(|s| updates.get(&s.id()).unwrap_or(&s.parameters)),
        );
        for params in updates.values() {
            app.sheet_page_with_segments(params, false, &mut Vec::new(), &segments)
                .map_err(|e| Error::Invalid(format!("Sheet {}: {e}", params.number)))?;
        }
        let commands = updates
            .into_iter()
            .map(|(id, parameters)| Command::UpdateSheet { id, parameters })
            .collect();
        app.editor.commands("Split and place schedule", commands)?;
        app.plans.pending_pdf = None;
        app.open_sheet(self.targets[0]);
        Ok(())
    }

    fn controls(&mut self, ui: &mut egui::Ui, app: &DesktopApp, draft: &Draft) -> Result<()> {
        let model = app.editor.document.model();
        let table = crate::opening_schedule::paper_table_for_editor(&app.editor, self.schedule)?;
        ui.label(format!(
            "{} · {} rows",
            model.schedules[&self.schedule].parameters.name,
            table.line_count()
        ));
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.custom, false, "Split evenly");
            ui.selectable_value(&mut self.custom, true, "Custom height");
            if self.custom {
                ui.add(
                    egui::DragValue::new(&mut self.height)
                        .range(20.0..=241.0)
                        .suffix(" mm"),
                );
                ui.label(format!("{} rows", self.limit().unwrap()));
            } else {
                ui.label("Extra rows per frame");
                ui.add(egui::DragValue::new(&mut self.spare).range(0..=36));
            }
        });
        ui.horizontal(|ui| {
            ui.label("Left / top mm");
            for n in [&mut self.anchor.x, &mut self.anchor.y] {
                ui.add(egui::DragValue::new(n).speed(0.5).max_decimals(2));
            }
            if ui.button("Add column on this sheet").clicked() {
                self.targets.push(draft.sheet);
            }
        });
        ui.add(
            egui::TextEdit::singleline(&mut self.search)
                .hint_text("Find a sheet by number or name")
                .desired_width(ui.available_width()),
        );
        let query = self.search.trim().to_ascii_lowercase();
        let mut sheets: Vec<_> = model
            .sheets
            .values()
            .filter(|s| {
                s.parameters.number.to_ascii_lowercase().contains(&query)
                    || s.parameters.name.to_ascii_lowercase().contains(&query)
            })
            .collect();
        sheets.sort_by_cached_key(|s| s.parameters.number.to_ascii_lowercase());
        ui.label("Choose sheets in page order. Click a selected sheet to remove it.");
        egui::ScrollArea::vertical()
            .id_salt("split_targets")
            .max_height(132.)
            .show(ui, |ui| {
                for sheet in sheets {
                    let selected = self.targets.contains(&sheet.id());
                    let label = format!("{} — {}", sheet.parameters.number, sheet.parameters.name);
                    if ui.selectable_label(selected, label).clicked() {
                        if selected {
                            self.targets.retain(|id| *id != sheet.id());
                        } else {
                            self.targets.push(sheet.id());
                        }
                    }
                }
            });
        let sizes = self.dimensions(&table)?;
        egui::ScrollArea::vertical()
            .id_salt("split_preview")
            .max_height(76.)
            .show(ui, |ui| {
                for (i, (&sheet, size)) in self.targets.iter().zip(sizes).enumerate() {
                    let range = schedule_line_range(
                        table.line_count(),
                        i,
                        self.targets.len(),
                        self.limit(),
                    )
                    .expect("checked row range");
                    ui.label(format!(
                        "{}. {} · rows {}–{} · {:.1} × {:.1} mm",
                        i + 1,
                        model.sheets[&sheet].parameters.number,
                        range.start + 1,
                        range.end,
                        size.x,
                        size.y
                    ));
                }
            });
        self.layouts(app, draft, &table)?;
        Ok(())
    }

    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        app: &mut DesktopApp,
        draft: &Draft,
    ) -> bool {
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::new("split_schedule")).show(ctx, |ui| {
            ui.set_width(460.);
            ui.heading("Split schedule");
            let status = self.controls(ui, app, draft);
            if let Err(error) = &status {
                ui.colored_label(theme::ERROR, error.to_string());
            } else if let Some(error) = &self.error {
                ui.colored_label(theme::ERROR, error);
            }
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(status.is_ok(), egui::Button::new("Place segments"))
                    .clicked()
                {
                    match self.apply(app, draft) {
                        Ok(()) => {
                            app.report(Ok(()), "Placed all schedule segments in one transaction.");
                            close = true;
                        }
                        Err(error) => self.error = Some(error.to_string()),
                    }
                }
                close |= ui.button("Cancel").clicked();
            });
        });
        close || modal.should_close()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::opening_schedule::rooms::tests::{fixture, move_partition};

    #[test]
    fn split_schedule_publishes_sixty_windows_once_in_order_from_an_oversized_table() {
        let mut app = DesktopApp::new().unwrap();
        let mut wall = crate::default_wall(app.active_level);
        wall.path = os_model::WallPath::Straight {
            start: Point2::default(),
            end: Point2::new(65., 0.),
        };
        let host = os_model::Wall::new(os_walls::WALL_TYPE, wall);
        let wall = host.id();
        let mut definition =
            os_model::ScheduleParams::new("Window list", os_model::ScheduleCategory::Window);
        definition.columns = vec![
            os_model::ScheduleColumn::Name,
            os_model::ScheduleColumn::Width,
        ];
        let schedule = os_model::Schedule::new("core.schedule", definition);
        let id = schedule.id();
        let mut commands = vec![Command::AddWall(host), Command::AddSchedule(schedule)];
        for n in 1..=60 {
            let opening = Opening::new(
                "core.opening",
                OpeningParams {
                    name: format!("W{n:02}"),
                    host: wall,
                    offset: f64::from(n),
                    definition: OpeningDefinition::Legacy {
                        kind: OpeningKind::Window,
                        width: 0.8,
                        height: 1.2,
                        sill: 1.,
                    },
                    open_state: Default::default(),
                    width_override: None,
                    height_override: None,
                    sill_override: None,
                    pane_position_override: None,
                    lite_side_override: None,
                    hinge: Default::default(),
                    swing: Default::default(),
                },
            );
            commands.push(Command::AddOpening(opening));
        }
        let mut sheets = Vec::new();
        for number in ["S102", "S101"] {
            let sheet = Sheet::new("core.sheet", SheetParams::new(number, "Windows"));
            sheets.push(sheet.id());
            commands.push(Command::AddSheet(sheet));
        }
        app.editor.commands("Window schedule", commands).unwrap();
        app.open_sheet(sheets[0]);
        let mut draft = Draft::new(&app.editor, sheets[0]);
        assert!(draft.add_schedule(&app.editor, id).is_err());
        assert!(!draft.dirty());
        let mut batch = Batch::new(sheets[0], id, None);
        batch.targets.push(sheets[1]);
        batch.apply(&mut app, &draft).unwrap();
        let pages: Vec<_> = sheets
            .iter()
            .map(|sheet| {
                app.sheet_page_for(&app.editor.document.model().sheets[sheet].parameters)
                    .unwrap()
            })
            .collect();
        let bytes = SheetPage::ordered_pdf(&pages).unwrap();
        let pdf = String::from_utf8(bytes).unwrap();
        let mut previous = 0;
        for n in 1..=60 {
            let hex: String = format!("W{n:02}")
                .bytes()
                .map(|b| format!("{b:02X}"))
                .collect();
            let needle = format!("<{hex}> Tj");
            assert_eq!(pdf.matches(&needle).count(), 1, "window {n}");
            let position = pdf.find(&needle).unwrap();
            assert!(position > previous);
            previous = position;
        }
    }

    #[test]
    fn split_schedule_custom_room_rows_footer_invalid_target_and_stale_transaction() {
        let (mut app, _, schedule, _, partition) = fixture();
        let first = Sheet::new("core.sheet", SheetParams::new("F01", "First"));
        let next = Sheet::new("core.sheet", SheetParams::new("F02", "Second"));
        let (a, b) = (first.id(), next.id());
        app.editor
            .commands(
                "Sheets",
                vec![Command::AddSheet(first), Command::AddSheet(next)],
            )
            .unwrap();
        app.open_sheet(a);
        let draft = Draft::new(&app.editor, a);
        let mut batch = Batch::new(a, schedule, None);
        batch.targets.push(b);
        batch.custom = true;
        batch.height = schedule_height_mm(1);
        let before = app.editor.document.model().clone();
        let history = app.editor.document.history_stats().undo_entries;
        batch.anchor = Point2::new(10., 225.);
        // A 20 mm frame fits the first row. The second needs 26 mm including the total.
        let error = batch.apply(&mut app, &draft).unwrap_err().to_string();
        assert!(error.contains("F02"), "{error}");
        assert_eq!(&before, app.editor.document.model());
        assert_eq!(app.editor.document.history_stats().undo_entries, history);
        batch.anchor = Point2::new(10., 10.);
        batch.apply(&mut app, &draft).unwrap();
        let model = app.editor.document.model();
        let first = &model.sheets[&a].parameters;
        let second = &model.sheets[&b].parameters;
        let p = &second.schedule_placements[0];
        assert_eq!(p.segment.unwrap().rows_per_segment, Some(1));
        assert_eq!(p.paper_rect_mm.max_mm.y - p.paper_rect_mm.min_mm.y, 26.);
        let labels = |page: SheetPage| {
            page.marks()
                .iter()
                .filter_map(|m| match &m.kind {
                    PaperMarkKind::Text { text, .. } => Some(text.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let first_labels = labels(app.sheet_page_for(first).unwrap());
        let last_labels = labels(app.sheet_page_for(second).unwrap());
        assert!(!first_labels.iter().any(|s| s.starts_with("Area subtotal")));
        assert!(last_labels.iter().any(|s| s == "Area subtotal: 24.00 m²"));
        assert!(first_labels.iter().any(|s| s == "12.00"));
        assert!(last_labels.iter().any(|s| s == "12.00"));
        move_partition(&mut app, partition);
        let refreshed = labels(app.sheet_page().unwrap());
        assert!(!refreshed.iter().any(|s| s == "12.00"));
        assert!(refreshed.iter().any(|s| s == "15.00" || s == "9.00"));
        let current = app.editor.document.model().clone();
        assert!(
            batch
                .apply(&mut app, &draft)
                .unwrap_err()
                .to_string()
                .contains("stale")
        );
        assert_eq!(app.editor.document.model(), &current);
    }
}
