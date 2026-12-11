use super::*;
use os_model::{Sheet, ViewKind};
use os_render::sheet::{PaperRect, PaperTable, append_schedule_table, minimum_schedule_size};
use std::cmp::Ordering;

#[derive(Default)]
pub(super) struct State {
    open: bool,
    query: String,
    set: Option<Id>,
    pdf_path: String,
    pending_pdf: Option<IndexPdf>,
    error: Option<String>,
}

struct IndexPdf {
    path: PathBuf,
    bytes: Vec<u8>,
    replace: bool,
    revision: u64,
}

fn number_order(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.trim(), b.trim());
    let (mut left, mut right) = (a.as_bytes(), b.as_bytes());
    while let (Some(&x), Some(&y)) = (left.first(), right.first()) {
        if x.is_ascii_digit() && y.is_ascii_digit() {
            let n = left.iter().take_while(|c| c.is_ascii_digit()).count();
            let m = right.iter().take_while(|c| c.is_ascii_digit()).count();
            let digits = |bytes: &[u8]| bytes.iter().take_while(|&&c| c == b'0').count();
            let a = &left[digits(&left[..n])..n];
            let b = &right[digits(&right[..m])..m];
            let order = a.len().cmp(&b.len()).then_with(|| a.cmp(b));
            if order != Ordering::Equal {
                return order;
            }
            left = &left[n..];
            right = &right[m..];
        } else {
            let order = x.to_ascii_lowercase().cmp(&y.to_ascii_lowercase());
            if order != Ordering::Equal {
                return order;
            }
            left = &left[1..];
            right = &right[1..];
        }
    }
    left.len().cmp(&right.len()).then_with(|| a.cmp(b))
}

fn sheets<'a>(model: &'a Model, set: Option<Id>, query: &str) -> Vec<&'a Sheet> {
    let drawing_set = set.and_then(|id| model.sheet_sets.get(&id));
    let mut rows: Vec<_> = if let Some(set) = drawing_set {
        set.sheets
            .iter()
            .filter_map(|id| model.sheets.get(id))
            .collect()
    } else {
        model.sheets.values().collect()
    };
    if !query.trim().is_empty() {
        let normalized = query.to_lowercase();
        let terms: Vec<_> = normalized.split_whitespace().collect();
        rows.retain(|sheet| {
            let number = sheet.parameters.number.to_lowercase();
            let name = sheet.parameters.name.to_lowercase();
            terms
                .iter()
                .all(|term| number.contains(term) || name.contains(term))
        });
    }
    if drawing_set.is_none() {
        rows.sort_by(|a, b| number_order(&a.parameters.number, &b.parameters.number));
    }
    rows
}

fn index_pdf(model: &Model, set: Option<Id>, query: &str) -> Result<Vec<u8>> {
    let rows: Vec<_> = sheets(model, set, query)
        .into_iter()
        .map(|sheet| {
            vec![
                sheet.parameters.number.clone(),
                sheet.parameters.name.clone(),
            ]
        })
        .collect();
    os_core::ensure(!rows.is_empty(), "No matching sheets to export")?;
    let mut table = PaperTable {
        heading: set
            .and_then(|id| model.sheet_sets.get(&id))
            .map_or_else(|| "Project sheets".into(), |set| set.name.clone()),
        columns: vec!["Sheet number".into(), "Sheet name".into()],
        column_alignments: Vec::new(),
        rows: Vec::new(),
        spanning_rows: Default::default(),
        cell_backgrounds: Default::default(),
        footer: Vec::new(),
    };
    let rect = PaperRect {
        min_mm: Point2::new(18., 18.),
        max_mm: Point2::new(402., 239.),
    };
    let header_height = minimum_schedule_size(&table)?.y;
    table.rows = vec![vec![String::new(); table.columns.len()]];
    let row_height = minimum_schedule_size(&table)?.y - header_height;
    let rows_per_page = ((rect.max_mm.y - rect.min_mm.y - header_height) / row_height) as usize;
    os_core::ensure(
        rows_per_page > 0,
        "A sheet index row does not fit on the page",
    )?;
    let count = rows.len().div_ceil(rows_per_page);
    let mut pages = Vec::with_capacity(count);
    for (page, rows) in rows.chunks(rows_per_page).enumerate() {
        let page_number = format!("{} / {count}", page + 1);
        let page = compose_sheet_views(
            PaperSheetInfo {
                width_mm: 420.,
                height_mm: 297.,
                name: "Sheet Index",
                number: &page_number,
            },
            &[],
        )?;
        table.rows = rows.to_vec();
        pages.push(append_schedule_table(page, rect, &table)?);
    }
    SheetPage::ordered_pdf(&pages)
}

