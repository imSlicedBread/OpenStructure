//! Transactional paper layout editor; geometry is never changed by a paper drag.
use super::*;
use os_model::{SheetPaperRect, SheetSchedulePlacement};

mod align_placements;
mod alignment;
mod breaks;
mod grips;
mod renumber;
mod split;
pub(super) use split::Segments;

const LAYOUT_AREA: SheetPaperRect = SheetPaperRect {
    min_mm: Point2 { x: 8.0, y: 8.0 },
    max_mm: Point2 { x: 412.0, y: 249.0 },
};

fn inside_layout(rect: SheetPaperRect) -> bool {
    rect.min_mm.x >= LAYOUT_AREA.min_mm.x
        && rect.min_mm.y >= LAYOUT_AREA.min_mm.y
        && rect.max_mm.x <= LAYOUT_AREA.max_mm.x
        && rect.max_mm.y <= LAYOUT_AREA.max_mm.y
}

fn overlaps(a: SheetPaperRect, b: SheetPaperRect) -> bool {
    a.min_mm.x < b.max_mm.x
        && a.max_mm.x > b.min_mm.x
        && a.min_mm.y < b.max_mm.y
        && a.max_mm.y > b.min_mm.y
}

fn sized_frame(anchor: Point2, size: Point2) -> SheetPaperRect {
    let fit_edge = |origin: f64, extent: f64| {
        let end = origin + extent;
        // Match the renderer's extent calculation after storing absolute bounds.
        if end - origin < extent {
            end.next_up()
        } else {
            end
        }
    };
    SheetPaperRect {
        min_mm: anchor,
        max_mm: Point2::new(fit_edge(anchor.x, size.x), fit_edge(anchor.y, size.y)),
    }
}

fn schedule_size(editor: &Editor, schedule: Id) -> Result<Point2> {
    let table = crate::opening_schedule::paper_table_for_editor(editor, schedule)?;
    os_render::sheet::minimum_schedule_size(&table)
}

fn validate_title_block(parameters: &SheetParams) -> Result<()> {
    let size = parameters.paper_size.dimensions_mm();
    PaperSheetInfo {
        width_mm: size.x,
        height_mm: size.y,
        number: &parameters.number,
        name: &parameters.name,
    }
    .validate_title_block()
}

fn placement_frames(parameters: &SheetParams) -> Vec<(Id, SheetPaperRect)> {
    parameters
        .viewports
        .iter()
        .map(|v| {
            (
                v.id,
                SheetPaperRect {
                    min_mm: Point2::new(
                        v.paper_center_mm.x - v.width_mm / 2.0,
                        v.paper_center_mm.y - v.height_mm / 2.0,
                    ),
                    max_mm: Point2::new(
                        v.paper_center_mm.x + v.width_mm / 2.0,
                        v.paper_center_mm.y + v.height_mm / 2.0,
                    ),
                },
            )
        })
        .chain(
            parameters
                .schedule_placements
                .iter()
                .map(|p| (p.id, p.paper_rect_mm)),
        )
        .collect()
}

fn free_table_frame(
    frames: &[(Id, SheetPaperRect)],
    size: Point2,
    preferred: &[Point2],
) -> Result<SheetPaperRect> {
    let is_free = |rect| inside_layout(rect) && !frames.iter().any(|(_, r)| overlaps(rect, *r));
    if let Some(rect) = preferred
        .iter()
        .map(|&p| sized_frame(p, size))
        .find(|&r| is_free(r))
    {
        return Ok(rect);
    }
    // A free rectangle can slide up and left until it meets a frame or the margin.
    let mut xs = vec![LAYOUT_AREA.min_mm.x];
    let mut ys = vec![LAYOUT_AREA.min_mm.y];
    for (_, frame) in frames {
        xs.push(frame.max_mm.x);
        ys.push(frame.max_mm.y);
    }
    for edges in [&mut xs, &mut ys] {
        edges.sort_by(f64::total_cmp);
        edges.dedup();
    }
    ys.iter()
        .flat_map(|&y| {
            xs.iter()
                .map(move |&x| sized_frame(Point2::new(x, y), size))
        })
        .find(|&rect| is_free(rect))
        .ok_or_else(|| {
            Error::Invalid(
                "No free space for this schedule; rearrange placements or use another sheet".into(),
            )
        })
}

pub(super) struct Draft {
    sheet: Id,
    session: Id,
    revision: u64,
    providers: Vec<(String, Id)>,
    original: SheetParams,
    pub(super) parameters: SheetParams,
    pub(super) selected: Option<Id>,
    pub(super) source: Option<Id>,
    schedule: Option<Id>,
    renumber: Option<renumber::Batch>,
    split: Option<split::Batch>,
    related: BTreeMap<Id, SheetParams>,
    grip: Option<grips::Drag>,
    grip_notice: Option<String>,
    align_batch: Option<align_placements::Batch>,
    drag: Option<(Id, egui::Pos2, SheetPaperRect, bool, f32)>,
    #[cfg(test)]
    canvas_rect: Option<egui::Rect>,
}

