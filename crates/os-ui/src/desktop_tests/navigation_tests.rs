//! Native UI input through the docked browser and tab strip.
use super::*;
use egui::{Key, Modifiers};
use os_model::{
    Opening, OpeningDefinition, OpeningKind, Schedule, ScheduleCategory, ScheduleParams,
};

const PROFILES: [(egui::Vec2, f32); 2] = [
    (egui::vec2(1280., 800.), 1.),
    (egui::vec2(1000., 650.), 1.5),
];

fn key(h: &mut Harness, key: Key, modifiers: Modifiers) {
    h.frame(vec![egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }]);
    h.frame(vec![egui::Event::Key {
        key,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers,
    }]);
}
fn search(h: &mut Harness, text: &str) {
    key(h, Key::F, Modifiers::COMMAND);
    assert!(
        h.ctx
            .memory(|m| m.has_focus(egui::Id::new("project_browser_search")))
    );
    h.frame(vec![egui::Event::Text(text.into())]);
    h.frame(vec![]);
}
fn enter(h: &mut Harness) {
    key(h, Key::Enter, Modifiers::NONE);
}
fn clear(h: &mut Harness) {
    let response = h
        .ctx
        .read_response(egui::Id::new("project_browser_search"))
        .unwrap();
    h.click_at(response.rect.center());
    key(h, Key::Escape, Modifiers::NONE);
    assert!(h.visible_text_rect("Search…").is_some());
}
fn fixture(size: egui::Vec2, scale: f32) -> (Harness, Id, Id, Id) {
    let (mut h, plan, door) = super::opening_tag_tests::setup(size, scale);
    let mut p = h.app.editor.document.model().openings[&door]
        .parameters
        .clone();
    p.name = "Studio light".into();
    p.offset = 2.6;
    p.definition = OpeningDefinition::Legacy {
        kind: OpeningKind::Window,
        width: 0.9,
        height: 1.2,
        sill: 0.8,
    };
    let window = Opening::new("core.opening", p);
    let id = window.id();
    h.app
        .editor
        .commands(
            "Marks",
            vec![
                Command::AddOpening(window),
                Command::SetOpeningMark {
                    id: door,
                    mark: Some("D03".into()),
                },
                Command::SetOpeningMark {
                    id,
                    mark: Some("W02".into()),
                },
            ],
        )
        .unwrap();
    h.settle_plan();
    h.frame(vec![]);
    (h, plan, door, id)
}

#[test]
fn browser_search_locates_marks_and_filters_without_editing() {
    for (size, dpi) in PROFILES {
        let (mut h, plan, door, window) = fixture(size, dpi);
        let model = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        h.click("3D");
        search(&mut h, "d03");
        assert!(h.visible_text_rect("All · 1 result").is_some());
        enter(&mut h);
        h.settle_plan();
        assert_eq!(
            (h.app.plans.active, h.app.selected),
            (Some(plan), Some(door))
        );
        assert!(h.app.status.contains("centered"));
        let door_x = h.plan_point(plan, Point2::new(1.45, 0.)).x;
        search(&mut h, "boundary w02");
        enter(&mut h);
        h.settle_plan();
        assert_eq!(h.app.selected, Some(window));
        assert!((h.plan_point(plan, Point2::new(3.05, 0.)).x - door_x).abs() < 1.);
        clear(&mut h);
        h.click("Filter");
        h.frame(vec![]);
        assert!(h.visible_text_rect("Doors").is_some());
        h.click("Doors");
        assert!(h.visible_text_rect("Doors · 1 result").is_some());
        search(&mut h, "W02");
        assert!(h.visible_text_rect("Doors · No matches").is_some());
        enter(&mut h);
        assert_eq!(h.app.selected, Some(window));
        clear(&mut h);
        search(&mut h, "Boundary");
        enter(&mut h);
        assert!(model.walls.contains_key(&h.app.selected.unwrap()));
        search(&mut h, "bound");
        key(&mut h, Key::ArrowDown, Modifiers::NONE);
        enter(&mut h);
        assert_eq!(h.app.selected, Some(window));
        assert_eq!(h.app.editor.document.model(), &model);
        assert_eq!(h.app.editor.document.history_stats(), history);
    }
}

