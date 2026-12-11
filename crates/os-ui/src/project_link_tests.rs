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

#[test]
fn linked_opening_schedule_uses_each_instance_phase_and_rejects_stale_snapshots() {
    use os_model::{
        PhaseFilter, Schedule, ScheduleCategory, ScheduleColumn, ScheduleParams, SchedulePhase,
    };

    let dir = tempfile::tempdir().unwrap();
    let source_path = dir.path().join("source.osb");
    let (mut source, _, _, source_phases, _) = crate::viewport::split_phase_fixture();
    source.save(&source_path).unwrap();
    let source_bytes = std::fs::read(&source_path).unwrap();

    let mut app = DesktopApp::new().unwrap();
    app.opened_path = Some(dir.path().join("host.osb"));
    app.sync_project_links();
    let target = app.editor.document.model().latest_phase().unwrap();
    let mut links = Vec::new();
    for source_phase in [source_phases[0], source_phases[1]] {
        app.links.selected = None;
        app.links.path = "source.osb".into();
        app.review_project_link(false).unwrap();
        app.links.review.as_mut().unwrap().params.phase_map =
            BTreeMap::from([(target, source_phase)]);
        app.apply_project_link().unwrap();
        links.push(app.links.selected.unwrap());
    }
    let mut parameters = ScheduleParams::new("Linked windows", ScheduleCategory::Window);
    parameters.columns = vec![ScheduleColumn::Name, ScheduleColumn::Source];
    parameters.phase = SchedulePhase::PhaseAware {
        target: Some(target),
        filter: PhaseFilter::ShowComplete,
    };
    let mut schedule = Schedule::new("core.schedule", parameters);
    let id = schedule.id();
    app.editor
        .command("Add host schedule", Command::AddSchedule(schedule.clone()))
        .unwrap();
    assert!(
        crate::opening_schedule::paper_table_for_editor(&app.editor, id)
            .unwrap()
            .rows
            .is_empty()
    );

    schedule.parameters.include_project_links = true;
    app.editor
        .command(
            "Include project links",
            Command::UpdateSchedule {
                id,
                parameters: schedule.parameters.clone(),
            },
        )
        .unwrap();
    let paper = |app: &DesktopApp| crate::opening_schedule::paper_table_for_editor(&app.editor, id);
    let rows = paper(&app).unwrap().rows;
    assert_eq!(rows.len(), 2, "{rows:?}");
    let names: BTreeSet<_> = rows.iter().map(|row| row[0].as_str()).collect();
    assert_eq!(names, BTreeSet::from(["Phase window 0", "Phase window 1"]));
    assert!(rows.iter().all(|row| !row[1].is_empty()));
    assert_ne!(rows[0][1], rows[1][1]);

    let edit = links[1];
    let mut parameters = app.editor.document.model().project_links[&edit]
        .parameters
        .clone();
    parameters.phase_map.clear();
    app.editor
        .command(
            "Remove phase mapping",
            Command::UpdateProjectLink {
                id: edit,
                parameters,
            },
        )
        .unwrap();
    assert!(paper(&app).is_err());
    app.editor.undo().unwrap();
    assert_eq!(paper(&app).unwrap().rows, rows);

    let mut parameters = app.editor.document.model().project_links[&edit]
        .parameters
        .clone();
    parameters.source_sha256 = "0".repeat(64);
    app.editor
        .command(
            "Change accepted digest",
            Command::UpdateProjectLink {
                id: edit,
                parameters,
            },
        )
        .unwrap();
    let Err(error) = paper(&app) else {
        panic!("schedule accepted a stale linked source");
    };
    assert!(error.to_string().contains("source"));
    app.editor.undo().unwrap();
    assert_eq!(paper(&app).unwrap().rows, rows);
    assert_eq!(std::fs::read(source_path).unwrap(), source_bytes);
}

// Loader-only fixtures intentionally avoid app restore queues and drawing consumers.
fn recursive_loader_link(
    owner: &mut Editor,
    source: &Editor,
    locator: &str,
    digest: String,
    attachment: bool,
) -> Id {
    let link = ProjectLink::new(
        "core.project_link",
        ProjectLinkParams {
            relative_path: locator.into(),
            source_project: source.document.model().project.id(),
            source_sha256: digest,
            phase_map: BTreeMap::from([(
                owner.document.model().latest_phase().unwrap(),
                source.document.model().latest_phase().unwrap(),
            )]),
            translation: [0.; 3],
            yaw: 0.,
            room_bounding: false,
            room_level_map: BTreeMap::new(),
        },
    );
    let id = link.id();
    owner
        .document
        .execute(
            "Loader fixture attachment",
            vec![
                Command::AddProjectLink(link),
                Command::SetProjectLinkAttachment { id, attachment },
            ],
        )
        .unwrap();
    id
}

fn recursive_loader_digest(path: &Path) -> String {
    os_model::sha256(&std::fs::read(path).unwrap())
}