impl Draft {
    pub(super) fn new(editor: &Editor, sheet: Id) -> Self {
        let parameters = editor.document.model().sheets[&sheet].parameters.clone();
        Self {
            sheet,
            session: editor.document.session_id(),
            revision: editor.document.revision(),
            providers: plan_provider_signature(editor),
            selected: parameters
                .viewports
                .first()
                .map(|v| v.id)
                .or_else(|| parameters.schedule_placements.first().map(|p| p.id)),
            original: parameters.clone(),
            parameters,
            source: None,
            schedule: None,
            renumber: None,
            split: None,
            related: BTreeMap::new(),
            grip: None,
            grip_notice: None,
            align_batch: None,
            drag: None,
            #[cfg(test)]
            canvas_rect: None,
        }
    }
    pub(super) fn current(&self, editor: &Editor, sheet: Option<Id>) -> bool {
        sheet == Some(self.sheet)
            && self.session == editor.document.session_id()
            && self.revision == editor.document.revision()
            && self.providers == plan_provider_signature(editor)
            && editor
                .document
                .model()
                .sheets
                .get(&self.sheet)
                .is_some_and(|s| s.parameters == self.original)
    }
    pub(super) fn dirty(&self) -> bool {
        self.original != self.parameters || !self.related.is_empty() || self.grip.is_some()
    }

    fn add_view(&mut self, editor: &Editor, view: Id) -> Result<()> {
        os_core::ensure(
            self.parameters.viewports.len() < os_model::MAX_SHEET_VIEWPORTS,
            "sheet exceeds 64 viewports",
        )?;
        let context = editor.native_view_context(view)?;
        let id = Id::new();
        self.parameters.viewports.push(SheetViewport {
            id,
            view,
            model_center_m: context.crop.map_or(Point2::default(), |crop| {
                Point2::new(
                    (crop.min.x + crop.max.x) / 2.0,
                    (crop.min.y + crop.max.y) / 2.0,
                )
            }),
            paper_center_mm: Point2::new(210.0, 120.0),
            width_mm: 100.0,
            height_mm: 65.0,
            scale_denominator: context.scale_denominator,
            detail_number: (1..)
                .map(|n| n.to_string())
                .find(|n| {
                    !self
                        .parameters
                        .viewports
                        .iter()
                        .any(|v| &v.detail_number == n)
                })
                .unwrap(),
            title_override: None,
        });
        self.selected = Some(id);
        Ok(())
    }

    fn add_schedule(&mut self, editor: &Editor, schedule: Id) -> Result<()> {
        os_core::ensure(
            self.parameters.schedule_placements.len() < os_model::MAX_SHEET_SCHEDULES,
            "sheet exceeds 16 schedule tables",
        )?;
        let frames = self.frames();
        let is_free = |rect| inside_layout(rect) && !frames.iter().any(|(_, r)| overlaps(rect, *r));
        let size = schedule_size(editor, schedule)?;
        let default = SheetPaperRect {
            min_mm: Point2::new(18.0, 178.0),
            max_mm: Point2::new(402.0, 238.0),
        };
        let rect = if self.parameters.schedule_placements.is_empty()
            && size.x <= default.max_mm.x - default.min_mm.x
            && size.y <= default.max_mm.y - default.min_mm.y
            && is_free(default)
        {
            default
        } else {
            free_table_frame(&frames, size, &[])?
        };
        let id = Id::new();
        self.parameters
            .schedule_placements
            .push(SheetSchedulePlacement {
                id,
                schedule,
                segment: None,
                paper_rect_mm: rect,
            });
        self.selected = Some(id);
        Ok(())
    }

    fn fit_schedule(&mut self, editor: &Editor) -> Result<()> {
        let index = self
            .parameters
            .schedule_placements
            .iter()
            .position(|placement| Some(placement.id) == self.selected)
            .ok_or_else(|| Error::Invalid("Select a schedule placement".into()))?;
        let placement = &self.parameters.schedule_placements[index];
        let original = placement.paper_rect_mm;
        let table = crate::opening_schedule::paper_table_for_editor(editor, placement.schedule)?;
        let size = self.segments(editor).page(&table, placement)?.size_mm();
        self.parameters.schedule_placements[index].paper_rect_mm =
            sized_frame(original.min_mm, size);
        if let Err(error) = self.validate(editor) {
            self.parameters.schedule_placements[index].paper_rect_mm = original;
            return Err(error);
        }
        Ok(())
    }

