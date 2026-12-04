use super::*;
use os_model::{
    ElementLifecycle, Opening, OpeningDefinition, OpeningKind, OpeningParams, PhaseFilter,
};

pub(crate) fn fixture() -> (Editor, Id, [Id; 6], [Id; 3], [Id; 4]) {
    let (mut editor, view, walls, phases) = crate::plan::phase_tests::fixture();
    let openings = std::array::from_fn(|i| {
        let opening = Opening::new(
            "core.opening",
            OpeningParams {
                name: format!("Phase window {i}"),
                host: walls[0],
                offset: 0.5 + i as f64 * 1.3,
                definition: OpeningDefinition::Legacy {
                    kind: OpeningKind::Window,
                    width: 0.8,
                    height: 1.,
                    sill: 1.,
                },
                width_override: None,
                height_override: None,
                sill_override: None,
                pane_position_override: None,
                lite_side_override: None,
                hinge: Default::default(),
                swing: Default::default(),
                open_state: Default::default(),
            },
        );
        let id = opening.id();
        let (created_in, demolished_in) = match i {
            0 => (phases[0], Some(phases[1])),
            1 => (phases[1], None),
            2 => (phases[1], Some(phases[1])),
            _ => (phases[2], None),
        };
        editor
            .document
            .execute(
                "Phase opening",
                vec![
                    Command::AddOpening(opening),
                    Command::SetElementLifecycle {
                        element: id,
                        lifecycle: ElementLifecycle {
                            created_in,
                            demolished_in,
                        },
                    },
                ],
            )
            .unwrap();
        id
    });
    editor.pending_geometry.extend(walls);
    editor.regenerate().unwrap();
    (editor, view, walls, phases, openings)
}

#[test]
fn physical_scene_rebuilds_only_present_apertures_and_preserves_global_scene() {
    let (editor, _, walls, phases, openings) = fixture();
    let committed = editor.scene.clone();
    for (phase, wall_indices, opening_indices, apertures) in [
        (phases[0], vec![0, 2, 5], vec![0], 1.),
        (phases[1], vec![0, 1, 3], vec![1, 2], 2.),
    ] {
        let (scene, errors, _) = derive(&editor, phase);
        assert!(errors.is_empty(), "{errors:?}");
        for (i, id) in walls.iter().enumerate() {
            assert_eq!(scene.contains_key(id), wall_indices.contains(&i));
        }
        for (i, id) in openings.iter().enumerate() {
            assert_eq!(scene.contains_key(id), opening_indices.contains(&i));
        }
        assert!((scene[&walls[0]].signed_volume() - (3.6 - 0.16 * apertures)).abs() < 1e-8);
    }
    assert_eq!(editor.scene, committed);
}

#[test]
fn cache_tracks_phase_revision_session_availability_and_keeps_provider_meshes() {
    let (editor, view, walls, phases, _) = fixture();
    let mut app = DesktopApp::new().unwrap();
    app.editor = editor;
    app.plans.active = Some(view);
    app.plans.split = true;
    app.refresh_split_phase_scene();
    let identity = app.split_phase_scene.as_ref().unwrap().identity;
    app.refresh_split_phase_scene();
    assert_eq!(app.split_phase_scene.as_ref().unwrap().identity, identity);
    app.select(Some(walls[0]));
    app.refresh_split_phase_scene();
    assert_eq!(app.split_phase_scene.as_ref().unwrap().identity, identity);
    let provider = Id::new();
    let mesh = app.editor.scene[&walls[0]].clone();
    app.editor.scene.insert(provider, mesh.clone());
    app.refresh_split_phase_scene();
    assert_ne!(app.split_phase_scene.as_ref().unwrap().identity, identity);
    assert_eq!(
        app.split_phase_scene.as_ref().unwrap().scene[&provider],
        mesh
    );
    let previous = app.split_phase_scene.as_ref().unwrap().identity;
    // Same-size in-place changes defeat pointer/length cache stamps.
    app.editor.scene.get_mut(&provider).unwrap().vertices[0].x += 0.25;
    app.refresh_split_phase_scene();
    assert_ne!(app.split_phase_scene.as_ref().unwrap().identity, previous);
    assert_eq!(
        app.split_phase_scene.as_ref().unwrap().scene[&provider],
        app.editor.scene[&provider]
    );
    let expected = app.split_phase_scene.as_ref().unwrap().scene.clone();
    app.editor.scene.remove(&walls[0]);
    let baseline = app.editor.scene.clone();
    app.refresh_split_phase_scene();
    let cache = app.split_phase_scene.as_ref().unwrap();
    assert_eq!(cache.scene, expected);
    assert!(cache.diagnostics.is_empty());
    assert_eq!(app.editor.scene, baseline);
    app.editor.pending_geometry.insert(walls[0]);
    app.editor.regenerate().unwrap();
    app.refresh_split_phase_scene();
    assert!(
        app.split_phase_scene
            .as_ref()
            .unwrap()
            .diagnostics
            .is_empty()
    );
    let restored = app.split_phase_scene.as_ref().unwrap().identity;
    crate::plan::phase_tests::set_phase(
        &mut app.editor,
        view,
        phases[0],
        PhaseFilter::ShowDemolished,
    );
    app.refresh_split_phase_scene();
    assert_ne!(app.split_phase_scene.as_ref().unwrap().identity, restored);
    assert!(
        app.split_phase_scene
            .as_ref()
            .unwrap()
            .scene
            .contains_key(&walls[0])
    );
    app.editor.undo().unwrap();
    app.editor.regenerate().unwrap();
    app.refresh_split_phase_scene();
    assert!(
        app.split_phase_scene
            .as_ref()
            .unwrap()
            .scene
            .contains_key(&walls[1])
    );
    let identity = app.split_phase_scene.as_ref().unwrap().identity;
    app.editor.document = Document::from_model(app.editor.document.model().clone()).unwrap();
    app.refresh_split_phase_scene();
    assert_ne!(app.split_phase_scene.as_ref().unwrap().identity, identity);
    let mut parameters = app.editor.document.model().views[&view].parameters.clone();
    parameters.plan.as_mut().unwrap().target_phase = None;
    app.editor
        .command(
            "Unpin phase",
            Command::UpdateView {
                id: view,
                parameters,
            },
        )
        .unwrap();
    app.refresh_split_phase_scene();
    assert!(app.split_phase_scene.is_none());
    app.plans.split = false;
    app.refresh_split_phase_scene();
    assert!(app.split_phase_scene.is_none());
}

