//! Strict frozen elevation v1 wire upgrade; never infer old constructor defaults.
use super::{Result, ensure, storage};
use serde_json::{Value, json};

const V1_FIELDS: [&str; 7] = [
    "schema_version",
    "host",
    "side",
    "min_station",
    "max_station",
    "bottom_elevation",
    "top_elevation",
];

pub(super) fn reject_premature(model: &Value, from: u32) -> Result<()> {
    if from >= 89 {
        return Ok(());
    }
    for view in model["views"]
        .as_object()
        .into_iter()
        .flat_map(|views| views.values())
    {
        if let Some(elevation) = view["parameters"].get("elevation").filter(|v| !v.is_null()) {
            ensure(
                elevation.get("phase").is_none(),
                "elevation phase settings require schema 89",
            )?;
            ensure(
                elevation["schema_version"] == 1,
                "elevation settings version does not match source schema",
            )?;
        }
    }
    Ok(())
}

pub(super) fn upgrade_v1(value: &Value) -> Result<Value> {
    let object = value
        .as_object()
        .ok_or_else(|| storage("invalid legacy elevation"))?;
    ensure(
        object.len() == V1_FIELDS.len() && V1_FIELDS.iter().all(|key| object.contains_key(*key)),
        "invalid or ambiguous v1 elevation fields",
    )?;
    ensure(
        value["schema_version"] == 1,
        "expected elevation settings v1",
    )?;
    let mut next = value.clone();
    next["schema_version"] = 2.into();
    next["phase"] = json!({"mode":"legacy_unphased"});
    let settings: os_model::ElevationViewSettings =
        serde_json::from_value(next.clone()).map_err(storage)?;
    settings.validate()?;
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frozen_v1_upgrades_only_explicit_legacy_wire_and_rejects_missing_or_extra_fields() {
        let old = json!({"schema_version":1,
            "host":"00000000-0000-4000-8000-000000000001", "side":"Right",
            "min_station":-0.5,"max_station":9.0,"bottom_elevation":-1.0,"top_elevation":5.0});
        let mut expected = old.clone();
        expected["schema_version"] = 2.into();
        expected["phase"] = json!({"mode":"legacy_unphased"});
        assert_eq!(upgrade_v1(&old).unwrap(), expected);
        for field in V1_FIELDS {
            let mut missing = old.clone();
            missing.as_object_mut().unwrap().remove(field);
            assert!(upgrade_v1(&missing).is_err(), "{field}");
        }
        for field in ["phase", "unknown"] {
            let mut extra = old.clone();
            extra[field] = Value::Null;
            assert!(upgrade_v1(&extra).is_err(), "{field}");
        }
    }
}
