use crate::{decode_profile_ring, encode_profile_ring, opening_lengths, step};
use os_core::{Id, Point2, Result, ensure};
use os_model::{OpeningAttachment, OpeningExtrusion, OpeningFamily};
use std::{collections::BTreeSet, fmt::Write};

pub(super) fn accessory_role_name(id: Id) -> String {
    format!("Accessory:{}", step::guid(id))
}

pub(super) fn parse_accessory_role(name: &str) -> Result<Id> {
    let id = name
        .strip_prefix("Accessory:")
        .ok_or_else(|| step::bad("unsupported opening material role"))?;
    step::identity(id)
}

pub(super) fn encode_opening_accessories(accessories: &[OpeningExtrusion]) -> Option<String> {
    if accessories.is_empty() {
        return None;
    }
    let records: Vec<_> = accessories
        .iter()
        .map(|part| {
            let mut name = String::with_capacity(part.name.len() * 2);
            for byte in part.name.as_bytes() {
                write!(name, "{byte:02X}").expect("writing to a String cannot fail");
            }
            let mut record = format!(
                "{},{name},{:?},{:?},{:?},{:?},{:?},{}",
                step::guid(part.id),
                part.attachment,
                part.depth,
                part.normal_offset,
                part.position.x,
                part.position.y,
                encode_profile_ring(&part.profile)
            );
            let bindings = part.bindings;
            if bindings != Default::default() {
                record.push('~');
                record.push_str(&opening_lengths::encode_accessory_binding_ids([
                    bindings.x,
                    bindings.y,
                    bindings.depth,
                    bindings.normal_offset,
                ]));
            }
            record
        })
        .collect();
    Some(records.join("|"))
}

fn decode_name(text: &str) -> Result<String> {
    ensure(
        (2..=256).contains(&text.len())
            && text.len().is_multiple_of(2)
            && text
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'A'..=b'F').contains(&byte)),
        "IFC: invalid opening accessory name encoding",
    )?;
    let bytes = text
        .as_bytes()
        .chunks_exact(2)
        .map(|hex| {
            let hex = std::str::from_utf8(hex).map_err(|_| step::bad("invalid accessory name"))?;
            u8::from_str_radix(hex, 16).map_err(|_| step::bad("invalid accessory name"))
        })
        .collect::<Result<Vec<_>>>()?;
    String::from_utf8(bytes).map_err(|_| step::bad("opening accessory name is not valid UTF-8"))
}

fn dimension(text: &str) -> Result<f64> {
    let value = text
        .parse::<f64>()
        .map_err(|_| step::bad("invalid opening accessory dimension"))?;
    ensure(
        value.is_finite() && text == format!("{value:?}"),
        "IFC: invalid opening accessory dimension",
    )?;
    Ok(value)
}

fn decode_accessory(record: &str) -> Result<OpeningExtrusion> {
    let (record, bindings) = if let Some((record, bindings)) = record.split_once('~') {
        (
            record,
            opening_lengths::decode_accessory_binding_ids(bindings)?,
        )
    } else {
        (record, [None; 4])
    };
    let [x_binding, y_binding, depth_binding, offset_binding] = bindings;
    let fields = record.splitn(8, ',').collect::<Vec<_>>();
    let [id, name, attachment, depth, normal, x, y, profile] = fields.as_slice() else {
        return Err(step::bad("missing opening accessory fields"));
    };
    let attachment = match *attachment {
        "OpeningFixed" => OpeningAttachment::OpeningFixed,
        "PrimaryPanel" => OpeningAttachment::PrimaryPanel,
        "MovingSash" => OpeningAttachment::MovingSash,
        "StartSash" => OpeningAttachment::StartSash,
        "EndSash" => OpeningAttachment::EndSash,
        "ActiveLeaf" => OpeningAttachment::ActiveLeaf,
        "InactiveLeaf" => OpeningAttachment::InactiveLeaf,
        _ => return Err(step::bad("unsupported opening accessory attachment")),
    };
    let part = OpeningExtrusion {
        id: step::identity(id)?,
        name: decode_name(name)?,
        attachment,
        profile: decode_profile_ring(profile)?,
        position: Point2::new(dimension(x)?, dimension(y)?),
        depth: dimension(depth)?,
        normal_offset: dimension(normal)?,
        bindings: os_model::OpeningExtrusionBindings {
            x: x_binding,
            y: y_binding,
            depth: depth_binding,
            normal_offset: offset_binding,
        },
        material: None,
    };
    part.validate()?;
    Ok(part)
}

pub(super) fn split_opening_accessories(text: &str) -> Result<(&str, Vec<OpeningExtrusion>)> {
    let Some((base, metadata)) = text.split_once(";accessories=") else {
        return Ok((text, Vec::new()));
    };
    ensure(
        base.starts_with("OpenStructure.Type.v3;"),
        "IFC: opening accessories require v3 type dimensions",
    )?;
    let mut accessories = Vec::new();
    let mut ids = BTreeSet::new();
    for record in metadata.split('|') {
        ensure(
            accessories.len() < OpeningFamily::MAX_EXTRUSIONS,
            "IFC: too many opening accessories",
        )?;
        let part = decode_accessory(record)?;
        ensure(
            ids.insert(part.id),
            "IFC: repeated opening accessory identity",
        )?;
        accessories.push(part);
    }
    Ok((base, accessories))
}