impl DesktopApp {
    pub(super) fn sheet_menu(&mut self, ui: &mut egui::Ui) {
        let model = self.editor.document.model();
        let active = self.plans.active_sheet;
        let title = active.and_then(|id| model.sheets.get(&id)).map_or_else(
            || "Sheets".to_owned(),
            |sheet| format!("{} - {}", sheet.parameters.number, sheet.parameters.name),
        );
        let can_create_from_view = self
            .plans
            .active
            .and_then(|id| model.views.get(&id))
            .is_some_and(|view| {
                matches!(
                    view.parameters.kind,
                    ViewKind::Plan
                        | ViewKind::Section
                        | ViewKind::Elevation
                        | ViewKind::Facade
                        | ViewKind::Drafting
                ) && view.parameters.validate_edit().is_ok()
            });
        let mut selected = None;
        let mut blank = false;
        let mut from_view = false;
        ui.menu_button(title, |ui| {
            if ui.button("Sheet index").clicked() {
                self.plans.sheet_index.open = true;
                ui.close();
            }
            if ui.button("New blank sheet").clicked() {
                blank = true;
                ui.close();
            }
            if ui
                .add_enabled(
                    can_create_from_view,
                    egui::Button::new("New sheet from view"),
                )
                .clicked()
            {
                from_view = true;
                ui.close();
            }
            if !model.sheets.is_empty() {
                ui.separator();
                let rows = sheets(model, None, "");
                egui::ScrollArea::vertical().max_height(240.0).show_rows(
                    ui,
                    ui.spacing().interact_size.y,
                    rows.len(),
                    |ui, range| {
                        for sheet in &rows[range] {
                            let id = sheet.id();
                            let label =
                                format!("{} - {}", sheet.parameters.number, sheet.parameters.name);
                            if ui.selectable_label(active == Some(id), label).clicked() {
                                selected = Some(id);
                                ui.close();
                            }
                        }
                    },
                );
            }
        });
        if blank {
            self.create_blank_sheet();
        } else if from_view {
            self.create_sheet_from_active_view();
        } else if let Some(id) = selected {
            self.open_sheet(id);
        }
    }