#[test]
fn view_tabs_switch_close_and_restore_plan_camera_and_split_selection() {
    for (size, dpi) in PROFILES {
        let (mut h, plan, door, _) = fixture(size, dpi);
        let upper = h
            .app
            .editor
            .create_floor_plan("Gallery", h.app.active_level)
            .unwrap();
        h.settle_plan();
        h.app.select(Some(door));
        h.frame(vec![]);
        h.click("Split 2D / 3D");
        h.click("Fit plan");
        h.settle_plan();
        let before = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        let projected = h.plan_point(plan, Point2::new(0., 0.));
        h.click_browser("Gallery");
        h.settle_plan();
        assert_eq!(h.app.plans.active, Some(upper));
        assert!(h.visible_text_rect("Tabs (3)").is_some());
        key(&mut h, Key::Tab, Modifiers::COMMAND | Modifiers::SHIFT);
        h.settle_plan();
        assert_eq!(h.app.plans.active, Some(plan));
        assert_eq!(h.app.selected, Some(door));
        assert!(h.app.plans.split);
        assert_eq!(h.plan_point(plan, Point2::new(0., 0.)), projected);
        key(&mut h, Key::Tab, Modifiers::COMMAND);
        assert_eq!(h.app.plans.active, Some(upper));
        h.click("Plan · Tag plan");
        h.settle_plan();
        assert_eq!(h.app.plans.active, Some(plan));
        key(&mut h, Key::W, Modifiers::COMMAND);
        assert_eq!(h.app.plans.active, Some(upper));
        assert!(h.visible_text_rect("Tabs (2)").is_some());
        h.click("Tabs (2)");
        h.frame(vec![]);
        h.click("Close other tabs");
        assert!(h.visible_text_rect("Tabs (1)").is_some());
        key(&mut h, Key::W, Modifiers::COMMAND);
        assert_eq!(h.app.plans.active, Some(upper));
        h.click_browser("Tag plan");
        h.settle_plan();
        assert!(h.visible_text_rect("Tabs (2)").is_some());
        assert_eq!(h.app.editor.document.model(), &before);
        assert_eq!(h.app.editor.document.history_stats(), history);
    }
}

#[test]
fn browser_search_tracks_rename_undo_delete_and_replacement() {
    let (mut h, plan, door, _) = fixture(PROFILES[0].0, 1.);
    search(&mut h, "d03");
    h.app
        .editor
        .command(
            "New mark",
            Command::SetOpeningMark {
                id: door,
                mark: Some("D15".into()),
            },
        )
        .unwrap();
    h.frame(vec![]);
    assert!(h.visible_text_rect("All · No matches").is_some());
    h.app.history(false);
    h.frame(vec![]);
    assert!(h.visible_text_rect("All · 1 result").is_some());
    clear(&mut h);
    let mut parameters = h.app.editor.document.model().views[&plan]
        .parameters
        .clone();
    parameters.name = "Renamed lobby".into();
    h.app
        .editor
        .command(
            "Rename",
            Command::UpdateView {
                id: plan,
                parameters,
            },
        )
        .unwrap();
    h.frame(vec![]);
    assert!(h.visible_text_rect("Plan · Renamed lobby").is_some());
    assert!(h.visible_text_rect("Tabs (2)").is_some());
    h.app.editor.document.delete_plan(plan).unwrap();
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(h.visible_text_rect("Plan · Renamed lobby").is_none());
    assert!(h.visible_text_rect("Tabs (1)").is_some());
    search(&mut h, "d03");
    h.app.editor = Editor::new().unwrap();
    h.app.refresh_document();
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(h.visible_text_rect("Search…").is_some());
    assert!(h.visible_text_rect("All · 1 result").is_none());
    assert!(h.visible_text_rect("Tabs (1)").is_some());
}