    fn frames(&self) -> Vec<(Id, SheetPaperRect)> {
        placement_frames(&self.parameters)
    }

    fn set_frame(&mut self, id: Id, rect: SheetPaperRect) {
        if let Some(v) = self.parameters.viewports.iter_mut().find(|v| v.id == id) {
            v.paper_center_mm = Point2::new(
                (rect.min_mm.x + rect.max_mm.x) / 2.0,
                (rect.min_mm.y + rect.max_mm.y) / 2.0,
            );
            v.width_mm = rect.max_mm.x - rect.min_mm.x;
            v.height_mm = rect.max_mm.y - rect.min_mm.y;
        } else if let Some(p) = self
            .parameters
            .schedule_placements
            .iter_mut()
            .find(|p| p.id == id)
        {
            p.paper_rect_mm = rect;
        }
    }

    fn validate(&self, editor: &Editor) -> Result<()> {
        let model = editor.document.model();
        self.parameters.validate(model)?;
        if self.parameters.number != self.original.number
            || self.parameters.name != self.original.name
        {
            os_core::ensure(
                !model.sheets.values().any(|sheet| {
                    sheet.id() != self.sheet
                        && sheet
                            .parameters
                            .number
                            .trim()
                            .eq_ignore_ascii_case(self.parameters.number.trim())
                }),
                "sheet number must be unique (trimmed, ASCII case-insensitive)",
            )?;
            validate_title_block(&self.parameters)?;
        }
        // Metadata edits preserve historic full-page placement bounds.
        if self.parameters.viewports == self.original.viewports
            && self.parameters.schedule_placements == self.original.schedule_placements
            && self.parameters.paper_size == self.original.paper_size
        {
            return Ok(());
        }
        let frames = self.frames();
        for (i, (_, r)) in frames.iter().enumerate() {
            os_core::ensure(
                inside_layout(*r),
                "layout crosses the 8 mm paper frame or reserved title block",
            )?;
            os_core::ensure(
                !frames[..i].iter().any(|(_, b)| overlaps(*r, *b)),
                "sheet placements overlap; move or resize the selected frame",
            )?;
        }
        Ok(())
    }

    fn canvas(&mut self, editor: &Editor, response: &egui::Response, painter: &egui::Painter) {
        #[cfg(test)]
        {
            self.canvas_rect = Some(response.rect);
        }
        let Some((paper, scale)) = sheet_fit_rect(response.rect, 420.0, 297.0) else {
            self.cancel_grip();
            self.drag = None;
            return;
        };
        let screen_rect = |r: SheetPaperRect| {
            egui::Rect::from_min_max(
                paper_to_screen(r.min_mm, paper, scale),
                paper_to_screen(r.max_mm, paper, scale),
            )
        };
        let frames = self.frames();
        let interrupted = response.ctx.input(|i| {
            !i.focused
                || i.events
                    .iter()
                    .any(|event| matches!(event, egui::Event::PointerGone))
        });
        if self.schedule_grips(editor, response, painter, paper, scale, interrupted) {
            return;
        }
        if interrupted {
            self.drag = None;
        } else if response.contains_pointer() && response.ctx.input(|i| i.pointer.primary_pressed())
        {
            let at = response
                .ctx
                .input(|i| i.pointer.press_origin())
                .or(response.interact_pointer_pos());
            if let Some(at) = at {
                let hit = frames
                    .iter()
                    .find(|(id, r)| {
                        Some(*id) == self.selected
                            && at.distance(screen_rect(*r).right_bottom()) <= 7.0
                    })
                    .or_else(|| {
                        frames
                            .iter()
                            .rev()
                            .find(|(_, r)| screen_rect(*r).contains(at))
                    })
                    .or_else(|| {
                        frames
                            .iter()
                            .rev()
                            .find(|(_, r)| screen_rect(*r).expand(7.0).contains(at))
                    });
                if let Some((id, rect)) = hit {
                    self.selected = Some(*id);
                    let resize = at.distance(screen_rect(*rect).right_bottom()) <= 10.0;
                    self.drag = Some((*id, at, *rect, resize, scale));
                }
            }
        }
        let mut guides = [None, None];
        if let Some((id, start, original, resize, drag_scale)) = self.drag
            && let Some(at) = response.interact_pointer_pos()
        {
            let delta = (at - start) / drag_scale;
            let mut rect = original;
            rect.max_mm.x += f64::from(delta.x);
            rect.max_mm.y += f64::from(delta.y);
            if resize && at != start {
                rect.max_mm.x = rect.max_mm.x.max(rect.min_mm.x + 1.0);
                rect.max_mm.y = rect.max_mm.y.max(rect.min_mm.y + 1.0);
            } else {
                rect.min_mm.x += f64::from(delta.x);
                rect.min_mm.y += f64::from(delta.y);
            }
            if at != start && !response.ctx.input(|i| i.modifiers.alt) {
                let others: Vec<_> = frames
                    .iter()
                    .filter_map(|(other_id, frame)| (*other_id != id).then_some(*frame))
                    .collect();
                let viewport = self.parameters.viewports.iter().any(|v| v.id == id);
                (rect, guides) = alignment::snap_frame(rect, resize, scale, &others, viewport);
            }
            if frames
                .iter()
                .any(|(key, frame)| *key == id && *frame != rect)
            {
                self.set_frame(id, rect);
            }
        }
        if response.drag_stopped() || !response.ctx.input(|i| i.pointer.primary_down()) {
            self.drag = None;
        } else {
            let [x, y] = guides;
            let line = |start, end| {
                painter.line_segment(
                    [
                        paper_to_screen(start, paper, scale),
                        paper_to_screen(end, paper, scale),
                    ],
                    egui::Stroke::new(1.0, theme::ACCENT.gamma_multiply(0.65)),
                );
            };
            if let Some(x) = x {
                line(
                    Point2::new(x, LAYOUT_AREA.min_mm.y),
                    Point2::new(x, LAYOUT_AREA.max_mm.y),
                );
            }
            if let Some(y) = y {
                line(
                    Point2::new(LAYOUT_AREA.min_mm.x, y),
                    Point2::new(LAYOUT_AREA.max_mm.x, y),
                );
            }
        }
        for (id, rect) in self.frames() {
            let selected = self.selected == Some(id);
            let color = if selected {
                theme::ACCENT
            } else {
                egui::Color32::GRAY
            };
            let rect = screen_rect(rect);
            if rect.is_finite() && rect.is_positive() {
                painter.rect_stroke(
                    rect,
                    0.0,
                    egui::Stroke::new(if selected { 2.0 } else { 1.0 }, color),
                    egui::StrokeKind::Inside,
                );
                if selected {
                    painter.rect_filled(
                        egui::Rect::from_center_size(rect.right_bottom(), egui::vec2(8.0, 8.0)),
                        0.0,
                        color,
                    );
                }
            }
        }
    }
}

