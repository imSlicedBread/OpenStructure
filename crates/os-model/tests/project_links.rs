use os_core::Id;
use os_model::*;
use std::collections::BTreeMap;

fn parameters(model: &Model) -> ProjectLinkParams {
    ProjectLinkParams {
        room_bounding: false,
        room_level_map: BTreeMap::new(),
        relative_path: "../coordination/Structure.osb".into(),
        source_project: Id::new(),
        source_sha256: "ab".repeat(32),
        phase_map: BTreeMap::from([(model.latest_phase().unwrap(), Id::new())]),
        translation: [1., 2., 3.],
        yaw: 0.5,
    }
}

#[test]
fn project_link_paths_are_portable_relative_osb_and_allow_reviewed_parent_components() {
    for path in [
        "Structure.osb",
        "../Structure.osb",
        "../../Shared/構造.OSB",
        "./Models/Structure.osb",
        "模型/linked file.osb",
    ] {
        validate_project_link_path(path).unwrap();
    }
    for path in [
        "",
        "/Structure.osb",
        "//server/share.osb",
        "C:/Structure.osb",
        "C:Structure.osb",
        "C:\\Structure.osb",
        "models\\Structure.osb",
        "file:///x.osb",
        "x.osb:stream",
        "a//x.osb",
        "a/",
        "a/..",
        "a/.",
        "a.ifc",
        ".osb",
        "a.osb/child",
        "a/child.osb ",
        "a./child.osb",
        "CON.osb",
        "aux/file.osb",
        "COM1.osb",
        "x?.osb",
        "x*.osb",
        "x\n.osb",
        "x\0.osb",
    ] {
        assert!(validate_project_link_path(path).is_err(), "{path:?}");
    }
    assert!(
        validate_project_link_path(&format!("{}.osb", "a".repeat(MAX_PROJECT_LINK_PATH_BYTES)))
            .is_err()
    );
}

#[test]
fn links_default_to_empty_omit_empty_wire_and_keep_source_identity_outside_host_graph() {
    let mut model = Model::new("Links");
    assert!(model.project_links.is_empty());
    let wire = serde_json::to_value(&model).unwrap();
    assert!(wire.get("project_links").is_none());
    let decoded: Model = serde_json::from_value(wire).unwrap();
    decoded.validate().unwrap();
    let link = ProjectLink::new("core.project_link", parameters(&model));
    let id = link.id();
    model.project_links.insert(id, link.clone());
    model.validate().unwrap();
    let wire = serde_json::to_value(&model).unwrap();
    assert!(wire["project_links"].get(id.to_string()).is_some());
    assert_eq!(serde_json::from_value::<Model>(wire).unwrap(), model);
    for field in [
        "relative_path",
        "room_bounding",
        "source_project",
        "source_sha256",
        "phase_map",
        "translation",
        "yaw",
    ] {
        let mut wire = serde_json::to_value(&link.parameters).unwrap();
        wire.as_object_mut().unwrap().remove(field);
        assert!(
            serde_json::from_value::<ProjectLinkParams>(wire).is_err(),
            "{field}"
        );
    }
    let mut unknown = serde_json::to_value(&link.parameters).unwrap();
    unknown["unknown"] = true.into();
    assert!(serde_json::from_value::<ProjectLinkParams>(unknown).is_err());
}

#[test]
fn project_link_validation_checks_digest_source_host_phases_bounds_and_native_identity() {
    let model = Model::new("Validation");
    let valid = parameters(&model);
    for digest in ["01".repeat(32), "AB".repeat(32)] {
        let mut p = valid.clone();
        p.source_sha256 = digest;
        p.validate(&model).unwrap();
    }
    for case in 0..12 {
        let mut p = valid.clone();
        match case {
            0 => p.source_project = Id(Default::default()),
            1 => p.source_project = model.project.id(),
            2 => p.source_sha256 = "0".repeat(63),
            3 => p.source_sha256 = "z".repeat(64),
            4 => p.translation[0] = f64::NAN,
            5 => p.translation[1] = f64::INFINITY,
            6 => p.translation[2] = MAX_PROJECT_LINK_TRANSFORM + 1.,
            7 => p.yaw = f64::NAN,
            8 => p.yaw = MAX_PROJECT_LINK_TRANSFORM + 1.,
            9 => {
                p.phase_map.insert(Id::new(), Id::new());
            }
            10 => {
                p.phase_map
                    .insert(model.latest_phase().unwrap(), Id(Default::default()));
            }
            _ => p.relative_path = "/absolute.osb".into(),
        }
        assert!(p.validate(&model).is_err(), "{case}");
    }
    let mut empty = valid.clone();
    empty.phase_map.clear();
    empty.validate(&model).unwrap();
    let mut linked = model.clone();
    let mut link = ProjectLink::new("core.project_link", valid);
    let id = link.id();
    linked.project_links.insert(id, link.clone());
    linked.validate().unwrap();
    link.header.type_id = "extension.link".into();
    linked.project_links.insert(id, link.clone());
    assert!(linked.validate().is_err());
    link.header.type_id = "core.project_link".into();
    link.header.id = Id::new();
    linked.project_links.insert(id, link);
    assert!(linked.validate().is_err());
}

