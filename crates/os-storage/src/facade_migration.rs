//! Frozen facade v1 wire upgrade. Never author historical schemas via constructors.
use super::{Result, ensure, storage};
use serde_json::{Value, json};

const V1_FIELDS: [&str; 11] = [
    "schema_version",
    "origin",
    "axis",
    "side",
    "marker_length",
    "min_station",
    "max_station",
    "bottom_elevation",
    "top_elevation",
    "near_depth",
    "far_depth",
];

pub(super) fn reject_premature(model: &Value, from: u32) -> Result<()> {
    if from >= 90 {
        return Ok(());
    }
    for view in model["views"]
        .as_object()
        .into_iter()
        .flat_map(|views| views.values())
    {
        if let Some(facade) = view["parameters"].get("facade").filter(|v| !v.is_null()) {
            ensure(
                facade.get("phase").is_none(),
                "facade phase settings require schema 90",
            )?;
            ensure(
                facade["schema_version"] == 1,
                "facade settings version does not match source schema",
            )?;
        }
    }
    Ok(())
}

pub(super) fn upgrade_v1(value: &Value) -> Result<Value> {
    let object = value
        .as_object()
        .ok_or_else(|| storage("invalid legacy facade"))?;
    ensure(
        object.len() == V1_FIELDS.len() && V1_FIELDS.iter().all(|key| object.contains_key(*key)),
        "invalid or ambiguous v1 facade fields",
    )?;
    ensure(value["schema_version"] == 1, "expected facade settings v1")?;
    let mut next = value.clone();
    next["schema_version"] = 2.into();
    next["phase"] = json!({"mode":"legacy_unphased"});
    let settings: os_model::FacadeViewSettings =
        serde_json::from_value(next.clone()).map_err(storage)?;
    settings.validate()?;
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frozen_v1_upgrade_preserves_values_and_requires_exact_strict_fields() {
        let old = json!({"schema_version":1,"origin":{"x":3.0,"y":7.0},
            "axis":{"x":0.6,"y":0.8},"side":"Right","marker_length":10.0,
            "min_station":-1.0,"max_station":12.0,"bottom_elevation":-2.0,
            "top_elevation":20.0,"near_depth":0.0,"far_depth":30.0});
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
            assert!(upgrade_v1(&extra).is_err());
        }
        let mut nested = old;
        nested["axis"]["z"] = 0.into();
        assert!(upgrade_v1(&nested).is_err());
    }
}