impl DesktopApp {
    fn duplicate_sheet_layout(&mut self, draft: &Draft, copy_plans: bool) -> Result<Id> {
        os_core::ensure(
            !draft.dirty() && draft.current(&self.editor, self.plans.active_sheet),
            "Apply or reset the current layout before duplicating it",
        )?;
        let model = self.editor.document.model();
        let mut preview = draft.parameters.clone();
        preview.number = next_sheet_number(model)?;
        let (copy, mut commands) = if copy_plans {
            self.editor
                .document
                .sheet_plan_copy_commands(draft.sheet, preview.number.clone())?
        } else {
            let mut parameters = preview.clone();
            for viewport in &mut parameters.viewports {
                viewport.id = Id::new();
            }
            for placement in &mut parameters.schedule_placements {
                placement.id = Id::new();
            }
            (Sheet::new("core.sheet", parameters), Vec::new())
        };
        let automatic_targets: std::collections::BTreeSet<_> = model
            .plan_callouts
            .values()
            .map(|callout| (callout.parameters.target, callout.parameters.destination))
            .chain(
                model
                    .section_callouts
                    .values()
                    .map(|callout| (callout.parameters.target, callout.parameters.destination)),
            )
            .filter_map(|(target, destination)| destination.is_none().then_some(target))
            .collect();
        for (viewport, copied) in draft
            .parameters
            .viewports
            .iter()
            .zip(&copy.parameters.viewports)
        {
            if viewport.view == copied.view
                && automatic_targets.contains(&viewport.view)
                && matches!(
                    model.drawing_reference(viewport.view, None),
                    os_model::CalloutReference::Placed { .. }
                )
            {
                let name = &model.views[&viewport.view].parameters.name;
                return Err(Error::Invalid(format!(
                    "Choose an explicit callout destination for '{name}' before duplicating this sheet"
                )));
            }
        }
        // New view graphics regenerate after commit. The checked source page has
        // the same frame and caption geometry as the copy.
        self.sheet_page_for(&preview)?;
        let id = copy.id();
        commands.push(Command::AddSheet(copy));
        self.editor.commands("Duplicate sheet layout", commands)?;
        Ok(id)
    }