#[test]
fn recursive_loader_preserves_siblings_checks_child_digest_and_ignores_overlays() {
    let dir = tempfile::tempdir().unwrap();
    let sources = dir.path().join("sources");
    std::fs::create_dir(&sources).unwrap();
    let leaf_path = sources.join("leaf.osb");
    let mut leaf = Editor::new().unwrap();
    leaf.save(&leaf_path).unwrap();
    let leaf_bytes = std::fs::read(&leaf_path).unwrap();
    let mut root = Editor::new().unwrap();
    let good = recursive_loader_link(
        &mut root,
        &leaf,
        "leaf.osb",
        recursive_loader_digest(&leaf_path),
        true,
    );
    let bad = recursive_loader_link(&mut root, &leaf, "leaf.osb", "0".repeat(64), true);
    let overlay = recursive_loader_link(
        &mut root,
        &leaf,
        "missing-overlay.osb",
        "0".repeat(64),
        false,
    );
    let root_path = sources.join("root.osb");
    root.save(&root_path).unwrap();
    let root_bytes = std::fs::read(&root_path).unwrap();
    let loaded = ReadSource::read(
        &dir.path().join("host.osb"),
        "sources/root.osb",
        Id::new(),
        Some((
            root.document.model().project.id(),
            Some(&recursive_loader_digest(&root_path)),
        )),
    )
    .unwrap()
    .snapshot();
    assert_eq!(loaded.nested.len(), 2);
    assert!(!loaded.nested.contains_key(&overlay));
    let child = loaded.nested[&good].as_ref().unwrap();
    assert_eq!(child.editor.document.model(), leaf.document.model());
    assert_eq!(child.digest, recursive_loader_digest(&leaf_path));
    assert!(child.nested.is_empty());
    assert!(
        loaded.nested[&bad]
            .as_ref()
            .err()
            .unwrap()
            .contains("digest")
    );
    assert_eq!(std::fs::read(leaf_path).unwrap(), leaf_bytes);
    assert_eq!(std::fs::read(root_path).unwrap(), root_bytes);
}

#[test]
fn recursive_loader_preflights_ancestor_uuid_and_canonical_path_cycles() {
    let dir = tempfile::tempdir().unwrap();
    let mut host = Editor::new().unwrap();
    let host_path = dir.path().join("host.osb");
    host.save(&host_path).unwrap();
    let decoy = Editor::new().unwrap();
    let mut root = Editor::new().unwrap();
    // UUID cycle is rejected before attempting to open this absent archive.
    let uuid_cycle = recursive_loader_link(
        &mut root,
        &host,
        "missing-ancestor.osb",
        "0".repeat(64),
        true,
    );
    // A mismatching expected UUID must not evade canonical-path preflight.
    let path_cycle = recursive_loader_link(&mut root, &decoy, "./root.osb", "0".repeat(64), true);
    let good = recursive_loader_link(
        &mut root,
        &host,
        "missing-overlay.osb",
        "0".repeat(64),
        false,
    );
    root.save(&dir.path().join("root.osb")).unwrap();
    let loaded = ReadSource::read(
        &host_path,
        "root.osb",
        host.document.model().project.id(),
        None,
    )
    .unwrap()
    .snapshot();
    assert!(
        loaded.nested[&uuid_cycle]
            .as_ref()
            .err()
            .unwrap()
            .contains("ancestor UUID cycle")
    );
    assert!(
        loaded.nested[&path_cycle]
            .as_ref()
            .err()
            .unwrap()
            .contains("archive path cycle")
    );
    assert!(!loaded.nested.contains_key(&good));
}

#[test]
fn recursive_loader_depth_four_retains_valid_ancestors_and_records_fifth_as_error() {
    let dir = tempfile::tempdir().unwrap();
    let mut editors = (0..5).map(|_| Editor::new().unwrap()).collect::<Vec<_>>();
    let mut children = Vec::new();
    editors[4].save(&dir.path().join("level4.osb")).unwrap();
    for index in (0..4).rev() {
        let locator = format!("level{}.osb", index + 1);
        let digest = recursive_loader_digest(&dir.path().join(&locator));
        let (parents, descendants) = editors.split_at_mut(index + 1);
        let id =
            recursive_loader_link(&mut parents[index], &descendants[0], &locator, digest, true);
        children.push((index, id));
        parents[index]
            .save(&dir.path().join(format!("level{index}.osb")))
            .unwrap();
    }
    children.sort_by_key(|(index, _)| *index);
    let loaded = ReadSource::read(&dir.path().join("host.osb"), "level0.osb", Id::new(), None)
        .unwrap()
        .snapshot();
    let mut node = &loaded;
    for (_, child) in &children[..3] {
        node = node.nested[child].as_ref().unwrap();
    }
    assert!(
        node.nested[&children[3].1]
            .as_ref()
            .err()
            .unwrap()
            .contains("depth exceeds 4")
    );
}
