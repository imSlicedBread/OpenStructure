use os_model::{Model, SCHEMA_VERSION};
use os_storage::migrate;
use serde_json::{Value, json};

#[test]
fn schema_84_adds_empty_marks_and_rejects_pre_85_mark_semantics_atomically() {
    let mut current: Value =
        serde_json::from_str(include_str!("fixtures/schema-40-opening-tags.json")).unwrap();
    migrate(&mut current, 40).unwrap();
    assert_eq!(current["schema_version"], json!(SCHEMA_VERSION));
    assert_eq!(current["opening_marks"], json!({}));
    let model: Model = serde_json::from_value(current.clone()).unwrap();
    model.validate().unwrap();

    let mut legacy = current.clone();
    legacy.as_object_mut().unwrap().remove("opening_marks");
    legacy["schema_version"] = 84.into();
    for (key, data) in legacy.as_object_mut().unwrap() {
        if key == "project" {
            data["header"]["schema_version"] = 84.into();
        } else if key != "extensions"
            && let Some(map) = data.as_object_mut()
        {
            for entity in map.values_mut().filter(|v| v.get("header").is_some()) {
                entity["header"]["schema_version"] = 84.into();
            }
        }
    }
    let mut upgraded = legacy.clone();
    migrate(&mut upgraded, 84).unwrap();
    assert_eq!(upgraded, current);

    for version in [40, 83, 84] {
        for mutation in 0..5 {
            let mut bad = legacy.clone();
            bad["schema_version"] = version.into();
            let expected = match mutation {
                0 => {
                    bad["opening_marks"] = json!({});
                    "opening marks require schema 85"
                }
                1 => {
                    bad["opening_marks"] = Value::Null;
                    "opening marks require schema 85"
                }
                2 => {
                    bad["opening_tags"] = json!({"example": {
                        "parameters": {"label_preset": "Mark"}
                    }});
                    "opening tag Mark preset requires schema 85"
                }
                3 => {
                    bad["schedules"] = json!({"example": {
                        "parameters": {"columns": ["Name", "Mark"]}
                    }});
                    "schedule Mark column requires schema 85"
                }
                _ => {
                    bad["group_definitions"] = json!({"example": {
                        "parameters": {"template": {"opening_tags": {"tag": {
                            "parameters": {"label_preset": "Mark"}
                        }}}}
                    }});
                    "opening tag Mark preset requires schema 85"
                }
            };
            let before = bad.clone();
            let error = migrate(&mut bad, version).unwrap_err().to_string();
            assert!(error.contains(expected), "{error}");
            assert_eq!(bad, before);
        }
    }
    current.as_object_mut().unwrap().remove("opening_marks");
    assert!(serde_json::from_value::<Model>(current).is_err());
}