#[test]
fn browser_search_sheet_source_and_schedule_have_distinct_destinations() {
    for (size, dpi) in PROFILES {
        let (mut h, plan, _, _) = fixture(size, dpi);
        let schedule = Schedule::new(
            "core.schedule",
            ScheduleParams::new("Door hardware", ScheduleCategory::Door),
        );
        let schedule_id = schedule.id();
        h.app
            .editor
            .command("Schedule", Command::AddSchedule(schedule))
            .unwrap();
        h.settle_plan();
        h.app.create_sheet_from_active_view();
        h.frame(vec![]);
        h.frame(vec![]);
        let sheet = h.app.plans.active_sheet.unwrap();
        let number = h.app.editor.document.model().sheets[&sheet]
            .parameters
            .number
            .clone();
        let history = h.app.editor.document.history_stats();
        h.click("Plan · Tag plan");
        h.settle_plan();
        assert_eq!(h.app.plans.active_sheet, None);
        assert_eq!(h.app.plans.active, Some(plan));
        search(&mut h, &number);
        assert!(h.visible_text_rect("All · 2 results").is_some());
        enter(&mut h);
        assert_eq!(h.app.plans.active_sheet, Some(sheet));
        search(&mut h, "door hardware");
        enter(&mut h);
        assert!(h.app.opening_schedule.open);
        assert_eq!(h.app.opening_schedule.selected, Some(schedule_id));
        assert_eq!(h.app.editor.document.history_stats(), history);
    }
}

#[test]
fn view_tabs_protect_sheet_drafts_and_keep_overflow_accessible() {
    let (mut h, plan, _, _) = fixture(PROFILES[1].0, 1.5);
    for index in 1..=7 {
        let id = h
            .app
            .editor
            .create_floor_plan(&format!("Study {index}"), h.app.active_level)
            .unwrap();
        h.app.focus_plan(Some(id));
        h.frame(vec![]);
    }
    h.settle_plan();
    assert!(h.visible_text_rect("Plan · Study 7").is_some());
    h.click("Tabs (9)");
    h.frame(vec![]);
    h.click("Plan · Tag plan");
    h.settle_plan();
    assert_eq!(h.app.plans.active, Some(plan));
    h.app.create_sheet_from_active_view();
    h.frame(vec![]);
    h.frame(vec![]);
    let id = h.app.plans.active_sheet.unwrap();
    let history = h.app.editor.document.history_stats();
    let label = h.text_rect("Sheet number");
    h.click_at(label.right_center() + egui::vec2(22., 0.));
    h.replace_focused("A688");
    h.frame(vec![]);
    h.click("3D");
    assert_eq!(h.app.plans.active_sheet, Some(id));
    assert!(h.app.status.contains("sheet layout"));
    key(&mut h, Key::W, Modifiers::COMMAND);
    assert_eq!(h.app.plans.active_sheet, Some(id));
    assert!(h.visible_text_rect("A688").is_some());
    h.click("Reset layout draft");
    h.frame(vec![]);
    h.click("3D");
    assert_eq!(h.app.plans.active_sheet, None);
    assert_eq!(h.app.editor.document.history_stats(), history);
}

#[test]
fn browser_search_respects_hidden_openings_and_rejects_stale_enter() {
    let (mut h, plan, door, window) = fixture(PROFILES[0].0, 1.);
    let alt = h
        .app
        .editor
        .create_floor_plan("Visible copy", h.app.active_level)
        .unwrap();
    h.app
        .editor
        .command(
            "Hide door",
            Command::SetPlanHiddenOpenings {
                view: plan,
                hidden: [door].into(),
            },
        )
        .unwrap();
    h.settle_plan();
    let history = h.app.editor.document.history_stats();
    search(&mut h, "D03");
    enter(&mut h);
    h.settle_plan();
    assert_eq!(
        (h.app.plans.active, h.app.selected),
        (Some(alt), Some(door))
    );
    assert_eq!(h.app.editor.document.history_stats(), history);
    assert!(h.app.editor.document.model().plan_hidden_openings[&plan].contains(&door));
    search(&mut h, "W02");
    h.app
        .editor
        .command(
            "Rename opening",
            Command::SetOpeningMark {
                id: window,
                mark: Some("W020".into()),
            },
        )
        .unwrap();
    enter(&mut h);
    assert_eq!(h.app.selected, Some(door));
    enter(&mut h);
    assert_eq!(h.app.selected, Some(window));
}