    fn move_sheet_placement(&mut self, source: Id, target: Id, placement: Id) -> Result<()> {
        os_core::ensure(source != target, "choose a different destination sheet")?;
        let sheets = &self.editor.document.model().sheets;
        os_core::ensure(
            sheets.contains_key(&source) && sheets.contains_key(&target),
            "source or destination sheet is missing",
        )?;
        let mut from = Draft::new(&self.editor, source);
        let mut to = Draft::new(&self.editor, target);
        if let Some(index) = from
            .parameters
            .viewports
            .iter()
            .position(|v| v.id == placement)
        {
            let mut viewport = from.parameters.viewports.remove(index);
            if to.parameters.viewports.iter().any(|v| {
                v.detail_number
                    .trim()
                    .eq_ignore_ascii_case(viewport.detail_number.trim())
            }) {
                viewport.detail_number = (1..)
                    .map(|n| n.to_string())
                    .find(|n| {
                        !to.parameters
                            .viewports
                            .iter()
                            .any(|v| v.detail_number.trim().eq_ignore_ascii_case(n))
                    })
                    .unwrap();
            }
            to.parameters.viewports.push(viewport);
        } else {
            let index = from
                .parameters
                .schedule_placements
                .iter()
                .position(|p| p.id == placement)
                .ok_or_else(|| Error::Invalid("placement missing".into()))?;
            to.parameters
                .schedule_placements
                .push(from.parameters.schedule_placements.remove(index));
        }
        // Keep the paper coordinates and preflight the destination before moving.
        to.validate(&self.editor)?;
        self.editor.commands(
            "Move sheet placement",
            vec![
                Command::UpdateSheet {
                    id: source,
                    parameters: from.parameters,
                },
                Command::UpdateSheet {
                    id: target,
                    parameters: to.parameters,
                },
            ],
        )
    }
    fn apply_sheet_draft(&mut self, draft: &Draft) -> Result<()> {
        draft.commit_layout(self)
    }

