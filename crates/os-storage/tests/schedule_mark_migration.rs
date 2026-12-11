use os_model::{Model, SCHEMA_VERSION};
use os_storage::migrate;
use serde_json::{Value, json};

const SCHEDULE: &str = "00000000-0000-4000-8000-000000000071";

#[test]
fn lifecycle_schedule_fields_require_schema_87_and_migrate_headers_only() {
    let mut current: Value =
        serde_json::from_str(include_str!("fixtures/schema-41-schedule-filters.json")).unwrap();
    migrate(&mut current, 41).unwrap();
    current["schedules"][SCHEDULE]["header"]["properties"]["opaque"] =
        json!({"columns":["CreatedIn"], "filters":[{"kind":"demolished_in","phase":null}]});
    let mut old = current.clone();
    headers(&mut old, 86);
    let mut upgraded = old.clone();
    migrate(&mut upgraded, 86).unwrap();
    assert_eq!(upgraded["schema_version"], SCHEMA_VERSION);
    assert_eq!(upgraded, current);
    for (key, value) in [
        ("columns", json!(["CreatedIn"])),
        ("columns", json!(["DemolishedIn"])),
        ("sort", json!("CreatedIn")),
        ("sort", json!("DemolishedIn")),
        ("filters", json!([{"kind":"created_in","phase":SCHEDULE}])),
        ("filters", json!([{"kind":"demolished_in","phase":null}])),
    ] {
        let mut bad = old.clone();
        bad["schedules"][SCHEDULE]["parameters"][key] = value;
        let original = bad.clone();
        assert!(
            migrate(&mut bad, 86)
                .unwrap_err()
                .to_string()
                .contains("require schema 87")
        );
        assert_eq!(bad, original);
    }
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
            for entity in map
                .values_mut()
                .filter(|entity| entity.get("header").is_some())
            {
                entity["header"]["schema_version"] = version.into();
            }
        }
    }
}

#[test]
fn schedule_mark_sort_and_text_filters_require_schema_86_atomically() {
    let mut current: Value =
        serde_json::from_str(include_str!("fixtures/schema-41-schedule-filters.json")).unwrap();
    migrate(&mut current, 41).unwrap();
    // Schema 85 Mark columns remain legal, and opaque metadata is untouched.
    current["schedules"][SCHEDULE]["parameters"]["columns"] = json!(["Name", "Mark"]);
    current["schedules"][SCHEDULE]["header"]["properties"]["opaque"] =
        json!({"sort":"Mark", "filters":[{"kind":"text", "field":"mark"}]});
    let mut old = current.clone();
    headers(&mut old, 85);
    let mut upgraded = old.clone();
    migrate(&mut upgraded, 85).unwrap();
    assert_eq!(upgraded, current);

    for version in [41, 84, 85] {
        for mark_sort in [false, true] {
            let mut bad = old.clone();
            headers(&mut bad, version);
            let parameters = &mut bad["schedules"][SCHEDULE]["parameters"];
            let expected = if mark_sort {
                parameters["sort"] = "Mark".into();
                "schedule Mark sort requires schema 86"
            } else {
                parameters["filters"] = json!([
                    {"kind":"text", "field":"mark", "operator":"contains", "value":"D-"}
                ]);
                "schedule mark text filter requires schema 86"
            };
            let before = bad.clone();
            assert!(
                migrate(&mut bad, version)
                    .unwrap_err()
                    .to_string()
                    .contains(expected)
            );
            assert_eq!(bad, before);
        }
    }

    let mut bad_header = old;
    bad_header["project"]["header"]["schema_version"] = 84.into();
    let before = bad_header.clone();
    assert!(migrate(&mut bad_header, 85).is_err());
    assert_eq!(bad_header, before);

    current["schedules"][SCHEDULE]["parameters"]["sort"] = "Mark".into();
    current["schedules"][SCHEDULE]["parameters"]["filters"] = json!([
        {"kind":"text", "field":"mark", "operator":"starts_with", "value":"D-"}
    ]);
    let model: Model = serde_json::from_value(current.clone()).unwrap();
    model.validate().unwrap();
    let mut reopened = current.clone();
    migrate(&mut reopened, SCHEMA_VERSION).unwrap();
    assert_eq!(reopened, current);
}
