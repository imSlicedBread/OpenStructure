use super::*;

#[test]
fn project_links_dialog_attaches_reviewed_sibling_source_at_both_dpis() {
    for (size, scale) in [
        (egui::vec2(1280., 800.), 1.),
        (egui::vec2(1000., 650.), 1.5),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let host_dir = temp.path().join("host");
        std::fs::create_dir(&host_dir).unwrap();
        let host_path = host_dir.join("host.osb");
        let source_path = temp.path().join("source.osb");
        let (mut source, _, walls, _, _) = crate::viewport::split_phase_fixture();
        let (&source_level, level) = source.document.model().levels.iter().next().unwrap();
        let source_label = format!(
            "{} ({:.3} m)",
            level.parameters.name, level.parameters.elevation
        );
        source.save(&source_path).unwrap();
        let source_bytes = std::fs::read(&source_path).unwrap();

        let mut h = Harness::at_size(size, scale);
        h.app.editor.save(&host_path).unwrap();
        h.app.opened_path = Some(host_path);
        h.frame(vec![]);
        let original = h.app.editor.document.model().clone();
        let host_level = h.app.active_level;
        let history = h.app.editor.document.history_stats();
        h.click("Manage");
        h.click("Project links…");
        h.frame(vec![]);
        h.click("Relative .osb path");
        h.frame(vec![egui::Event::Text("../source.osb".into())]);
        assert!(
            h.visible_text_rect("../source.osb").is_some(),
            "path entry at {scale}"
        );
        h.click("Review attachment");
        h.frame(vec![]);
        assert_eq!(h.app.editor.document.model(), &original);
        assert_eq!(h.app.editor.document.history_stats(), history);
        h.click("Room Bounding");
        h.frame(vec![]);
        let automatic = h
            .visible_text_rect("Automatic by elevation")
            .unwrap_or_else(|| panic!("Room level dropdown is clipped at scale {scale}"));
        h.click_at(automatic.center());
        h.click("Exclude this host level");
        h.click("Exclude this host level");
        h.click(&source_label);
        assert_eq!(h.app.editor.document.model(), &original);
        assert_eq!(h.app.editor.document.history_stats(), history);
        let apply = h
            .visible_text_rect("Apply link")
            .unwrap_or_else(|| panic!("Apply link is clipped at scale {scale}"));
        h.click_at(apply.center());
        h.frame(vec![]);
        let model = h.app.editor.document.model();
        let (&instance, link) = model.project_links.iter().next().unwrap();
        assert_eq!(model.project_links.len(), 1);
        assert_eq!(link.parameters.relative_path, "../source.osb");
        assert!(link.parameters.room_bounding);
        assert_eq!(
            link.parameters.room_level_map.get(&host_level),
            Some(&Some(source_level))
        );
        assert_eq!(
            link.parameters.source_project,
            source.document.model().project.id()
        );
        assert_eq!(
            link.parameters.source_sha256,
            os_model::sha256(&source_bytes)
        );
        assert_eq!(
            h.app.editor.document.history_stats().undo_entries,
            history.undo_entries + 1
        );
        assert_eq!(std::fs::read(&source_path).unwrap(), source_bytes);
        h.click("Close");
        h.frame(vec![]);
        let layer = h.app.links.layer.as_ref().unwrap();
        assert!(
            layer
                .picks
                .values()
                .any(|owner| *owner == (instance, walls[0]))
        );
        h.app.history(false);
        h.frame(vec![]);
        assert_eq!(h.app.editor.document.model(), &original);
        assert!(h.app.links.layer.is_none());
    }
}
