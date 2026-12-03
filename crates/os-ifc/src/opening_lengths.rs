use crate::step;
use os_core::{Id, Result, ensure};
use os_model::{LengthParameterParams, OpeningTypeLengthBindings, OpeningTypeParams};

pub(super) const LENGTH_SET_NAME: &str = "OpenStructure_LengthParameters";

pub(super) struct OpeningLengthMetadata {
    pub(super) literals: [f64; 3],
    pub(super) bindings: OpeningTypeLengthBindings,
}

pub(super) fn encode_length_parameter_description(
    id: Id,
    params: &LengthParameterParams,
) -> String {
    let mut description = format!(
        "OpenStructure.LengthParameter.v1;id={};literal={:?}",
        step::guid(id),
        params.value
    );
    if let Some(formula) = &params.formula {
        description.push_str(";formula=");
        description.push_str(formula);
    }
    description
}

fn finite_decimal(text: &str) -> Result<f64> {
    let value = text
        .parse::<f64>()
        .map_err(|_| step::bad("invalid Length fallback"))?;
    ensure(
        value.is_finite() && text == format!("{value:?}"),
        "IFC: invalid Length fallback",
    )?;
    Ok(value)
}

pub(super) fn decode_length_parameter_description(text: &str) -> Result<(Id, f64, Option<String>)> {
    let (id, value) = text
        .strip_prefix("OpenStructure.LengthParameter.v1;id=")
        .and_then(|text| text.split_once(";literal="))
        .ok_or_else(|| step::bad("unsupported Length parameter description"))?;
    let (literal, formula) = value
        .split_once(";formula=")
        .map_or((value, None), |(literal, formula)| {
            (literal, Some(formula.to_owned()))
        });
    Ok((step::identity(id)?, finite_decimal(literal)?, formula))
}

fn encode_length_id(id: Option<Id>) -> String {
    id.map_or_else(|| "none".into(), step::guid)
}

fn decode_length_id(text: &str) -> Result<Option<Id>> {
    if text == "none" {
        Ok(None)
    } else {
        Ok(Some(step::identity(text)?))
    }
}

pub(super) fn encode_opening_length_bindings(
    raw: &OpeningTypeParams,
    bindings: OpeningTypeLengthBindings,
) -> String {
    format!(
        "{:?},{:?},{:?},{},{},{}",
        raw.width,
        raw.height,
        raw.sill,
        encode_length_id(bindings.width),
        encode_length_id(bindings.height),
        encode_length_id(bindings.sill)
    )
}

pub(super) fn split_opening_length_bindings(
    text: &str,
) -> Result<(&str, Option<OpeningLengthMetadata>)> {
    let Some((base, fields)) = text.split_once(";lengths=") else {
        return Ok((text, None));
    };
    ensure(
        base.starts_with("OpenStructure.Type.v3;"),
        "IFC: opening Length bindings require v3 type dimensions",
    )?;
    let fields = fields.splitn(7, ',').collect::<Vec<_>>();
    let [width, height, sill, width_id, height_id, sill_id] = fields.as_slice() else {
        return Err(step::bad("malformed opening Length bindings"));
    };
    let literals = [
        finite_decimal(width)?,
        finite_decimal(height)?,
        finite_decimal(sill)?,
    ];
    let bindings = OpeningTypeLengthBindings {
        width: decode_length_id(width_id)?,
        height: decode_length_id(height_id)?,
        sill: decode_length_id(sill_id)?,
    };
    ensure(
        bindings != OpeningTypeLengthBindings::default()
            && literals.iter().all(|value| *value >= 0.),
        "IFC: empty Length bindings or invalid type literal",
    )?;
    Ok((base, Some(OpeningLengthMetadata { literals, bindings })))
}

pub(super) fn encode_accessory_binding_ids(ids: [Option<Id>; 4]) -> String {
    ids.map(encode_length_id).join(",")
}

pub(super) fn decode_accessory_binding_ids(text: &str) -> Result<[Option<Id>; 4]> {
    let ids = text.splitn(5, ',').collect::<Vec<_>>();
    let [x, y, depth, offset] = ids.as_slice() else {
        return Err(step::bad("malformed accessory Length bindings"));
    };
    let ids = [
        decode_length_id(x)?,
        decode_length_id(y)?,
        decode_length_id(depth)?,
        decode_length_id(offset)?,
    ];
    ensure(
        ids.iter().any(Option::is_some),
        "IFC: empty accessory Length bindings",
    )?;
    Ok(ids)
}
