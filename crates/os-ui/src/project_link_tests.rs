use super::*;

fn settle(app: &mut DesktopApp) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        app.sync_project_links();
        if !app.restoring_project_links() {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "link restore worker did not settle"
        );
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

#[test]
fn sibling_link_restore_checks_digest_on_open_and_undo_detach() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().join("host");
    std::fs::create_dir(&base).unwrap();
    let host = base.join("host.osb");
    let path = temp.path().join("source.osb");
    let mut source = Editor::new().unwrap();
    source.save(&path).unwrap();
    let mut app = DesktopApp::new().unwrap();
    app.editor.save(&host).unwrap();
    app.opened_path = Some(host.clone());
    app.sync_project_links();
    app.links.path = "../source.osb".into();
    app.review_project_link(false).unwrap();
    app.editor
        .command("Invalidate review", Command::RenameProject("Host".into()))
        .unwrap();
    assert!(app.apply_project_link().is_err());
    assert!(app.editor.document.model().project_links.is_empty());
    app.review_project_link(false).unwrap();
    app.apply_project_link().unwrap();
    let id = app.links.selected.unwrap();
    let mut params = app.editor.document.model().project_links[&id]
        .parameters
        .clone();
    params.source_sha256.make_ascii_uppercase();
    app.editor
        .document
        .execute(
            "Uppercase digest",
            vec![Command::UpdateProjectLink {
                id,
                parameters: params.clone(),
            }],
        )
        .unwrap();
    app.editor.save(&host).unwrap();
    app.editor.open(&host).unwrap();
    let revision = app.editor.document.revision();
    settle(&mut app);
    assert!(app.links.loaded.contains_key(&id), "{:?}", app.links.issues);
    assert_eq!(revision, app.editor.document.revision());
    app.editor
        .document
        .execute("Detach", vec![Command::RemoveProjectLink { id }])
        .unwrap();
    settle(&mut app);
    assert!(app.links.loaded.is_empty());
    assert!(app.editor.document.undo());
    settle(&mut app);
    assert!(app.links.loaded.contains_key(&id));
    source
        .command(
            "Change source",
            Command::RenameProject("Revised source".into()),
        )
        .unwrap();
    source.save(&path).unwrap();
    app.editor.open(&host).unwrap();
    settle(&mut app);
    assert!(app.links.loaded.is_empty());
    assert!(app.links.issues[&id].contains("digest"));
    assert_eq!(
        app.editor.document.model().project_links[&id].parameters,
        params
    );
    app.links.selected = Some(id);
    app.links.path = params.relative_path.clone();
    app.review_project_link(false).unwrap();
    assert_eq!(
        app.links.review.as_ref().unwrap().params.phase_map,
        params.phase_map
    );
    app.apply_project_link().unwrap();
    assert_ne!(
        app.editor.document.model().project_links[&id]
            .parameters
            .source_sha256
            .to_ascii_uppercase(),
        params.source_sha256
    );
    std::fs::remove_file(path).unwrap();
    app.editor.open(&host).unwrap();
    settle(&mut app);
    assert!(app.links.loaded.is_empty());
    assert!(app.links.issues.contains_key(&id));
}

#[test]
fn mapped_instances_keep_separate_pick_ids_and_physical_apertures() {
    let temp = tempfile::tempdir().unwrap();
    let (mut source, _, walls, phases, openings) = crate::viewport::split_phase_fixture();
    source.save(&temp.path().join("source.osb")).unwrap();
    let (host, view, _, _, _) = crate::viewport::split_phase_fixture();
    let mut app = DesktopApp::new().unwrap();
    app.editor = host;
    let path = temp.path().join("host.osb");
    app.editor.save(&path).unwrap();
    app.opened_path = Some(path);
    app.sync_project_links();
    app.plans.active = Some(view);
    app.plans.split = true;
    let target = app.pinned_plan_phase().unwrap().1;
    let mut instances = Vec::new();
    for (i, phase) in phases[..2].iter().enumerate() {
        app.links.selected = None;
        app.links.path = "source.osb".into();
        app.review_project_link(false).unwrap();
        let review = app.links.review.as_mut().unwrap();
        review.params.phase_map = BTreeMap::from([(target, *phase)]);
        review.params.translation[0] = 10. * i as f64;
        app.apply_project_link().unwrap();
        instances.push(app.links.selected.unwrap());
    }
    let baseline = app.editor.scene.clone();
    app.refresh_split_phase_scene();
    app.refresh_project_link_layer();
    let layer = app.links.layer.as_ref().unwrap();
    let mut tokens = Vec::new();
    for (i, instance) in instances.iter().enumerate() {
        let pick = |entity| {
            layer
                .picks
                .iter()
                .find_map(|(token, owner)| (*owner == (*instance, entity)).then_some(*token))
        };
        let token = pick(walls[0]).unwrap();
        tokens.push(token);
        assert!(!baseline.contains_key(&token));
        let mesh = &layer.scene[&token];
        assert!((mesh.signed_volume() - (3.6 - 0.16 * (i + 1) as f64)).abs() < 1e-8);
        assert_eq!(pick(openings[0]).is_some(), i == 0);
        assert_eq!(pick(openings[1]).is_some(), i == 1);
    }
    assert_ne!(tokens[0], tokens[1]);
    let identity = layer.identity;
    app.refresh_project_link_layer();
    assert_eq!(app.links.layer.as_ref().unwrap().identity, identity);
    assert_eq!(app.editor.scene, baseline);

    // A host-side edit can change a mapping after the source snapshot is open.
    let first = app.editor.document.model().existing_phase().unwrap();
    assert_ne!(first, target);
    let mut parameters = app.editor.document.model().project_links[&instances[0]]
        .parameters
        .clone();
    parameters.phase_map.insert(first, phases[1]);
    app.editor
        .document
        .execute(
            "Set reversed mapping",
            vec![Command::UpdateProjectLink {
                id: instances[0],
                parameters,
            }],
        )
        .unwrap();
    app.refresh_split_phase_scene();
    app.refresh_project_link_layer();
    let layer = app.links.layer.as_ref().unwrap();
    assert!(
        layer
            .diagnostics
            .iter()
            .any(|line| line.contains("chronological order"))
    );
    assert!(
        layer
            .picks
            .values()
            .all(|(instance, _)| *instance != instances[0])
    );
    assert!(
        layer
            .picks
            .values()
            .any(|(instance, _)| *instance == instances[1])
    );
}
