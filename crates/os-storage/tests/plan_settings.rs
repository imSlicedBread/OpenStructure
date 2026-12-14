use os_core::Id;
use os_document::{Command, Document};
use os_model::{Model, PlanSettings, SCHEMA_VERSION, ViewKind};
use os_storage::{Manifest, StorageBackend, ZipJsonStorage, migrate};
use serde_json::{Value, json};
use std::{fs::File, io::Write, path::Path};
use zip::{ZipWriter, write::SimpleFileOptions};
mod common;

const FIXTURE: &str = include_str!("../../../fixtures/schema-2-plans.json");
const PLAN: &str = "55555555-5555-4555-8555-555555555555";

#[test]
fn plan_underlay_migrates_the_two_storey_project_and_reopens_both_directions() {
    use os_model::{PlanUnderlay, UnderlayDirection};
    let original: Value =
        serde_json::from_str(include_str!("fixtures/schema-118-stacked-bays.json")).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let old = directory.path().join("stacked.osb");
    archive(&old, &original);
    let before = std::fs::read(&old).unwrap();
    let mut doc = ZipJsonStorage.open(&old).unwrap();
    assert_eq!(before, std::fs::read(&old).unwrap());
    let model = doc.model();
    assert_eq!(model.schema_version, SCHEMA_VERSION);
    assert_eq!(model.opening_clearances.len(), 3);
    assert_eq!(model.sheets.len(), 1);
    let view = |name: &str| {
        model
            .views
            .values()
            .find(|v| v.parameters.name == name)
            .unwrap()
    };
    let (a, b) = (view("Entry"), view("Gallery"));
    let (entry, gallery) = (a.id(), b.id());
    let (ground, upper) = (a.parameters.level.unwrap(), b.parameters.level.unwrap());
    let mut commands = vec![];
    for (v, base, top, direction) in [
        (a, upper, None, UnderlayDirection::LookUp),
        (b, ground, Some(upper), UnderlayDirection::LookDown),
    ] {
        let mut parameters = v.parameters.clone();
        let plan = parameters.plan.as_mut().unwrap();
        assert!(plan.underlay.is_none());
        let mut u = PlanUnderlay::at_level(model, base).unwrap();
        assert_eq!(u.top, top);
        u.direction = direction;
        plan.underlay = Some(u);
        commands.push(Command::UpdateView {
            id: v.id(),
            parameters,
        });
    }
    let prior = model.clone();
    doc.execute("Coordinate floors", commands).unwrap();
    let path = directory.path().join("underlays.osb");
    ZipJsonStorage.save(&doc, &path).unwrap();
    let mut saved = ZipJsonStorage.open(&path).unwrap();
    assert_eq!(doc.model(), saved.model());
    assert!(doc.undo());
    assert_eq!(doc.model(), &prior);
    assert!(doc.redo());
    assert_eq!(doc.model(), saved.model());
    let mut settings = saved.model().views[&gallery].parameters.clone();
    settings.plan.as_mut().unwrap().underlay = None;
    saved
        .execute(
            "Clear",
            vec![Command::UpdateView {
                id: gallery,
                parameters: settings,
            }],
        )
        .unwrap();
    assert!(
        saved.model().views[&entry]
            .parameters
            .plan
            .unwrap()
            .underlay
            .is_some()
    );
    let serialized = serde_json::to_value(saved.model()).unwrap();
    assert!(
        serialized["views"][gallery.to_string()]["parameters"]["plan"]
            .get("underlay")
            .is_none()
    );
    let encoded = serialized["views"][entry.to_string()]["parameters"]["plan"]["underlay"].clone();
    for value in [encoded.clone(), Value::Null] {
        let mut disguised = original.clone();
        disguised["views"][entry.to_string()]["parameters"]["plan"]["underlay"] = value;
        let before = disguised.clone();
        assert!(
            migrate(&mut disguised, 118)
                .unwrap_err()
                .to_string()
                .contains("schema 119")
        );
        assert_eq!(disguised, before);
    }
    for invalid in [
        Value::Null,
        json!({"base":upper,"direction":"LookDown"}),
        json!({"base":upper,"top":null,"direction":"Sideways"}),
        json!({"base":upper,"top":null,"direction":"LookUp","view":gallery}),
    ] {
        let mut malformed = serialized.clone();
        malformed["views"][entry.to_string()]["parameters"]["plan"]["underlay"] = invalid;
        assert!(serde_json::from_value::<Model>(malformed).is_err());
    }
}