#[test]
fn cache_refreshes_reused_native_meshes_and_reports_missing_panel() {
    let (editor, view, walls, _, openings) = fixture();
    let mut app = DesktopApp::new().unwrap();
    app.editor = editor;
    app.plans.active = Some(view);
    app.plans.split = true;
    app.refresh_split_phase_scene();
    for id in [walls[1], openings[1]] {
        let previous = app.split_phase_scene.as_ref().unwrap().identity;
        app.editor.scene.get_mut(&id).unwrap().vertices[0].x += 0.01;
        app.refresh_split_phase_scene();
        let cache = app.split_phase_scene.as_ref().unwrap();
        assert_ne!(cache.identity, previous);
        assert_eq!(cache.scene[&id], app.editor.scene[&id]);
        assert!(cache.diagnostics.is_empty());
    }
    app.editor.scene.remove(&walls[1]);
    app.editor.scene.remove(&openings[1]);
    app.refresh_split_phase_scene();
    let cache = app.split_phase_scene.as_ref().unwrap();
    assert!(!cache.scene.contains_key(&openings[1]));
    assert!(cache.scene.contains_key(&walls[0]));
    assert!(!cache.scene.contains_key(&walls[1]));
    assert_eq!(
        cache.diagnostics,
        vec![
            format!("Wall {}: native geometry unavailable", walls[1]),
            format!("Opening {}: native geometry unavailable", openings[1]),
        ]
    );
}

#[cfg(feature = "external-plugins")]
#[test]
#[ignore = "requires explicitly installed independent Wall guest via OPENSTRUCTURE_WALL_TEST_PLUGIN"]
fn installed_wall_guest_has_the_same_scoped_apertures_and_panels_as_bundled_wall() {
    use os_plugin_api::Permission;
    let directory =
        std::env::var_os("OPENSTRUCTURE_WALL_TEST_PLUGIN").expect("Wall guest directory");
    let (mut editor, _, walls, phases, openings) = fixture();
    let (before, diagnostics, _) = derive(&editor, phases[1]);
    assert!(diagnostics.is_empty());
    editor.host.unload(os_walls::PLUGIN_ID).unwrap();
    editor
        .host
        .load_wasm_directory(
            std::path::Path::new(&directory),
            [
                Permission::ModelRead,
                Permission::ModelWrite,
                Permission::UiTool,
            ]
            .into(),
        )
        .unwrap();
    assert!(editor.host.worker_supported(os_walls::PLUGIN_ID));
    editor.pending_geometry.extend(walls);
    editor.pending_geometry.extend(openings);
    editor.regenerate().unwrap();
    let (after, diagnostics, _) = derive(&editor, phases[1]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(after, before);
    assert!((after[&walls[0]].signed_volume() - 3.28).abs() < 1e-8);
    for (index, opening) in openings.iter().enumerate() {
        assert_eq!(after.contains_key(opening), matches!(index, 1 | 2));
    }
}

mod categories;
