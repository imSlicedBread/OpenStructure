//! Frozen schema90 -> 91 Perspective phase upgrade.
use super::{Result, ensure, storage};
use serde_json::{Value, json};

pub(super) fn reject_premature(model: &Value, from: u32) -> Result<()> {
    if from >= 91 {
        return Ok(());
    }
    for view in model["views"]
        .as_object()
        .into_iter()
        .flat_map(|map| map.values())
    {
        ensure(
            view["parameters"].get("perspective").is_none(),
            "perspective settings require schema 91",
        )?;
    }
    Ok(())
}

pub(super) fn upgrade_views(model: &mut Value) -> Result<()> {
    let views = model["views"]
        .as_object_mut()
        .ok_or_else(|| storage("missing views"))?;
    for view in views.values_mut() {
        let parameters = view["parameters"]
            .as_object_mut()
            .ok_or_else(|| storage("invalid view parameters"))?;
        ensure(
            !parameters.contains_key("perspective"),
            "ambiguous legacy perspective settings",
        )?;
        if parameters.get("kind").and_then(Value::as_str) == Some("Perspective") {
            parameters.insert(
                "perspective".into(),
                json!({"phase":{"mode":"legacy_unphased"}}),
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frozen_upgrade_does_not_use_current_constructor_defaults_or_touch_opaque_fields() {
        let mut old = json!({"views":{
            "3d":{"parameters":{"kind":"Perspective","name":"Legacy 3D","level":null},
                "header":{"properties":{"perspective":{"phase":{"mode":"future"}}}}},
            "plan":{"parameters":{"kind":"Plan","name":"Plan","plan":{"phase_filter":"ShowAll"}}}
        }});
        let mut expected = old.clone();
        expected["views"]["3d"]["parameters"]["perspective"] =
            json!({"phase":{"mode":"legacy_unphased"}});
        upgrade_views(&mut old).unwrap();
        assert_eq!(old, expected);
    }
}