#[test]
fn browser_search_explains_the_requested_hidden_symbol_from_3d() {
    for (size, dpi) in PROFILES {
        let (mut h, plan, door, window) = fixture(size, dpi);
        h.app
            .editor
            .command(
                "Hide both",
                Command::SetPlanHiddenOpenings {
                    view: plan,
                    hidden: [door, window].into(),
                },
            )
            .unwrap();
        h.settle_plan();
        let model = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        h.click("3D");
        search(&mut h, "W02");
        enter(&mut h);
        h.settle_plan();
        for _ in 0..4 {
            h.frame(vec![]);
        }
        assert_eq!(h.app.plans.active, Some(plan));
        assert!(h.visible_text_rect("Door and window visibility").is_some());
        assert!(h.visible_text_rect(&window.to_string()).is_some());
        assert!(h.visible_text_rect(&door.to_string()).is_none());
        h.click("Inspect in 3D");
        h.frame(vec![]);
        assert!(h.app.plans.split);
        assert!(
            h.app
                .viewport_cache
                .as_ref()
                .unwrap()
                .contains_rendered_entity(window)
        );
        assert_eq!(h.app.editor.document.model(), &model);
        assert_eq!(h.app.editor.document.history_stats(), history);
    }
}

#[test]
fn browser_search_keeps_selected_opening_tag_clear_of_flip_controls() {
    use os_model::{OpeningTag, OpeningTagLabelPreset, OpeningTagParams};
    for (size, dpi) in PROFILES {
        let (mut h, view, door, _) = fixture(size, dpi);
        h.click("Room");
        // The caption at the seed would overlap the relocated buttons.
        h.click_at(h.plan_point(view, Point2::new(1.55, 58. / 65.)));
        key(&mut h, Key::Escape, Modifiers::NONE);
        h.settle_plan();
        assert_eq!(h.app.editor.document.model().rooms.len(), 1);
        let tag = OpeningTag::new(
            "core.opening_tag",
            OpeningTagParams {
                opening: door,
                view,
                label_preset: OpeningTagLabelPreset::Mark,
                // Place the badge over the normal hinge position at default zoom.
                position: Point2::new(1.45 - 32. / 65., 30. / 65.),
            },
        );
        let tag_id = tag.id();
        h.app
            .editor
            .command("Mark", Command::AddOpeningTag(tag))
            .unwrap();
        h.settle_plan();
        let model = h.app.editor.document.model().clone();
        let history = h.app.editor.document.history_stats();
        search(&mut h, "d03");
        enter(&mut h);
        h.settle_plan();
        assert_eq!(h.app.selected, Some(door));
        let badge = h.plan_point(view, model.opening_tags[&tag_id].parameters.position);
        let anchor = h.plan_point(view, Point2::new(1.45, 0.));
        assert!(badge.distance(anchor - egui::vec2(32., 30.)) < 1.);
        let caption = h
            .output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if t.pos.x > 320. && t.galley.job.text.contains("m²") => {
                    Some(egui::Rect::from_min_size(t.pos, t.galley.size()))
                }
                _ => None,
            })
            .expect("automatic room caption");
        for text in ["Hinge", "Swing"] {
            let button = h.visible_text_rect(text).unwrap().center();
            assert!(
                !caption.intersects(egui::Rect::from_center_size(button, egui::vec2(58., 24.)))
            );
            assert!(
                !egui::Rect::from_center_size(button, egui::vec2(58., 24.))
                    .intersects(egui::Rect::from_center_size(badge, egui::vec2(48., 24.)))
            );
        }
        h.click_at(badge);
        assert_eq!(h.app.selected, Some(tag_id));
        assert_eq!(h.app.editor.document.model(), &model);
        assert_eq!(h.app.editor.document.history_stats(), history);
        search(&mut h, "d03");
        enter(&mut h);
        h.settle_plan();
        h.click("Hinge");
        h.settle_plan();
        assert_ne!(
            h.app.editor.document.model().openings[&door]
                .parameters
                .hinge,
            model.openings[&door].parameters.hinge
        );
        h.app.history(false);
        assert_eq!(h.app.editor.document.model(), &model);
    }
}