#[test]
fn project_link_count_and_owned_memory_are_bounded_and_accounted() {
    let mut model = Model::new("Link bounds");
    let empty = model.estimated_memory_bytes();
    let mut link = ProjectLink::new("core.project_link", parameters(&model));
    let mut path = String::with_capacity(8192);
    path.push_str("Structure.osb");
    link.parameters.relative_path = path;
    model.project_links.insert(link.id(), link);
    model.validate().unwrap();
    assert!(model.estimated_memory_bytes() >= empty + 8192);
    let id = *model.project_links.keys().next().unwrap();
    let before = model.estimated_memory_bytes();
    model
        .project_links
        .get_mut(&id)
        .unwrap()
        .parameters
        .phase_map
        .clear();
    assert!(model.estimated_memory_bytes() < before);
    for _ in 1..MAX_PROJECT_LINKS {
        let link = ProjectLink::new("core.project_link", parameters(&model));
        model.project_links.insert(link.id(), link);
    }
    model.validate().unwrap();
    let link = ProjectLink::new("core.project_link", parameters(&model));
    model.project_links.insert(link.id(), link);
    assert!(
        model
            .validate()
            .unwrap_err()
            .to_string()
            .contains("project link limit")
    );
}

#[test]
fn room_level_mapping_defaults_qualifies_and_bounds_host_and_source_levels() {
    let mut host = Model::new("Host levels");
    let source = Model::new("Source levels");
    let host_id = *host.levels.keys().next().unwrap();
    let source_id = *source.levels.keys().next().unwrap();
    let mut p = parameters(&host);
    let wire = serde_json::to_value(&p).unwrap();
    assert!(wire.get("room_level_map").is_none());
    assert!(
        serde_json::from_value::<ProjectLinkParams>(wire)
            .unwrap()
            .room_level_map
            .is_empty()
    );
    p.room_level_map.insert(host_id, None);
    p.validate(&host).unwrap();
    validate_project_link_room_levels(&source, &p.room_level_map).unwrap();
    p.room_level_map.insert(host_id, Some(source_id));
    let mut second = host.levels[&host_id].clone();
    second.header.id = Id::new();
    let second_id = second.id();
    host.levels.insert(second_id, second);
    p.room_level_map.insert(second_id, Some(source_id));
    p.validate(&host).unwrap(); // Many host levels may select the same source.
    validate_project_link_room_levels(&source, &p.room_level_map).unwrap();
    let mut link = ProjectLink::new("core.project_link", p.clone());
    host.project_links.insert(link.id(), link.clone());
    let memory = host.estimated_memory_bytes();
    link.parameters.room_level_map.clear();
    host.project_links.insert(link.id(), link);
    assert!(host.estimated_memory_bytes() < memory);
    p.room_level_map.insert(host_id, Some(Id::new()));
    p.validate(&host).unwrap(); // Source existence belongs to checked snapshot.
    assert!(validate_project_link_room_levels(&source, &p.room_level_map).is_err());
    p.room_level_map
        .insert(host_id, Some(Id(Default::default())));
    assert!(p.validate(&host).is_err());
    p.room_level_map = BTreeMap::from([(Id::new(), None)]);
    assert!(p.validate(&host).is_err());
    p.room_level_map = BTreeMap::from([(Id(Default::default()), None)]);
    assert!(validate_project_link_room_levels(&source, &p.room_level_map).is_err());
    p.room_level_map = (0..1024).map(|_| (Id::new(), None)).collect();
    validate_project_link_room_levels(&source, &p.room_level_map).unwrap();
    p.room_level_map.insert(Id::new(), None);
    assert!(p.validate(&host).is_err());
    assert!(validate_project_link_room_levels(&source, &p.room_level_map).is_err());
}

#[test]
fn attachment_ids_are_sparse_unique_bounded_and_reference_existing_instances() {
    let mut model = Model::new("Attachment wire");
    let link = ProjectLink::new("core.project_link", parameters(&model));
    let id = link.id();
    model.project_links.insert(id, link);
    let wire = serde_json::to_value(&model).unwrap();
    assert!(wire.get("project_link_attachments").is_none());
    for invalid in [
        serde_json::json!([id, id]),
        serde_json::json!(null),
        serde_json::json!(
            (0..=MAX_PROJECT_LINKS)
                .map(|_| Id::new())
                .collect::<Vec<_>>()
        ),
    ] {
        let mut bad = wire.clone();
        bad["project_link_attachments"] = invalid;
        assert!(serde_json::from_value::<Model>(bad).is_err());
    }
    model.project_link_attachments.insert(id);
    model.validate().unwrap();
    assert_eq!(
        serde_json::to_value(&model).unwrap()["project_link_attachments"],
        serde_json::json!([id])
    );
    model.project_link_attachments.insert(Id::new());
    assert!(model.validate().is_err());
}
