use os_core::Id;
use os_document::Document;
use os_model::{
    Model, PhaseFilter, SCHEMA_VERSION, Schedule, ScheduleCategory, ScheduleParams, SchedulePhase,
    View, ViewParams,
};
use os_storage::{StorageBackend, ZipJsonStorage, migrate};
use serde_json::{Value, json};

fn fixture() -> (Value, Id, Id) {
    let mut model = Model::new("Combined phase presets");
    let level = *model.levels.keys().next().unwrap();
    let view = View::new("core.view", ViewParams::floor_plan("Plan", level));
    let view_id = view.id();
    model.views.insert(view_id, view);
    let mut parameters = ScheduleParams::new("Openings", ScheduleCategory::All);
    parameters.phase = SchedulePhase::PhaseAware {
        target: None,
        filter: PhaseFilter::ShowAll,
    };
    let schedule = Schedule::new("core.schedule", parameters);
    let schedule_id = schedule.id();
    model.schedules.insert(schedule_id, schedule);
    model.validate().unwrap();
    (serde_json::to_value(model).unwrap(), view_id, schedule_id)
}

fn headers(value: &mut Value, version: u32) {
    for view in value["views"].as_object_mut().unwrap().values_mut() {
        let parameters = view["parameters"].as_object_mut().unwrap();
        if version < 91 {
            parameters.remove("perspective");
        } else if parameters.get("kind").and_then(Value::as_str) == Some("Perspective") {
            parameters
                .entry("perspective")
                .or_insert_with(|| serde_json::json!({"phase":{"mode":"legacy_unphased"}}));
        }
    }

    value["schema_version"] = version.into();
    for (name, data) in value.as_object_mut().unwrap() {
        if name == "project" {
            data["header"]["schema_version"] = version.into();
        } else if name != "extensions"
            && let Some(map) = data.as_object_mut()
        {
            for entity in map.values_mut().filter(|v| v.get("header").is_some()) {
                entity["header"]["schema_version"] = version.into();
            }
        }
    }
}

#[test]
fn combined_filters_require_schema90_at_plan_and_schedule_fields_atomically() {
    let (current, view, schedule) = fixture();
    for version in [45, 88, 89] {
        for filter in [
            "ShowComplete",
            "ShowExistingAndDemolished",
            "ShowNewAndDemolished",
        ] {
            for plan in [true, false] {
                let mut old = current.clone();
                headers(&mut old, version);
                if plan {
                    old["views"][view.to_string()]["parameters"]["plan"]["phase_filter"] =
                        filter.into();
                } else {
                    old["schedules"][schedule.to_string()]["parameters"]["phase"]["filter"] =
                        filter.into();
                }
                let before = old.clone();
                let error = migrate(&mut old, version).unwrap_err().to_string();
                assert!(
                    error.contains(if plan {
                        "combined plan phase filters require schema 90"
                    } else {
                        "combined schedule phase filters require schema 90"
                    }),
                    "{error}"
                );
                assert_eq!(old, before);
            }
        }
    }
}

#[test]
fn legacy_filter_defaults_and_opaque_combined_values_survive_schema89_migration() {
    let (mut old, view, schedule) = fixture();
    headers(&mut old, 89);
    let opaque = json!({"plan":{"phase_filter":"ShowComplete"},
        "phase":{"filter":"ShowExistingAndDemolished"},"filter":"ShowNewAndDemolished"});
    old["project"]["header"]["properties"]["opaque"] = opaque.clone();
    old["views"][view.to_string()]["header"]["properties"]["opaque"] = opaque.clone();
    old["schedules"][schedule.to_string()]["header"]["properties"]["opaque"] = opaque;
    let mut expected = old.clone();
    headers(&mut expected, SCHEMA_VERSION);
    migrate(&mut old, 89).unwrap();
    assert_eq!(old, expected);
}

#[test]
fn combined_plan_and_schedule_presets_persist_in_schema90() {
    let (base, view, schedule) = fixture();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("phase-presets.osb");
    for filter in PhaseFilter::PRESETS {
        let mut value = base.clone();
        value["views"][view.to_string()]["parameters"]["plan"]["phase_filter"] =
            serde_json::to_value(filter).unwrap();
        value["schedules"][schedule.to_string()]["parameters"]["phase"]["filter"] =
            serde_json::to_value(filter).unwrap();
        let before = value.clone();
        migrate(&mut value, SCHEMA_VERSION).unwrap();
        assert_eq!(value, before);
        let model: Model = serde_json::from_value(value).unwrap();
        let document = Document::from_model(model).unwrap();
        ZipJsonStorage.save(&document, &path).unwrap();
        assert_eq!(
            ZipJsonStorage.open(&path).unwrap().model(),
            document.model()
        );
    }
}