#[test]
fn saved_workspace_reopens_split_cameras_tabs_and_preserves_osb() {
    for (size, dpi) in PROFILES {
        let (mut h, plan, _, _) = fixture(size, dpi);
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("Studio.osb");
        h.app.editor.save(&path).unwrap();
        h.app.opened_path = Some(path.clone());
        let before = std::fs::read(&path).unwrap();
        h.click("Split 2D / 3D");
        h.click("Fit plan");
        h.frame(vec![]);
        h.app.camera.yaw = 0.79;
        h.app.camera.pitch = 0.42;
        h.app.camera.pixels_per_metre = 88.;
        h.app.fit_requested = false;
        h.frame(vec![]);
        let camera = h.app.camera;
        let origin = h.plan_point(plan, Point2::new(1., 0.));
        let history = h.app.editor.document.history_stats();
        h.click("Tabs (2)");
        h.frame(vec![]);
        h.click("Saved workspaces…");
        h.frame(vec![]);
        h.click("Workspace name");
        h.frame(vec![egui::Event::Text("Entry review".into())]);
        h.click("Save workspace");
        h.frame(vec![]);
        assert!(
            h.visible_text_rect("Entry review").is_some(),
            "{}",
            h.app.status
        );
        h.click("Close");
        assert_eq!(h.app.editor.document.history_stats(), history);
        assert_eq!(std::fs::read(&path).unwrap(), before);

        let mut h = Harness::at_size(size, dpi);
        h.app.open_path(&path).unwrap();
        for _ in 0..5 {
            h.frame(vec![]);
        }
        let history = h.app.editor.document.history_stats();
        h.click("Tabs (1)");
        h.frame(vec![]);
        h.click("Saved workspaces…");
        h.frame(vec![]);
        h.click("Entry review");
        h.settle_plan();
        h.frame(vec![]);
        assert_eq!(h.app.plans.active, Some(plan));
        assert!(h.app.plans.split);
        assert!(h.visible_text_rect("Tabs (2)").is_some());
        assert!(origin.distance(h.plan_point(plan, Point2::new(1., 0.))) < 1.);
        assert_eq!(h.app.camera, camera);
        assert_eq!(h.app.editor.document.history_stats(), history);
        h.click("Tabs (2)");
        h.frame(vec![]);
        h.click("Saved workspaces…");
        h.frame(vec![]);
        h.click("Remove");
        h.click("Confirm");
        h.frame(vec![]);
        assert!(h.visible_text_rect("Entry review").is_none());
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }
}

