//! Live native opening schedules. Rows are derived; instance edits use document transactions.
use crate::{DesktopApp, Editor, egui};
use os_core::{Error, Id, Result};
use os_model::{Model, OpeningDefinition, OpeningKind, ViewKind};
mod calculations;
mod collapsed;
mod conditional;
mod csv_export;
mod definitions;
mod display;
use display::Units;
mod grouping;
mod mark_review;
pub(crate) mod rooms;
use definitions::DefinitionDraft;
use os_model::{ScheduleCategory, ScheduleColumn, ScheduleParams, SchedulePhase, ScheduleSort};
use os_model::{ScheduleFilter, ScheduleNumericField, ScheduleTextField};

#[derive(Default)]
pub(super) struct OpeningSchedule {
    pub open: bool,
    pub(super) draft: Option<NumericDraft>,
    text_draft: Option<TextDraft>,
    pub(super) selected: Option<Id>,
    session: Option<Id>,
    definition_draft: Option<DefinitionDraft>,
    csv_export: Option<csv_export::ExportDraft>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TextKind {
    Name,
    Mark,
}

struct TextDraft {
    kind: TextKind,
    schedule: Option<Id>,
    focus: bool,
    id: Id,
    session: Id,
    revision: u64,
    value: String,
    error: Option<String>,
}

pub(super) struct NumericDraft {
    id: Id,
    session: Id,
    revision: u64,
    schedule: Id,
    schedule_params: ScheduleParams,
    kind: OpeningKind,
    field: ScheduleNumericField,
    pub(super) value: String,
    effective: f64,
    inherit: bool,
    typed: bool,
    error: Option<String>,
}

impl TextDraft {
    fn current(&self, app: &DesktopApp) -> bool {
        self.session == app.editor.document.session_id()
            && self.revision == app.editor.document.revision()
            && app.opening_schedule.selected == self.schedule
            && app.editor.document.model().openings.contains_key(&self.id)
    }
}

impl NumericDraft {
    fn current(&self, app: &DesktopApp) -> bool {
        let model = app.editor.document.model();
        self.session == app.editor.document.session_id()
            && self.revision == app.editor.document.revision()
            && app.opening_schedule.selected == Some(self.schedule)
            && model
                .schedules
                .get(&self.schedule)
                .is_some_and(|s| s.parameters == self.schedule_params)
            && model.openings.get(&self.id).is_some_and(|o| {
                model
                    .resolve_opening(&o.parameters)
                    .is_ok_and(|r| r.kind == self.kind)
            })
    }