    pub(super) fn sheet_workspace(&mut self, ui: &mut egui::Ui) {
        let Some(sheet) = self
            .plans
            .active_sheet
            .filter(|id| self.editor.document.model().sheets.contains_key(id))
        else {
            return;
        };
        let mut draft = self
            .plans
            .sheet_draft
            .take()
            .filter(|d| d.current(&self.editor, Some(sheet)))
            .unwrap_or_else(|| Draft::new(&self.editor, sheet));
        let mut cancel = draft.split.is_none()
            && draft.grip.is_none()
            && draft.align_batch.is_none()
            && ui.input(|i| i.key_pressed(egui::Key::Escape));
        let mut apply = false;
        let mut duplicate = None;
        let mut navigate = None;
        let mut move_to_sheet = None;
        let views: Vec<_> = self
            .editor
            .document
            .model()
            .views
            .values()
            .filter(|v| {
                v.parameters.kind != os_model::ViewKind::Perspective
                    && v.parameters.validate_edit().is_ok()
            })
            .map(|v| (v.id(), v.parameters.name.clone()))
            .collect();
        if draft.source.is_none() {
            draft.source = views.first().map(|v| v.0);
        }
        ui.horizontal_wrapped(|ui| {
            let number = ui.label("Sheet number");
            ui.add(
                egui::TextEdit::singleline(&mut draft.parameters.number)
                    .id_salt(("sheet_number", draft.session, sheet))
                    .desired_width(66.0)
                    .char_limit(64),
            )
            .labelled_by(number.id);
            let name = ui.label("Sheet name");
            ui.add(
                egui::TextEdit::singleline(&mut draft.parameters.name)
                    .id_salt(("sheet_name", draft.session, sheet))
                    .desired_width(175.0)
                    .char_limit(256),
            )
            .labelled_by(name.id);
        });
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("sheet_source_picker")
                .width(130.0)
                .selected_text(
                    views
                        .iter()
                        .find(|v| Some(v.0) == draft.source)
                        .map_or("Source view", |v| v.1.as_str()),
                )
                .show_ui(ui, |ui| {
                    for (id, name) in &views {
                        ui.selectable_value(&mut draft.source, Some(*id), name);
                    }
                });
            if ui.button("Add linked view").clicked()
                && let Some(view) = draft.source
            {
                let result = draft.add_view(&self.editor, view);
                self.report(result, "Added draft viewport; existing frames unchanged.");
            }
            if ui.button("Apply layout").clicked() {
                apply = true;
            }
            cancel |= ui.button("Reset layout draft").clicked();
            if ui
                .add_enabled(!draft.dirty(), egui::Button::new("Duplicate sheet layout"))
                .on_disabled_hover_text("Apply or reset the layout before duplicating it")
                .clicked()
            {
                duplicate = Some(false);
            }
            if ui
                .add_enabled(
                    !draft.dirty(),
                    egui::Button::new("Duplicate with plan copies"),
                )
                .on_hover_text("Make independent copies of the floor plans and their details")
                .on_disabled_hover_text("Apply or reset the layout before duplicating it")
                .clicked()
            {
                duplicate = Some(true);
            }
            if ui
                .add_enabled(!draft.dirty(), egui::Button::new("Renumber sheets"))
                .on_disabled_hover_text("Apply or reset the layout before renumbering")
                .clicked()
            {
                draft.renumber = Some(renumber::Batch::new(self.editor.document.model()));
                draft.drag = None;
                self.plans.pending_pdf = None;
            }
        });
        ui.horizontal_wrapped(|ui| {
            let schedules = &self.editor.document.model().schedules;
            let table_label = |index: usize, p: &SheetSchedulePlacement| {
                let name = schedules
                    .get(&p.schedule)
                    .map_or("Missing schedule", |s| s.parameters.name.as_str());
                format!("Table {}: {name}", index + 1)
            };
            let selected_label = draft.selected.and_then(|id| {
                draft
                    .parameters
                    .viewports
                    .iter()
                    .position(|v| v.id == id)
                    .map(|i| format!("Viewport {}", i + 1))
                    .or_else(|| {
                        draft
                            .parameters
                            .schedule_placements
                            .iter()
                            .enumerate()
                            .find(|(_, p)| p.id == id)
                            .map(|(i, p)| table_label(i, p))
                    })
            });
            egui::ComboBox::from_id_salt("sheet_placement_picker")
                .width(170.0)
                .selected_text(selected_label.as_deref().unwrap_or("Select placement"))
                .show_ui(ui, |ui| {
                    for (i, v) in draft.parameters.viewports.iter().enumerate() {
                        let name = self
                            .editor
                            .document
                            .model()
                            .views
                            .get(&v.view)
                            .map_or("Missing view", |v| v.parameters.name.as_str());
                        ui.selectable_value(
                            &mut draft.selected,
                            Some(v.id),
                            format!("{}: {}", i + 1, name),
                        );
                    }
                    for (i, p) in draft.parameters.schedule_placements.iter().enumerate() {
                        ui.selectable_value(&mut draft.selected, Some(p.id), table_label(i, p));
                    }
                });
            let can_align = draft.selected.is_some()
                && draft.parameters.viewports.len() + draft.parameters.schedule_placements.len()
                    >= 2;
            if ui
                .add_enabled(can_align, egui::Button::new("Align placements"))
                .clicked()
                && let Some(anchor) = draft.selected
            {
                draft.align_batch = Some(align_placements::Batch::new(anchor));
                draft.drag = None;
                self.plans.pending_pdf = None;
            }
            if ui.button("Remove placement").clicked() {
                draft
                    .parameters
                    .viewports
                    .retain(|v| Some(v.id) != draft.selected);
                draft
                    .parameters
                    .schedule_placements
                    .retain(|v| Some(v.id) != draft.selected);
                draft.selected = draft
                    .parameters
                    .viewports
                    .first()
                    .map(|v| v.id)
                    .or_else(|| draft.parameters.schedule_placements.first().map(|p| p.id));
            }
            ui.add_enabled_ui(!draft.dirty() && draft.selected.is_some(), |ui| {
                ui.menu_button("Move placement to sheet", |ui| {
                    for target in self
                        .editor
                        .document
                        .model()
                        .sheets
                        .values()
                        .filter(|s| s.id() != sheet)
                    {
                        if ui.button(&target.parameters.number).clicked()
                            && let Some(placement) = draft.selected
                        {
                            move_to_sheet = Some((target.id(), placement));
                            ui.close();
                        }
                    }
                });
            });
            if let Some(v) = draft
                .parameters
                .viewports
                .iter_mut()
                .find(|v| Some(v.id) == draft.selected)
            {
                let kind = self
                    .editor
                    .document
                    .model()
                    .views
                    .get(&v.view)
                    .map_or(os_model::ViewKind::Plan, |v| v.parameters.kind);
                let label = match kind {
                    os_model::ViewKind::Section => "Edit source section",
                    os_model::ViewKind::Elevation => "Edit source elevation",
                    os_model::ViewKind::Facade => "Edit source facade",
                    os_model::ViewKind::Drafting => "Edit source drafting view",
                    _ => "Edit source plan",
                };
                if ui.button(label).clicked() {
                    navigate = Some(v.view);
                }
                ui.label("Scale 1:");
                ui.add(
                    egui::DragValue::new(&mut v.scale_denominator)
                        .speed(1.0)
                        .max_decimals(3),
                );
                ui.label("Title");
                let mut title = v.title_override.clone().unwrap_or_default();
                ui.label("Detail number");
                ui.text_edit_singleline(&mut v.detail_number);
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut title)
                            .hint_text("Source name")
                            .desired_width(120.0)
                            .char_limit(256),
                    )
                    .changed()
                {
                    v.title_override = if title.is_empty() { None } else { Some(title) };
                }
            }
        });
        let applied = !draft.dirty();
        if let Some(v) = draft
            .parameters
            .viewports
            .iter_mut()
            .find(|v| Some(v.id) == draft.selected)
        {
            ui.horizontal_wrapped(|ui| {
                ui.label("Paper center X/Y mm");
                for value in [&mut v.paper_center_mm.x, &mut v.paper_center_mm.y] {
                    ui.add(egui::DragValue::new(value).speed(0.5).max_decimals(2));
                }
                ui.label("Size W/H mm");
                for value in [&mut v.width_mm, &mut v.height_mm] {
                    ui.add(egui::DragValue::new(value).speed(0.5).max_decimals(2));
                }
                ui.label("Source center X/Y m");
                for value in [&mut v.model_center_m.x, &mut v.model_center_m.y] {
                    ui.add(egui::DragValue::new(value).speed(0.05).max_decimals(3));
                }
            });
        } else if let Some(p) = draft
            .parameters
            .schedule_placements
            .iter_mut()
            .find(|p| Some(p.id) == draft.selected)
        {
            let mut fit = false;
            let mut split_selected = false;
            let mut balance = false;
            ui.horizontal_wrapped(|ui| {
                ui.label("Table bounds left/top/right/bottom mm");
                for value in [
                    &mut p.paper_rect_mm.min_mm.x,
                    &mut p.paper_rect_mm.min_mm.y,
                    &mut p.paper_rect_mm.max_mm.x,
                    &mut p.paper_rect_mm.max_mm.y,
                ] {
                    ui.add(egui::DragValue::new(value).speed(0.5).max_decimals(2));
                }
                fit = ui.button("Fit schedule to content").clicked();
                if p.segment.is_none() {
                    split_selected = ui
                        .add_enabled(applied, egui::Button::new("Split selected"))
                        .clicked();
                } else {
                    balance = ui
                        .add_enabled(
                            p.segment.is_some_and(|s| s.rows_per_segment.is_some()),
                            egui::Button::new("Balance rows"),
                        )
                        .on_hover_text(
                            "Return this schedule to an even split across its placements",
                        )
                        .clicked();
                }
            });
            if split_selected {
                draft.split = Some(split::Batch::new(sheet, p.schedule, Some(p)));
                draft.drag = None;
                self.plans.pending_pdf = None;
            }
            if balance {
                let result = draft.balance(&self.editor);
                self.report(result, "Balanced schedule rows. Apply layout to save.");
            }
            if fit {
                let result = draft.fit_schedule(&self.editor);
                self.report(result, "Schedule frame fitted. Apply layout to save.");
            }
        }
        ui.horizontal_wrapped(|ui| {
            let schedules = &self.editor.document.model().schedules;
            if draft.schedule.is_none() {
                draft.schedule = schedules.keys().next().copied();
            }
            egui::ComboBox::from_id_salt("sheet_schedule_picker")
                .width(150.0)
                .selected_text(
                    draft
                        .schedule
                        .and_then(|id| schedules.get(&id))
                        .map_or("Saved schedule", |s| s.parameters.name.as_str()),
                )
                .show_ui(ui, |ui| {
                    for s in schedules.values() {
                        ui.selectable_value(&mut draft.schedule, Some(s.id()), &s.parameters.name);
                    }
                });
            if ui
                .add_enabled(
                    draft.schedule.is_some()
                        && draft.parameters.schedule_placements.len()
                            < os_model::MAX_SHEET_SCHEDULES,
                    egui::Button::new("Add saved schedule to sheet"),
                )
                .clicked()
                && let Some(id) = draft.schedule
            {
                let result = draft.add_schedule(&self.editor, id);
                self.report(result, "Added draft table. Apply layout to save.");
            }
            if ui
                .add_enabled(
                    draft.schedule.is_some() && !draft.dirty(),
                    egui::Button::new("Split & Place"),
                )
                .on_hover_text("Split a saved schedule across sheets or columns")
                .on_disabled_hover_text(
                    "Select a saved schedule and apply or reset the layout first",
                )
                .clicked()
                && let Some(id) = draft.schedule
            {
                draft.split = Some(split::Batch::new(sheet, id, None));
                draft.drag = None;
                self.plans.pending_pdf = None;
            }
            ui.label("PDF path");
            ui.add(
                egui::TextEdit::singleline(&mut self.plans.pdf_path)
                    .desired_width(160.0)
                    .char_limit(1024),
            );
        });
        ui.add_enabled_ui(!draft.dirty(), |ui| {
            self.drawing_issues_ui(ui, draft.dirty())
        });
        let page = draft.page(self);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    page.is_ok() && !draft.dirty(),
                    egui::Button::new("Export vector PDF"),
                )
                .clicked()
                && let Ok(page) = &page
            {
                self.prepare_sheet_pdf(page);
            }
            if draft
                .parameters
                .schedule_placements
                .iter()
                .any(|p| Some(p.id) == draft.selected)
            {
                ui.label("Z splits the table. Drag the dot to adjust rows or the arrows to merge.");
            } else {
                ui.label("Drag frame or corner grip. Hold Alt to bypass alignment.");
            }
        });
        let diagnostic = draft
            .grip_notice
            .clone()
            .or_else(|| page.as_ref().err().map(ToString::to_string))
            .unwrap_or_else(|| {
                if draft.related.is_empty() {
                    "Layout preview — model unchanged until Apply".into()
                } else {
                    format!(
                        "Preview across {} sheets · Apply layout saves all changes together",
                        draft.related.len() + 1
                    )
                }
            });
        ui.add_sized(
            [ui.available_width(), 30.0],
            egui::Label::new(egui::RichText::new(diagnostic).color(
                if page.is_err() || draft.grip_notice.is_some() {
                    theme::ERROR
                } else {
                    theme::MUTED
                },
            ))
            .truncate(),
        );
        let (response, painter) =
            ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
        painter.rect_filled(response.rect, 0.0, theme::CANVAS);
        if let Ok(page) = &page {
            let _ = paint_sheet_page(&painter, response.rect, page);
        } else if let Some((rect, _)) = sheet_fit_rect(response.rect, 420.0, 297.0) {
            painter.rect_filled(rect, 0.0, egui::Color32::WHITE);
        }
        draft.canvas(&self.editor, &response, &painter);
        if draft.dirty() {
            self.plans.pending_pdf = None;
        }
        if let Some(mut batch) = draft.split.take() {
            if !batch.show(ui.ctx(), self, &draft) {
                draft.split = Some(batch);
            }
            if draft.current(&self.editor, self.plans.active_sheet) {
                self.plans.sheet_draft = Some(draft);
            }
            return;
        }
        if let Some(mut batch) = draft.align_batch.take() {
            let (closed, staged) = batch.show(ui.ctx(), &mut draft, &self.editor);
            if staged {
                self.report(Ok(()), "Arranged draft placements. Apply layout to save.");
            }
            if !closed {
                draft.align_batch = Some(batch);
            }
            self.plans.sheet_draft = Some(draft);
            return;
        }
        if let Some(mut batch) = draft.renumber.take() {
            let (closed, commands) = batch.show(ui.ctx(), self.editor.document.model());
            if let Some(commands) = commands {
                let result = os_core::ensure(
                    draft.current(&self.editor, self.plans.active_sheet) && !draft.dirty(),
                    "Sheet numbering draft is stale",
                )
                .and_then(|()| self.editor.commands("Renumber sheets", commands));
                if result.is_ok() {
                    self.report(result, "Updated sheet numbers in one transaction.");
                    return;
                }
                self.report(result, "");
            }
            if !closed {
                draft.renumber = Some(batch);
            }
            if !cancel {
                self.plans.sheet_draft = Some(draft);
            }
            return;
        }
        if let Some(copy_plans) = duplicate {
            match self.duplicate_sheet_layout(&draft, copy_plans) {
                Ok(id) => {
                    self.plans.pending_pdf = None;
                    self.open_sheet(id);
                    self.report(
                        Ok(()),
                        if copy_plans {
                            "Duplicated sheet and floor plans with detailing."
                        } else {
                            "Duplicated sheet layout with linked views and schedules."
                        },
                    );
                    return;
                }
                Err(error) => self.report(Err(error), ""),
            }
        }
        if let Some((target, placement)) = move_to_sheet {
            let result = os_core::ensure(
                !draft.dirty() && draft.current(&self.editor, self.plans.active_sheet),
                "apply or reset sheet changes before moving a placement",
            )
            .and_then(|()| self.move_sheet_placement(sheet, target, placement));
            if result.is_ok() {
                self.plans.pending_pdf = None;
                cancel = true;
            }
            self.report(result, "Placement moved in one transaction.");
        }
        if apply {
            let result = self.apply_sheet_draft(&draft);
            cancel |= result.is_ok();
            self.report(result, "Sheet layout applied in one transaction.");
        }
        if let Some(view) = navigate {
            self.focus_plan(Some(view));
            self.plans.active_sheet = None;
        } else if !cancel {
            self.plans.sheet_draft = Some(draft);
        }
    }
}

#[cfg(test)]
mod tests;
