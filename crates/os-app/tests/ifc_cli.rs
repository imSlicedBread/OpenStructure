use os_storage::{StorageBackend, ZipJsonStorage};
use std::{
    path::Path,
    process::{Command, Output},
};

fn app(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_os-app"))
        .args(args)
        .output()
        .unwrap()
}
fn text(p: &Path) -> &str {
    p.to_str().unwrap()
}

#[test]
fn exchange_cli_requires_loss_acknowledgement_and_never_clobbers() {
    let dir = tempfile::tempdir().unwrap();
    let native = dir.path().join("original.osb");
    let ifc = dir.path().join("exchange.ifc");
    let imported = dir.path().join("imported.osb");
    assert!(app(&["--smoke", text(&native)]).status.success());
    let refused = app(&["--export-ifc", text(&native), text(&ifc)]);
    assert!(!refused.status.success());
    assert!(!ifc.exists());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("--allow-loss"));
    let exported = app(&["--export-ifc", text(&native), text(&ifc), "--allow-loss"]);
    assert!(
        exported.status.success(),
        "{}",
        String::from_utf8_lossy(&exported.stderr)
    );
    let original = std::fs::read(&ifc).unwrap();
    assert!(
        !app(&["--export-ifc", text(&native), text(&ifc), "--allow-loss"])
            .status
            .success()
    );
    assert_eq!(std::fs::read(&ifc).unwrap(), original);
    let result = app(&["--import-ifc", text(&ifc), text(&imported)]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let a = ZipJsonStorage.open(&native).unwrap();
    let b = ZipJsonStorage.open(&imported).unwrap();
    assert_eq!(a.model().walls, b.model().walls);
    assert_eq!(a.model().levels, b.model().levels);
    let saved = std::fs::read(&imported).unwrap();
    assert!(
        !app(&["--import-ifc", text(&ifc), text(&imported)])
            .status
            .success()
    );
    assert_eq!(std::fs::read(&imported).unwrap(), saved);
}

#[test]
fn bad_import_and_wrong_extensions_write_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let bad = dir.path().join("bad.ifc");
    let dest = dir.path().join("new.osb");
    std::fs::write(&bad, b"ISO-10303-21; corrupted").unwrap();
    assert!(
        !app(&["--import-ifc", text(&bad), text(&dest)])
            .status
            .success()
    );
    assert!(!dest.exists());
    assert!(
        !app(&["--import-ifc", text(&bad), "wrong.ifc"])
            .status
            .success()
    );
    assert!(
        !app(&["--import-ifc", text(&bad), text(&dest), "--allow-loss"])
            .status
            .success()
    );
}

#[test]
fn auxiliary_files_are_preserved_natively_and_reported_as_ifc_loss() {
    let directory = tempfile::tempdir().unwrap();
    let native = directory.path().join("attachments.osb");
    let output = directory.path().join("exchange.ifc");
    let files = std::collections::BTreeMap::from([(
        "assets/reference.bin".into(),
        b"opaque attachment".to_vec(),
    )]);
    let mut model = os_model::Model::new("Attachments");
    // Remove other native-only data so the attachment itself triggers consent.
    model.views.clear();
    let document = os_document::Document::from_model_and_files(model, files).unwrap();
    ZipJsonStorage.save(&document, &native).unwrap();
    let original = std::fs::read(&native).unwrap();
    let refused = app(&["--export-ifc", text(&native), text(&output)]);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("1 native auxiliary file"));
    assert!(!output.exists());
    assert!(
        app(&["--export-ifc", text(&native), text(&output), "--allow-loss"])
            .status
            .success()
    );
    assert_eq!(std::fs::read(&native).unwrap(), original);
}