    fn editable(&self, model: &Model) -> Result<os_model::OpeningParams> {
        let opening = model
            .openings
            .get(&self.id)
            .ok_or_else(|| Error::Invalid("Schedule opening is missing".into()))?;
        let mut params = opening.parameters.clone();
        let value = if self.inherit {
            None
        } else {
            let value = crate::length_input::metres(&self.value)
                .map_err(|_| Error::Invalid(crate::length_input::HELP.into()))?;
            Some(value)
        };
        match &mut params.definition {
            OpeningDefinition::Typed { .. } => match self.field {
                ScheduleNumericField::Width => params.width_override = value,
                ScheduleNumericField::Height => params.height_override = value,
                ScheduleNumericField::Sill => params.sill_override = value,
                _ => return Err(Error::Invalid("Room measurements are read-only".into())),
            },
            OpeningDefinition::Legacy {
                kind,
                width,
                height,
                sill,
            } => {
                os_core::ensure(
                    !self.inherit,
                    "Legacy openings do not inherit schedule values",
                )?;
                match self.field {
                    ScheduleNumericField::Width => *width = value.unwrap(),
                    ScheduleNumericField::Height => *height = value.unwrap(),
                    ScheduleNumericField::Sill => {
                        os_core::ensure(*kind == OpeningKind::Window, "Door sill is read-only")?;
                        *sill = value.unwrap();
                    }
                    _ => return Err(Error::Invalid("Room measurements are read-only".into())),
                }
            }
        }
        Ok(params)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use os_document::Command;
    use os_model::{
        Opening, OpeningDefinition, OpeningParams, OpeningType, OpeningTypeParams, Wall,
        WindowPanePosition,
    };

    pub(super) fn fixture() -> (DesktopApp, Id, Id) {
        let mut app = DesktopApp::new().unwrap();
        let mut params = crate::default_wall(app.active_level);
        params.name = "Schedule host".into();
        *params.path.straight_end_mut().unwrap() = os_core::Point2::new(10.0, 0.0);
        let wall = Wall::new(os_walls::WALL_TYPE, params);
        let host = wall.id();
        let ty = OpeningType::new(
            "core.opening_type",
            OpeningTypeParams {
                window_operation: Default::default(),
                family: Default::default(),
                name: "D-900".into(),
                pane_position: Default::default(),
                kind: OpeningKind::Door,
                width: 0.9,
                height: 2.1,
                sill: 0.0,
            },
        );
        let type_id = ty.id();
        let door = Opening::new(
            "core.opening",
            OpeningParams {
                open_state: Default::default(),
                width_override: None,
                height_override: None,
                sill_override: None,
                pane_position_override: None,
                lite_side_override: None,
                name: "Schedule door".into(),
                host,
                offset: 1.0,
                definition: OpeningDefinition::Typed { type_id },
                hinge: Default::default(),
                swing: Default::default(),
            },
        );
        let door_id = door.id();
        let window = Opening::new(
            "core.opening",
            OpeningParams {
                open_state: Default::default(),
                width_override: None,
                height_override: None,
                sill_override: None,
                pane_position_override: None,
                lite_side_override: None,
                name: "Schedule window".into(),
                host,
                offset: 5.0,
                definition: OpeningDefinition::Legacy {
                    kind: OpeningKind::Window,
                    width: 1.2,
                    height: 1.1,
                    sill: 0.9,
                },
                hinge: Default::default(),
                swing: Default::default(),
            },
        );
        app.editor
            .document
            .execute(
                "Schedule fixture",
                vec![
                    Command::AddWall(wall),
                    Command::AddOpeningType(ty),
                    Command::AddOpening(door),
                    Command::AddOpening(window),
                ],
            )
            .unwrap();
        app.opening_schedule.open = true;
        (app, door_id, type_id)
    }

    fn save_schedule(app: &mut DesktopApp, category: ScheduleCategory) -> Id {
        let schedule =
            os_model::Schedule::new("core.schedule", ScheduleParams::new("Editable", category));
        let id = schedule.id();
        app.editor
            .command("Save schedule", Command::AddSchedule(schedule))
            .unwrap();
        app.opening_schedule.selected = Some(id);
        app.opening_schedule.session = Some(app.editor.document.session_id());
        id
    }

    #[test]
    fn resolved_rows_follow_type_history_and_archive_without_cached_data() {
        let (mut app, door, ty) = fixture();
        let before = rows(app.editor.document.model()).unwrap();
        assert_eq!(before.len(), 2);
        assert_eq!(before[0].id, door);
        assert_eq!(before[0].type_name, "D-900");
        assert_eq!(before[0].host_name, "Schedule host");
        assert_eq!(before[0].level, app.active_level);
        assert_eq!(before[0].width, 0.9);
        assert_eq!(
            (before[1].width, before[1].height, before[1].sill),
            (1.2, 1.1, 0.9)
        );
        assert_eq!(before[1].type_name, "Legacy (instance dimensions)");
        let mut parameters = app.editor.document.model().opening_types[&ty]
            .parameters
            .clone();
        parameters.width = 1.05;
        parameters.name = "D-1050".into();
        app.editor
            .document
            .execute(
                "Edit type",
                vec![Command::UpdateOpeningType { id: ty, parameters }],
            )
            .unwrap();
        let after = rows(app.editor.document.model()).unwrap();
        assert_eq!(after[0].width, 1.05);
        assert_eq!(after[0].type_name, "D-1050");
        app.editor.document.undo();
        assert_eq!(rows(app.editor.document.model()).unwrap(), before);
        app.editor.document.redo();
        assert_eq!(rows(app.editor.document.model()).unwrap(), after);
        let path = std::env::temp_dir().join(format!("opening-schedule-{}.osb", Id::new()));
        use os_storage::StorageBackend;
        os_storage::ZipJsonStorage
            .save(&app.editor.document, &path)
            .unwrap();
        let restored = os_storage::ZipJsonStorage.open(&path).unwrap();
        assert_eq!(rows(restored.model()).unwrap(), after);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn deterministic_order_and_invalid_references_are_explicit() {
        let (app, door, _) = fixture();
        let mut model = app.editor.document.model().clone();
        let mut duplicate = model.openings[&door].clone();
        duplicate = Opening::new("core.opening", duplicate.parameters);
        let other = duplicate.id();
        model.openings.insert(other, duplicate);
        let result = rows(&model).unwrap();
        assert_eq!(
            [result[0].id, result[1].id],
            [door.min(other), door.max(other)]
        );
        model.walls.clear();
        assert!(
            rows(&model)
                .unwrap_err()
                .to_string()
                .contains("host is missing")
        );
    }

    #[test]
    fn row_click_selects_and_navigates_without_model_or_history_changes() {
        for (size, scale) in [
            (egui::vec2(1280.0, 800.0), 1.0),
            (egui::vec2(1000.0, 650.0), 1.5),
        ] {
            for with_plan in [false, true] {
                let (mut app, door, _) = fixture();
                let plan = with_plan.then(|| {
                    app.editor
                        .create_floor_plan("Schedule plan", app.active_level)
                        .unwrap()
                });
                let before = app.editor.document.model().clone();
                let history = app.editor.document.history_stats();
                let ctx = egui::Context::default();
                crate::theme::apply(&ctx);
                let frame = |app: &mut DesktopApp, events| {
                    let mut input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        events,
                        ..Default::default()
                    };
                    input
                        .viewports
                        .get_mut(&egui::ViewportId::ROOT)
                        .unwrap()
                        .native_pixels_per_point = Some(scale);
                    ctx.run(input, |ctx| app.opening_schedule_window(ctx))
                };
                frame(&mut app, vec![]);
                let output = frame(&mut app, vec![]);
                let position = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.job.text == "Schedule door" => {
                            Some(text.pos + egui::vec2(8.0, 5.0))
                        }
                        _ => None,
                    })
                    .expect("door row must be visible");
                for pressed in [true, false] {
                    frame(
                        &mut app,
                        vec![
                            egui::Event::PointerMoved(position),
                            egui::Event::PointerButton {
                                pos: position,
                                button: egui::PointerButton::Primary,
                                pressed,
                                modifiers: egui::Modifiers::NONE,
                            },
                        ],
                    );
                }
                assert_eq!(app.selected, Some(door));
                assert_eq!(app.plans.active, plan);
                assert_eq!(app.editor.document.model(), &before);
                assert_eq!(app.editor.document.history_stats(), history);
                if !with_plan {
                    assert!(app.status.contains("Create a floor plan"));
                    let output = frame(&mut app, vec![]);
                    assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text.contains("Create a floor plan"))));
                }
            }
        }
    }

    #[test]
    fn view_ribbon_opens_schedule_window() {
        let (mut app, _, _) = fixture();
        app.opening_schedule.open = false;
        app.ribbon_tab = crate::RibbonTab::View;
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let frame = |app: &mut DesktopApp, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| app.show(ctx),
            )
        };
        let output = frame(&mut app, vec![]);
        let position = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == "Door/window schedule" => {
                    Some(text.pos + egui::vec2(8.0, 5.0))
                }
                _ => None,
            })
            .expect("View ribbon must expose the opening schedule");
        for pressed in [true, false] {
            frame(
                &mut app,
                vec![
                    egui::Event::PointerMoved(position),
                    egui::Event::PointerButton {
                        pos: position,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
        assert!(app.opening_schedule.open);
        let output = frame(&mut app, vec![]);
        assert!(output.shapes.iter().any(|shape| matches!(
            &shape.shape,
            egui::Shape::Text(text) if text.galley.job.text == "Doors"
        )));
        assert!(output.shapes.iter().any(|shape| matches!(
            &shape.shape,
            egui::Shape::Text(text) if text.galley.job.text == "Windows"
        )));
    }

    fn frame(
        app: &mut DesktopApp,
        ctx: &egui::Context,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 800.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| app.opening_schedule_window(ctx),
        )
    }

    fn click_text(app: &mut DesktopApp, ctx: &egui::Context, label: &str) {
        frame(app, ctx, vec![]);
        let output = frame(app, ctx, vec![]);
        let position = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == label => {
                    Some(text.pos + egui::vec2(5.0, 5.0))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing visible control: {label}"));
        for pressed in [true, false] {
            frame(
                app,
                ctx,
                vec![
                    egui::Event::PointerMoved(position),
                    egui::Event::PointerButton {
                        pos: position,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
    }

    #[test]
    fn typed_schedule_dimensions_pin_equal_inherit_and_follow_type_edits() {
        let (mut app, door, ty) = fixture();
        let schedule = save_schedule(&mut app, ScheduleCategory::Door);
        let before = app.editor.document.model().clone();
        let history = app.editor.document.history_stats();
        app.begin_schedule_cell(schedule, door, ScheduleNumericField::Width);
        app.opening_schedule.draft.as_mut().unwrap().value = "0.9".into();
        assert_eq!(app.editor.document.model(), &before);
        assert_eq!(app.editor.document.history_stats(), history);
        app.apply_schedule_cell();
        assert!(app.opening_schedule.draft.is_none());
        assert_eq!(
            app.editor.document.model().openings[&door]
                .parameters
                .width_override,
            Some(0.9)
        );
        assert_eq!(
            app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        let mut defaults = app.editor.document.model().opening_types[&ty]
            .parameters
            .clone();
        defaults.width = 1.1;
        app.editor
            .command(
                "Change type width",
                Command::UpdateOpeningType {
                    id: ty,
                    parameters: defaults,
                },
            )
            .unwrap();
        assert_eq!(
            app.editor
                .document
                .model()
                .resolve_opening(&app.editor.document.model().openings[&door].parameters)
                .unwrap()
                .width,
            0.9
        );
        app.begin_schedule_cell(schedule, door, ScheduleNumericField::Width);
        app.opening_schedule.draft.as_mut().unwrap().inherit = true;
        app.apply_schedule_cell();
        assert_eq!(
            app.editor.document.model().openings[&door]
                .parameters
                .width_override,
            None
        );
        let mut defaults = app.editor.document.model().opening_types[&ty]
            .parameters
            .clone();
        defaults.width = 1.2;
        app.editor
            .command(
                "Change inherited type width",
                Command::UpdateOpeningType {
                    id: ty,
                    parameters: defaults,
                },
            )
            .unwrap();
        assert_eq!(
            app.editor
                .document
                .model()
                .resolve_opening(&app.editor.document.model().openings[&door].parameters)
                .unwrap()
                .width,
            1.2
        );
        app.editor.undo().unwrap();
        assert_eq!(
            app.editor
                .document
                .model()
                .resolve_opening(&app.editor.document.model().openings[&door].parameters)
                .unwrap()
                .width,
            1.1
        );
    }

    #[test]
    fn project_units_schedule_edit_updates_tag_sheet_and_history() {
        use os_model::{LengthDisplay, OpeningTag, OpeningTagLabelPreset, OpeningTagParams};
        let (mut app, door, _) = fixture();
        let view = app
            .editor
            .create_floor_plan("Plan", app.active_level)
            .unwrap();
        let tag = OpeningTag::new(
            "core.opening_tag",
            OpeningTagParams {
                view,
                opening: door,
                position: os_core::Point2::new(2., 1.),
                label_preset: OpeningTagLabelPreset::DimensionsOnly,
            },
        );
        let id = tag.id();
        app.editor
            .command("Tag", Command::AddOpeningTag(tag))
            .unwrap();
        let schedule = save_schedule(&mut app, ScheduleCategory::Door);
        let units = LengthDisplay::FeetInches;
        app.editor
            .document
            .set_project_length_display(units)
            .unwrap();
        let changes = app.editor.document.drain_events();
        let change = changes.last().unwrap();
        assert!(change.invalidated.contains(&id) && change.invalidated.contains(&schedule));
        let before = app.editor.document.model().clone();
        let history = app.editor.document.history_stats();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        click_text(&mut app, &ctx, &units.length(0.9));
        assert_eq!(app.opening_schedule.draft.as_ref().unwrap().value, "0.9");
        app.opening_schedule.draft.as_mut().unwrap().value = "2'-8 1/2\"".into();
        app.apply_schedule_cell();
        assert!(app.opening_schedule.draft.is_none(), "{}", app.status);
        let after = app.editor.document.model().clone();
        assert_eq!(
            after.openings[&door].parameters.width_override,
            Some(0.8255)
        );
        assert_eq!(after.opening_tags[&id], before.opening_tags[&id]);
        assert_eq!(
            after.opening_tags[&id].parameters.label(&after).0,
            "2'-8 1/2\" × 6'-10 11/16\""
        );
        let drawing = app.editor.native_drawing(view).unwrap();
        let ctx = app.editor.native_plan_context(view).unwrap();
        assert_eq!(
            drawing.opening_tags(ctx).unwrap()[0].label,
            units.pair(0.8255, 2.1)
        );
        let table = paper_table(&after, schedule).unwrap();
        let width = table
            .columns
            .iter()
            .position(|c| c == "Width (ft-in)")
            .unwrap();
        assert_eq!(table.rows[0][width], "2'-8 1/2\"");
        use os_core::Point2;
        use os_render::sheet::{
            PaperRect, PaperSheetInfo, PaperViewport, append_schedule_table, compose_view_sheet,
        };
        let page = compose_view_sheet(
            PaperSheetInfo {
                width_mm: 594.,
                height_mm: 420.,
                name: "Door labels",
                number: "A201",
            },
            "Plan",
            PaperViewport {
                center_mm: Point2::new(297., 120.),
                width_mm: 440.,
                height_mm: 180.,
                model_center_m: Point2::new(4., 1.),
                scale_denominator: ctx.scale_denominator,
            },
            ctx,
            &drawing,
        )
        .unwrap();
        let page = append_schedule_table(
            page,
            PaperRect {
                min_mm: Point2::new(15., 240.),
                max_mm: Point2::new(579., 350.),
            },
            &table,
        )
        .unwrap();
        let pdf = String::from_utf8(page.to_pdf().unwrap()).unwrap();
        // Two searchable WinAnsi operands, width × height on the plan and width in the schedule.
        assert!(pdf.contains("<32272D3820312F322220D72036272D31302031312F313622> Tj"));
        assert!(pdf.contains("<32272D3820312F3222> Tj"));
        assert_eq!(
            app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        app.editor.undo().unwrap();
        assert_eq!(app.editor.document.model(), &before);
        app.editor.redo().unwrap();
        assert_eq!(app.editor.document.model(), &after);
    }

    #[test]
    fn numeric_schedule_cell_pointer_edit_opens_editor_and_enter_commits() {
        let (mut app, door, _) = fixture();
        save_schedule(&mut app, ScheduleCategory::Door);
        let before = app.editor.document.model().clone();
        let history = app.editor.document.history_stats();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);

        click_text(&mut app, &ctx, "0.900");
        assert!(app.opening_schedule.draft.is_some());
        assert_eq!(app.editor.document.model(), &before);
        assert_eq!(app.editor.document.history_stats(), history);
        click_text(&mut app, &ctx, "0.9");
        app.opening_schedule.draft.as_mut().unwrap().value = "1.05".into();
        frame(
            &mut app,
            &ctx,
            vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );

        assert!(app.opening_schedule.draft.is_none());
        assert_eq!(
            app.editor.document.model().openings[&door]
                .parameters
                .width_override,
            Some(1.05)
        );
        assert_eq!(
            app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
    }

    #[test]
    fn instance_name_editor_remains_draft_only_undoable_and_stale_safe() {
        let (mut app, door, _) = fixture();
        let before = app.editor.document.model().clone();
        let history = app.editor.document.history_stats();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        click_text(&mut app, &ctx, "Edit name");
        assert_eq!(app.opening_schedule.text_draft.as_ref().unwrap().id, door);
        click_text(&mut app, &ctx, "Schedule door");
        frame(&mut app, &ctx, vec![egui::Event::Text(" renamed".into())]);
        let name = app
            .opening_schedule
            .text_draft
            .as_ref()
            .unwrap()
            .value
            .clone();
        assert_ne!(name, "Schedule door");
        assert_eq!(app.editor.document.model(), &before);
        assert_eq!(app.editor.document.history_stats(), history);
        click_text(&mut app, &ctx, "Apply name");
        assert_eq!(
            app.editor.document.model().openings[&door].parameters.name,
            name
        );
        app.editor.undo().unwrap();
        assert_eq!(app.editor.document.model(), &before);
        app.editor.redo().unwrap();
        assert_eq!(
            app.editor.document.model().openings[&door].parameters.name,
            name
        );

        app.begin_schedule_name(door);
        app.opening_schedule.text_draft.as_mut().unwrap().value = "Uncommitted".into();
        app.editor
            .command(
                "Concurrent rename",
                Command::RenameProject("Changed".into()),
            )
            .unwrap();
        let after = app.editor.document.model().clone();
        let stats = app.editor.document.history_stats();
        frame(&mut app, &ctx, vec![]);
        assert!(app.opening_schedule.text_draft.is_none());
        assert_eq!(app.editor.document.model(), &after);
        assert_eq!(app.editor.document.history_stats(), stats);
    }

    #[test]
    fn invalid_name_draft_retains_value_and_model_until_correction() {
        let (mut app, door, _) = fixture();
        let before = app.editor.document.model().clone();
        let history = app.editor.document.history_stats();

        for name in [" ".to_string(), "bad\nname".into(), "x".repeat(257)] {
            app.begin_schedule_name(door);
            app.opening_schedule.text_draft.as_mut().unwrap().value = name.clone();
            app.apply_schedule_text();
            let draft = app.opening_schedule.text_draft.as_ref().unwrap();
            assert_eq!(draft.value, name);
            assert!(draft.error.as_ref().unwrap().contains("name"));
            assert_eq!(app.editor.document.model(), &before);
            assert_eq!(app.editor.document.history_stats(), history);
        }

        app.opening_schedule.text_draft.as_mut().unwrap().value = "Corrected".into();
        app.apply_schedule_text();
        assert_eq!(
            app.editor.document.model().openings[&door].parameters.name,
            "Corrected"
        );
        assert_eq!(
            app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
    }

    #[test]
    fn name_editor_cancel_and_escape_discard_without_history() {
        let (mut app, door, _) = fixture();
        let before = app.editor.document.model().clone();
        let history = app.editor.document.history_stats();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);

        app.begin_schedule_name(door);
        app.opening_schedule.text_draft.as_mut().unwrap().value = "Uncommitted".into();
        click_text(&mut app, &ctx, "Cancel name");
        assert!(app.opening_schedule.text_draft.is_none());

        app.begin_schedule_name(door);
        app.opening_schedule.text_draft.as_mut().unwrap().value = "Uncommitted".into();
        frame(
            &mut app,
            &ctx,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(app.opening_schedule.text_draft.is_none());
        assert_eq!(app.editor.document.model(), &before);
        assert_eq!(app.editor.document.history_stats(), history);
    }

    #[test]
    fn legacy_window_schedule_edits_fields_and_door_sill_is_suppressed() {
        let (mut app, door, _) = fixture();
        let model = app.editor.document.model().clone();
        let window = model
            .openings
            .values()
            .find(|o| {
                matches!(
                    o.parameters.definition,
                    OpeningDefinition::Legacy {
                        kind: OpeningKind::Window,
                        ..
                    }
                )
            })
            .unwrap()
            .id();
        let schedule = save_schedule(&mut app, ScheduleCategory::Window);
        app.begin_schedule_cell(schedule, window, ScheduleNumericField::Width);
        app.opening_schedule.draft.as_mut().unwrap().value = "1.3".into();
        app.apply_schedule_cell();
        assert_eq!(
            app.editor.document.model().openings[&window]
                .parameters
                .definition,
            OpeningDefinition::Legacy {
                kind: OpeningKind::Window,
                width: 1.3,
                height: 1.1,
                sill: 0.9
            }
        );
        assert!(!app.opening_schedule.draft.as_ref().is_some_and(|d| d.typed));
        let window_type = OpeningType::new(
            "core.opening_type",
            OpeningTypeParams {
                window_operation: Default::default(),
                family: Default::default(),
                name: "W-1200".into(),
                kind: OpeningKind::Window,
                width: 1.2,
                height: 1.1,
                sill: 0.9,
                pane_position: Default::default(),
            },
        );
        let type_id = window_type.id();
        let mut params = model.openings[&window].parameters.clone();
        params.definition = OpeningDefinition::Typed { type_id };
        params.pane_position_override = Some(WindowPanePosition::RightFace);
        app.editor
            .document
            .execute(
                "Type window",
                vec![
                    Command::AddOpeningType(window_type),
                    Command::UpdateOpening {
                        id: window,
                        parameters: params,
                    },
                ],
            )
            .unwrap();
        app.opening_schedule.selected = Some(schedule);
        app.begin_schedule_cell(schedule, window, ScheduleNumericField::Sill);
        let history = app.editor.document.history_stats();
        app.opening_schedule.draft.as_mut().unwrap().value = "0.900".into();
        app.apply_schedule_cell();
        assert_eq!(
            app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1,
            "equal to type default still pins"
        );
        assert_eq!(
            app.editor.document.model().openings[&window]
                .parameters
                .sill_override,
            Some(0.9)
        );
        let history = app.editor.document.history_stats();
        let pinned = app.editor.document.model().clone();
        app.begin_schedule_cell(schedule, window, ScheduleNumericField::Sill);
        app.opening_schedule.draft.as_mut().unwrap().value = "0.9".into();
        app.apply_schedule_cell();
        assert_eq!(
            app.editor.document.history_stats(),
            history,
            "no-op creates no history"
        );
        assert_eq!(app.editor.document.model(), &pinned);
        app.begin_schedule_cell(schedule, window, ScheduleNumericField::Height);
        app.opening_schedule.draft.as_mut().unwrap().value = "1.25".into();
        app.apply_schedule_cell();
        assert_eq!(
            app.editor.document.model().openings[&window]
                .parameters
                .height_override,
            Some(1.25)
        );
        assert_eq!(
            app.editor.document.model().openings[&window]
                .parameters
                .pane_position_override,
            Some(WindowPanePosition::RightFace)
        );
        assert!(editable_cell(
            ScheduleCategory::Door,
            OpeningKind::Door,
            ScheduleColumn::Width
        ));
        assert!(!editable_cell(
            ScheduleCategory::Door,
            OpeningKind::Door,
            ScheduleColumn::Sill
        ));
        assert!(!editable_cell(
            ScheduleCategory::All,
            OpeningKind::Door,
            ScheduleColumn::Width
        ));
        assert!(!editable_cell(
            ScheduleCategory::RoomFinish,
            OpeningKind::Window,
            ScheduleColumn::Height
        ));
        assert!(!editable_cell(
            ScheduleCategory::Window,
            OpeningKind::Door,
            ScheduleColumn::Sill
        ));
        assert_eq!(
            app.editor.document.model().openings[&door]
                .parameters
                .sill_override,
            None
        );
    }

    #[test]
    fn invalid_numeric_edit_rolls_back_retains_draft_and_allows_correction() {
        let (mut app, door, _) = fixture();
        let schedule = save_schedule(&mut app, ScheduleCategory::Door);
        let before = app.editor.document.model().clone();
        let history = app.editor.document.history_stats();
        app.begin_schedule_cell(schedule, door, ScheduleNumericField::Width);
        app.opening_schedule.draft.as_mut().unwrap().value = "6.0".into();
        app.apply_schedule_cell();
        assert_eq!(app.editor.document.model(), &before);
        assert_eq!(app.editor.document.history_stats(), history);
        assert!(app.opening_schedule.draft.as_ref().unwrap().error.is_some());
        app.opening_schedule.draft.as_mut().unwrap().value = "1.0".into();
        app.apply_schedule_cell();
        assert!(app.opening_schedule.draft.is_none());
        assert_eq!(
            app.editor
                .document
                .model()
                .resolve_opening(&app.editor.document.model().openings[&door].parameters)
                .unwrap()
                .width,
            1.0
        );
    }

    #[test]
    fn numeric_edit_cancel_escape_and_stale_schedule_or_session_never_commit() {
        let (mut app, door, _) = fixture();
        let ctx = egui::Context::default();
        let schedule = save_schedule(&mut app, ScheduleCategory::Door);
        let before = app.editor.document.model().clone();
        let history = app.editor.document.history_stats();
        app.opening_schedule.open = true;
        app.begin_schedule_cell(schedule, door, ScheduleNumericField::Width);
        app.opening_schedule.draft.as_mut().unwrap().value = "1.4".into();
        click_text(&mut app, &ctx, "Cancel");
        assert!(app.opening_schedule.draft.is_none());
        assert_eq!(app.editor.document.model(), &before);
        assert_eq!(app.editor.document.history_stats(), history);
        for stale in [false, true] {
            app.begin_schedule_cell(schedule, door, ScheduleNumericField::Width);
            if stale {
                app.opening_schedule.draft.as_mut().unwrap().session = Id::new();
            } else {
                app.opening_schedule.selected = None;
            }
            app.apply_schedule_cell();
            assert!(app.opening_schedule.draft.is_none());
            assert_eq!(app.editor.document.model(), &before);
            assert_eq!(app.editor.document.history_stats(), history);
            app.opening_schedule.selected = Some(schedule);
            app.opening_schedule.session = Some(app.editor.document.session_id());
        }

        app.begin_schedule_cell(schedule, door, ScheduleNumericField::Width);
        let mut parameters = app.editor.document.model().openings[&door]
            .parameters
            .clone();
        parameters.name = "Concurrent edit".into();
        app.editor
            .command(
                "Concurrent opening edit",
                Command::UpdateOpening {
                    id: door,
                    parameters,
                },
            )
            .unwrap();
        let after = app.editor.document.model().clone();
        let history_after_edit = app.editor.document.history_stats();
        app.apply_schedule_cell();
        assert!(app.opening_schedule.draft.is_none());
        assert_eq!(app.editor.document.model(), &after);
        assert_eq!(app.editor.document.history_stats(), history_after_edit);

        app.begin_schedule_cell(schedule, door, ScheduleNumericField::Width);
        app.opening_schedule.open = true;
        frame(
            &mut app,
            &ctx,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(app.opening_schedule.draft.is_none());
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Row {
    instance: Option<Id>,
    source_project: Option<Id>,
    source: String,
    id: Id,
    mark: String,
    name: String,
    kind: OpeningKind,
    type_name: String,
    type_id: Option<Id>,
    level: Id,
    level_name: String,
    host: Id,
    host_name: String,
    width: f64,
    height: f64,
    sill: f64,
    created_in: Id,
    created_name: String,
    created_order: u32,
    demolished_in: Option<Id>,
    demolished_name: String,
    demolished_order: Option<u32>,
}

fn rows(model: &Model) -> Result<Vec<Row>> {
    let mut rows = model
        .openings
        .values()
        .map(|opening| {
            let resolved = model.resolve_opening(&opening.parameters)?;
            let host = model
                .walls
                .get(&resolved.host)
                .ok_or_else(|| Error::Invalid("Schedule opening host is missing".into()))?;
            let level = model
                .levels
                .get(&host.parameters.level)
                .ok_or_else(|| Error::Invalid("Schedule host level is missing".into()))?;
            let lifecycle = model
                .element_lifecycle(opening.id())
                .ok_or_else(|| Error::Invalid("Schedule opening lifecycle is missing".into()))?;
            let created = model
                .phases
                .get(&lifecycle.created_in)
                .ok_or_else(|| Error::Invalid("Schedule creation phase is missing".into()))?;
            let demolished = lifecycle
                .demolished_in
                .map(|id| {
                    model.phases.get(&id).ok_or_else(|| {
                        Error::Invalid("Schedule demolition phase is missing".into())
                    })
                })
                .transpose()?;
            Ok(Row {
                instance: None,
                source_project: None,
                source: "Host".into(),
                id: opening.id(),
                mark: model
                    .opening_mark(opening.id())
                    .unwrap_or_default()
                    .to_owned(),
                name: resolved.name,
                kind: resolved.kind,
                type_id: match opening.parameters.definition {
                    OpeningDefinition::Typed { type_id } => Some(type_id),
                    OpeningDefinition::Legacy { .. } => None,
                },
                type_name: resolved
                    .type_name
                    .unwrap_or_else(|| "Legacy (instance dimensions)".into()),
                level: level.id(),
                level_name: level.parameters.name.clone(),
                host: host.id(),
                host_name: host.parameters.name.clone(),
                width: resolved.width,
                height: resolved.height,
                sill: resolved.sill,
                created_in: lifecycle.created_in,
                created_name: created.parameters.name.clone(),
                created_order: created.parameters.order,
                demolished_in: lifecycle.demolished_in,
                demolished_name: demolished
                    .map(|p| p.parameters.name.clone())
                    .unwrap_or_default(),
                demolished_order: demolished.map(|p| p.parameters.order),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    rows.sort_by(|a, b| {
        (&a.level_name, a.kind == OpeningKind::Window, &a.name, a.id).cmp(&(
            &b.level_name,
            b.kind == OpeningKind::Window,
            &b.name,
            b.id,
        ))
    });
    Ok(rows)
}

const QUANTITY_COLUMNS: [&str; 7] = [
    "Kind",
    "Type",
    "Type ID",
    "Width (m)",
    "Height (m)",
    "Sill (m)",
    "Count",
];

#[derive(Debug, PartialEq)]
struct QuantityRow<'a> {
    members: Vec<&'a Row>,
}

impl QuantityRow<'_> {
    fn cells(&self) -> Vec<String> {
        self.cells_in(&display::QuantityLabels::default())
    }
    fn cells_in(&self, labels: &display::QuantityLabels) -> Vec<String> {
        let row = self.members[0];
        vec![
            format!("{:?}", row.kind),
            row.type_name.clone(),
            row.qualified_type_id(),
            labels.format(ScheduleColumn::Width, row.width),
            labels.format(ScheduleColumn::Height, row.height),
            labels.format(ScheduleColumn::Sill, row.sill),
            self.members.len().to_string(),
        ]
    }
}

fn quantity_dimension(value: f64) -> String {
    let rounded = format!("{value:.3}");
    if rounded
        .parse::<f64>()
        .is_ok_and(|v| v.to_bits() == value.to_bits())
    {
        rounded
    } else {
        value.to_string()
    }
}

fn compare_quantity(a: &Row, b: &Row) -> std::cmp::Ordering {
    (a.kind == OpeningKind::Window, a.source_project, a.type_id)
        .cmp(&(b.kind == OpeningKind::Window, b.source_project, b.type_id))
        .then(a.width.total_cmp(&b.width))
        .then(a.height.total_cmp(&b.height))
        .then(a.sill.total_cmp(&b.sill))
}

// Group exact effective dimensions and type IDs. Sorting references leaves the
// instance report in its configured order.
fn quantities(rows: &[Row]) -> Vec<QuantityRow<'_>> {
    let mut sorted: Vec<_> = rows.iter().collect();
    sorted.sort_by(|a, b| compare_quantity(a, b));
    let mut groups: Vec<QuantityRow<'_>> = Vec::new();
    for row in sorted {
        if let Some(group) = groups.last_mut()
            && compare_quantity(group.members[0], row).is_eq()
        {
            group.members.push(row);
        } else {
            groups.push(QuantityRow { members: vec![row] });
        }
    }
    groups
}

fn select_quantity_row(
    ui: &mut egui::Ui,
    members: &[&Row],
) -> Option<std::collections::BTreeSet<Id>> {
    ui.add_enabled(
        members.iter().any(|row| row.instance.is_none()),
        egui::Button::new("Select instances"),
    )
    .on_hover_text("Select the independent openings counted by this row")
    .clicked()
    .then(|| {
        members
            .iter()
            .filter(|row| row.instance.is_none())
            .map(|row| row.id)
            .collect()
    })
}

#[cfg(test)]
fn defined_rows(model: &Model, definition: Option<&ScheduleParams>) -> Result<Vec<Row>> {
    schedule_rows(model, definition, None)
}

fn schedule_rows(
    model: &Model,
    definition: Option<&ScheduleParams>,
    editor: Option<&Editor>,
) -> Result<Vec<Row>> {
    if let Some(definition) = definition {
        definition.validate()?;
        definition.validate_phase_filters(model)?;
        os_core::ensure(
            definition.category != ScheduleCategory::RoomFinish,
            "room schedule requires room rows",
        )?;
    }
    let mut result = filtered_rows(model, definition)?;
    if let Some(definition) = definition.filter(|d| d.include_project_links) {
        let editor =
            editor.ok_or_else(|| Error::Invalid("Linked schedule sources unavailable".into()))?;
        const MAX_COMBINED_ROWS: usize = 10_000;
        os_core::ensure(
            result.len() <= MAX_COMBINED_ROWS,
            "Linked opening schedule exceeds the 10,000 row limit",
        )?;
        for placement in editor.schedule_link_sources(&definition.excluded_project_links)? {
            let source = placement.editor.document.model();
            let label = &placement.label;
            let Some(mapped) =
                mapped_definition(model, source, definition, &placement.params, label)?
            else {
                continue;
            };
            let linked = filtered_rows(source, Some(&mapped))?;
            if linked.is_empty() {
                continue;
            }
            os_core::ensure(
                result.len().saturating_add(linked.len()) <= MAX_COMBINED_ROWS,
                "Linked opening schedule exceeds the 10,000 row limit",
            )?;
            for mut row in linked {
                row.instance = Some(placement.instance);
                row.source_project = Some(source.project.id());
                row.source = label.clone();
                result.push(row);
            }
        }
    }
    if let Some(definition) = definition {
        sort_rows(&mut result, definition);
    }
    Ok(result)
}

fn mapped_definition(
    host: &Model,
    source: &Model,
    definition: &ScheduleParams,
    link: &os_model::ProjectLinkParams,
    label: &str,
) -> Result<Option<ScheduleParams>> {
    os_model::validate_project_link_phase_map(host, source, &link.phase_map)
        .map_err(|error| Error::Invalid(format!("Schedule link {label}: {error}")))?;
    let mapped = |id: Id| link.phase_map.get(&id).copied();
    let mut definition = definition.clone();
    if let Some((target, filter)) = definition.phase.resolve(host)? {
        let target = mapped(target).ok_or_else(|| {
            Error::Invalid(format!(
                "Schedule link {label} has no mapped source phase for schedule target {target}"
            ))
        })?;
        definition.phase = SchedulePhase::PhaseAware {
            target: Some(target),
            filter,
        };
    }
    for rule in &mut definition.filters {
        match rule {
            ScheduleFilter::CreatedIn { phase }
            | ScheduleFilter::DemolishedIn { phase: Some(phase) } => {
                // An unmapped lifecycle predicate cannot match any opening in this source.
                let Some(id) = mapped(*phase) else {
                    return Ok(None);
                };
                *phase = id;
            }
            _ => {}
        }
    }
    Ok(Some(definition))
}

fn filtered_rows(model: &Model, definition: Option<&ScheduleParams>) -> Result<Vec<Row>> {
    let mut result = rows(model)?;
    if let Some(definition) = definition {
        if let Some((target, filter)) = definition.phase.resolve(model)? {
            let mut eligible = Vec::with_capacity(result.len());
            for row in result {
                let opening = &model.openings[&row.id];
                let host = model.phase_status(opening.parameters.host, target)?;
                let host_eligible = filter.includes(host)
                    || (filter == os_model::PhaseFilter::ShowNewAndDemolished
                        && host == os_model::PhaseStatus::Existing);
                if filter.includes(model.phase_status(row.id, target)?) && host_eligible {
                    eligible.push(row);
                }
            }
            result = eligible;
        }
        result.retain(|r| match definition.category {
            ScheduleCategory::All => true,
            ScheduleCategory::Door => r.kind == OpeningKind::Door,
            ScheduleCategory::Window => r.kind == OpeningKind::Window,
            ScheduleCategory::RoomFinish => false,
        });
        result.retain(|row| definition.filters.iter().all(|filter| row.matches(filter)));
    }
    Ok(result)
}

fn in_direction(order: std::cmp::Ordering, descending: bool) -> std::cmp::Ordering {
    if descending { order.reverse() } else { order }
}

// Missing values stay at the end in both directions.
fn compare_optional<T>(
    a: Option<T>,
    b: Option<T>,
    descending: bool,
    compare: impl FnOnce(T, T) -> std::cmp::Ordering,
) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (a, b) {
        (Some(a), Some(b)) => in_direction(compare(a, b), descending),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

fn sort_rows(result: &mut [Row], definition: &ScheduleParams) {
    let descending = definition.sort_descending;
    result.sort_by(|a, b| {
        let order = match definition.sort {
            ScheduleSort::Mark => compare_optional(
                (!a.mark.is_empty()).then_some(a.mark.as_str()),
                (!b.mark.is_empty()).then_some(b.mark.as_str()),
                descending,
                |a, b| a.cmp(b),
            ),
            ScheduleSort::DemolishedIn => compare_optional(
                a.demolished_order,
                b.demolished_order,
                descending,
                |a, b| a.cmp(&b),
            ),
            sort => in_direction(
                match sort {
                    ScheduleSort::LevelKindName => {
                        (&a.level_name, a.kind == OpeningKind::Window, &a.name).cmp(&(
                            &b.level_name,
                            b.kind == OpeningKind::Window,
                            &b.name,
                        ))
                    }
                    ScheduleSort::Name => a.name.cmp(&b.name),
                    ScheduleSort::Type => a.type_name.cmp(&b.type_name),
                    ScheduleSort::Width => a.width.total_cmp(&b.width),
                    ScheduleSort::Height => a.height.total_cmp(&b.height),
                    ScheduleSort::Sill => a.sill.total_cmp(&b.sill),
                    ScheduleSort::CreatedIn => a.created_order.cmp(&b.created_order),
                    _ => unreachable!("validated opening sort"),
                },
                descending,
            ),
        };
        order.then((a.instance, a.id).cmp(&(b.instance, b.id)))
    });
}

impl Row {
    fn qualified_type_id(&self) -> String {
        let local = self
            .type_id
            .map_or_else(|| "Legacy".into(), |id| id.to_string());
        match self.source_project {
            Some(project) => format!("{project}/{local}"),
            None => local,
        }
    }
    fn matches(&self, filter: &ScheduleFilter) -> bool {
        match filter {
            ScheduleFilter::CreatedIn { phase } => self.created_in == *phase,
            ScheduleFilter::DemolishedIn { phase } => self.demolished_in == *phase,
            ScheduleFilter::Text {
                field,
                operator,
                value,
            } => operator.matches(
                match field {
                    ScheduleTextField::Name => &self.name,
                    ScheduleTextField::Mark => &self.mark,
                    ScheduleTextField::Type => &self.type_name,
                    ScheduleTextField::Level => &self.level_name,
                    ScheduleTextField::Host => &self.host_name,
                    _ => unreachable!("validated opening text filter"),
                },
                value,
            ),
            ScheduleFilter::Numeric {
                field,
                operator,
                value,
            } => operator.matches(
                match field {
                    ScheduleNumericField::Width => self.width,
                    ScheduleNumericField::Height => self.height,
                    ScheduleNumericField::Sill => self.sill,
                    _ => unreachable!("validated opening number filter"),
                },
                *value,
            ),
        }
    }

    fn measurement(&self, column: ScheduleColumn) -> Option<f64> {
        match column {
            ScheduleColumn::Width => Some(self.width),
            ScheduleColumn::Height => Some(self.height),
            ScheduleColumn::Sill => Some(self.sill),
            _ => None,
        }
    }

    fn same_value(&self, other: &Self, column: ScheduleColumn) -> bool {
        match column {
            ScheduleColumn::Type => {
                grouping::same_key(self, other, os_model::ScheduleGroupField::Type)
            }
            ScheduleColumn::Level => {
                (self.source_project, self.level) == (other.source_project, other.level)
            }
            ScheduleColumn::Host => {
                (self.source_project, self.host) == (other.source_project, other.host)
            }
            ScheduleColumn::Id => (self.instance, self.id) == (other.instance, other.id),
            ScheduleColumn::Source => self.instance == other.instance,
            ScheduleColumn::CreatedIn => {
                (self.source_project, self.created_in) == (other.source_project, other.created_in)
            }
            ScheduleColumn::DemolishedIn => {
                self.demolished_in == other.demolished_in
                    && (self.demolished_in.is_none() || self.source_project == other.source_project)
            }
            ScheduleColumn::Width => self.width == other.width,
            ScheduleColumn::Height => self.height == other.height,
            ScheduleColumn::Sill => self.sill == other.sill,
            ScheduleColumn::Name => self.name == other.name,
            ScheduleColumn::Mark => self.mark == other.mark,
            _ => unreachable!("validated opening column"),
        }
    }

    fn display_cell(
        &self,
        column: ScheduleColumn,
        definition: Option<&ScheduleParams>,
        units: Units,
    ) -> String {
        units
            .measurement(definition, column, self.measurement(column))
            .unwrap_or_else(|| self.cell(column))
    }

    fn cell(&self, column: ScheduleColumn) -> String {
        match column {
            ScheduleColumn::Count => "1".into(),
            ScheduleColumn::Source => self.source.clone(),
            ScheduleColumn::Name => self.name.clone(),
            ScheduleColumn::Mark => self.mark.clone(),
            ScheduleColumn::Type => self.type_name.clone(),
            ScheduleColumn::Level => self.level_name.clone(),
            ScheduleColumn::Host => self.host_name.clone(),
            ScheduleColumn::Width => format!("{:.3}", self.width),
            ScheduleColumn::Height => format!("{:.3}", self.height),
            ScheduleColumn::Sill => format!("{:.3}", self.sill),
            ScheduleColumn::Id => self.id.to_string(),
            ScheduleColumn::CreatedIn => self.created_name.clone(),
            ScheduleColumn::DemolishedIn => self.demolished_name.clone(),
            _ => unreachable!("validated opening column"),
        }
    }
}

#[cfg(test)]
pub(super) fn paper_table(model: &Model, id: Id) -> Result<os_render::sheet::PaperTable> {
    paper_table_with_sources(model, id, None)
}

pub(super) fn paper_table_for_editor(
    editor: &Editor,
    id: Id,
) -> Result<os_render::sheet::PaperTable> {
    paper_table_with_sources(editor.document.model(), id, Some(editor))
}

fn paper_table_with_sources(
    model: &Model,
    id: Id,
    editor: Option<&Editor>,
) -> Result<os_render::sheet::PaperTable> {
    let definition = &model
        .schedules
        .get(&id)
        .ok_or_else(|| Error::Invalid("Sheet schedule is missing".into()))?
        .parameters;
    definition.validate()?;
    if definition.collapse_groups {
        return collapsed::paper(model, definition, editor);
    }
    if definition.itemize_groups {
        return instance_paper_table(model, definition, editor, true);
    }
    if !definition.group_by.is_empty() {
        let mut table = if definition.category == ScheduleCategory::RoomFinish {
            rooms::grouped_table(
                &rooms::rows_with_sources(model, definition, editor)?,
                definition,
                Units::project(model),
            )
        } else {
            grouping::table_in(
                &schedule_rows(model, Some(definition), editor)?,
                definition,
                Units::project(model),
            )
        };
        table.heading = schedule_heading(model, definition)?;
        return Ok(table);
    }
    instance_paper_table(model, definition, editor, true)
}

fn phase_context(model: &Model, definition: &ScheduleParams) -> Result<String> {
    let Some((target, filter)) = definition.phase.resolve(model)? else {
        return Ok(if definition.category == ScheduleCategory::RoomFinish {
            "Unphased".into()
        } else {
            "Legacy unphased".into()
        });
    };
    let mode = if matches!(
        definition.phase,
        SchedulePhase::PhaseAware { target: None, .. }
    ) {
        "Latest phase"
    } else {
        "Pinned phase"
    };
    Ok(format!(
        "{mode}: {} · {filter:?}",
        model.phases[&target].parameters.name
    ))
}

fn schedule_heading(model: &Model, definition: &ScheduleParams) -> Result<String> {
    if matches!(definition.phase, SchedulePhase::LegacyUnphased) {
        return Ok(definition.name.clone());
    }
    Ok(format!(
        "{} · {}",
        definition.name,
        phase_context(model, definition)?
    ))
}

#[cfg(test)]
fn instance_table(model: &Model, id: Id) -> Result<os_render::sheet::PaperTable> {
    instance_table_with_sources(model, id, None)
}

fn instance_table_with_sources(
    model: &Model,
    id: Id,
    editor: Option<&Editor>,
) -> Result<os_render::sheet::PaperTable> {
    let definition = &model
        .schedules
        .get(&id)
        .ok_or_else(|| Error::Invalid("Sheet schedule is missing".into()))?
        .parameters;
    instance_paper_table(model, definition, editor, false)
}

fn instance_column_label(category: ScheduleCategory, column: ScheduleColumn) -> &'static str {
    if category == ScheduleCategory::RoomFinish && column == ScheduleColumn::Name {
        "Name"
    } else {
        column.label()
    }
}

fn empty_instance_table(
    model: &Model,
    definition: &ScheduleParams,
    units: Units,
) -> Result<os_render::sheet::PaperTable> {
    Ok(os_render::sheet::PaperTable {
        heading: schedule_heading(model, definition)?,
        columns: definition
            .columns
            .iter()
            .map(|&column| units.heading(Some(definition), column))
            .collect(),
        column_alignments: definition
            .columns
            .iter()
            .map(|&column| definition.column_alignment(column))
            .collect(),
        rows: Vec::new(),
        spanning_rows: Default::default(),
        cell_backgrounds: Default::default(),
        footer: Vec::new(),
    })
}

fn instance_paper_table(
    model: &Model,
    definition: &ScheduleParams,
    editor: Option<&Editor>,
    on_paper: bool,
) -> Result<os_render::sheet::PaperTable> {
    use grouping::ItemizedRow;
    definition.validate()?;
    let units = if on_paper {
        Units::project(model)
    } else {
        Units::default()
    };
    let mut table = empty_instance_table(model, definition, units)?;
    let show_bands = on_paper && definition.itemize_groups;
    let show_colors = on_paper && definition.conditional_format_on_sheets;
    if definition.category == ScheduleCategory::RoomFinish {
        let rows = rooms::rows_with_sources(model, definition, editor)?;
        let lines = if show_bands {
            rooms::itemized(&rows, definition, units)
        } else if definition.itemize_groups {
            rooms::ordered_by_group(&rows, definition)
                .into_iter()
                .map(ItemizedRow::Instance)
                .collect()
        } else {
            table.footer = rooms::area_summary(&rows, definition, units);
            rows.iter().map(ItemizedRow::Instance).collect()
        };
        append_instance_lines(
            &mut table,
            lines,
            &definition.columns,
            |row, column| row.display_cell(column, definition, units),
            |row, column| {
                if show_colors {
                    conditional::color(definition, column, |filter| row.matches(model, filter))
                } else {
                    None
                }
            },
        );
    } else {
        let rows = schedule_rows(model, Some(definition), editor)?;
        let lines = if show_bands {
            grouping::itemized_openings(
                units,
                &grouping::ordered(&rows, Some(definition)),
                definition,
            )
        } else if definition.itemize_groups {
            grouping::ordered(&rows, Some(definition))
                .into_iter()
                .map(ItemizedRow::Instance)
                .collect()
        } else {
            rows.iter().map(ItemizedRow::Instance).collect()
        };
        append_instance_lines(
            &mut table,
            lines,
            &definition.columns,
            |row, column| row.display_cell(column, Some(definition), units),
            |row, column| {
                if show_colors {
                    conditional::color(definition, column, |filter| row.matches(filter))
                } else {
                    None
                }
            },
        );
    }
    Ok(table)
}

fn append_instance_lines<T>(
    table: &mut os_render::sheet::PaperTable,
    lines: Vec<grouping::ItemizedRow<'_, T>>,
    columns: &[ScheduleColumn],
    cell: impl Fn(&T, ScheduleColumn) -> String,
    color: impl Fn(&T, ScheduleColumn) -> Option<os_render::sheet::PaperColor>,
) {
    for line in lines {
        let values = match line {
            grouping::ItemizedRow::Instance(row) => columns
                .iter()
                .enumerate()
                .map(|(index, &column)| {
                    if let Some(fill) = color(row, column) {
                        table
                            .cell_backgrounds
                            .insert((table.rows.len(), index), fill);
                    }
                    cell(row, column)
                })
                .collect(),
            grouping::ItemizedRow::Band(text) => {
                table.spanning_rows.insert(table.rows.len());
                let mut values = vec![text];
                values.resize(columns.len(), String::new());
                values
            }
        };
        table.rows.push(values);
    }
}

fn floor_plan(model: &Model, level: Id) -> Option<Id> {
    model
        .views
        .values()
        .find(|view| {
            view.parameters.kind == ViewKind::Plan
                && view.parameters.level == Some(level)
                && view.parameters.plan.is_some()
        })
        .map(|view| view.id())
}

fn opening_floor_plans(model: &Model, level: Id) -> impl Iterator<Item = Id> + '_ {
    model
        .views
        .values()
        .filter(move |view| {
            view.parameters.level == Some(level) && model.is_native_floor_plan(view.id())
        })
        .map(|view| view.id())
}

fn numeric_field(column: ScheduleColumn) -> Option<ScheduleNumericField> {
    match column {
        ScheduleColumn::Width => Some(ScheduleNumericField::Width),
        ScheduleColumn::Height => Some(ScheduleNumericField::Height),
        ScheduleColumn::Sill => Some(ScheduleNumericField::Sill),
        _ => None,
    }
}

fn editable_cell(category: ScheduleCategory, kind: OpeningKind, column: ScheduleColumn) -> bool {
    match category {
        ScheduleCategory::Door => {
            kind == OpeningKind::Door
                && matches!(column, ScheduleColumn::Width | ScheduleColumn::Height)
        }
        ScheduleCategory::Window => {
            kind == OpeningKind::Window
                && matches!(
                    column,
                    ScheduleColumn::Width | ScheduleColumn::Height | ScheduleColumn::Sill
                )
        }
        ScheduleCategory::All | ScheduleCategory::RoomFinish => false,
    }
}

impl DesktopApp {
    fn begin_schedule_name(&mut self, id: Id) {
        self.begin_schedule_text(id, TextKind::Name);
    }

    fn begin_schedule_text(&mut self, id: Id, kind: TextKind) {
        let model = self.editor.document.model();
        self.opening_schedule.text_draft = model.openings.get(&id).map(|opening| TextDraft {
            id,
            kind,
            schedule: self.opening_schedule.selected,
            focus: true,
            session: self.editor.document.session_id(),
            revision: self.editor.document.revision(),
            value: match kind {
                TextKind::Name => opening.parameters.name.clone(),
                TextKind::Mark => model.opening_mark(id).unwrap_or_default().to_owned(),
            },
            error: None,
        });
    }

    fn apply_schedule_text(&mut self) {
        let Some(mut draft) = self.opening_schedule.text_draft.take() else {
            return;
        };
        if !draft.current(self) {
            self.report(
                Err(Error::Invalid(
                    "Schedule text edit cancelled: document or schedule changed.".into(),
                )),
                "",
            );
            return;
        }
        let model = self.editor.document.model();
        let (label, command) = match draft.kind {
            TextKind::Name => {
                let mut parameters = model.openings[&draft.id].parameters.clone();
                parameters.name.clone_from(&draft.value);
                (
                    "Rename opening",
                    os_document::Command::UpdateOpening {
                        id: draft.id,
                        parameters,
                    },
                )
            }
            TextKind::Mark => {
                let mark = (!draft.value.is_empty()).then_some(draft.value.as_str());
                if model.opening_mark(draft.id) == mark {
                    return;
                }
                (
                    "Set opening mark",
                    os_document::Command::SetOpeningMark {
                        id: draft.id,
                        mark: mark.map(str::to_owned),
                    },
                )
            }
        };
        match self.editor.command(label, command) {
            Ok(()) => match draft.kind {
                TextKind::Name => self.report(Ok(()), "Opening name updated."),
                TextKind::Mark => {
                    if self.selected == Some(draft.id) {
                        self.opening_mark_draft = draft.value;
                    }
                    self.report(Ok(()), "Opening mark updated.");
                }
            },
            Err(error) => {
                draft.error = Some(error.to_string());
                self.opening_schedule.text_draft = Some(draft);
            }
        }
    }

    pub(super) fn begin_schedule_cell(
        &mut self,
        schedule: Id,
        id: Id,
        field: ScheduleNumericField,
    ) {
        let Some(definition) = self
            .editor
            .document
            .model()
            .schedules
            .get(&schedule)
            .map(|s| s.parameters.clone())
        else {
            return;
        };
        let Some(opening) = self.editor.document.model().openings.get(&id) else {
            return;
        };
        let Ok(resolved) = self
            .editor
            .document
            .model()
            .resolve_opening(&opening.parameters)
        else {
            return;
        };
        let column = match field {
            ScheduleNumericField::Width => ScheduleColumn::Width,
            ScheduleNumericField::Height => ScheduleColumn::Height,
            ScheduleNumericField::Sill => ScheduleColumn::Sill,
            _ => return,
        };
        if !editable_cell(definition.category, resolved.kind, column) {
            return;
        }
        let value = match field {
            ScheduleNumericField::Width => resolved.width,
            ScheduleNumericField::Height => resolved.height,
            ScheduleNumericField::Sill => resolved.sill,
            _ => return,
        };
        self.opening_schedule.draft = Some(NumericDraft {
            id,
            session: self.editor.document.session_id(),
            revision: self.editor.document.revision(),
            schedule,
            schedule_params: definition,
            kind: resolved.kind,
            field,
            value: value.to_string(),
            effective: value,
            inherit: false,
            typed: matches!(
                opening.parameters.definition,
                OpeningDefinition::Typed { .. }
            ),
            error: None,
        });
    }

    pub(super) fn apply_schedule_cell(&mut self) {
        let Some(mut draft) = self.opening_schedule.draft.take() else {
            return;
        };
        if !draft.current(self) {
            self.report(
                Err(Error::Invalid(
                    "Schedule edit cancelled: document, opening or schedule changed.".into(),
                )),
                "",
            );
            return;
        }
        let result = draft
            .editable(self.editor.document.model())
            .and_then(|parameters| {
                self.editor.command(
                    "Edit scheduled opening dimension",
                    os_document::Command::UpdateOpening {
                        id: draft.id,
                        parameters,
                    },
                )
            });
        match result {
            Ok(()) => self.report(Ok(()), "Opening dimension updated."),
            Err(error) => {
                draft.error = Some(error.to_string());
                self.opening_schedule.draft = Some(draft);
            }
        }
    }

    pub(crate) fn open_browser_schedule(&mut self, id: Id) {
        if !self.editor.document.model().schedules.contains_key(&id) {
            return;
        }
        let state = &mut self.opening_schedule;
        if state.open
            && state.selected != Some(id)
            && (state.draft.is_some()
                || state.text_draft.is_some()
                || state.definition_draft.is_some()
                || state.csv_export.is_some())
        {
            self.report(
                Err(Error::Invalid(
                    "Finish editing the current schedule first.".into(),
                )),
                "",
            );
            return;
        }
        state.session = Some(self.editor.document.session_id());
        state.selected = Some(id);
        state.open = true;
    }

    pub(crate) fn select_schedule_opening(&mut self, id: Id) {
        self.locate_opening(id);
    }

    /// Select and center a visible symbol. If it is missing in every native
    /// floor plan, return the preferred plan for an optional visibility review.
    pub(crate) fn locate_opening(&mut self, id: Id) -> Option<Id> {
        let level = self
            .editor
            .document
            .model()
            .openings
            .get(&id)
            .and_then(|opening| {
                self.editor
                    .document
                    .model()
                    .walls
                    .get(&opening.parameters.host)
            })
            .map(|wall| wall.parameters.level);
        let Some(level) = level else {
            self.report(
                Err(Error::Invalid("Opening is no longer available".into())),
                "",
            );
            return None;
        };
        let active = self.plans.active;
        let mut plans: Vec<_> = opening_floor_plans(self.editor.document.model(), level).collect();
        plans.sort_by_key(|view| (Some(*view) != active, *view));
        let fallback = plans.first().copied();
        let mut drawing_error = None;
        for view in plans {
            match self.focus_visible_opening(view, id) {
                Ok(true) => {
                    self.select(Some(id));
                    self.report(Ok(()), "Opening centered in its floor plan.");
                    return None;
                }
                Ok(false) => {}
                Err(error) => {
                    drawing_error.get_or_insert(error);
                }
            }
        }
        self.select(Some(id));
        if let Some(error) = drawing_error {
            self.report(
                Err(Error::Invalid(format!(
                    "Could not locate the opening: {error}"
                ))),
                "",
            );
            return None;
        }
        self.report(
            Ok(()),
            if fallback.is_some() {
                "No floor plan on its level shows this opening."
            } else {
                "Opening selected. Create a floor plan on its level to navigate to it."
            },
        );
        fallback
    }

    pub(super) fn opening_schedule_window(&mut self, ctx: &egui::Context) {
        self.refresh_schedule_definition(ctx);
        if self
            .opening_schedule
            .text_draft
            .as_ref()
            .is_some_and(|draft| !draft.current(self))
        {
            self.opening_schedule.text_draft = None;
            self.report(
                Err(Error::Invalid(
                    "Schedule text edit cancelled: document or schedule changed.".into(),
                )),
                "",
            );
        }
        if self
            .opening_schedule
            .draft
            .as_ref()
            .is_some_and(|draft| !draft.current(self))
        {
            self.opening_schedule.draft = None;
            self.opening_schedule.text_draft = None;
            self.report(
                Err(Error::Invalid(
                    "Schedule edit cancelled: document, opening or schedule changed.".into(),
                )),
                "",
            );
        }
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) || !self.opening_schedule.open {
            self.opening_schedule.draft = None;
            self.opening_schedule.text_draft = None;
        }
        if !self.opening_schedule.open {
            self.opening_schedule.csv_export = None;
            return;
        }
        let mut open = true;
        let mut clicked = None;
        let mut selected_group = None;
        let mut edit_window = None;
        let mut edit_text = None;
        let mut edit_cell = None;
        let mut apply_text = false;
        let mut apply_cell = false;
        let mut cancel = false;
        egui::Window::new("Schedules")
            .open(&mut open)
            .default_size(egui::vec2(820.0, 360.0))
            .show(ctx, |ui| {
                let selected_schedule = self.opening_schedule.selected;
                self.schedule_definition_controls(ui);
                if self.opening_schedule.selected != selected_schedule {
                    self.opening_schedule.text_draft = None;
                }
                self.schedule_csv_action(ui);
                let definition = self.opening_schedule.selected.and_then(|id| self.editor.document.model().schedules.get(&id)).map(|s| s.parameters.clone());
                if let Some(definition) = definition.as_ref().filter(|definition| {
                    matches!(definition.phase, SchedulePhase::PhaseAware { .. })
                }) {
                    match phase_context(self.editor.document.model(), definition) {
                        Ok(context) => { ui.label(context); }
                        Err(error) => { ui.colored_label(crate::theme::ERROR, error.to_string()); }
                    }
                }
                let columns = definition.as_ref().map(|d| d.columns.clone()).unwrap_or_else(|| ScheduleColumn::ALL.to_vec());
                if let Some(definition) = definition.as_ref().filter(|d| d.category == ScheduleCategory::RoomFinish) {
                    self.room_schedule_rows(ui, definition);
                    return;
                }
                ui.label("Dimensions in metres • Click a row to select • Click a mark or editable dimension to edit");
                if let Some(ids) = mark_review::show(ui, self.editor.document.model()) {
                    selected_group = Some(ids);
                }
                if let Some(id) = self.selected.filter(|id| self.editor.document.model().openings.get(id)
                    .and_then(|o| self.editor.document.model().resolve_opening(&o.parameters).ok())
                    .is_some_and(|o| o.kind == OpeningKind::Window))
                    && ui.add_enabled(self.opening_schedule.draft.is_none(), egui::Button::new("Edit window properties")).clicked() {
                    edit_window = Some(id);
                }
                if let Some(draft) = &mut self.opening_schedule.draft {
                    ui.label(format!("Edit {:?} (m) · effective {}", draft.field, self.editor.document.model().project.length_display().length(draft.effective))).on_hover_text(crate::length_input::HELP);
                    if let Some(error) = &draft.error { ui.colored_label(crate::theme::ERROR, error); }
                    if draft.typed {
                        ui.checkbox(&mut draft.inherit, "Inherit type value / reset override");
                    }
                    ui.horizontal(|ui| {
                        apply_cell = ui.button("Apply").clicked();
                        cancel = ui.button("Cancel").clicked();
                    });
                    ui.separator();
                }
                if let Some(draft) = &mut self.opening_schedule.text_draft {
                    let (title, apply_label, cancel_label) = match draft.kind {
                        TextKind::Name => ("Edit instance name", "Apply name", "Cancel name"),
                        TextKind::Mark => ("Edit instance mark", "Apply mark", "Cancel mark"),
                    };
                    ui.label(format!("{title} · {}", draft.id));
                    let field = ui.add(egui::TextEdit::singleline(&mut draft.value)
                        .id(egui::Id::new("opening_schedule_text_value")));
                    if std::mem::take(&mut draft.focus) {
                        field.request_focus();
                    }
                    if let Some(error) = &draft.error { ui.colored_label(crate::theme::ERROR, error); }
                    ui.horizontal(|ui| {
                        apply_text = ui.button(apply_label).clicked();
                        cancel |= ui.button(cancel_label).clicked();
                    });
                    ui.separator();
                }
                let units=Units::project(self.editor.document.model());
                match schedule_rows(self.editor.document.model(), definition.as_ref(), Some(&self.editor)) {
                    Err(error) => { ui.colored_label(crate::theme::ERROR, error.to_string()); }
                    Ok(rows) => {
                        if let Some(row) = rows.iter().find(|row| row.instance.is_none() && Some(row.id) == self.selected)
                            && opening_floor_plans(self.editor.document.model(), row.level).next().is_none()
                        {
                            ui.label("Opening selected. Create a floor plan on its level to navigate to it.");
                        }
                        egui::ScrollArea::both().show(ui, |ui| {
                            if let Some(definition) = definition.as_ref().filter(|d| d.collapse_groups) {
                                if rows.is_empty() {
                                    ui.label("No matching openings.");
                                }
                                let sorted = grouping::ordered(&rows, Some(definition));
                                if let Some(ids) = collapsed::show(ui, units,definition, collapsed::openings_in(&sorted, definition,units), select_quantity_row, Row::matches, Row::measurement) {
                                    selected_group = Some(ids);
                                }
                                return;
                            }
                            let groups = if definition.is_some() { vec![(None, "Openings")] } else { vec![(Some(OpeningKind::Door), "Doors"), (Some(OpeningKind::Window), "Windows")] };
                            for (kind, title) in groups {
                                ui.heading(title);
                                if !rows.iter().any(|row| kind.is_none_or(|kind| row.kind == kind)) {
                                    ui.label("No openings of this kind.");
                                }
                                egui::Grid::new(("opening_schedule", title)).striped(true).show(ui, |ui| {
                                    ui.strong("Action");
                                    for &column in &columns {
                                        display::cell(ui, definition.as_ref(), column, |ui| {
                                            ui.strong(units.heading(definition.as_ref(), column));
                                        });
                                    }
                                    ui.end_row();
                                    let sorted = grouping::ordered(&rows, definition.as_ref());
                                    let lines = if let Some(definition) = definition.as_ref().filter(|d| d.itemize_groups) {
                                        grouping::itemized_openings(units,&sorted, definition)
                                    } else {
                                        sorted.into_iter()
                                            .filter(|row| kind.is_none_or(|kind| row.kind == kind))
                                            .map(grouping::ItemizedRow::Instance)
                                            .collect()
                                    };
                                    for line in lines {
                                        let row = match line {
                                            grouping::ItemizedRow::Instance(row) => row,
                                            grouping::ItemizedRow::Band(text) => {
                                                grouping::draw_band(ui, &text, columns.len() + 1);
                                                continue;
                                            }
                                        };
                                        ui.push_id((row.instance, row.id), |ui| {
                                            if row.instance.is_some() {
                                                ui.label("Read-only").on_hover_text(&row.source);
                                                for &column in &columns {
                                                    let fill = definition.as_ref().and_then(|d| conditional::color(d, column, |filter| row.matches(filter)));
                                                    display::highlighted_cell(ui, definition.as_ref(), column, fill, |ui| {
                                                        ui.label(row.display_cell(column, definition.as_ref(),units));
                                                    });
                                                }
                                                ui.end_row();
                                                return;
                                            }
                                            let can_edit = self.opening_schedule.text_draft.is_none() && self.opening_schedule.draft.is_none();
                                            ui.horizontal(|ui| {
                                                if ui.add_enabled(can_edit, egui::Button::new("Edit name")).clicked() {
                                                    edit_text = Some((row.id, TextKind::Name));
                                                }
                                                if !columns.contains(&ScheduleColumn::Mark)
                                                    && ui.add_enabled(can_edit, egui::Button::new("Edit mark")).clicked() {
                                                    edit_text = Some((row.id, TextKind::Mark));
                                                }
                                            });
                                            for &column in &columns {
                                                let fill = definition.as_ref().and_then(|d| conditional::color(d, column, |filter| row.matches(filter)));
                                                display::highlighted_cell(ui, definition.as_ref(), column, fill, |ui| {
                                                if column == ScheduleColumn::Mark {
                                                    let label = if row.mark.is_empty() { "Set mark…" } else { row.mark.as_str() };
                                                    if ui.add_enabled(can_edit, egui::Button::new(label)).clicked() {
                                                        edit_text = Some((row.id, TextKind::Mark));
                                                    }
                                                    return;
                                                }
                                                let field = numeric_field(column);
                                                let editable = definition.as_ref().is_some_and(|d| field.is_some_and(|_| editable_cell(d.category, row.kind, column)));
                                                if editable && self.opening_schedule.draft.is_none() {
                                                    if ui.add_enabled(can_edit, egui::Button::new(row.display_cell(column, definition.as_ref(),units))).clicked() {
                                                        edit_cell = Some((self.opening_schedule.selected.unwrap(), row.id, field.unwrap()));
                                                    }
                                                } else if self.opening_schedule.draft.as_ref().is_some_and(|d| d.id == row.id && Some(d.field) == field) {
                                                    let draft = self.opening_schedule.draft.as_mut().unwrap();
                                                    let response = ui.add(egui::TextEdit::singleline(&mut draft.value).desired_width(78.0));
                                                    apply_cell |= response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                                } else if ui.selectable_label(self.selected == Some(row.id), row.display_cell(column, definition.as_ref(),units)).clicked() {
                                                    clicked = Some(row.id);
                                                }
                                                });
                                            }
                                            ui.end_row();
                                        });
                                    }
                                });
                                ui.separator();
                            }
                            if let Some(definition) = definition.as_ref().filter(|d| !d.group_by.is_empty()) {
                                ui.heading("Grouped quantity summary");
                                let keys = &definition.group_by;
                                let sorted = grouping::ordered(&rows, Some(definition));
                                egui::Grid::new("opening_group_summary").striped(true).show(ui, |ui| {
                                    ui.strong("Action");
                                    for column in grouping::summary_columns(keys) { ui.strong(column); }
                                    ui.end_row();
                                    for row in grouping::summary_rows_in(units,&sorted, definition) {
                                        if let Some(members) = row.members {
                                            if let Some(ids) = select_quantity_row(ui, members) {
                                                selected_group = Some(ids);
                                            }
                                        } else {
                                            ui.label("");
                                        }
                                        for cell in row.cells { ui.label(cell); }
                                        ui.end_row();
                                    }
                                });
                            } else if definition.is_some() {
                                ui.heading("Quantity summary");
                                ui.label(units.title("Filtered counts by kind, type ID and exact effective dimensions (m)"));
                                egui::Grid::new("opening_quantity_summary").striped(true).show(ui, |ui| {
                                    ui.strong("Action");
                                    for column in QUANTITY_COLUMNS { ui.strong(units.title(column)); }
                                    ui.end_row();
                                    let labels=display::QuantityLabels::new(units,&rows);
                                    for group in quantities(&rows) {
                                        if let Some(ids) = select_quantity_row(ui, &group.members) {
                                            selected_group = Some(ids);
                                        }
                                        for cell in group.cells_in(&labels) { ui.label(cell); }
                                        ui.end_row();
                                    }
                                });
                            }
                        });
                    }
                }
            });
        self.opening_schedule.open = open;
        if cancel || !open {
            self.opening_schedule.draft = None;
            self.opening_schedule.text_draft = None;
            if !open {
                self.opening_schedule.definition_draft = None;
            }
        } else if apply_cell {
            self.apply_schedule_cell();
        }
        if apply_text {
            self.apply_schedule_text();
        }
        if let Some((id, kind)) = edit_text {
            match kind {
                TextKind::Name => self.begin_schedule_name(id),
                TextKind::Mark => self.begin_schedule_text(id, kind),
            }
        }
        if let Some((schedule, id, field)) = edit_cell {
            self.begin_schedule_cell(schedule, id, field);
        }
        if let Some(id) = clicked {
            self.select_schedule_opening(id);
        }
        if let Some(ids) = selected_group {
            self.select_schedule_instances(ids);
        }
        if let Some(id) = edit_window {
            self.select_schedule_opening(id);
            self.begin_opening(None);
        }
        self.schedule_csv_window(ctx);
    }
}
