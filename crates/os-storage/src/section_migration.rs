//! Frozen section wire upgrades. Current constructor defaults never author old schemas.
use super::{Result, ensure, storage};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const V2_FIELDS: [&str; 11] = [
    "schema_version",
    "start",
    "end",
    "bottom_elevation",
    "top_elevation",
    "side",
    "mode",
    "far_depth",
    "min_station",
    "max_station",
    "scale_denominator",
];

pub(super) fn reject_premature(model: &Value, from: u32) -> Result<()> {
    if from >= 88 {
        return Ok(());
    }
    for view in model["views"]
        .as_object()
        .into_iter()
        .flat_map(|views| views.values())
    {
        if let Some(section) = view["parameters"].get("section").filter(|s| !s.is_null()) {
            ensure(
                section.get("phase").is_none(),
                "section phase settings require schema 88",
            )?;
            ensure(
                section["schema_version"] == if from < 68 { 1 } else { 2 },
                "section settings version does not match source schema",
            )?;
        }
    }
    Ok(())
}

fn validate_v2(value: &Value) -> Result<()> {
    let object = value
        .as_object()
        .ok_or_else(|| storage("invalid legacy section"))?;
    ensure(
        object.len() == V2_FIELDS.len() && V2_FIELDS.iter().all(|key| object.contains_key(*key)),
        "invalid or ambiguous v2 section fields",
    )?;
    ensure(value["schema_version"] == 2, "expected section settings v2")?;
    // Use current geometry validation only on a disposable upgraded copy.
    let mut check = value.clone();
    check["schema_version"] = os_model::SECTION_SETTINGS_VERSION.into();
    check["phase"] = json!({"mode":"legacy_unphased"});
    let settings: os_model::SectionViewSettings = serde_json::from_value(check).map_err(storage)?;
    settings.validate()
}

pub(super) fn upgrade_v2(value: &Value) -> Result<Value> {
    validate_v2(value)?;
    let mut next = value.clone();
    next["schema_version"] = 3.into();
    next["phase"] = json!({"mode":"legacy_unphased"});
    Ok(next)
}

pub(super) fn upgrade_v1(value: &Value) -> Result<Value> {
    #[derive(Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Legacy {
        schema_version: u32,
        start: Value,
        end: Value,
        bottom_elevation: f64,
        top_elevation: f64,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Point {
        x: f64,
        y: f64,
    }
    let old: Legacy = serde_json::from_value(value.clone()).map_err(storage)?;
    ensure(old.schema_version == 1, "ambiguous legacy section settings")?;
    let start: Point = serde_json::from_value(old.start.clone()).map_err(storage)?;
    let end: Point = serde_json::from_value(old.end.clone()).map_err(storage)?;
    let next = json!({
        "schema_version": 2,
        "start": old.start,
        "end": old.end,
        "bottom_elevation": value["bottom_elevation"],
        "top_elevation": value["top_elevation"],
        "side": "Left",
        "mode": "CutOnly",
        "far_depth": 30.0,
        "min_station": 0.0,
        "max_station": (end.x - start.x).hypot(end.y - start.y),
        "scale_denominator": 100.0,
    });
    validate_v2(&next)?;
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn v1_upgrade_is_frozen_v2_without_current_phase_defaults() {
        let old = json!({"schema_version":1,"start":{"x":0,"y":0},"end":{"x":3,"y":4},
            "bottom_elevation":-1,"top_elevation":8});
        let next = upgrade_v1(&old).unwrap();
        assert_eq!(
            next,
            json!({"schema_version":2,"start":{"x":0,"y":0},"end":{"x":3,"y":4},
            "bottom_elevation":-1,"top_elevation":8,"side":"Left","mode":"CutOnly",
            "far_depth":30.0,"min_station":0.0,"max_station":5.0,"scale_denominator":100.0})
        );
        assert!(next.get("phase").is_none());
        let current = upgrade_v2(&next).unwrap();
        assert_eq!(current["schema_version"], 3);
        assert_eq!(current["phase"], json!({"mode":"legacy_unphased"}));
    }
}