    pub(super) fn sheet_index_ui(&mut self, ctx: &egui::Context) {
        let index = &mut self.plans.sheet_index;
        if !index.open {
            return;
        }
        let revision = self.editor.document.revision();
        if let Some(pending) = index.pending_pdf.take() {
            if pending.revision == revision {
                let mut export = false;
                let mut cancel = false;
                let modal = egui::Modal::new(egui::Id::new("sheet_index_pdf")).show(ctx, |ui| {
                    ui.heading("Export sheet index PDF?");
                    ui.label(pending.path.display().to_string());
                    if pending.replace {
                        ui.colored_label(theme::ERROR, "The existing PDF will be replaced.");
                    }
                    ui.horizontal(|ui| {
                        cancel = ui.button("Cancel").clicked();
                        export = ui
                            .button(if pending.replace {
                                "Replace PDF"
                            } else {
                                "Export PDF"
                            })
                            .clicked();
                    });
                });
                if export {
                    if pending.path.exists() && !pending.replace {
                        index.pending_pdf = Some(IndexPdf {
                            replace: true,
                            ..pending
                        });
                    } else {
                        let result =
                            write_sheet_pdf(&pending.path, &pending.bytes, pending.replace);
                        index.error = result.as_ref().err().map(ToString::to_string);
                        self.report(result, "Exported the current sheet index PDF.");
                    }
                } else if !cancel && !modal.should_close() {
                    index.pending_pdf = Some(pending);
                }
                return;
            }
            index.error = Some("The document changed. Prepare the current index again.".into());
        }
        let model = self.editor.document.model();
        if index
            .set
            .is_some_and(|id| !model.sheet_sets.contains_key(&id))
        {
            index.set = None;
        }
        let mut selected = None;
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::new("sheet_index")).show(ctx, |ui| {
            ui.set_width(470.0);
            ui.heading("Sheet index");
            ui.horizontal_wrapped(|ui| {
                let label = ui.label("Search sheets");
                ui.add(
                    egui::TextEdit::singleline(&mut index.query)
                        .id(egui::Id::new("sheet_index_search"))
                        .hint_text("Number or name")
                        .desired_width(195.0)
                        .char_limit(128),
                )
                .labelled_by(label.id);
                egui::ComboBox::from_id_salt("sheet_index_set")
                    .selected_text(
                        index
                            .set
                            .and_then(|id| model.sheet_sets.get(&id))
                            .map_or("All sheets", |set| &set.name),
                    )
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut index.set, None, "All sheets");
                        for set in model.sheet_sets.values() {
                            ui.selectable_value(&mut index.set, Some(set.id), &set.name);
                        }
                    });
            });
            let rows = sheets(model, index.set, &index.query);
            if rows.is_empty() {
                ui.label("No matching sheets.");
            }
            let active = self.plans.active_sheet;
            egui::ScrollArea::vertical().max_height(305.0).show_rows(
                ui,
                ui.spacing().interact_size.y,
                rows.len(),
                |ui, range| {
                    for sheet in &rows[range] {
                        let id = sheet.id();
                        let label =
                            format!("{} — {}", sheet.parameters.number, sheet.parameters.name);
                        if ui
                            .add(
                                egui::Button::selectable(active == Some(id), &label)
                                    .wrap_mode(egui::TextWrapMode::Truncate),
                            )
                            .on_hover_text(label)
                            .clicked()
                        {
                            selected = Some(id);
                        }
                    }
                },
            );
            ui.horizontal_wrapped(|ui| {
                let label = ui.label("PDF path");
                ui.add(
                    egui::TextEdit::singleline(&mut index.pdf_path)
                        .id(egui::Id::new("sheet_index_pdf_path"))
                        .hint_text("sheet-index.pdf")
                        .desired_width(210.)
                        .char_limit(1024),
                )
                .labelled_by(label.id);
                if ui
                    .add_enabled(!rows.is_empty(), egui::Button::new("Export index PDF"))
                    .clicked()
                {
                    let result = sheet_pdf_path(&index.pdf_path).and_then(|path| {
                        Ok(IndexPdf {
                            replace: path.exists(),
                            path,
                            bytes: index_pdf(model, index.set, &index.query)?,
                            revision,
                        })
                    });
                    match result {
                        Ok(pending) => {
                            index.pending_pdf = Some(pending);
                            index.error = None;
                        }
                        Err(error) => index.error = Some(error.to_string()),
                    }
                }
                close = ui.button("Close").clicked();
            });
            if let Some(error) = &index.error {
                ui.colored_label(theme::ERROR, error);
            }
        });
        index.open = !(close || selected.is_some() || modal.should_close());
        if !index.open {
            index.pending_pdf = None;
        }
        if let Some(sheet) = selected {
            self.open_sheet(sheet);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use os_model::SheetSet;

    #[test]
    fn project_order_is_numeric_and_filtered_sets_keep_their_order() {
        let mut model = Model::new("Project");
        let small = Sheet::new("core.sheet", SheetParams::new("A2", "Door layouts"));
        let large = Sheet::new("core.sheet", SheetParams::new("A10", "Door details"));
        let other = Sheet::new("core.sheet", SheetParams::new("M2", "Services"));
        let (a, b, c) = (small.id(), large.id(), other.id());
        model.sheets.extend([(a, small), (b, large), (c, other)]);
        let id = Id::new();
        model.sheet_sets.insert(
            id,
            SheetSet {
                id,
                name: "Doors".into(),
                sheets: vec![b, c, a],
            },
        );
        let ids = |set, query| {
            sheets(&model, set, query)
                .into_iter()
                .map(Sheet::id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(None, ""), [a, b, c]);
        assert_eq!(ids(None, "A10 DOOR"), [b]);
        assert_eq!(ids(Some(id), "door"), [b, a]);
    }

    #[test]
    fn export_repeats_columns_and_preserves_filtered_order_across_pages() {
        let mut model = Model::new("Project");
        for number in 1..=75 {
            let sheet = Sheet::new(
                "core.sheet",
                SheetParams::new(format!("A{number}"), "Details"),
            );
            model.sheets.insert(sheet.id(), sheet);
        }
        let excluded = Sheet::new("core.sheet", SheetParams::new("M1", "Mechanical"));
        model.sheets.insert(excluded.id(), excluded);
        let pdf = String::from_utf8(index_pdf(&model, None, "details").unwrap()).unwrap();
        assert!(pdf.contains("/Count 3"));
        assert_eq!(pdf.matches("<5368656574206E756D626572> Tj").count(), 3); // Sheet number
        assert!(pdf.find("<4132> Tj").unwrap() < pdf.find("<413130> Tj").unwrap()); // A2 precedes A10
        assert!(pdf.contains("<413735> Tj")); // A75
        assert!(!pdf.contains("<4D31> Tj")); // M1
    }
}