#[test]
fn schema_44_phase_defaults_preserve_settings_and_reject_partial_data_atomically() {
    // Start with a frozen old document, then isolate the schema 44 -> 45 step.
    let mut legacy: Value = serde_json::from_str(FIXTURE).unwrap();
    migrate(&mut legacy, 2).unwrap();
    common::remove_opening_visibility(&mut legacy);
    common::reverse_wall_paths(&mut legacy);
    legacy["schema_version"] = 44.into();
    for (key, data) in legacy.as_object_mut().unwrap() {
        if key == "project" {
            data["header"]["schema_version"] = 44.into();
        } else if key != "extensions"
            && let Some(map) = data.as_object_mut()
        {
            for entity in map
                .values_mut()
                .filter(|value| value.get("header").is_some())
            {
                entity["header"]["schema_version"] = 44.into();
            }
        }
    }
    for view in legacy["views"].as_object_mut().unwrap().values_mut() {
        if let Some(plan) = view["parameters"]["plan"].as_object_mut() {
            plan.remove("target_phase");
            plan.remove("phase_filter");
            plan.insert("schema_version".into(), 2.into());
        }
    }
    let old_plan = &mut legacy["views"][PLAN]["parameters"]["plan"];
    old_plan["scale_denominator"] = 75.into();
    old_plan["basis"]["rotation"] = 0.3.into();
    old_plan["crop"] = json!({"min":{"x":-4.,"y":-3.},"max":{"x":9.,"y":8.}});
    let before = legacy.clone();
    migrate(&mut legacy, 44).unwrap();
    let model: Model = serde_json::from_value(legacy.clone()).unwrap();
    let p = model.views[&serde_json::from_value(json!(PLAN)).unwrap()]
        .parameters
        .plan
        .unwrap();
    assert_eq!(p.target_phase, model.latest_phase());
    assert_eq!(p.phase_filter, os_model::PhaseFilter::ShowAll);
    let mut restored = legacy["views"][PLAN]["parameters"]["plan"].clone();
    restored.as_object_mut().unwrap().remove("target_phase");
    restored.as_object_mut().unwrap().remove("phase_filter");
    restored["schema_version"] = 2.into();
    restored["visibility"]
        .as_object_mut()
        .unwrap()
        .remove("doors");
    restored["visibility"]
        .as_object_mut()
        .unwrap()
        .remove("windows");
    assert_eq!(restored, before["views"][PLAN]["parameters"]["plan"]);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("legacy44.osb");
    archive(&path, &before);
    let bytes = std::fs::read(&path).unwrap();
    let doc = ZipJsonStorage.open(&path).unwrap();
    assert_eq!(doc.model(), &model);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    ZipJsonStorage.save(&doc, &path).unwrap();
    assert_eq!(ZipJsonStorage.open(&path).unwrap().model(), &model);
    for field in ["target_phase", "phase_filter"] {
        let mut ambiguous = before.clone();
        ambiguous["views"][PLAN]["parameters"]["plan"][field] = Value::Null;
        let copy = ambiguous.clone();
        assert!(migrate(&mut ambiguous, 44).is_err());
        assert_eq!(ambiguous, copy);
        archive(&path, &copy);
        let bytes = std::fs::read(&path).unwrap();
        assert!(ZipJsonStorage.open(&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        let mut missing = legacy.clone();
        missing["views"][PLAN]["parameters"]["plan"]
            .as_object_mut()
            .unwrap()
            .remove(field);
        let copy = missing.clone();
        assert!(migrate(&mut missing, SCHEMA_VERSION).is_err());
        assert_eq!(missing, copy);
    }
}

fn archive(path: &Path, value: &Value) {
    let mut zip = ZipWriter::new(File::create(path).unwrap());
    zip.add_directory("assets/", SimpleFileOptions::default())
        .unwrap();
    zip.add_directory("previews/", SimpleFileOptions::default())
        .unwrap();
    let manifest = Manifest {
        format: "OpenStructure".into(),
        container_version: 2,
        schema_version: value["schema_version"].as_u64().unwrap() as u32,
        project_id: serde_json::from_value(value["project"]["header"]["id"].clone()).unwrap(),
        model_entry: "model.json".into(),
        units: "metres".into(),
    };
    zip.start_file("manifest.toml", SimpleFileOptions::default())
        .unwrap();
    zip.write_all(toml::to_string(&manifest).unwrap().as_bytes())
        .unwrap();
    zip.start_file("model.json", SimpleFileOptions::default())
        .unwrap();
    zip.write_all(serde_json::to_string(value).unwrap().as_bytes())
        .unwrap();
    zip.start_file("assets/vendor.bin", SimpleFileOptions::default())
        .unwrap();
    zip.write_all(&[0, 255, 1, 254]).unwrap();
    zip.finish().unwrap();
}

#[test]
fn frozen_schema_two_views_migrate_without_losing_identity_or_opaque_contents() {
    let mut value: Value = serde_json::from_str(FIXTURE).unwrap();
    let original = value.clone();
    migrate(&mut value, 2).unwrap();
    assert_eq!(value["schema_version"], SCHEMA_VERSION);
    assert_eq!(value["extensions"], original["extensions"]);
    assert_eq!(
        value["plugin_requirements"],
        original["plugin_requirements"]
    );
    let model: Model = serde_json::from_value(value.clone()).unwrap();
    model.validate().unwrap();
    for (id, view) in &model.views {
        let old = &original["views"][id.to_string()];
        assert_eq!(
            serde_json::to_value(&view.header.properties).unwrap(),
            old["header"]["properties"]
        );
        assert_eq!(
            serde_json::to_value(&view.header.relationships).unwrap(),
            old["header"]["relationships"]
        );
        assert_eq!(view.parameters.name, old["parameters"]["name"]);
        assert_eq!(
            serde_json::to_value(view.parameters.level).unwrap(),
            old["parameters"]["level"]
        );
        assert_eq!(view.parameters.settings_revision, 0);
        assert_eq!(
            view.parameters.plan,
            (view.parameters.kind == ViewKind::Plan).then(|| PlanSettings {
                target_phase: model.latest_phase(),
                ..PlanSettings::default()
            })
        );
    }
    let directory = tempfile::tempdir().unwrap();
    let old_path = directory.path().join("original.osb");
    archive(&old_path, &original);
    let bytes = std::fs::read(&old_path).unwrap();
    let document = ZipJsonStorage.open(&old_path).unwrap();
    assert_eq!(document.model(), &model);
    assert_eq!(
        document.auxiliary_files()["assets/vendor.bin"],
        [0, 255, 1, 254]
    );
    let new_path = directory.path().join("upgraded.osb");
    ZipJsonStorage.save(&document, &new_path).unwrap();
    let reopened = ZipJsonStorage.open(&new_path).unwrap();
    assert_eq!(reopened.model(), &model);
    assert_eq!(reopened.auxiliary_files(), document.auxiliary_files());
    assert_eq!(std::fs::read(&old_path).unwrap(), bytes);
}

#[test]
fn ambiguous_or_invalid_old_view_migration_is_atomic() {
    let source: Value = serde_json::from_str(FIXTURE).unwrap();
    for case in [
        "plan field",
        "revision field",
        "header",
        "kind",
        "missing level",
    ] {
        let mut value = source.clone();
        match case {
            "plan field" => value["views"][PLAN]["parameters"]["plan"] = json!({"vendor":true}),
            "revision field" => value["views"][PLAN]["parameters"]["settings_revision"] = json!(7),
            "header" => value["views"][PLAN]["header"]["schema_version"] = json!(3),
            "kind" => value["views"][PLAN]["parameters"]["kind"] = json!("FutureKind"),
            "missing level" => value["views"][PLAN]["parameters"]["level"] = json!(Id::new()),
            _ => unreachable!(),
        }
        let original = value.clone();
        assert!(migrate(&mut value, 2).is_err(), "{case}");
        assert_eq!(value, original, "{case}");
    }
}

#[test]
fn future_malformed_or_ambiguous_current_settings_are_rejected_without_replacing_a_file() {
    let mut source: Value = serde_json::from_str(FIXTURE).unwrap();
    migrate(&mut source, 2).unwrap();
    let directory = tempfile::tempdir().unwrap();
    for (index, field, bad) in [
        (
            0,
            "schema_version",
            json!(os_model::PLAN_SETTINGS_VERSION + 1),
        ),
        (1, "range", json!({"top":1,"cut":2,"bottom":0,"depth":-1})),
        (2, "scale_denominator", json!(0)),
        (
            3,
            "basis",
            json!({"origin":{"x":0,"y":0,"z":1},"rotation":0}),
        ),
        (
            4,
            "visibility",
            json!({"walls":true,"extensions":true,"unknown":true}),
        ),
        (5, "crop", json!({"min":{"x":2,"y":0},"max":{"x":1,"y":1}})),
        (6, "target_phase", json!(Id::new())),
        (7, "phase_filter", json!("FutureFilter")),
    ] {
        let mut value = source.clone();
        value["views"][PLAN]["parameters"]["plan"][field] = bad;
        let before = value.clone();
        assert!(migrate(&mut value, SCHEMA_VERSION).is_err());
        assert_eq!(value, before);
        let path = directory.path().join(format!("invalid-{index}.osb"));
        archive(&path, &value);
        let bytes = std::fs::read(&path).unwrap();
        assert!(ZipJsonStorage.open(&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }
}

#[test]
fn a_legacy_unassigned_plan_is_preserved_and_requires_explicit_level_assignment() {
    let mut value: Value = serde_json::from_str(FIXTURE).unwrap();
    migrate(&mut value, 2).unwrap();
    let mut document = Document::from_model(serde_json::from_value(value).unwrap()).unwrap();
    let id = document
        .model()
        .views
        .values()
        .find(|view| view.parameters.kind == ViewKind::Plan && view.parameters.level.is_none())
        .unwrap()
        .id();
    let original = document.model().clone();
    let mut parameters = document.model().views[&id].parameters.clone();
    parameters.name = "Assigned plan".into();
    assert!(
        document
            .execute(
                "Invalid",
                vec![Command::UpdateView {
                    id,
                    parameters: parameters.clone()
                }]
            )
            .is_err()
    );
    assert_eq!(document.model(), &original);
    parameters.level = document.model().levels.keys().next().copied();
    document
        .execute("Assign", vec![Command::UpdateView { id, parameters }])
        .unwrap();
    assert_eq!(document.model().views[&id].parameters.settings_revision, 1);
    assert!(document.undo());
    assert_eq!(document.model(), &original);
}