#[test]
fn saved_workspace_restores_door_box_and_linked_cutaway_on_separate_tabs() {
    fn manager(h: &mut Harness, n: usize) {
        h.click(&format!("Tabs ({n})"));
        h.frame(vec![]);
        h.click("Saved workspaces…");
        h.frame(vec![]);
    }
    fn save(h: &mut Harness, n: usize, name: &str) {
        manager(h, n);
        h.click("Workspace name");
        h.frame(vec![egui::Event::Text(name.into())]);
        h.click("Save workspace");
        h.frame(vec![]);
        assert!(h.visible_text_rect(name).is_some(), "{}", h.app.status);
        h.click("Close");
    }
    for (size, dpi) in PROFILES {
        let (mut h, view, door, _) = fixture(size, dpi);
        let other = h
            .app
            .editor
            .create_floor_plan("Cut plan", h.app.active_level)
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Detail.osb");
        h.app.editor.save(&path).unwrap();
        h.app.opened_path = Some(path.clone());
        h.settle_plan();
        h.click("Split 2D / 3D");
        h.frame(vec![]);
        save(&mut h, 2, "Overview");
        h.app.box_plan_selection(&[door].into()).unwrap();
        h.frame(vec![]);
        h.frame(vec![]);
        let (fixed, cam) = h.app.box_state().unwrap();
        h.app.focus_plan(Some(other));
        h.settle_plan();
        h.app.open_plan_cutaway().unwrap();
        h.frame(vec![]);
        h.frame(vec![]);
        let (linked, _) = h.app.box_state().unwrap();
        save(&mut h, 3, "Detail set");
        let mut h = Harness::at_size(size, dpi);
        h.app.open_path(&path).unwrap();
        for _ in 0..5 {
            h.frame(vec![]);
        }
        let history = h.app.editor.document.history_stats();
        manager(&mut h, 1);
        h.click("Detail set");
        h.settle_plan();
        h.frame(vec![]);
        assert_eq!(h.app.plans.active, Some(other));
        let (actual, _) = h.app.box_state().unwrap();
        assert!((actual.size()[2] - linked.size()[2]).abs() < 1e-8);
        let mut parameters = h.app.editor.document.model().views[&other]
            .parameters
            .clone();
        parameters.plan.as_mut().unwrap().range.cut = 0.75;
        h.app
            .editor
            .command(
                "Lower cut",
                Command::UpdateView {
                    id: other,
                    parameters,
                },
            )
            .unwrap();
        h.settle_plan();
        h.frame(vec![]);
        let (updated, _) = h.app.box_state().unwrap();
        assert!((updated.center().z + updated.size()[2] * 0.5 - 0.75).abs() < 1e-8);
        h.app.history(false);
        h.settle_plan();
        h.click("Plan · Tag plan");
        h.settle_plan();
        h.frame(vec![]);
        assert_eq!(h.app.plans.active, Some(view));
        let (actual, current) = h.app.box_state().unwrap();
        assert!((current.pixels_per_metre - cam.pixels_per_metre).abs() < 1e-7);
        assert!((actual.center().x - fixed.center().x).abs() < 1e-8);
        assert!((actual.size()[0] - fixed.size()[0]).abs() < 1e-8);
        manager(&mut h, 3);
        h.click("Overview");
        h.settle_plan();
        assert!(h.app.box_state().is_none());
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries
        );
    }
}

fn organize(h: &mut Harness) {
    h.click("Filter");
    h.frame(vec![]);
    h.click("Organize views…");
    h.frame(vec![]);
    h.frame(vec![]);
}

#[test]
fn browser_organization_folders_follow_renames_cancel_and_restart() {
    for (size, dpi) in PROFILES {
        let (mut h, view, _, _) = fixture(size, dpi);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Filed.osb");
        h.app.editor.save(&path).unwrap();
        h.app.opened_path = Some(path.clone());
        let history = h.app.editor.document.history_stats();
        organize(&mut h);
        h.click("Folders");
        h.frame(vec![]);
        h.click("Folder name");
        h.frame(vec![egui::Event::Text("Permit plans".into())]);
        h.click("Add folder");
        h.frame(vec![]);
        h.click("Plan · Tag plan");
        h.click("Apply organization");
        h.frame(vec![]);
        assert!(h.visible_text_rect("Permit plans (1)").is_some());
        organize(&mut h);
        h.click("Remove folder");
        h.click("Cancel");
        h.frame(vec![]);
        assert!(h.visible_text_rect("Permit plans (1)").is_some());
        assert_eq!(h.app.editor.document.history_stats(), history);
        let mut parameters = h.app.editor.document.model().views[&view]
            .parameters
            .clone();
        parameters.name = "Lobby layout".into();
        h.app
            .editor
            .command(
                "Rename",
                Command::UpdateView {
                    id: view,
                    parameters,
                },
            )
            .unwrap();
        h.settle_plan();
        h.app.editor.save(&path).unwrap();
        assert!(h.visible_text_rect("Permit plans (1)").is_some());
        h.click("Tabs (2)");
        h.frame(vec![]);
        h.click("Saved workspaces…");
        h.frame(vec![]);
        h.click("Workspace name");
        h.frame(vec![egui::Event::Text("Permit".into())]);
        h.click("Save workspace");
        h.click("Close");
        let mut h = Harness::at_size(size, dpi);
        h.app.open_path(&path).unwrap();
        for _ in 0..5 {
            h.frame(vec![]);
        }
        h.click("Tabs (1)");
        h.frame(vec![]);
        h.click("Saved workspaces…");
        h.frame(vec![]);
        h.click("Permit");
        h.settle_plan();
        h.frame(vec![]);
        assert!(h.visible_text_rect("Permit plans (1)").is_some());
        h.click("3D");
        h.click_browser("Lobby layout");
        assert_eq!(h.app.plans.active, Some(view));
        organize(&mut h);
        h.click("Remove folder");
        h.click("Apply organization");
        h.frame(vec![]);
        assert!(h.visible_text_rect("Permit plans (1)").is_none());
        assert!(h.app.editor.document.model().views.contains_key(&view));
    }
}