fn renovation_project(
    path: &Path,
) -> (
    os_model::Model,
    [os_core::Id; 2],
    [os_core::Id; 2],
    os_core::Id,
) {
    use os_model::{
        ElementLifecycle, Model, Opening, OpeningDefinition, OpeningKind, OpeningParams, Wall,
        WallParams,
    };
    let mut model = Model::new("Gold renovation project");
    model.views.clear();
    let phases = [
        model.existing_phase().unwrap(),
        model.latest_phase().unwrap(),
    ];
    let level = *model.levels.keys().next().unwrap();
    let wall = Wall::new(
        os_walls::WALL_TYPE,
        WallParams {
            name: "Retained host".into(),
            level,
            material: None,
            thickness: 0.2,
            height: 3.,
            path: os_model::WallPath::Straight {
                start: os_core::Point2::new(0., 0.),
                end: os_core::Point2::new(7., 0.),
            },
        },
    );
    let host = wall.id();
    model.walls.insert(host, wall);
    let openings = [
        (OpeningKind::Door, 0.9, 2.1, 0., 1.),
        (OpeningKind::Window, 1.4, 1.1, 0.9, 3.5),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (kind, width, height, sill, offset))| {
        let opening = Opening::new(
            "core.opening",
            OpeningParams {
                name: format!("Renovation filling {i}"),
                host,
                offset,
                definition: OpeningDefinition::Legacy {
                    kind,
                    width,
                    height,
                    sill,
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
        model.openings.insert(id, opening);
        model.element_lifecycles.insert(
            id,
            if i == 0 {
                ElementLifecycle {
                    created_in: phases[0],
                    demolished_in: Some(phases[1]),
                }
            } else {
                ElementLifecycle {
                    created_in: phases[1],
                    demolished_in: None,
                }
            },
        );
        id
    })
    .collect::<Vec<_>>();
    let files = std::collections::BTreeMap::from([(
        "assets/gold.bin".into(),
        b"keep original attachment".to_vec(),
    )]);
    let document = os_document::Document::from_model_and_files(model.clone(), files).unwrap();
    ZipJsonStorage.save(&document, path).unwrap();
    (model, phases, [openings[0], openings[1]], host)
}

#[test]
fn phase_export_cli_roundtrips_both_option_orders_and_preserves_gold_input() {
    let directory = tempfile::tempdir().unwrap();
    let gold = directory.path().join("gold-project.osb");
    let (model, phases, openings, host) = renovation_project(&gold);
    let original = std::fs::read(&gold).unwrap();
    for (index, phase) in phases.iter().enumerate() {
        let phase = phase.to_string();
        let output = directory.path().join(format!("phase-{index}.ifc"));
        let imported = directory.path().join(format!("phase-{index}.osb"));
        let mut args = vec!["--export-ifc", text(&gold), text(&output)];
        if index == 0 {
            args.extend(["--phase", &phase, "--allow-loss"]);
        } else {
            args.extend(["--allow-loss", "--phase", &phase]);
        }
        let result = app(&args);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let warnings = String::from_utf8_lossy(&result.stderr);
        assert!(warnings.contains("Physical phase snapshot:"));
        assert!(warnings.contains(&phase));
        let bytes = std::fs::read(&output).unwrap();
        let ifc = std::str::from_utf8(&bytes).unwrap();
        for kind in [
            "IFCOPENINGELEMENT",
            "IFCRELVOIDSELEMENT",
            "IFCRELFILLSELEMENT",
        ] {
            assert_eq!(ifc.matches(&format!("={kind}(")).count(), 1);
        }
        let result = app(&["--import-ifc", text(&output), text(&imported)]);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let document = ZipJsonStorage.open(&imported).unwrap();
        assert_eq!(
            document
                .model()
                .openings
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            vec![openings[index]]
        );
        assert_eq!(
            document.model().openings[&openings[index]],
            model.openings[&openings[index]]
        );
        assert_eq!(document.model().phases, model.phases);
        let volume = os_geometry::walls::NativeWall::from_model(document.model(), host)
            .unwrap()
            .net_volume()
            .unwrap();
        let area = if index == 0 { 0.9 * 2.1 } else { 1.4 * 1.1 };
        assert!((volume - (4.2 - area * 0.2)).abs() < 1e-8);
        let refused = app(&[
            "--export-ifc",
            text(&gold),
            text(&output),
            "--phase",
            &phase,
            "--allow-loss",
        ]);
        assert!(!refused.status.success());
        assert_eq!(std::fs::read(&output).unwrap(), bytes);
        assert_eq!(std::fs::read(&gold).unwrap(), original);
    }
    // The original invocation still exports all historical occurrences.
    let all = directory.path().join("all.ifc");
    let result = app(&["--export-ifc", text(&gold), text(&all), "--allow-loss"]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(!String::from_utf8_lossy(&result.stderr).contains("Physical phase snapshot:"));
    let reopened = os_ifc::WallIfc
        .import_report(&std::fs::read(all).unwrap())
        .unwrap()
        .value;
    assert_eq!(reopened.openings, model.openings);
    assert_eq!(reopened.phases, model.phases);
    assert_eq!(ZipJsonStorage.open(&gold).unwrap().model(), &model);
    assert_eq!(std::fs::read(&gold).unwrap(), original);
}

#[test]
fn phase_export_cli_rejects_bad_options_and_missing_consent_without_output() {
    let directory = tempfile::tempdir().unwrap();
    let gold = directory.path().join("gold-project.osb");
    let (_, phases, _, _) = renovation_project(&gold);
    let original = std::fs::read(&gold).unwrap();
    let valid = phases[1].to_string();
    let absent = os_core::Id::new().to_string();
    for (index, options) in [
        vec!["--phase"],
        vec!["--allow-loss", "--phase"],
        vec!["--phase", "--allow-loss"],
        vec!["--phase", "not-a-uuid", "--allow-loss"],
        vec!["--phase", &absent, "--allow-loss"],
        vec!["--phase", &valid, "--phase", &valid, "--allow-loss"],
        vec!["--allow-loss", "--allow-loss"],
        vec!["--phase", &valid, "--allow-loss", "--allow-loss"],
        vec!["--phase", &valid, "--unknown", "--allow-loss"],
        vec!["--unknown"],
        vec!["--phase", &valid, "unexpected", "--allow-loss"],
        vec!["--phase", &valid],
    ]
    .into_iter()
    .enumerate()
    {
        let output = directory.path().join(format!("refused-{index}.ifc"));
        let mut args = vec!["--export-ifc", text(&gold), text(&output)];
        args.extend(options);
        let result = app(&args);
        assert!(
            !result.status.success(),
            "accepted invalid options: {args:?}"
        );
        assert!(!output.exists());
        assert_eq!(std::fs::read(&gold).unwrap(), original);
        if index == 11 {
            assert!(String::from_utf8_lossy(&result.stderr).contains("--allow-loss"));
        }
    }
    let ifc = directory.path().join("invalid.ifc");
    std::fs::write(&ifc, b"invalid").unwrap();
    let output = directory.path().join("import.osb");
    assert!(
        !app(&["--import-ifc", text(&ifc), text(&output), "--phase", &valid])
            .status
            .success()
    );
    assert!(!output.exists());
    assert_eq!(std::fs::read(&gold).unwrap(), original);
}
