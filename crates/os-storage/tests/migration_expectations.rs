mod common;

use serde_json::json;

#[test]
fn native_header_expectation_preserves_opaque_payloads_and_existing_hides() {
    let opaque = json!({"header":{"schema_version":73},"version":9,
        "parameters":{"schema_version":73,"plan_hidden_openings":{"keep":["opaque"]}}});
    let mut expected = json!({
        "schema_version":73,
        "project":{"header":{"schema_version":73,"properties":opaque}},
        "views":{"view":{"header":{"schema_version":73},"parameters":opaque}},
        "extensions":{"plugin":opaque}
    });
    common::current_native_headers(&mut expected);
    assert_eq!(expected["schema_version"], os_model::SCHEMA_VERSION);
    assert_eq!(
        expected["project"]["header"]["schema_version"],
        os_model::SCHEMA_VERSION
    );
    assert_eq!(
        expected["views"]["view"]["header"]["schema_version"],
        os_model::SCHEMA_VERSION
    );
    assert_eq!(expected["project"]["header"]["properties"], opaque);
    assert_eq!(expected["views"]["view"]["parameters"], opaque);
    assert_eq!(expected["extensions"]["plugin"], opaque);
    assert_eq!(expected["plan_hidden_openings"], json!({}));
    expected["plan_hidden_openings"] = json!({"view":["opening"]});
    let before = expected.clone();
    common::current_native_headers(&mut expected);
    assert_eq!(expected, before);
}

#[test]
fn perspective_expectation_adds_only_legacy_all_and_preserves_saved_pins_and_opaque_data() {
    let pin = json!({"phase":{"mode":"pinned","phase":"00000000-0000-4000-8000-000000000001"}});
    let opaque = json!({"perspective":{"phase":{"mode":"future"}}});
    let mut value = json!({
        "views":{
            "legacy":{"parameters":{"kind":"Perspective","name":"3D"},"header":{"properties":opaque}},
            "pinned":{"parameters":{"kind":"Perspective","perspective":pin}},
            "plan":{"parameters":{"kind":"Plan","plan":{"phase_filter":"ShowAll"}}}
        },
        "extensions":{"plugin":opaque}
    });
    let mut expected = value.clone();
    expected["views"]["legacy"]["parameters"]["perspective"] =
        json!({"phase":{"mode":"legacy_unphased"}});
    common::apply_perspective_defaults(&mut value);
    assert_eq!(value, expected);
    common::apply_perspective_defaults(&mut value);
    assert_eq!(value, expected);
}