#[test]
fn browser_organization_nested_folders_with_scale() {
    for (size, dpi) in PROFILES {
        let (mut h, view, _, _) = fixture(size, dpi);
        let history = h.app.editor.document.history_stats();
        organize(&mut h);
        h.click("Folders");
        h.frame(vec![]);
        h.click("None");
        h.frame(vec![]);
        h.click("By scale");
        h.frame(vec![]);
        for name in ["Issue set", "Plans A"] {
            h.click("Folder name");
            h.frame(vec![egui::Event::Text(name.into())]);
            h.click("Add folder");
            h.frame(vec![]);
        }
        h.click("Top level");
        h.frame(vec![]);
        h.click("Issue set");
        h.frame(vec![]);
        h.click("Plan · Tag plan");
        h.click("Apply organization");
        h.frame(vec![]);
        for title in ["Issue set (1)", "Plans A (1)", "1:100 (1)"] {
            assert!(h.visible_text_rect(title).is_some(), "{title}");
        }
        h.click("3D");
        h.click_browser("Tag plan");
        assert_eq!(h.app.plans.active, Some(view));
        organize(&mut h);
        h.click("Remove folder");
        h.click("Apply organization");
        h.frame(vec![]);
        assert!(h.visible_text_rect("Issue set (1)").is_none());
        assert!(h.visible_text_rect("Plans A (1)").is_some());
        assert_eq!(h.app.editor.document.history_stats(), history);
    }
}

#[test]
fn browser_organization_sheet_and_unplaced_groups_route_to_source() {
    let (mut h, plan, _, _) = fixture(PROFILES[0].0, 1.);
    let spare = h
        .app
        .editor
        .create_floor_plan("Unissued", h.app.active_level)
        .unwrap();
    h.settle_plan();
    h.app.create_sheet_from_active_view();
    h.frame(vec![]);
    h.frame(vec![]);
    let sheet = h.app.plans.active_sheet.unwrap();
    let history = h.app.editor.document.history_stats();
    organize(&mut h);
    h.click("Sheet");
    h.click("Apply organization");
    h.frame(vec![]);
    h.click_browser("Tag plan");
    h.settle_plan();
    assert_eq!(h.app.plans.active, Some(plan));
    assert!(h.app.plans.active_sheet.is_none());
    h.click_browser("Open sheet");
    assert_eq!(h.app.plans.active_sheet, Some(sheet));
    organize(&mut h);
    h.click("Only unplaced drawings");
    h.click("Apply organization");
    h.frame(vec![]);
    assert!(h.visible_text_rect("Unplaced (1)").is_some());
    h.click_browser("Unissued");
    assert_eq!(h.app.plans.active, Some(spare));
    assert_eq!(h.app.editor.document.history_stats(), history);
}
