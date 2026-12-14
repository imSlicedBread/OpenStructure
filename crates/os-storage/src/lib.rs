//! Versioned ZIP/JSON project storage with bounded reads and atomic replacement.
use os_core::{Error, Id, Result, ensure};
use os_document::Document;
use os_model::{Model, SCHEMA_VERSION};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
pub mod drawing_issue;
mod elevation_migration;
mod facade_migration;
mod json_guard;
pub mod opening_type_library;
mod perspective_migration;
mod section_migration;
pub use opening_type_library::{
    MAX_OPENING_TYPE_LIBRARY_BYTES, MAX_OPENING_TYPE_LIBRARY_ENTRIES,
    MAX_OPENING_TYPE_LIBRARY_PACKAGES, OpeningTypeLibraryEntry, OpeningTypeLibraryIssue,
    OpeningTypeLibraryScan, scan_opening_type_library,
};
pub mod opening_type_package;
pub use opening_type_package::{
    MAX_OPENING_TYPE_PACKAGE_BYTES, OPENING_TYPE_PACKAGE_FORMAT, OPENING_TYPE_PACKAGE_VERSION,
    OpeningTypePackage, OpeningTypePackageMaterial, export_opening_type_package,
    parse_opening_type_package, read_opening_type_package, write_opening_type_package,
};

const MAX_MODEL_BYTES: u64 = 64 * 1024 * 1024;
const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
pub const CONTAINER_VERSION: u32 = 2;
pub const MAX_AUXILIARY_FILE_BYTES: u64 = 16 * 1024 * 1024;
pub const MAX_AUXILIARY_TOTAL_BYTES: u64 = 64 * 1024 * 1024;
#[derive(Debug, Serialize, Deserialize)]
pub struct Manifest {
    pub format: String,
    pub container_version: u32,
    pub schema_version: u32,
    pub project_id: Id,
    pub model_entry: String,
    pub units: String,
}

pub trait StorageBackend {
    fn save(&self, document: &Document, path: &Path) -> Result<()>;
    fn open(&self, path: &Path) -> Result<Document>;
}
#[derive(Default)]
pub struct ZipJsonStorage;
fn storage(error: impl std::fmt::Display) -> Error {
    Error::Storage(error.to_string())
}

impl StorageBackend for ZipJsonStorage {
    fn save(&self, document: &Document, path: &Path) -> Result<()> {
        document.model().validate()?;
        validate_auxiliary_files(document.auxiliary_files())?;
        let model = serde_json::to_vec_pretty(document.model()).map_err(storage)?;
        ensure(
            model.len() as u64 <= MAX_MODEL_BYTES,
            "model exceeds 64 MiB limit",
        )?;
        let manifest = Manifest {
            format: "OpenStructure".into(),
            container_version: CONTAINER_VERSION,
            schema_version: SCHEMA_VERSION,
            project_id: document.model().project.id(),
            model_entry: "model.json".into(),
            units: "metres".into(),
        };
        let directory = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let mut temporary = tempfile::NamedTempFile::new_in(directory).map_err(storage)?;
        {
            let mut zip = ZipWriter::new(temporary.as_file_mut());
            let options =
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            zip.start_file("manifest.toml", options).map_err(storage)?;
            zip.write_all(toml::to_string(&manifest).map_err(storage)?.as_bytes())
                .map_err(storage)?;
            zip.start_file("model.json", options).map_err(storage)?;
            zip.write_all(&model).map_err(storage)?;
            for name in ["assets/", "previews/"] {
                if !document.auxiliary_files().contains_key(name) {
                    zip.add_directory(name, options).map_err(storage)?;
                }
            }
            for (name, bytes) in document.auxiliary_files() {
                if name.ends_with('/') {
                    zip.add_directory(name, options).map_err(storage)?;
                } else {
                    zip.start_file(name, options).map_err(storage)?;
                    zip.write_all(bytes).map_err(storage)?;
                }
            }
            zip.finish().map_err(storage)?;
        }
        temporary.as_file_mut().sync_all().map_err(storage)?;
        temporary.persist(path).map_err(storage)?;
        Ok(())
    }
    fn open(&self, path: &Path) -> Result<Document> {
        let file = File::open(path).map_err(storage)?;
        open_project_archive(file.try_clone().map_err(storage)?, file)
    }
}

/// Opens a native project as an immutable link snapshot. The digest identifies
/// the exact container bytes used to decode the returned document.
pub fn read_project_link_source(path: &Path) -> Result<(Document, String)> {
    let (document, digest, _) = read_project_link_source_bounded(path, u64::MAX)?;
    Ok((document, digest))
}

/// Reads a checked snapshot within the remaining compressed-byte budget.
/// The returned byte count and digest describe the same buffer used for parsing.
pub fn read_project_link_source_bounded(
    path: &Path,
    max_bytes: u64,
) -> Result<(Document, String, u64)> {
    let mut remaining = max_bytes;
    let (document, digest) = read_project_link_source_against_budget(path, &mut remaining)?;
    Ok((document, digest, max_bytes - remaining))
}

/// Debits compressed bytes as read, including bytes consumed by failed snapshots.
pub fn read_project_link_source_against_budget(
    path: &Path,
    remaining: &mut u64,
) -> Result<(Document, String)> {
    // Bound the compressed snapshot as well as the existing limits on entries
    // after decompression. Leave room for ZIP overhead.
    const MAX_LINK_CONTAINER_BYTES: u64 = 160 * 1024 * 1024;
    let limit = (*remaining).min(MAX_LINK_CONTAINER_BYTES);
    let limit_error = if limit == MAX_LINK_CONTAINER_BYTES {
        "linked project archive exceeds 160 MiB"
    } else {
        "linked project archive exceeds remaining byte budget"
    };
    let file = File::open(path).map_err(storage)?;
    let metadata = file.metadata().map_err(storage)?;
    ensure(metadata.is_file(), "linked source must be a file")?;
    ensure(metadata.len() <= limit, limit_error)?;
    let mut bytes = Vec::new();
    let read = (&file).take(limit).read_to_end(&mut bytes);
    *remaining -= bytes.len() as u64;
    read.map_err(storage)?;
    // At the cap, detect file growth without spending another byte on a probe.
    if bytes.len() as u64 == limit {
        ensure(
            file.metadata().map_err(storage)?.len() <= limit,
            limit_error,
        )?;
    }
    let snapshot = std::io::Cursor::new(bytes.as_slice());
    let document = open_project_archive(snapshot.clone(), snapshot)?;
    Ok((document, os_model::sha256(&bytes)))
}

fn open_project_archive<R: Read + Seek>(
    archive: R,
    directory: impl Read + Seek,
) -> Result<Document> {
    let mut zip = ZipArchive::new(archive).map_err(storage)?;
    ensure(zip.len() <= 1024, "too many archive entries")?;
    validate_directory(directory, zip.central_directory_start(), zip.len())?;
    let text = read_entry(&mut zip, "manifest.toml", MAX_MANIFEST_BYTES)?;
    let manifest: Manifest = toml::from_str(&text).map_err(storage)?;
    ensure(
        manifest.format == "OpenStructure" && matches!(manifest.container_version, 1 | 2),
        "unsupported container format/version",
    )?;
    ensure(
        manifest.model_entry == "model.json" && manifest.units == "metres",
        "unsupported model backend or units",
    )?;
    ensure(
        manifest.schema_version <= SCHEMA_VERSION,
        "file requires a newer OpenStructure version",
    )?;
    let raw = read_entry(&mut zip, "model.json", MAX_MODEL_BYTES)?;
    json_guard::validate(&raw).map_err(storage)?;
    let mut value: serde_json::Value = serde_json::from_str(&raw).map_err(storage)?;
    ensure(
        value["schema_version"].as_u64() == Some(manifest.schema_version as u64),
        "manifest/model schema mismatch",
    )?;
    migrate(&mut value, manifest.schema_version)?;
    let model: Model = serde_json::from_value(value).map_err(storage)?;
    ensure(
        model.project.id() == manifest.project_id,
        "manifest project identity mismatch",
    )?;
    let auxiliary_files = read_auxiliary_files(&mut zip)?;
    Document::from_model_and_files(model, auxiliary_files)
}
/// ZIP lookup deduplicates names internally. Inspect the actual directory rather
/// than counting an already-deduplicated iterator. No archive path is extracted.
fn validate_directory(mut file: impl Read + Seek, start: u64, expected: usize) -> Result<()> {
    let mut names = std::collections::BTreeSet::new();
    file.seek(SeekFrom::Start(start)).map_err(storage)?;
    loop {
        let mut signature = [0_u8; 4];
        file.read_exact(&mut signature).map_err(storage)?;
        if signature != *b"PK\x01\x02" {
            ensure(
                matches!(&signature, b"PK\x05\x06" | b"PK\x06\x06" | b"PK\x05\x05"),
                "invalid central-directory terminator",
            )?;
            return ensure(names.len() == expected, "ambiguous archive directory");
        }
        ensure(names.len() < 1024, "too many archive entries")?;
        let mut header = [0_u8; 42];
        file.read_exact(&mut header).map_err(storage)?;
        let length = |offset| u16::from_le_bytes([header[offset], header[offset + 1]]) as usize;
        let mut name = vec![0_u8; length(24)];
        file.read_exact(&mut name).map_err(storage)?;
        validate_entry_name(std::str::from_utf8(&name).map_err(storage)?)?;
        ensure(names.insert(name), "duplicate archive entry")?;
        file.seek(SeekFrom::Current((length(26) + length(28)) as i64))
            .map_err(storage)?;
    }
}
fn read_entry<R: Read + Seek>(zip: &mut ZipArchive<R>, name: &str, limit: u64) -> Result<String> {
    ensure(
        zip.file_names().filter(|entry| *entry == name).count() == 1,
        format!("missing or duplicate {name}"),
    )?;
    let entry = zip.by_name(name).map_err(storage)?;
    ensure(entry.size() <= limit, format!("{name} exceeds size limit"))?;
    let mut bytes = Vec::new();
    entry
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(storage)?;
    ensure(
        bytes.len() as u64 <= limit,
        "decompressed entry exceeds size limit",
    )?;
    String::from_utf8(bytes).map_err(storage)
}

/// Portable virtual archive paths, never filesystem extraction targets.
fn validate_entry_name(name: &str) -> Result<()> {
    ensure(
        !name.is_empty() && name.len() <= 1024,
        "invalid archive path length",
    )?;
    ensure(
        !name.contains(['\\', ':', '<', '>', '"', '|', '?', '*'])
            && !name.chars().any(char::is_control),
        "unsafe archive path",
    )?;
    let path = name.strip_suffix('/').unwrap_or(name);
    for part in path.split('/') {
        ensure(
            !part.is_empty()
                && part != "."
                && part != ".."
                && part.len() <= 255
                && !part.ends_with(['.', ' ']),
            "unsafe archive path component",
        )?;
        let stem = part.split('.').next().unwrap_or("").to_ascii_uppercase();
        ensure(
            !matches!(
                stem.as_str(),
                "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
            ) && !(stem.len() == 4
                && (stem.starts_with("COM") || stem.starts_with("LPT"))
                && matches!(stem.as_bytes()[3], b'1'..=b'9')),
            "reserved device path",
        )?;
    }
    Ok(())
}

fn validate_path_set<'a>(names: impl IntoIterator<Item = &'a str>) -> Result<()> {
    let mut paths = BTreeMap::new();
    for name in names {
        validate_entry_name(name)?;
        let path = name.trim_end_matches('/').to_lowercase();
        ensure(
            paths.insert(path, name.ends_with('/')).is_none(),
            "ambiguous case or file/directory collision",
        )?;
    }
    for name in paths.keys() {
        for (i, _) in name.match_indices('/') {
            ensure(
                paths.get(&name[..i]) != Some(&false),
                "archive file is also a parent directory",
            )?;
        }
    }
    Ok(())
}

fn validate_auxiliary_files(files: &BTreeMap<String, Vec<u8>>) -> Result<()> {
    ensure(
        !files.contains_key("manifest.toml") && !files.contains_key("model.json"),
        "reserved auxiliary filename",
    )?;
    let mut names: Vec<_> = files.keys().map(String::as_str).collect();
    names.extend(["manifest.toml", "model.json"]);
    for directory in ["assets/", "previews/"] {
        if !files.contains_key(directory) {
            names.push(directory);
        }
    }
    ensure(names.len() <= 1024, "too many archive entries")?;
    validate_path_set(names)?;
    let mut total = 0_u64;
    for (name, bytes) in files {
        ensure(
            bytes.len() as u64 <= MAX_AUXILIARY_FILE_BYTES,
            "auxiliary file exceeds 16 MiB",
        )?;
        ensure(
            !name.ends_with('/') || bytes.is_empty(),
            "directory contains data",
        )?;
        total += bytes.len() as u64;
        ensure(
            total <= MAX_AUXILIARY_TOTAL_BYTES,
            "auxiliary contents exceed 64 MiB",
        )?;
    }
    Ok(())
}

fn read_auxiliary_files<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
) -> Result<BTreeMap<String, Vec<u8>>> {
    validate_path_set(zip.file_names())?;
    let mut total = 0_u64;
    // Inspect every entry before allocating contents. Special files and links
    // must not be repackaged into apparently ordinary files.
    for i in 0..zip.len() {
        let entry = zip.by_index(i).map_err(storage)?;
        ensure(
            entry.name_raw() == entry.name().as_bytes(),
            "archive name is not canonical UTF-8",
        )?;
        if let Some(mode) = entry.unix_mode() {
            let kind = mode & 0o170000;
            ensure(
                kind == 0
                    || (kind == 0o040000 && entry.is_dir())
                    || (kind == 0o100000 && !entry.is_dir()),
                "unsupported archive entry type",
            )?;
        }
        if matches!(entry.name(), "manifest.toml" | "model.json") {
            continue;
        }
        ensure(
            entry.size() <= MAX_AUXILIARY_FILE_BYTES,
            "auxiliary file exceeds 16 MiB",
        )?;
        ensure(
            !entry.is_dir() || entry.size() == 0,
            "directory contains data",
        )?;
        total += entry.size();
        ensure(
            total <= MAX_AUXILIARY_TOTAL_BYTES,
            "auxiliary contents exceed 64 MiB",
        )?;
    }
    let mut files = BTreeMap::new();
    let mut actual_total = 0_u64;
    for i in 0..zip.len() {
        let entry = zip.by_index(i).map_err(storage)?;
        if matches!(entry.name(), "manifest.toml" | "model.json") {
            continue;
        }
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        let limit = MAX_AUXILIARY_FILE_BYTES.min(MAX_AUXILIARY_TOTAL_BYTES - actual_total);
        entry
            .take(limit + 1)
            .read_to_end(&mut bytes)
            .map_err(storage)?;
        ensure(
            bytes.len() as u64 <= limit,
            "decompressed auxiliary contents exceed limit",
        )?;
        actual_total += bytes.len() as u64;
        files.insert(name, bytes);
    }
    validate_auxiliary_files(&files)?;
    Ok(files)
}

/// Migrate a copy and validate before replacing the supplied value.
pub fn migrate(value: &mut serde_json::Value, from: u32) -> Result<()> {
    ensure(
        value.get("schema_version").and_then(|v| v.as_u64()) == Some(u64::from(from)),
        "migration source schema mismatch",
    )?;
    let mut candidate = value.clone();
    migrate_inner(&mut candidate, from)?;
    let model: Model = serde_json::from_value(candidate.clone()).map_err(storage)?;
    model.validate()?;
    // Added defaults can expand an old compact file. Do not adopt a migrated
    // document that cannot be saved under the current writer's model-byte limit.
    validate_serialized_model_size(&model, MAX_MODEL_BYTES)?;
    *value = candidate;
    Ok(())
}

fn validate_serialized_model_size(model: &Model, limit: u64) -> Result<()> {
    struct Counter(u64);
    impl Write for Counter {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            let count = bytes.len() as u64;
            if count > self.0 {
                return Err(std::io::Error::other(
                    "native model exceeds serialized byte limit",
                ));
            }
            self.0 -= count;
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    serde_json::to_writer_pretty(Counter(limit), model).map_err(storage)
}

/// Stable project-scoped UUIDs make repeated opens of an unsaved legacy file
/// produce the same phase identities. Fixed domain salts separate generated
/// IDs from each other and the existing project identity.
fn migrated_phase_id(project: Id, salt: u128) -> Id {
    let mut value = project.0.as_u128().rotate_left(37) ^ salt;
    value = (value & !(0xf_u128 << 76)) | (4_u128 << 76);
    value = (value & !(0x3_u128 << 62)) | (0x2_u128 << 62);
    Id(uuid::Uuid::from_u128(value))
}

/// Family 7 only allowed accessories on doors/Fixed windows. Preserve the old
/// attachment values exactly and reject new semantics in an old wire version.
fn migrate_opening_family_v7(parameters: &mut serde_json::Value) -> Result<()> {
    let operation = parameters["window_operation"].as_str().map(str::to_owned);
    let family = parameters["family"]
        .as_object_mut()
        .ok_or_else(|| Error::Invalid("missing opening family".into()))?;
    ensure(
        family.get("version") == Some(&serde_json::json!(7)),
        "legacy opening family must be version 7",
    )?;
    let extrusions = family
        .get("extrusions")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| Error::Invalid("missing legacy extrusions".into()))?;
    ensure(
        extrusions.iter().all(|s| {
            matches!(
                s["attachment"].as_str(),
                Some("OpeningFixed" | "PrimaryPanel")
            )
        }) && (extrusions.is_empty() || operation.as_deref() == Some("Fixed")),
        "moving sash accessories require family 8/model 72/package 8",
    )?;
    family.insert("version".into(), 8.into());
    Ok(())
}

/// Family 8 never allowed authored solids on paired doors. Reject new semantics
/// even when the new enum can deserialize them, before advancing the wire version.
fn migrate_opening_family_v8(parameters: &mut serde_json::Value) -> Result<()> {
    let family = &mut parameters["family"];
    ensure(
        family["version"] == 8,
        "legacy opening family must be version 8",
    )?;
    let extrusions = family["extrusions"]
        .as_array()
        .ok_or_else(|| Error::Invalid("missing legacy extrusions".into()))?;
    ensure(
        extrusions.iter().all(|s| {
            matches!(
                s["attachment"].as_str(),
                Some("OpeningFixed" | "PrimaryPanel" | "MovingSash")
            )
        }) && (extrusions.is_empty() || family["door_leaves"] == "Single"),
        "paired leaf accessories require family 9/model 73/package 9",
    )?;
    family["version"] = 9.into();
    Ok(())
}

/// Explicit native schema chain; never infer a version from optional field shapes.
fn migrate_inner(value: &mut serde_json::Value, from: u32) -> Result<()> {
    if from < 119 {
        ensure(
            value["views"]
                .as_object()
                .into_iter()
                .flat_map(|views| views.values())
                .all(|v| v["parameters"]["plan"].get("underlay").is_none()),
            "plan underlays require schema 119",
        )?;
    }
    if from < 118 {
        let templates = value["group_definitions"]
            .as_object()
            .into_iter()
            .flat_map(|groups| groups.values())
            .map(|group| &group["parameters"]["template"]);
        for owner in std::iter::once(&*value).chain(templates) {
            for raw in owner["opening_clearances"]
                .as_object()
                .into_iter()
                .flat_map(|locks| locks.values())
            {
                // Check the decoded variant, including all Serde representations.
                let lock: os_model::OpeningClearance =
                    serde_json::from_value(raw.clone()).map_err(storage)?;
                ensure(
                    !matches!(lock.end, os_model::ClearanceEnd::Align(_)),
                    "opening edge and datum locks require schema 118",
                )?;
                ensure(
                    from >= 117 || lock.alignment().is_none(),
                    "opening alignment locks require schema 117",
                )?;
                ensure(
                    from >= 116 || lock.gap_member().is_none(),
                    "equal spacing series require schema 116",
                )?;
                ensure(
                    from >= 115 || lock.end != os_model::ClearanceEnd::Equal,
                    "equal opening end clearances require schema 115",
                )?;
            }
        }
    }
    if from <= 113 {
        let mut limits = BTreeMap::new();
        for placement in value["sheets"]
            .as_object()
            .into_iter()
            .flat_map(|sheets| sheets.values())
            .filter_map(|sheet| sheet["parameters"]["schedule_placements"].as_array())
            .flatten()
        {
            let Some(raw) = placement.get("segment") else {
                continue;
            };
            ensure(from == 113, "sheet schedule segments require schema 113")?;
            // In 113 a custom limit was repeated unchanged across the whole series.
            if let Some(segment) =
                serde_json::from_value::<Option<os_model::SheetScheduleSegment>>(raw.clone())
                    .map_err(storage)?
            {
                ensure(
                    *limits
                        .entry(segment.series)
                        .or_insert(segment.rows_per_segment)
                        == segment.rows_per_segment,
                    "independent schedule segment row limits require schema 114",
                )?;
            }
        }
    }
    if from < 112 {
        for schedule in value["schedules"]
            .as_object()
            .into_iter()
            .flat_map(|schedules| schedules.values())
        {
            if let Some(params) = schedule["parameters"].as_object() {
                ensure(
                    !params.contains_key("conditional_formatting")
                        && !params.contains_key("conditional_format_on_sheets"),
                    "schedule conditional formatting requires schema 112",
                )?;
            }
        }
    }
    if from < 111 {
        for schedule in value["schedules"]
            .as_object()
            .into_iter()
            .flat_map(|schedules| schedules.values())
        {
            let formats = schedule["parameters"]["column_formatting"].as_object();
            ensure(
                !formats
                    .into_iter()
                    .flat_map(|formats| formats.values())
                    .any(|format| {
                        format.as_object().is_some_and(|format| {
                            ["heading", "alignment", "precision"]
                                .iter()
                                .any(|field| format.contains_key(*field))
                        })
                    }),
                "schedule column headings, alignment and precision require schema 111",
            )?;
        }
    }
    if from < 110 {
        for schedule in value["schedules"]
            .as_object()
            .into_iter()
            .flat_map(|schedules| schedules.values())
        {
            if let Some(params) = schedule["parameters"].as_object() {
                ensure(
                    !params.contains_key("column_formatting"),
                    "schedule column formatting requires schema 110",
                )?;
            }
        }
    }
    if from < 109 {
        for schedule in value["schedules"]
            .as_object()
            .into_iter()
            .flat_map(|schedules| schedules.values())
        {
            if let Some(params) = schedule["parameters"].as_object() {
                ensure(
                    !params.contains_key("collapse_groups")
                        && !params.contains_key("mixed_values")
                        && !params
                            .get("columns")
                            .and_then(serde_json::Value::as_array)
                            .is_some_and(|columns| columns.iter().any(|column| column == "Count")),
                    "collapsed schedules and the Count column require schema 109",
                )?;
            }
        }
    }
    if from < 108 {
        for schedule in value["schedules"]
            .as_object()
            .into_iter()
            .flat_map(|schedules| schedules.values())
        {
            if let Some(params) = schedule["parameters"].as_object() {
                ensure(
                    !params.contains_key("itemize_groups"),
                    "grouped itemized schedules require schema 108",
                )?;
            }
        }
    }
    if from < 107 {
        for schedule in value["schedules"]
            .as_object()
            .into_iter()
            .flat_map(|schedules| schedules.values())
        {
            if let Some(params) = schedule["parameters"].as_object() {
                ensure(
                    !params.contains_key("group_formatting")
                        && !params.contains_key("hide_grand_total"),
                    "schedule group formatting requires schema 107",
                )?;
            }
        }
    }
    if from < 106 {
        for params in value
            .get_mut("schedules")
            .and_then(serde_json::Value::as_object_mut)
            .into_iter()
            .flat_map(|schedules| schedules.values_mut())
            .filter_map(|schedule| schedule.get_mut("parameters"))
        {
            if let Some(keys) = params["group_by"].as_array() {
                ensure(
                    keys.len() <= 2,
                    "three or more schedule group keys require schema 106",
                )?;
            }
            if from == 105
                && let Some(directions) = params.get_mut("group_descending")
            {
                let flags = directions
                    .as_array_mut()
                    .filter(|flags| {
                        flags.len() == 2 && flags.iter().all(serde_json::Value::is_boolean)
                    })
                    .ok_or_else(|| {
                        Error::Invalid(
                            "schema 105 schedule group directions must contain two Boolean values"
                                .into(),
                        )
                    })?;
                flags.resize(os_model::MAX_SCHEDULE_GROUP_FIELDS, false.into());
            }
        }
    }
    if from < 105 {
        for schedule in value["schedules"]
            .as_object()
            .into_iter()
            .flat_map(|schedules| schedules.values())
        {
            if let Some(params) = schedule["parameters"].as_object() {
                ensure(
                    !params.contains_key("sort_descending")
                        && !params.contains_key("group_descending"),
                    "schedule sort directions require schema 105",
                )?;
            }
        }
    }
    if from < 104 {
        for schedule in value["schedules"]
            .as_object()
            .into_iter()
            .flat_map(|schedules| schedules.values())
        {
            let params = &schedule["parameters"];
            if let Some(keys) = params["group_by"].as_array() {
                ensure(
                    (params["category"] != "RoomFinish" || keys.is_empty())
                        && keys.iter().all(|key| {
                            matches!(
                                key.as_str(),
                                Some("level" | "kind" | "type" | "width" | "height" | "sill")
                            )
                        }),
                    "room schedule grouping requires schema 104",
                )?;
            }
        }
    }
    if from < 103 {
        for schedule in value["schedules"]
            .as_object()
            .into_iter()
            .flat_map(|schedules| schedules.values())
        {
            let params = &schedule["parameters"];
            if let Some(filters) = params["filters"].as_array() {
                ensure(
                    (params["category"] != "RoomFinish" || filters.is_empty())
                        && !filters.iter().any(|filter| {
                            matches!(
                                filter["field"].as_str(),
                                Some(
                                    "number"
                                        | "floor_finish"
                                        | "wall_finish"
                                        | "ceiling_finish"
                                        | "enclosure_status"
                                        | "area"
                                        | "perimeter"
                                )
                            )
                        }),
                    "room schedule filters require schema 103",
                )?;
            }
        }
    }
    if from < 102 {
        for schedule in value["schedules"]
            .as_object()
            .into_iter()
            .flat_map(|schedules| schedules.values())
        {
            let params = &schedule["parameters"];
            ensure(
                params["sort"] != "Perimeter"
                    && !params["columns"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|column| column == "Perimeter"),
                "room schedule perimeter requires schema 102",
            )?;
        }
    }
    if from < 101 {
        ensure(
            value.get("non_room_bounding_walls").is_none(),
            "wall room bounding requires schema 101",
        )?;
    }
    if from < 100 {
        for room in value["rooms"]
            .as_object()
            .into_iter()
            .flat_map(|map| map.values())
        {
            ensure(
                !room["parameters"]["boundary_signature"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|side| {
                        side.get(0)
                            .is_some_and(|source| source.get("link_path").is_some())
                    }),
                "nested linked room boundaries require schema 100",
            )?;
        }
    }
    if from < 99 {
        for schedule in value["schedules"]
            .as_object()
            .into_iter()
            .flat_map(|map| map.values())
        {
            ensure(
                schedule["parameters"]
                    .get("excluded_project_links")
                    .is_none(),
                "schedule project link exclusions require schema 99",
            )?;
        }
    }
    if from < 98 {
        ensure(
            value.get("project_link_attachments").is_none(),
            "project link attachments require schema 98",
        )?;
    }
    if from < 97 {
        ensure(
            value.get("plan_hidden_project_links").is_none(),
            "plan hidden project links require schema 97",
        )?;
    }
    if from < 96 {
        for schedule in value["schedules"]
            .as_object()
            .into_iter()
            .flat_map(|map| map.values())
        {
            let parameters = &schedule["parameters"];
            ensure(
                parameters.get("include_project_links").is_none()
                    && !parameters["columns"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|column| column.as_str() == Some("Source")),
                "linked opening schedules require schema 96",
            )?;
        }
    }
    if from < 93 {
        ensure(
            value.get("project_links").is_none(),
            "project links require schema 93",
        )?;
    }
    if from < 95 {
        for link in value["project_links"]
            .as_object()
            .into_iter()
            .flat_map(|map| map.values())
        {
            ensure(
                link["parameters"].get("room_level_map").is_none(),
                "project link room_level_map requires schema 95",
            )?;
        }
    }
    if from < 94 {
        for link in value["project_links"]
            .as_object()
            .into_iter()
            .flat_map(|map| map.values())
        {
            ensure(
                link["parameters"].get("room_bounding").is_none(),
                "project link room_bounding requires schema 94",
            )?;
        }
        for room in value["rooms"]
            .as_object()
            .into_iter()
            .flat_map(|map| map.values())
        {
            ensure(
                !room["parameters"]["boundary_signature"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|side| side.get(0).is_some_and(serde_json::Value::is_object)),
                "qualified linked room boundaries require schema 94",
            )?;
        }
    }
    if from < 92 {
        let template_tags = value["group_definitions"]
            .as_object()
            .into_iter()
            .flat_map(|map| map.values())
            .flat_map(|group| {
                group["parameters"]["template"]["opening_tags"]
                    .as_object()
                    .into_iter()
                    .flat_map(|map| map.values())
            });
        for tag in value["opening_tags"]
            .as_object()
            .into_iter()
            .flat_map(|map| map.values())
            .chain(template_tags)
        {
            ensure(
                !matches!(
                    tag["parameters"]["label_preset"].as_str(),
                    Some("CreatedPhase" | "DemolishedPhase" | "PhaseStatus")
                ),
                "opening tag phase presets require schema 92",
            )?;
        }
    }
    section_migration::reject_premature(value, from)?;
    elevation_migration::reject_premature(value, from)?;
    facade_migration::reject_premature(value, from)?;
    perspective_migration::reject_premature(value, from)?;
    if from < 90 {
        let new_filter = |value: &serde_json::Value| {
            matches!(
                value.as_str(),
                Some("ShowComplete" | "ShowExistingAndDemolished" | "ShowNewAndDemolished")
            )
        };
        // Inspect authored fields only, never opaque properties or extension payloads.
        for view in value["views"]
            .as_object()
            .into_iter()
            .flat_map(|map| map.values())
        {
            ensure(
                !new_filter(&view["parameters"]["plan"]["phase_filter"]),
                "combined plan phase filters require schema 90",
            )?;
        }
        for schedule in value["schedules"]
            .as_object()
            .into_iter()
            .flat_map(|map| map.values())
        {
            ensure(
                !new_filter(&schedule["parameters"]["phase"]["filter"]),
                "combined schedule phase filters require schema 90",
            )?;
        }
    }
    if from < 87 {
        for schedule in value["schedules"]
            .as_object()
            .into_iter()
            .flat_map(|map| map.values())
        {
            let parameters = &schedule["parameters"];
            let lifecycle_field =
                |v: &serde_json::Value| matches!(v.as_str(), Some("CreatedIn" | "DemolishedIn"));
            ensure(
                !lifecycle_field(&parameters["sort"])
                    && !parameters["columns"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(lifecycle_field)
                    && !parameters["filters"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|f| {
                            matches!(f["kind"].as_str(), Some("created_in" | "demolished_in"))
                        }),
                "opening schedule lifecycle fields require schema 87",
            )?;
        }
    }
    if from < 86 {
        for schedule in value["schedules"]
            .as_object()
            .into_iter()
            .flat_map(|map| map.values())
        {
            let parameters = &schedule["parameters"];
            ensure(
                parameters["sort"] != "Mark",
                "schedule Mark sort requires schema 86",
            )?;
            ensure(
                !parameters["filters"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|filter| filter["kind"] == "text" && filter["field"] == "mark"),
                "schedule mark text filter requires schema 86",
            )?;
        }
    }
    if from < 85 {
        ensure(
            value.get("opening_marks").is_none(),
            "opening marks require schema 85",
        )?;
        let template_tags = value["group_definitions"]
            .as_object()
            .into_iter()
            .flat_map(|map| map.values())
            .flat_map(|group| {
                group["parameters"]["template"]["opening_tags"]
                    .as_object()
                    .into_iter()
                    .flat_map(|map| map.values())
            });
        for tag in value["opening_tags"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.values())
            .chain(template_tags)
        {
            ensure(
                tag["parameters"]["label_preset"] != "Mark",
                "opening tag Mark preset requires schema 85",
            )?;
        }
        for schedule in value["schedules"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.values())
        {
            ensure(
                !schedule["parameters"]["columns"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|column| column == "Mark"),
                "schedule Mark column requires schema 85",
            )?;
        }
    }
    if from < 84 {
        for opening in value["openings"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.values())
        {
            ensure(
                opening["parameters"]["open_state"]
                    .get("CasementPairAngles")
                    .is_none(),
                "paired casement poses require schema 84",
            )?;
        }
        for ty in value["opening_types"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.values())
        {
            reject_legacy_paired_casement(&ty["parameters"])?;
        }
    }
    if from < 83 {
        ensure(
            value.get("plan_graphics_rules").is_none(),
            "plan graphics rules require schema 83",
        )?;
    }
    if from < 82 {
        ensure(
            value
                .get("plan_element_graphics_overrides")
                .is_none_or(|v| v.as_object().is_some_and(serde_json::Map::is_empty)),
            "plan element graphics overrides require schema 82",
        )?;
    }
    if from < 81 {
        ensure(
            value.get("group_definitions").is_none() && value.get("group_instances").is_none(),
            "groups require schema 81",
        )?;
    }
    if from < 80 {
        ensure(
            value.get("plan_hidden_openings").is_none(),
            "hidden openings require schema 80",
        )?;
    }
    if from < 79
        && let Some(views) = value["views"].as_object()
    {
        ensure(
            views
                .values()
                .all(|v| v["parameters"]["plan"].get("annotation_crop").is_none()),
            "annotation crop requires schema 79",
        )?;
    }

    if from < 71 {
        ensure(
            value.get("sheet_sets").is_none() && value.get("drawing_issues").is_none(),
            "ambiguous legacy drawing issues",
        )?;
    }
    if from < 70 {
        ensure(
            value.get("material_patterns").is_none(),
            "ambiguous legacy material patterns",
        )?;
        if let Some(materials) = value["materials"].as_object() {
            ensure(
                materials
                    .values()
                    .all(|m| m["parameters"].get("cut_pattern").is_none()),
                "ambiguous legacy material cut pattern",
            )?;
        }
    }
    if from < 64
        && let Some(views) = value.get("views").and_then(serde_json::Value::as_object)
    {
        ensure(
            views.values().all(|view| {
                view["parameters"].get("elevation").is_none()
                    && view["parameters"]["kind"] != "Elevation"
            }),
            "ambiguous legacy elevation settings or view kind",
        )?;
    }
    if from < 63
        && let Some(dimensions) = value
            .get("dimensions")
            .and_then(serde_json::Value::as_object)
    {
        ensure(
            dimensions
                .values()
                .all(|d| d["parameters"]["layout"] != "ArcLength"),
            "ambiguous legacy arc-length layout",
        )?;
    }
    if from < 54
        && let Some(walls) = value.get("walls").and_then(serde_json::Value::as_object)
    {
        ensure(
            walls
                .values()
                .all(|w| w["parameters"].get("path").is_none()),
            "ambiguous legacy wall path: schema 53 and earlier require straight endpoints",
        )?;
    }
    if from < 53
        && let Some(dimensions) = value
            .get("dimensions")
            .and_then(serde_json::Value::as_object)
    {
        for dimension in dimensions.values() {
            let p = &dimension["parameters"];
            let references = [p.get("first"), p.get("second")]
                .into_iter()
                .flatten()
                .chain(
                    p.get("additional")
                        .and_then(serde_json::Value::as_array)
                        .into_iter()
                        .flatten(),
                );
            ensure(
                references
                    .into_iter()
                    .all(|reference| reference.get("WallFace").is_none()),
                "ambiguous legacy wall face reference",
            )?;
        }
    }
    if from < 66
        && let Some(views) = value.get("views").and_then(serde_json::Value::as_object)
    {
        ensure(
            views.values().all(|v| {
                v["parameters"].get("facade").is_none() && v["parameters"]["kind"] != "Facade"
            }),
            "ambiguous legacy facade settings",
        )?;
    }
    if from < 65
        && let Some(dimensions) = value
            .get("dimensions")
            .and_then(serde_json::Value::as_object)
    {
        for dimension in dimensions.values() {
            let p = &dimension["parameters"];
            ensure(
                !matches!(
                    p["layout"].as_str(),
                    Some("ElevationHorizontal" | "ElevationVertical")
                ),
                "ambiguous legacy elevation dimension",
            )?;
            for r in [p.get("first"), p.get("second")]
                .into_iter()
                .flatten()
                .chain(
                    p.get("additional")
                        .and_then(serde_json::Value::as_array)
                        .into_iter()
                        .flatten(),
                )
            {
                ensure(
                    r.get("ElevationWall").is_none() && r.get("ElevationOpening").is_none(),
                    "ambiguous legacy elevation reference",
                )?;
            }
        }
    }
    ensure(
        from <= os_model::SCHEMA_VERSION,
        "unsupported future model schema",
    )?;
    if from < 51
        && let Some(types) = value
            .get("opening_types")
            .and_then(serde_json::Value::as_object)
    {
        ensure(
            types.values().all(|ty| {
                ty.get("parameters")
                    .and_then(serde_json::Value::as_object)
                    .is_none_or(|parameters| !parameters.contains_key("window_operation"))
            }),
            "ambiguous legacy window operation",
        )?;
    }
    // Keep the entire chain within the default desktop/test thread stack.
    for version in from..os_model::SCHEMA_VERSION {
        migrate_step(value, version)?;
        // A handful of historical migrations deserialize and reserialize
        // OpeningTypeParams. Strip this newer field until schema 51→52 owns
        // adding it, preserving the exact old-wire contract at each step.
        if version < 51
            && let Some(types) = value
                .get_mut("opening_types")
                .and_then(serde_json::Value::as_object_mut)
        {
            for ty in types.values_mut() {
                if let Some(parameters) = ty
                    .get_mut("parameters")
                    .and_then(serde_json::Value::as_object_mut)
                {
                    parameters.remove("window_operation");
                }
            }
        }
    }
    Ok(())
}

fn migrate_parameters_v76(parameters: &mut serde_json::Value) -> Result<()> {
    let p = parameters
        .as_object_mut()
        .ok_or_else(|| storage("invalid legacy parameter"))?;
    ensure(
        !p.contains_key("formula") && p.get("unit") == Some(&serde_json::json!("Metres")),
        "ambiguous legacy typed parameter",
    )?;
    p.insert("formula".into(), serde_json::Value::Null);
    Ok(())
}
fn migrate_opening_family_v9(parameters: &mut serde_json::Value) -> Result<()> {
    let family = &mut parameters["family"];
    ensure(family["version"] == 9, "expected legacy family v9")?;
    for solid in family["extrusions"]
        .as_array_mut()
        .ok_or_else(|| storage("missing legacy extrusions"))?
    {
        let solid = solid
            .as_object_mut()
            .ok_or_else(|| storage("invalid legacy extrusion"))?;
        ensure(
            !solid.contains_key("bindings"),
            "ambiguous legacy extrusion bindings",
        )?;
        solid.insert(
            "bindings".into(),
            serde_json::json!({"x":null,"y":null,"depth":null,"normal_offset":null}),
        );
    }
    family["version"] = 10.into();
    Ok(())
}
fn reject_legacy_paired_casement(p: &serde_json::Value) -> Result<()> {
    ensure(
        p["window_operation"].get("PairedCasement").is_none()
            && p["family"]["version"].as_u64().is_none_or(|v| v <= 10)
            && p["family"]["extrusions"]
                .as_array()
                .into_iter()
                .flatten()
                .all(|s| !matches!(s["attachment"].as_str(), Some("StartSash" | "EndSash"))),
        "paired casements require schema 84/family 11/package 11",
    )
}
fn migrate_opening_family_v10(p: &mut serde_json::Value) -> Result<()> {
    reject_legacy_paired_casement(p)?;
    ensure(p["family"]["version"] == 10, "expected legacy family v10")?;
    p["family"]["version"] = 11.into();
    Ok(())
}
fn advance_header(entity: &mut serde_json::Value, from: u32) -> Result<()> {
    ensure(
        entity["header"]["schema_version"] == from,
        "invalid native header",
    )?;
    entity["header"]["schema_version"] = (from + 1).into();
    Ok(())
}

fn migrate_step(value: &mut serde_json::Value, from: u32) -> Result<()> {
    if from == 84 {
        value["opening_marks"] = serde_json::json!({});
    }
    if from == 83 {
        for ty in value["opening_types"]
            .as_object_mut()
            .ok_or_else(|| storage("missing opening types"))?
            .values_mut()
        {
            migrate_opening_family_v10(&mut ty["parameters"])?;
        }
    }
    if from == 82 {
        value["plan_graphics_rules"] = serde_json::json!({});
    }
    if from == 81 {
        value["plan_element_graphics_overrides"] = serde_json::json!({});
        value["plan_graphics_rules"] = serde_json::json!({});
    }
    if from == 80 {
        value["group_definitions"] = serde_json::json!({});
        value["group_instances"] = serde_json::json!({});
    }
    if from == 79 {
        value["plan_hidden_openings"] = serde_json::json!({});
    }
    if from == 77 {
        for view in value["views"]
            .as_object()
            .ok_or_else(|| storage("missing views"))?
            .values()
        {
            ensure(
                view["parameters"].get("drafting").is_none()
                    && view["parameters"]["kind"] != "Drafting",
                "drafting views require schema 78",
            )?;
        }
    }
    if from == 76 {
        for p in value["length_parameters"]
            .as_object_mut()
            .ok_or_else(|| storage("missing parameters"))?
            .values_mut()
        {
            migrate_parameters_v76(&mut p["parameters"])?;
        }
        for ty in value["opening_types"]
            .as_object_mut()
            .ok_or_else(|| storage("missing opening types"))?
            .values_mut()
        {
            migrate_opening_family_v9(&mut ty["parameters"])?;
        }
    }
    if from == 75 {
        ensure(
            value.get("text_notes").is_none(),
            "text notes require schema 76",
        )?;
        for line in value["detail_lines"]
            .as_object()
            .ok_or_else(|| Error::Invalid("missing detail lines".into()))?
            .values()
        {
            let owner = line["parameters"]["view"]
                .as_str()
                .ok_or_else(|| Error::Invalid("invalid detail owner".into()))?;
            ensure(
                value["views"][owner]["parameters"]["kind"] == "Plan",
                "section detail lines require schema 76",
            )?;
        }
        value["text_notes"] = serde_json::json!({});
    }
    if from == 74 {
        ensure(
            value.get("section_callouts").is_none(),
            "section callouts require schema 75",
        )?;
        value["section_callouts"] = serde_json::json!({});
    }
    if from == 73 {
        ensure(
            value.get("plan_callouts").is_none(),
            "callouts require schema 74",
        )?;
        value["plan_callouts"] = serde_json::json!({});
        for sheet in value["sheets"]
            .as_object_mut()
            .ok_or_else(|| Error::Invalid("missing sheets".into()))?
            .values_mut()
        {
            for (index, viewport) in sheet["parameters"]["viewports"]
                .as_array_mut()
                .ok_or_else(|| Error::Invalid("missing viewports".into()))?
                .iter_mut()
                .enumerate()
            {
                ensure(
                    viewport.get("detail_number").is_none(),
                    "detail numbers require schema 74",
                )?;
                viewport["detail_number"] = (index + 1).to_string().into();
            }
        }
    }
    if from == 72 {
        for ty in value["opening_types"]
            .as_object_mut()
            .ok_or_else(|| Error::Invalid("missing opening types".into()))?
            .values_mut()
        {
            migrate_opening_family_v8(&mut ty["parameters"])?;
        }
    }
    if from == 71 {
        for ty in value["opening_types"]
            .as_object_mut()
            .ok_or_else(|| Error::Invalid("missing opening types".into()))?
            .values_mut()
        {
            migrate_opening_family_v7(&mut ty["parameters"])?;
        }
    }
    if from == 70 {
        value["sheet_sets"] = serde_json::json!({});
        value["drawing_issues"] = serde_json::json!({});
    }
    if from == 69 {
        value["material_patterns"] = serde_json::json!({});
    }
    if from == 68 {
        for dimension in value["dimensions"]
            .as_object()
            .ok_or_else(|| Error::Invalid("missing dimensions".into()))?
            .values()
        {
            let p = &dimension["parameters"];
            ensure(
                !matches!(
                    p["layout"].as_str(),
                    Some("SectionHorizontal" | "SectionVertical")
                ),
                "section dimension discriminants require schema 69",
            )?;
            for reference in [&p["first"], &p["second"]]
                .into_iter()
                .chain(p["additional"].as_array().into_iter().flatten())
            {
                ensure(
                    reference.get("SectionWall").is_none()
                        && reference.get("SectionOpening").is_none(),
                    "section reference discriminants require schema 69",
                )?;
            }
        }
    }
    if from == 93
        && let Some(links) = value
            .get_mut("project_links")
            .and_then(serde_json::Value::as_object_mut)
    {
        for link in links.values_mut() {
            let parameters = link["parameters"]
                .as_object_mut()
                .ok_or_else(|| storage("invalid legacy project link parameters"))?;
            ensure(
                !parameters.contains_key("room_bounding"),
                "ambiguous legacy room_bounding",
            )?;
            parameters.insert("room_bounding".into(), false.into());
        }
    }
    if from == 92 {
        ensure(
            value.get("project_links").is_none(),
            "ambiguous legacy project links",
        )?;
        // The serde default adopts an empty link map without expanding old JSON.
    }
    if from == 90 {
        perspective_migration::upgrade_views(value)?;
    }
    if from == 89 {
        for view in value["views"]
            .as_object_mut()
            .ok_or_else(|| Error::Invalid("missing views".into()))?
            .values_mut()
        {
            if let Some(facade) = view["parameters"].get_mut("facade")
                && !facade.is_null()
            {
                *facade = facade_migration::upgrade_v1(facade)?;
            }
        }
    }
    if from == 88 {
        for view in value["views"]
            .as_object_mut()
            .ok_or_else(|| Error::Invalid("missing views".into()))?
            .values_mut()
        {
            if let Some(elevation) = view["parameters"].get_mut("elevation")
                && !elevation.is_null()
            {
                *elevation = elevation_migration::upgrade_v1(elevation)?;
            }
        }
    }
    if from == 87 {
        for view in value["views"]
            .as_object_mut()
            .ok_or_else(|| Error::Invalid("missing views".into()))?
            .values_mut()
        {
            if let Some(section) = view["parameters"].get_mut("section")
                && !section.is_null()
            {
                *section = section_migration::upgrade_v2(section)?;
            }
        }
    }
    if from == 67 {
        for view in value["views"]
            .as_object_mut()
            .ok_or_else(|| Error::Invalid("missing views".into()))?
            .values_mut()
        {
            if let Some(section) = view["parameters"].get_mut("section")
                && !section.is_null()
            {
                *section = section_migration::upgrade_v1(section)?;
            }
        }
    }
    if from == 66 {
        for ty in value["opening_types"]
            .as_object_mut()
            .ok_or_else(|| Error::Invalid("missing opening types".into()))?
            .values_mut()
        {
            let family = ty["parameters"]["family"]
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("missing opening family".into()))?;
            ensure(
                family.get("version") == Some(&serde_json::json!(6))
                    && !family.contains_key("extrusions"),
                "ambiguous legacy opening extrusions",
            )?;
            family.insert("version".into(), 7.into());
            family.insert("extrusions".into(), serde_json::json!([]));
        }
    }
    match from {
        63..=118 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("invalid model".into()))?;
            // Header-only migration: opaque properties/extensions are untouched.
            for (name, data) in object.iter_mut() {
                if name == "project" {
                    advance_header(data, from)?;
                } else if name != "extensions"
                    && let Some(map) = data.as_object_mut()
                {
                    for entity in map.values_mut().filter(|v| v.get("header").is_some()) {
                        advance_header(entity, from)?;
                        // Group prototypes own native entities distinct from the instances.
                        if name == "group_definitions"
                            && let Some(template) = entity.pointer_mut("/parameters/template")
                        {
                            for key in ["walls", "openings", "joins", "opening_tags"] {
                                if let Some(slots) =
                                    template.get_mut(key).and_then(|v| v.as_object_mut())
                                {
                                    for slot in slots.values_mut() {
                                        advance_header(slot, from)?;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            object.insert("schema_version".into(), (from + 1).into());
            Ok(())
        }
        62 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("invalid model".into()))?;
            // Header-only migration. Do not descend into opaque metadata/extensions.
            for (name, data) in object.iter_mut() {
                if name == "project" {
                    ensure(
                        data["header"]["schema_version"] == 62,
                        "invalid schema 62 header",
                    )?;
                    data["header"]["schema_version"] = 63.into();
                } else if name != "extensions"
                    && let Some(map) = data.as_object_mut()
                {
                    for entity in map.values_mut().filter(|v| v.get("header").is_some()) {
                        ensure(
                            entity["header"]["schema_version"] == 62,
                            "invalid schema 62 header",
                        )?;
                        entity["header"]["schema_version"] = 63.into();
                    }
                }
            }
            object.insert("schema_version".into(), 63.into());
            Ok(())
        }
        61 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("invalid model".into()))?;
            for key in ["casework_types", "casework"] {
                ensure(
                    !object.contains_key(key),
                    "ambiguous schema 61 casework collection",
                )?;
                object.insert(key.into(), serde_json::json!({}));
            }
            for (name, data) in object.iter_mut() {
                if name == "project" {
                    ensure(
                        data["header"]["schema_version"] == 61,
                        "invalid schema 61 header",
                    )?;
                    data["header"]["schema_version"] = 62.into();
                } else if name != "extensions"
                    && let Some(map) = data.as_object_mut()
                {
                    for entity in map.values_mut().filter(|v| v.get("header").is_some()) {
                        ensure(
                            entity["header"]["schema_version"] == 61,
                            "invalid schema 61 header",
                        )?;
                        entity["header"]["schema_version"] = 62.into();
                    }
                }
            }
            object.insert("schema_version".into(), 62.into());
            Ok(())
        }
        60 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("invalid model".into()))?;
            ensure(
                !object.contains_key("ramps"),
                "ambiguous schema 60 ramp collection",
            )?;
            object.insert("ramps".into(), serde_json::json!({}));
            for (name, data) in object.iter_mut() {
                if name == "project" {
                    ensure(
                        data["header"]["schema_version"] == 60,
                        "invalid schema 60 header",
                    )?;
                    data["header"]["schema_version"] = 61.into();
                } else if name != "extensions"
                    && let Some(map) = data.as_object_mut()
                {
                    for entity in map.values_mut().filter(|v| v.get("header").is_some()) {
                        ensure(
                            entity["header"]["schema_version"] == 60,
                            "invalid schema 60 header",
                        )?;
                        entity["header"]["schema_version"] = 61.into();
                    }
                }
            }
            object.insert("schema_version".into(), 61.into());
            Ok(())
        }
        59 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("invalid model".into()))?;
            for key in ["railings", "railing_types"] {
                ensure(
                    !object.contains_key(key),
                    "ambiguous schema 59 railing collection",
                )?;
                object.insert(key.into(), serde_json::json!({}));
            }
            for (name, data) in object.iter_mut() {
                if name == "project" {
                    ensure(
                        data["header"]["schema_version"] == 59,
                        "invalid schema 59 header",
                    )?;
                    data["header"]["schema_version"] = 60.into();
                } else if name != "extensions"
                    && let Some(map) = data.as_object_mut()
                {
                    for entity in map.values_mut().filter(|v| v.get("header").is_some()) {
                        ensure(
                            entity["header"]["schema_version"] == 59,
                            "invalid schema 59 header",
                        )?;
                        entity["header"]["schema_version"] = 60.into();
                    }
                }
            }
            object.insert("schema_version".into(), 60.into());
            Ok(())
        }
        58 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("invalid model".into()))?;
            for key in [
                "curtain_systems",
                "curtain_panel_types",
                "curtain_mullion_types",
            ] {
                ensure(
                    !object.contains_key(key),
                    "ambiguous schema 58 curtain collection",
                )?;
                object.insert(key.into(), serde_json::json!({}));
            }
            for (name, data) in object.iter_mut() {
                if name == "project" {
                    ensure(
                        data["header"]["schema_version"] == 58,
                        "invalid schema 58 header",
                    )?;
                    data["header"]["schema_version"] = 59.into();
                } else if name != "extensions"
                    && let Some(map) = data.as_object_mut()
                {
                    for entity in map.values_mut().filter(|v| v.get("header").is_some()) {
                        ensure(
                            entity["header"]["schema_version"] == 58,
                            "invalid schema 58 header",
                        )?;
                        entity["header"]["schema_version"] = 59.into();
                    }
                }
            }
            object.insert("schema_version".into(), 59.into());
            Ok(())
        }
        57 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("invalid model".into()))?;
            let types = object
                .get_mut("opening_types")
                .and_then(serde_json::Value::as_object_mut)
                .ok_or_else(|| Error::Invalid("invalid schema 57 opening types".into()))?;
            for ty in types.values_mut() {
                let family = ty["parameters"]["family"]
                    .as_object_mut()
                    .ok_or_else(|| Error::Invalid("invalid schema 57 family".into()))?;
                ensure(
                    family.get("version") == Some(&serde_json::json!(5))
                        && !family.contains_key("door_leaves"),
                    "ambiguous legacy door leaves",
                )?;
                family.insert("version".into(), 6.into());
                family.insert("door_leaves".into(), "Single".into());
            }
            for (name, data) in object.iter_mut() {
                if name == "project" {
                    ensure(
                        data["header"]["schema_version"] == 57,
                        "invalid schema 57 header",
                    )?;
                    data["header"]["schema_version"] = 58.into();
                } else if name != "extensions"
                    && let Some(map) = data.as_object_mut()
                {
                    for entity in map.values_mut().filter(|v| v.get("header").is_some()) {
                        ensure(
                            entity["header"]["schema_version"] == 57,
                            "invalid schema 57 header",
                        )?;
                        entity["header"]["schema_version"] = 58.into();
                    }
                }
            }
            object.insert("schema_version".into(), 58.into());
            Ok(())
        }
        56 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("invalid model".into()))?;
            let openings = object
                .get_mut("openings")
                .and_then(serde_json::Value::as_object_mut)
                .ok_or_else(|| Error::Invalid("invalid schema 56 openings".into()))?;
            for opening in openings.values_mut() {
                let params = opening
                    .get_mut("parameters")
                    .and_then(serde_json::Value::as_object_mut)
                    .ok_or_else(|| Error::Invalid("invalid schema 56 opening parameters".into()))?;
                ensure(
                    !params.contains_key("open_state"),
                    "ambiguous legacy opening state",
                )?;
                params.insert("open_state".into(), serde_json::json!("Default"));
            }
            for (name, data) in object.iter_mut() {
                if name == "project" {
                    ensure(
                        data["header"]["schema_version"] == 56,
                        "invalid schema 56 header",
                    )?;
                    data["header"]["schema_version"] = 57.into();
                } else if name != "extensions"
                    && let Some(map) = data.as_object_mut()
                {
                    for entity in map.values_mut().filter(|v| v.get("header").is_some()) {
                        ensure(
                            entity["header"]["schema_version"] == 56,
                            "invalid schema 56 header",
                        )?;
                        entity["header"]["schema_version"] = 57.into();
                    }
                }
            }
            object.insert("schema_version".into(), 57.into());
            Ok(())
        }
        55 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("invalid model".into()))?;
            for field in ["length_parameters", "opening_type_length_bindings"] {
                ensure(
                    !object.contains_key(field),
                    format!("ambiguous schema 55 {field}"),
                )?;
                object.insert(field.into(), serde_json::json!({}));
            }
            for (name, data) in object.iter_mut() {
                if name == "project" {
                    ensure(
                        data["header"]["schema_version"] == 55,
                        "invalid schema 55 header",
                    )?;
                    data["header"]["schema_version"] = 56.into();
                } else if name != "extensions"
                    && let Some(map) = data.as_object_mut()
                {
                    for entity in map.values_mut().filter(|v| v.get("header").is_some()) {
                        ensure(
                            entity["header"]["schema_version"] == 55,
                            "invalid schema 55 header",
                        )?;
                        entity["header"]["schema_version"] = 56.into();
                    }
                }
            }
            object.insert("schema_version".into(), 56.into());
            Ok(())
        }
        54 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("invalid model".into()))?;
            ensure(
                !object.contains_key("opening_clearances"),
                "ambiguous schema 54 opening clearances",
            )?;
            object.insert("opening_clearances".into(), serde_json::json!({}));
            for (name, data) in object.iter_mut() {
                if name == "project" {
                    ensure(
                        data["header"]["schema_version"] == 54,
                        "invalid schema 54 header",
                    )?;
                    data["header"]["schema_version"] = 55.into();
                } else if name != "extensions"
                    && let Some(map) = data.as_object_mut()
                {
                    for entity in map.values_mut().filter(|v| v.get("header").is_some()) {
                        ensure(
                            entity["header"]["schema_version"] == 54,
                            "invalid schema 54 header",
                        )?;
                        entity["header"]["schema_version"] = 55.into();
                    }
                }
            }
            object.insert("schema_version".into(), 55.into());
            Ok(())
        }
        53 => {
            let walls = value
                .get_mut("walls")
                .and_then(serde_json::Value::as_object_mut)
                .ok_or_else(|| Error::Invalid("missing walls".into()))?;
            for wall in walls.values_mut() {
                let p = wall
                    .get_mut("parameters")
                    .and_then(serde_json::Value::as_object_mut)
                    .ok_or_else(|| Error::Invalid("invalid wall parameters".into()))?;
                ensure(!p.contains_key("path"), "ambiguous schema 53 wall path")?;
                let start = p
                    .remove("start")
                    .ok_or_else(|| Error::Invalid("missing straight wall start".into()))?;
                let end = p
                    .remove("end")
                    .ok_or_else(|| Error::Invalid("missing straight wall end".into()))?;
                p.insert(
                    "path".into(),
                    serde_json::json!({"kind":"Straight", "start":start, "end":end}),
                );
            }
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "opening_tags",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "stairs",
                "roofs",
                "ceilings",
                "sheets",
                "schedules",
                "plan_graphics_templates",
                "phases",
            ] {
                let data = value
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<_> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid(format!("invalid {collection}")))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 53,
                        "invalid schema 53 native header",
                    )?;
                    entity["header"]["schema_version"] = 54.into();
                }
            }
            value["schema_version"] = 54.into();
            Ok(())
        }
        52 => {
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "opening_tags",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "stairs",
                "roofs",
                "ceilings",
                "sheets",
                "schedules",
                "plan_graphics_templates",
                "phases",
            ] {
                let data = value
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<_> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid(format!("invalid {collection}")))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 52,
                        "invalid schema 52 native header",
                    )?;
                    entity["header"]["schema_version"] = 53.into();
                }
            }
            value["schema_version"] = 53.into();
            Ok(())
        }
        51 => {
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "opening_tags",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "stairs",
                "roofs",
                "ceilings",
                "sheets",
                "schedules",
                "plan_graphics_templates",
                "phases",
            ] {
                let data = value
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<_> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid(format!("invalid {collection}")))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 51,
                        "invalid schema 51 native header",
                    )?;
                    entity["header"]["schema_version"] = 52.into();
                    if collection == "opening_types" {
                        let params = entity["parameters"]
                            .as_object_mut()
                            .ok_or_else(|| Error::Invalid("invalid schema 51 opening".into()))?;
                        ensure(
                            !params.contains_key("window_operation"),
                            "ambiguous schema 51 window operation",
                        )?;
                        params.insert("window_operation".into(), "Fixed".into());
                    }
                }
            }
            value["schema_version"] = 52.into();
            Ok(())
        }
        50 => {
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "opening_tags",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "stairs",
                "roofs",
                "ceilings",
                "sheets",
                "schedules",
                "plan_graphics_templates",
                "phases",
            ] {
                let data = value
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<_> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid(format!("invalid {collection}")))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 50,
                        "invalid schema 50 native header",
                    )?;
                    entity["header"]["schema_version"] = 51.into();
                    if collection == "openings" {
                        let params = entity["parameters"]
                            .as_object_mut()
                            .ok_or_else(|| Error::Invalid("invalid schema 50 opening".into()))?;
                        ensure(
                            !params.contains_key("lite_side_override"),
                            "ambiguous schema 50 lite side override",
                        )?;
                        params.insert("lite_side_override".into(), serde_json::Value::Null);
                    }
                }
            }
            value["schema_version"] = 51.into();
            Ok(())
        }
        49 => {
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "opening_tags",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "stairs",
                "roofs",
                "ceilings",
                "sheets",
                "schedules",
                "plan_graphics_templates",
                "phases",
            ] {
                let data = value
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<_> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid(format!("invalid {collection}")))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 49,
                        "invalid schema 49 native header",
                    )?;
                    entity["header"]["schema_version"] = 50.into();
                    if collection == "opening_types" {
                        let family = entity["parameters"]["family"]
                            .as_object_mut()
                            .ok_or_else(|| Error::Invalid("invalid schema 49 family".into()))?;
                        ensure(
                            family.get("version") == Some(&serde_json::json!(4))
                                && !family.contains_key("side_lite"),
                            "ambiguous schema 49 family",
                        )?;
                        family.insert("version".into(), 5.into());
                        family.insert("side_lite".into(), serde_json::Value::Null);
                    }
                }
            }
            value["schema_version"] = 50.into();
            Ok(())
        }
        48 => {
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "opening_tags",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "stairs",
                "roofs",
                "ceilings",
                "sheets",
                "schedules",
                "plan_graphics_templates",
                "phases",
            ] {
                let data = value
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<_> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid(format!("invalid {collection}")))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 48,
                        "invalid schema 48 native header",
                    )?;
                    entity["header"]["schema_version"] = 49.into();
                    if collection == "views" {
                        let parameters = entity
                            .get_mut("parameters")
                            .and_then(serde_json::Value::as_object_mut)
                            .ok_or_else(|| Error::Invalid("invalid view parameters".into()))?;
                        if let Some(plan) =
                            parameters.get_mut("plan").filter(|plan| !plan.is_null())
                        {
                            ensure(
                                plan["schema_version"] == 3,
                                "invalid schema 48 plan settings",
                            )?;
                            let visibility = plan["visibility"]
                                .as_object_mut()
                                .ok_or_else(|| Error::Invalid("invalid plan visibility".into()))?;
                            ensure(
                                !visibility.contains_key("doors")
                                    && !visibility.contains_key("windows"),
                                "ambiguous schema 48 opening visibility",
                            )?;
                            visibility.insert("doors".into(), true.into());
                            visibility.insert("windows".into(), true.into());
                            plan["schema_version"] = 4.into();
                        }
                    }
                }
            }
            value["schema_version"] = 49.into();
            Ok(())
        }
        47 => {
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "opening_tags",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "stairs",
                "roofs",
                "ceilings",
                "sheets",
                "schedules",
                "plan_graphics_templates",
                "phases",
            ] {
                let data = value
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<_> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid(format!("invalid {collection}")))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 47,
                        "invalid schema 47 native header",
                    )?;
                    entity["header"]["schema_version"] = 48.into();
                    if collection == "schedules" {
                        let parameters = entity["parameters"]
                            .as_object_mut()
                            .ok_or_else(|| Error::Invalid("invalid schedule parameters".into()))?;
                        ensure(
                            !parameters.contains_key("phase"),
                            "ambiguous schema 47 schedule phase",
                        )?;
                        parameters.insert(
                            "phase".into(),
                            serde_json::json!({"mode": "legacy_unphased"}),
                        );
                    }
                }
            }
            value["schema_version"] = 48.into();
            Ok(())
        }
        46 => {
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "opening_tags",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "stairs",
                "roofs",
                "ceilings",
                "sheets",
                "schedules",
                "plan_graphics_templates",
                "phases",
            ] {
                let data = value
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<_> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid(format!("invalid {collection}")))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 46,
                        "invalid schema 46 native header",
                    )?;
                    entity["header"]["schema_version"] = 47.into();
                    if collection == "schedules" {
                        let parameters = entity["parameters"]
                            .as_object_mut()
                            .ok_or_else(|| Error::Invalid("invalid schedule parameters".into()))?;
                        ensure(
                            !parameters.contains_key("group_by"),
                            "ambiguous schema 46 grouping",
                        )?;
                        parameters.insert("group_by".into(), serde_json::json!([]));
                    }
                }
            }
            value["schema_version"] = 47.into();
            Ok(())
        }
        45 => {
            // Validate every native collection/header before introducing defaults.
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "opening_tags",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "stairs",
                "roofs",
                "ceilings",
                "sheets",
                "schedules",
                "plan_graphics_templates",
                "phases",
            ] {
                let data = value
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<_> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid(format!("invalid {collection}")))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 45,
                        "invalid schema 45 native header",
                    )?;
                    entity["header"]["schema_version"] = 46.into();
                }
            }
            for opening in value["openings"].as_object_mut().unwrap().values_mut() {
                let parameters = opening["parameters"]
                    .as_object_mut()
                    .ok_or_else(|| Error::Invalid("invalid opening parameters".into()))?;
                ensure(
                    !parameters.contains_key("pane_position_override"),
                    "ambiguous schema 45 pane position override",
                )?;
                parameters.insert("pane_position_override".into(), serde_json::Value::Null);
            }
            value["schema_version"] = 46.into();
            Ok(())
        }
        44 => {
            let phases = value["phases"]
                .as_object()
                .ok_or_else(|| Error::Invalid("missing project phases".into()))?;
            let latest = phases
                .values()
                .max_by_key(|phase| phase["parameters"]["order"].as_u64())
                .ok_or_else(|| Error::Invalid("missing project phases".into()))?["header"]["id"]
                .clone();
            let views = value["views"]
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("invalid views map".into()))?;
            for view in views.values_mut() {
                if let Some(plan) = view["parameters"]
                    .get_mut("plan")
                    .filter(|plan| !plan.is_null())
                {
                    let plan = plan
                        .as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid plan settings".into()))?;
                    ensure(
                        plan.get("schema_version").and_then(|v| v.as_u64()) == Some(2)
                            && !plan.contains_key("target_phase")
                            && !plan.contains_key("phase_filter"),
                        "ambiguous schema 44 plan phase settings",
                    )?;
                    plan.insert("schema_version".into(), 3.into());
                    plan.insert("target_phase".into(), latest.clone());
                    plan.insert("phase_filter".into(), "ShowAll".into());
                }
            }
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "opening_tags",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "stairs",
                "roofs",
                "ceilings",
                "sheets",
                "schedules",
                "plan_graphics_templates",
                "phases",
            ] {
                let data = value
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<_> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid(format!("invalid {collection}")))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 44,
                        "invalid schema 44 native header",
                    )?;
                    entity["header"]["schema_version"] = 45.into();
                }
            }
            value["schema_version"] = 45.into();
            Ok(())
        }
        43 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            ensure(
                !object.contains_key("phases") && !object.contains_key("element_lifecycles"),
                "ambiguous schema 43 phase data",
            )?;
            let project_id: Id = serde_json::from_value(object["project"]["header"]["id"].clone())
                .map_err(storage)?;
            let mut existing = os_model::new_phase("Existing", 0);
            existing.header.schema_version = 44;
            existing.header.id = migrated_phase_id(project_id, 0x4f53_5048_4153_4501);
            let mut new_construction = os_model::new_phase("New Construction", 1);
            new_construction.header.schema_version = 44;
            new_construction.header.id = migrated_phase_id(project_id, 0x4f53_5048_4153_4502);
            let existing_id = existing.id();
            object.insert(
                "phases".into(),
                serde_json::to_value(BTreeMap::from([
                    (existing.id(), existing),
                    (new_construction.id(), new_construction),
                ]))
                .map_err(storage)?,
            );

            let mut lifecycles = serde_json::Map::new();
            for collection in [
                "walls",
                "openings",
                "floors",
                "stairs",
                "roofs",
                "ceilings",
                "columns",
                "rooms",
                "room_separation_lines",
            ] {
                let elements = object
                    .get(collection)
                    .and_then(serde_json::Value::as_object)
                    .ok_or_else(|| Error::Invalid(format!("missing or invalid {collection}")))?;
                for key in elements.keys() {
                    lifecycles.insert(
                        key.clone(),
                        serde_json::json!({"created_in": existing_id, "demolished_in": null}),
                    );
                }
            }
            object.insert(
                "element_lifecycles".into(),
                serde_json::Value::Object(lifecycles),
            );

            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "opening_tags",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "stairs",
                "roofs",
                "ceilings",
                "sheets",
                "schedules",
                "plan_graphics_templates",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid(format!("invalid {collection} map")))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 43,
                        "invalid schema 43 native header",
                    )?;
                    entity["header"]["schema_version"] = 44.into();
                }
            }
            object.insert("schema_version".into(), 44.into());
            Ok(())
        }
        42 => {
            // Decode the old shape strictly; tagged/new, mixed, and extra-field
            // references are ambiguous in schema 42 and must never be guessed.
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct LegacyReference {
                wall: os_core::Id,
                endpoint: os_model::DimensionEndpoint,
            }
            let convert = |reference: &mut serde_json::Value| -> Result<()> {
                let old: LegacyReference =
                    serde_json::from_value(reference.clone()).map_err(|e| {
                        Error::Invalid(format!("ambiguous schema 42 dimension reference: {e}"))
                    })?;
                *reference = serde_json::to_value(os_model::DimensionReference::WallEndpoint {
                    wall: old.wall,
                    endpoint: old.endpoint,
                })
                .map_err(storage)?;
                Ok(())
            };
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            let dimensions = object
                .get_mut("dimensions")
                .and_then(serde_json::Value::as_object_mut)
                .ok_or_else(|| Error::Invalid("missing or invalid dimensions map".into()))?;
            for dimension in dimensions.values_mut() {
                let p = dimension
                    .get_mut("parameters")
                    .and_then(serde_json::Value::as_object_mut)
                    .ok_or_else(|| Error::Invalid("invalid dimension parameters".into()))?;
                for key in ["first", "second"] {
                    convert(
                        p.get_mut(key)
                            .ok_or_else(|| Error::Invalid(format!("missing dimension {key}")))?,
                    )?;
                }
                let additional = p
                    .get_mut("additional")
                    .and_then(serde_json::Value::as_array_mut)
                    .ok_or_else(|| {
                        Error::Invalid("invalid dimension additional references".into())
                    })?;
                for reference in additional {
                    convert(reference)?;
                }
            }
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "opening_tags",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "stairs",
                "roofs",
                "ceilings",
                "sheets",
                "schedules",
                "plan_graphics_templates",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 42,
                        "invalid schema 42 native header",
                    )?;
                    entity["header"]["schema_version"] = 43.into();
                }
            }
            object.insert("schema_version".into(), 43.into());
            Ok(())
        }
        41 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            let schedules = object
                .get_mut("schedules")
                .and_then(serde_json::Value::as_object_mut)
                .ok_or_else(|| Error::Invalid("missing or invalid schedules map".into()))?;
            for schedule in schedules.values_mut() {
                let parameters = schedule
                    .get_mut("parameters")
                    .and_then(serde_json::Value::as_object_mut)
                    .ok_or_else(|| Error::Invalid("invalid schedule parameters".into()))?;
                ensure(
                    !parameters.contains_key("filters"),
                    "ambiguous schema 41 schedule filters",
                )?;
                parameters.insert("filters".into(), serde_json::json!([]));
            }
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "opening_tags",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "stairs",
                "roofs",
                "ceilings",
                "sheets",
                "schedules",
                "plan_graphics_templates",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 41,
                        "invalid schema 41 native header",
                    )?;
                    entity["header"]["schema_version"] = 42.into();
                }
            }
            object.insert("schema_version".into(), 42.into());
            Ok(())
        }
        40 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            let tags = object
                .get_mut("opening_tags")
                .and_then(serde_json::Value::as_object_mut)
                .ok_or_else(|| Error::Invalid("missing or invalid opening_tags map".into()))?;
            for tag in tags.values_mut() {
                let parameters = tag
                    .get_mut("parameters")
                    .and_then(serde_json::Value::as_object_mut)
                    .ok_or_else(|| Error::Invalid("invalid opening tag parameters".into()))?;
                ensure(
                    !parameters.contains_key("label_preset"),
                    "ambiguous schema 40 opening tag label preset",
                )?;
                parameters.insert("label_preset".into(), "Full".into());
            }
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "opening_tags",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "stairs",
                "roofs",
                "ceilings",
                "sheets",
                "schedules",
                "plan_graphics_templates",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 40,
                        "invalid schema 40 native header",
                    )?;
                    entity["header"]["schema_version"] = 41.into();
                }
            }
            object.insert("schema_version".into(), 41.into());
            Ok(())
        }
        39 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            let ceilings = object
                .get_mut("ceilings")
                .ok_or_else(|| Error::Invalid("missing ceilings".into()))?
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("invalid ceiling map".into()))?;
            for ceiling in ceilings.values_mut() {
                ensure(
                    ceiling["header"]["schema_version"] == 39,
                    "invalid schema 39 ceiling header",
                )?;
                let parameters = ceiling["parameters"]
                    .as_object_mut()
                    .ok_or_else(|| Error::Invalid("invalid ceiling parameters".into()))?;
                ensure(
                    !parameters.contains_key("boundary_room"),
                    "ambiguous schema 39 ceiling boundary source",
                )?;
                parameters.insert("boundary_room".into(), serde_json::Value::Null);
            }
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "opening_tags",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "stairs",
                "roofs",
                "ceilings",
                "sheets",
                "schedules",
                "plan_graphics_templates",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 39,
                        "invalid schema 39 native header",
                    )?;
                    entity["header"]["schema_version"] = 40.into();
                }
            }
            object.insert("schema_version".into(), 40.into());
            Ok(())
        }
        38 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            if let Some(ceilings) = object.get("ceilings") {
                // Some migration fixtures are produced by serializing the current
                // model and then downgrading only the schema markers. An empty
                // collection is unambiguous and safe to retain; real schema-38
                // data could not contain ceiling entities.
                ensure(
                    ceilings.as_object().is_some_and(serde_json::Map::is_empty),
                    "ambiguous schema 38 ceilings",
                )?;
            } else {
                object.insert("ceilings".into(), serde_json::json!({}));
            }
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "opening_tags",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "stairs",
                "roofs",
                "ceilings",
                "sheets",
                "schedules",
                "plan_graphics_templates",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 38,
                        "invalid schema 38 native header",
                    )?;
                    entity["header"]["schema_version"] = 39.into();
                }
            }
            for view in object["views"]
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("invalid views map".into()))?
                .values_mut()
            {
                if let Some(plan) = view["parameters"].get_mut("plan").filter(|p| !p.is_null()) {
                    match plan["schema_version"].as_u64() {
                        Some(1) => {
                            ensure(
                                plan.get("view_type").is_none()
                                    && plan["visibility"].get("ceilings").is_none(),
                                "ambiguous legacy plan settings",
                            )?;
                            plan["schema_version"] = 2.into();
                            plan["view_type"] = "FloorPlan".into();
                            plan["visibility"]["ceilings"] = true.into();
                        }
                        Some(2) => ensure(
                            matches!(
                                plan.get("view_type").and_then(serde_json::Value::as_str),
                                Some("FloorPlan" | "ReflectedCeilingPlan")
                            ) && plan["visibility"]["ceilings"].is_boolean(),
                            "ambiguous current plan settings",
                        )?,
                        _ => {
                            return Err(Error::Invalid("unsupported plan settings version".into()));
                        }
                    }
                }
            }
            object.insert("schema_version".into(), 39.into());
            Ok(())
        }
        37 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            ensure(!object.contains_key("roofs"), "ambiguous schema 37 roofs")?;
            object.insert("roofs".into(), serde_json::json!({}));
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "opening_tags",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "stairs",
                "roofs",
                "sheets",
                "schedules",
                "plan_graphics_templates",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 37,
                        "invalid schema 37 native header",
                    )?;
                    entity["header"]["schema_version"] = 38.into();
                }
            }
            object.insert("schema_version".into(), 38.into());
            Ok(())
        }
        36 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            ensure(!object.contains_key("stairs"), "ambiguous schema 36 stairs")?;
            object.insert("stairs".into(), serde_json::json!({}));
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "opening_tags",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "stairs",
                "sheets",
                "schedules",
                "plan_graphics_templates",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 36,
                        "invalid schema 36 native header",
                    )?;
                    entity["header"]["schema_version"] = 37.into();
                }
            }
            object.insert("schema_version".into(), 37.into());
            Ok(())
        }
        35 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "opening_tags",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "sheets",
                "schedules",
                "plan_graphics_templates",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 35,
                        "invalid schema 35 native header",
                    )?;
                    if collection == "floors" {
                        let params = entity
                            .get_mut("parameters")
                            .and_then(serde_json::Value::as_object_mut)
                            .ok_or_else(|| Error::Invalid("invalid floor parameters".into()))?;
                        ensure(
                            !params.contains_key("holes"),
                            "ambiguous schema 35 floor openings",
                        )?;
                        params.insert("holes".into(), serde_json::json!([]));
                    }
                    entity["header"]["schema_version"] = 36.into();
                }
            }
            object.insert("schema_version".into(), 36.into());
            Ok(())
        }
        34 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "opening_tags",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "sheets",
                "schedules",
                "plan_graphics_templates",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 34,
                        "invalid schema 34 native header",
                    )?;
                    if collection == "rooms" {
                        let params = entity
                            .get_mut("parameters")
                            .and_then(serde_json::Value::as_object_mut)
                            .ok_or_else(|| Error::Invalid("invalid room parameters".into()))?;
                        for field in ["floor_material", "wall_material", "ceiling_material"] {
                            ensure(
                                !params.contains_key(field),
                                "ambiguous schema 34 room material",
                            )?;
                            params.insert(field.into(), serde_json::Value::Null);
                        }
                    }
                    entity["header"]["schema_version"] = 35.into();
                }
            }
            object.insert("schema_version".into(), 35.into());
            Ok(())
        }
        33 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "opening_tags",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "sheets",
                "schedules",
                "plan_graphics_templates",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 33,
                        "invalid schema 33 native header",
                    )?;
                    if collection == "materials" {
                        let id: os_core::Id =
                            serde_json::from_value(entity["header"]["id"].clone())
                                .map_err(storage)?;
                        let params = entity
                            .get_mut("parameters")
                            .and_then(serde_json::Value::as_object_mut)
                            .ok_or_else(|| Error::Invalid("invalid material parameters".into()))?;
                        ensure(
                            !params.contains_key("color"),
                            "ambiguous schema 33 material color",
                        )?;
                        params.insert(
                            "color".into(),
                            serde_json::json!(os_model::legacy_surface_color(id)),
                        );
                    }
                    entity["header"]["schema_version"] = 34.into();
                }
            }
            object.insert("schema_version".into(), 34.into());
            Ok(())
        }
        32 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "opening_tags",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "sheets",
                "schedules",
                "plan_graphics_templates",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 32,
                        "invalid schema 32 native header",
                    )?;
                    if collection == "rooms" {
                        let params = entity
                            .get_mut("parameters")
                            .and_then(serde_json::Value::as_object_mut)
                            .ok_or_else(|| Error::Invalid("invalid room parameters".into()))?;
                        for field in ["floor_finish", "wall_finish", "ceiling_finish"] {
                            ensure(
                                !params.contains_key(field),
                                "ambiguous schema 32 room finish code",
                            )?;
                            params.insert(field.into(), serde_json::Value::Null);
                        }
                    }
                    if collection == "schedules" {
                        let params = &entity["parameters"];
                        ensure(
                            matches!(params["category"].as_str(), Some("Door" | "Window" | "All")),
                            "invalid schema 32 schedule category",
                        )?;
                        // Validation after migration also checks legacy column/sort compatibility.
                    }
                    entity["header"]["schema_version"] = 33.into();
                }
            }
            object.insert("schema_version".into(), 33.into());
            Ok(())
        }
        31 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "opening_tags",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "sheets",
                "schedules",
                "plan_graphics_templates",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 31,
                        "invalid schema 31 native header",
                    )?;
                    if collection == "opening_types" {
                        let family = entity
                            .get_mut("parameters")
                            .and_then(|p| p.get_mut("family"))
                            .and_then(serde_json::Value::as_object_mut)
                            .ok_or_else(|| Error::Invalid("invalid opening family".into()))?;
                        ensure(
                            family.get("version").and_then(serde_json::Value::as_u64) == Some(3),
                            "invalid schema 31 opening family version",
                        )?;
                        ensure(
                            !family.contains_key("panel_material")
                                && !family.contains_key("frame_material"),
                            "ambiguous schema 31 opening materials",
                        )?;
                        family.insert("version".into(), 4.into());
                        family.insert("panel_material".into(), serde_json::Value::Null);
                        family.insert("frame_material".into(), serde_json::Value::Null);
                    }
                    entity["header"]["schema_version"] = 32.into();
                }
            }
            object.insert("schema_version".into(), 32.into());
            Ok(())
        }
        30 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            ensure(
                !object.contains_key("opening_tags"),
                "ambiguous schema 30 opening_tags",
            )?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "sheets",
                "schedules",
                "plan_graphics_templates",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 30,
                        "invalid schema 30 native header",
                    )?;
                    entity["header"]["schema_version"] = 31.into();
                }
            }
            object.insert("opening_tags".into(), serde_json::json!({}));
            object.insert("schema_version".into(), 31.into());
            Ok(())
        }
        29 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "sheets",
                "schedules",
                "plan_graphics_templates",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 29,
                        "invalid schema 29 native header",
                    )?;
                    if collection == "openings" {
                        let params = entity["parameters"]
                            .as_object_mut()
                            .ok_or_else(|| Error::Invalid("invalid opening parameters".into()))?;
                        ensure(
                            !params.contains_key("width_override")
                                && !params.contains_key("height_override"),
                            "ambiguous schema 29 dimension overrides",
                        )?;
                        params.insert("width_override".into(), serde_json::Value::Null);
                        params.insert("height_override".into(), serde_json::Value::Null);
                    }
                    entity["header"]["schema_version"] = 30.into();
                }
            }
            object.insert("schema_version".into(), 30.into());
            Ok(())
        }
        28 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "sheets",
                "schedules",
                "plan_graphics_templates",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 28,
                        "invalid schema 28 native header",
                    )?;
                    if collection == "openings" {
                        let params = entity["parameters"]
                            .as_object_mut()
                            .ok_or_else(|| Error::Invalid("invalid opening parameters".into()))?;
                        ensure(
                            !params.contains_key("sill_override"),
                            "ambiguous schema 28 sill override",
                        )?;
                        params.insert("sill_override".into(), serde_json::Value::Null);
                    }
                    entity["header"]["schema_version"] = 29.into();
                }
            }
            object.insert("schema_version".into(), 29.into());
            Ok(())
        }
        27 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            ensure(
                !object.contains_key("plan_graphics_templates")
                    && !object.contains_key("plan_graphics"),
                "ambiguous schema 27 plan graphics",
            )?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "columns",
                "sheets",
                "schedules",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 27,
                        "invalid schema 27 native header",
                    )?;
                    entity["header"]["schema_version"] = 28.into();
                }
            }
            object.insert("plan_graphics_templates".into(), serde_json::json!({}));
            object.insert("plan_graphics".into(), serde_json::json!({}));
            object.insert("schema_version".into(), 28.into());
            Ok(())
        }
        26 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            ensure(
                !object.contains_key("columns"),
                "ambiguous schema 26 columns",
            )?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "sheets",
                "schedules",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 26,
                        "invalid schema 26 native header",
                    )?;
                    entity["header"]["schema_version"] = 27.into();
                }
            }
            object.insert("columns".into(), serde_json::json!({}));
            object.insert("schema_version".into(), 27.into());
            Ok(())
        }
        25 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "sheets",
                "schedules",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 25,
                        "invalid schema 25 native header",
                    )?;
                    entity["header"]["schema_version"] = 26.into();
                    if collection == "opening_types" {
                        let family = entity
                            .get_mut("parameters")
                            .and_then(|p| p.get_mut("family"))
                            .and_then(serde_json::Value::as_object_mut)
                            .ok_or_else(|| Error::Invalid("invalid opening family".into()))?;
                        ensure(
                            family.get("version").and_then(serde_json::Value::as_u64) == Some(2),
                            "invalid schema 25 opening family version",
                        )?;
                        ensure(
                            !family.contains_key("cut_profile"),
                            "ambiguous schema 25 cut profile",
                        )?;
                        ensure(
                            family.get("host_cut") == Some(&serde_json::json!("Rectangular")),
                            "invalid schema 25 host cut",
                        )?;
                        family.insert("version".into(), 3.into());
                        family.insert(
                            "cut_profile".into(),
                            serde_json::to_value(os_model::OpeningFamily::rectangle())
                                .map_err(|e| Error::Invalid(e.to_string()))?,
                        );
                    }
                }
            }
            object.insert("schema_version".into(), 26.into());
            Ok(())
        }
        24 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "sheets",
                "schedules",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 24,
                        "invalid schema 24 native header",
                    )?;
                    entity["header"]["schema_version"] = 25.into();
                    if collection == "opening_types" {
                        let family = entity
                            .get_mut("parameters")
                            .and_then(|p| p.get_mut("family"))
                            .and_then(serde_json::Value::as_object_mut)
                            .ok_or_else(|| Error::Invalid("invalid opening family".into()))?;
                        ensure(
                            family.get("version").and_then(serde_json::Value::as_u64) == Some(1),
                            "invalid schema 24 opening family version",
                        )?;
                        ensure(
                            !family.contains_key("frame_width")
                                && !family.contains_key("frame_depth"),
                            "ambiguous schema 24 frame definition",
                        )?;
                        family.insert("version".into(), 2.into());
                        family.insert("frame_width".into(), 0.0.into());
                        family.insert("frame_depth".into(), 0.05.into());
                    }
                }
            }
            object.insert("schema_version".into(), 25.into());
            Ok(())
        }
        23 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "sheets",
                "schedules",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 23,
                        "invalid schema 23 native header",
                    )?;
                    entity["header"]["schema_version"] = 24.into();
                    if collection == "opening_types" {
                        let p = entity
                            .get_mut("parameters")
                            .and_then(|p| p.as_object_mut())
                            .ok_or_else(|| {
                                Error::Invalid("invalid opening type parameters".into())
                            })?;
                        ensure(
                            !p.contains_key("family"),
                            "ambiguous schema 23 family definition",
                        )?;
                        let mut family = serde_json::to_value(os_model::OpeningFamily::default())
                            .map_err(storage)?;
                        let family = family
                            .as_object_mut()
                            .ok_or_else(|| Error::Invalid("invalid opening family".into()))?;
                        family.insert("version".into(), 1.into());
                        family.remove("frame_width");
                        family.remove("frame_depth");
                        family.remove("cut_profile");
                        family.remove("panel_material");
                        family.remove("frame_material");
                        family.remove("side_lite");
                        family.remove("door_leaves");
                        family.remove("extrusions");
                        p.insert("family".into(), serde_json::Value::Object(family.clone()));
                    }
                }
            }
            object.insert("schema_version".into(), 24.into());
            Ok(())
        }
        22 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "wall_types",
                "openings",
                "opening_types",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "sheets",
                "schedules",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    let header = entity
                        .get_mut("header")
                        .and_then(|h| h.as_object_mut())
                        .ok_or_else(|| Error::Invalid("missing native header".into()))?;
                    ensure(
                        header.get("schema_version").and_then(|v| v.as_u64()) == Some(22),
                        "invalid schema 22 native header",
                    )?;
                    header.insert("schema_version".into(), 23.into());
                    if collection == "opening_types" {
                        let parameters = entity
                            .get_mut("parameters")
                            .and_then(|p| p.as_object_mut())
                            .ok_or_else(|| {
                                Error::Invalid("invalid opening type parameters".into())
                            })?;
                        ensure(
                            !parameters.contains_key("pane_position"),
                            "ambiguous schema 22 pane position",
                        )?;
                        parameters.insert("pane_position".into(), "Center".into());
                    }
                }
            }
            object.insert("schema_version".into(), 23.into());
            Ok(())
        }
        21 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            ensure(
                !object.contains_key("wall_types") && !object.contains_key("wall_type_assignments"),
                "ambiguous schema 21 wall types",
            )?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "openings",
                "opening_types",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "sheets",
                "schedules",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    ensure(
                        entity["header"]["schema_version"] == 21,
                        "invalid schema 21 native header",
                    )?;
                    entity["header"]["schema_version"] = 22.into();
                }
            }
            object.insert("wall_types".into(), serde_json::json!({}));
            object.insert("wall_type_assignments".into(), serde_json::json!({}));
            object.insert("schema_version".into(), 22.into());
            Ok(())
        }
        20 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "wall_joins",
                "openings",
                "opening_types",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "sheets",
                "schedules",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    if collection == "wall_joins" {
                        ensure(
                            entity["header"]["type_id"] == "core.wall_butt_join",
                            "invalid schema 20 join type",
                        )?;
                        let p: os_model::ButtJoinParams =
                            serde_json::from_value(entity["parameters"].clone())
                                .map_err(storage)?;
                        entity["parameters"] =
                            serde_json::to_value(os_model::WallJoinParams::from(p))
                                .map_err(storage)?;
                        entity["header"]["type_id"] = "core.wall_join".into();
                    }
                    let header = entity
                        .get_mut("header")
                        .and_then(|h| h.as_object_mut())
                        .ok_or_else(|| Error::Invalid("missing native header".into()))?;
                    ensure(
                        header.get("schema_version").and_then(|v| v.as_u64()) == Some(20),
                        "invalid schema 20 native header",
                    )?;
                    header.insert("schema_version".into(), 21.into());
                }
            }
            object.insert("schema_version".into(), 21.into());
            Ok(())
        }
        19 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            ensure(
                !object.contains_key("wall_joins"),
                "ambiguous schema 19 wall_joins",
            )?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "openings",
                "opening_types",
                "rooms",
                "room_tags",
                "detail_lines",
                "room_separation_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "sheets",
                "schedules",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    let header = entity
                        .get_mut("header")
                        .and_then(|h| h.as_object_mut())
                        .ok_or_else(|| Error::Invalid("missing native header".into()))?;
                    ensure(
                        header.get("schema_version").and_then(|v| v.as_u64()) == Some(19),
                        "invalid schema 19 native header",
                    )?;
                    header.insert("schema_version".into(), 20.into());
                }
            }
            object.insert("wall_joins".into(), serde_json::json!({}));
            object.insert("schema_version".into(), 20.into());
            Ok(())
        }
        18 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            ensure(
                !object.contains_key("room_separation_lines"),
                "ambiguous schema 18 room_separation_lines",
            )?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "openings",
                "opening_types",
                "rooms",
                "room_tags",
                "detail_lines",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "sheets",
                "schedules",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    let header = entity
                        .get_mut("header")
                        .and_then(|h| h.as_object_mut())
                        .ok_or_else(|| Error::Invalid("missing native header".into()))?;
                    ensure(
                        header.get("schema_version").and_then(|v| v.as_u64()) == Some(18),
                        "invalid schema 18 native header",
                    )?;
                    header.insert("schema_version".into(), 19.into());
                }
            }
            object.insert("room_separation_lines".into(), serde_json::json!({}));
            object.insert("schema_version".into(), 19.into());
            Ok(())
        }

        17 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            ensure(
                !object.contains_key("detail_lines"),
                "ambiguous schema 17 detail_lines",
            )?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "openings",
                "opening_types",
                "rooms",
                "room_tags",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "sheets",
                "schedules",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    let header = entity
                        .get_mut("header")
                        .and_then(|h| h.as_object_mut())
                        .ok_or_else(|| Error::Invalid("missing native header".into()))?;
                    ensure(
                        header.get("schema_version").and_then(|v| v.as_u64()) == Some(17),
                        "invalid schema 17 native header",
                    )?;
                    header.insert("schema_version".into(), 18.into());
                }
            }
            object.insert("detail_lines".into(), serde_json::json!({}));
            object.insert("schema_version".into(), 18.into());
            Ok(())
        }
        16 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            let sheets = object
                .get_mut("sheets")
                .and_then(|s| s.as_object_mut())
                .ok_or_else(|| Error::Invalid("missing or invalid sheets".into()))?;
            for sheet in sheets.values_mut() {
                let parameters = sheet
                    .get_mut("parameters")
                    .and_then(|p| p.as_object_mut())
                    .ok_or_else(|| Error::Invalid("missing sheet parameters".into()))?;
                ensure(
                    !parameters.contains_key("schedule_placements"),
                    "ambiguous schema 16 schedule placements",
                )?;
                parameters.insert("schedule_placements".into(), serde_json::json!([]));
            }
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "openings",
                "opening_types",
                "rooms",
                "room_tags",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "sheets",
                "schedules",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    let header = entity
                        .get_mut("header")
                        .and_then(|h| h.as_object_mut())
                        .ok_or_else(|| Error::Invalid("missing native header".into()))?;
                    ensure(
                        header.get("schema_version").and_then(|v| v.as_u64()) == Some(16),
                        "invalid schema 16 native header",
                    )?;
                    header.insert("schema_version".into(), 17.into());
                }
            }
            object.insert("schema_version".into(), 17.into());
            Ok(())
        }
        15 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            ensure(
                !object.contains_key("schedules"),
                "ambiguous schema 15 schedules",
            )?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "openings",
                "opening_types",
                "rooms",
                "room_tags",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "sheets",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    let header = entity
                        .get_mut("header")
                        .and_then(|h| h.as_object_mut())
                        .ok_or_else(|| Error::Invalid("missing native header".into()))?;
                    ensure(
                        header.get("schema_version").and_then(|v| v.as_u64()) == Some(15),
                        "invalid schema 15 native header",
                    )?;
                    header.insert("schema_version".into(), 16.into());
                }
            }
            object.insert("schedules".into(), serde_json::json!({}));
            object.insert("schema_version".into(), 16.into());
            Ok(())
        }
        14 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "openings",
                "opening_types",
                "rooms",
                "room_tags",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
                "sheets",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    if collection == "views" {
                        ensure(
                            entity
                                .get("parameters")
                                .and_then(|parameters| parameters.get("section"))
                                .is_none(),
                            "ambiguous schema 14 section settings",
                        )?;
                    }
                    let header = entity
                        .get_mut("header")
                        .and_then(|h| h.as_object_mut())
                        .ok_or_else(|| Error::Invalid("missing native header".into()))?;
                    ensure(
                        header.get("schema_version").and_then(|v| v.as_u64()) == Some(14),
                        "invalid schema 14 native header",
                    )?;
                    header.insert("schema_version".into(), 15.into());
                }
            }
            object.insert("schema_version".into(), 15.into());
            Ok(())
        }
        13 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            ensure(!object.contains_key("sheets"), "ambiguous schema 13 sheets")?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "openings",
                "opening_types",
                "rooms",
                "room_tags",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    let header = entity
                        .get_mut("header")
                        .and_then(|h| h.as_object_mut())
                        .ok_or_else(|| Error::Invalid("missing native header".into()))?;
                    ensure(
                        header.get("schema_version").and_then(|v| v.as_u64()) == Some(13),
                        "invalid schema 13 native header",
                    )?;
                    header.insert("schema_version".into(), 14.into());
                }
            }
            object.insert("sheets".into(), serde_json::json!({}));
            object.insert("schema_version".into(), 14.into());
            Ok(())
        }
        12 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            ensure(
                !object.contains_key("room_tags"),
                "ambiguous schema 12 room_tags",
            )?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "openings",
                "opening_types",
                "rooms",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    let header = entity
                        .get_mut("header")
                        .and_then(|h| h.as_object_mut())
                        .ok_or_else(|| Error::Invalid("missing native header".into()))?;
                    ensure(
                        header.get("schema_version").and_then(|v| v.as_u64()) == Some(12),
                        "invalid schema 12 native header",
                    )?;
                    header.insert("schema_version".into(), 13.into());
                }
            }
            object.insert("room_tags".into(), serde_json::json!({}));
            object.insert("schema_version".into(), 13.into());
            Ok(())
        }
        11 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "openings",
                "opening_types",
                "rooms",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    if collection == "dimensions" {
                        ensure(
                            matches!(
                                entity["parameters"]["layout"].as_str(),
                                Some("Aligned" | "Chain" | "Baseline")
                            ),
                            "invalid schema 11 dimension layout",
                        )?;
                    }
                    let header = entity
                        .get_mut("header")
                        .and_then(|h| h.as_object_mut())
                        .ok_or_else(|| Error::Invalid("missing native header".into()))?;
                    ensure(
                        header.get("schema_version").and_then(|v| v.as_u64()) == Some(11),
                        "invalid schema 11 native header",
                    )?;
                    header.insert("schema_version".into(), 12.into());
                }
            }
            object.insert("schema_version".into(), 12.into());
            Ok(())
        }
        10 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "openings",
                "opening_types",
                "rooms",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    let header = entity
                        .get_mut("header")
                        .and_then(|h| h.as_object_mut())
                        .ok_or_else(|| Error::Invalid("missing native header".into()))?;
                    ensure(
                        header.get("schema_version").and_then(|v| v.as_u64()) == Some(10),
                        "invalid schema 10 native header",
                    )?;
                    header.insert("schema_version".into(), 11.into());
                    if collection == "dimensions" {
                        let params = entity
                            .get_mut("parameters")
                            .and_then(|p| p.as_object_mut())
                            .ok_or_else(|| Error::Invalid("missing dimension parameters".into()))?;
                        ensure(
                            !params.contains_key("layout")
                                && !params.contains_key("additional")
                                && !params.contains_key("baseline_spacing_m"),
                            "ambiguous schema 10 dimension layout",
                        )?;
                        params.insert("layout".into(), "Aligned".into());
                        params.insert("additional".into(), serde_json::json!([]));
                        params.insert("baseline_spacing_m".into(), 0.25.into());
                    }
                }
            }
            object.insert("schema_version".into(), 11.into());
            Ok(())
        }
        9 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "openings",
                "opening_types",
                "rooms",
                "dimensions",
                "grids",
                "materials",
                "views",
                "floors",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid collection".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    let header = entity
                        .get_mut("header")
                        .and_then(|h| h.as_object_mut())
                        .ok_or_else(|| Error::Invalid("missing native header".into()))?;
                    ensure(
                        header.get("schema_version").and_then(|v| v.as_u64()) == Some(9),
                        "invalid schema 9 native header",
                    )?;
                    header.insert("schema_version".into(), 10.into());
                    if collection == "openings" {
                        let params = entity
                            .get_mut("parameters")
                            .and_then(|p| p.as_object_mut())
                            .ok_or_else(|| Error::Invalid("missing opening parameters".into()))?;
                        ensure(
                            !params.contains_key("hinge") && !params.contains_key("swing"),
                            "ambiguous schema 9 opening orientation",
                        )?;
                        params.insert("hinge".into(), "Start".into());
                        params.insert("swing".into(), "Left".into());
                    }
                }
            }
            object.insert("schema_version".into(), 10.into());
            Ok(())
        }
        8 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            ensure(!object.contains_key("floors"), "ambiguous schema 8 floors")?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "openings",
                "opening_types",
                "rooms",
                "dimensions",
                "grids",
                "materials",
                "views",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid collection".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    let header = entity
                        .get_mut("header")
                        .and_then(|h| h.as_object_mut())
                        .ok_or_else(|| Error::Invalid("missing native header".into()))?;
                    ensure(
                        header.get("schema_version").and_then(|v| v.as_u64()) == Some(8),
                        "invalid schema 8 native header",
                    )?;
                    header.insert("schema_version".into(), 9.into());
                }
            }
            object.insert("floors".into(), serde_json::json!({}));
            object.insert("schema_version".into(), 9.into());
            Ok(())
        }
        7 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            ensure(
                !object.contains_key("opening_types"),
                "ambiguous schema 7 opening_types",
            )?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "openings",
                "rooms",
                "dimensions",
                "grids",
                "materials",
                "views",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    let header = entity
                        .get_mut("header")
                        .and_then(|v| v.as_object_mut())
                        .ok_or_else(|| Error::Invalid("missing header".into()))?;
                    ensure(
                        header.get("schema_version").and_then(|v| v.as_u64()) == Some(7),
                        "unsupported schema 7 entity header",
                    )?;
                    header.insert("schema_version".into(), 8.into());
                    if collection == "openings" {
                        let p = entity
                            .get_mut("parameters")
                            .and_then(|v| v.as_object_mut())
                            .ok_or_else(|| Error::Invalid("missing opening parameters".into()))?;
                        ensure(
                            p.len() == 7
                                && ["name", "host", "offset", "kind", "width", "height", "sill"]
                                    .iter()
                                    .all(|key| p.contains_key(*key)),
                            "ambiguous schema 7 opening parameters",
                        )?;
                        let mut legacy = serde_json::Map::new();
                        for key in ["kind", "width", "height", "sill"] {
                            legacy.insert(
                                key.into(),
                                p.remove(key).expect("checked old opening field"),
                            );
                        }
                        p.insert("definition".into(), serde_json::json!({"Legacy": legacy}));
                    }
                }
            }
            object.insert("opening_types".into(), serde_json::json!({}));
            object.insert("schema_version".into(), 8.into());
            Ok(())
        }
        6 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            ensure(
                !object.contains_key("dimensions"),
                "ambiguous schema 6 dimensions",
            )?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "openings",
                "rooms",
                "grids",
                "materials",
                "views",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    let header = entity
                        .get_mut("header")
                        .and_then(|v| v.as_object_mut())
                        .ok_or_else(|| Error::Invalid("missing header".into()))?;
                    ensure(
                        header.get("schema_version").and_then(|v| v.as_u64()) == Some(6),
                        "unsupported schema 6 entity header",
                    )?;
                    header.insert("schema_version".into(), 7.into());
                }
            }
            object.insert("dimensions".into(), serde_json::json!({}));
            object.insert("schema_version".into(), 7.into());
            Ok(())
        }
        5 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            ensure(!object.contains_key("rooms"), "ambiguous schema 5 rooms")?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "openings",
                "grids",
                "materials",
                "views",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    let header = entity
                        .get_mut("header")
                        .and_then(|v| v.as_object_mut())
                        .ok_or_else(|| Error::Invalid("missing header".into()))?;
                    ensure(
                        header.get("schema_version").and_then(|v| v.as_u64()) == Some(5),
                        "unsupported schema 5 entity header",
                    )?;
                    header.insert("schema_version".into(), 6.into());
                }
            }
            object.insert("rooms".into(), serde_json::json!({}));
            object.insert("schema_version".into(), 6.into());
            Ok(())
        }
        4 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            ensure(
                !object.contains_key("openings"),
                "ambiguous schema 4 openings",
            )?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "grids",
                "materials",
                "views",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    let header = entity
                        .get_mut("header")
                        .and_then(|v| v.as_object_mut())
                        .ok_or_else(|| Error::Invalid("missing header".into()))?;
                    ensure(
                        header.get("schema_version").and_then(|v| v.as_u64()) == Some(4),
                        "unsupported schema 4 entity header",
                    )?;
                    header.insert("schema_version".into(), 5.into());
                }
            }
            object.insert("openings".into(), serde_json::json!({}));
            object.insert("schema_version".into(), 5.into());
            Ok(())
        }
        3 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            ensure(!object.contains_key("grids"), "ambiguous schema 3 grids")?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "materials",
                "views",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    let header = entity
                        .get_mut("header")
                        .and_then(|v| v.as_object_mut())
                        .ok_or_else(|| Error::Invalid("missing header".into()))?;
                    ensure(
                        header.get("schema_version").and_then(|v| v.as_u64()) == Some(3),
                        "unsupported schema 3 entity header",
                    )?;
                    header.insert("schema_version".into(), 4.into());
                }
            }
            object.insert("grids".into(), serde_json::json!({}));
            object.insert("schema_version".into(), 4.into());
            Ok(())
        }
        2 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "materials",
                "views",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    let header = entity
                        .get_mut("header")
                        .and_then(|v| v.as_object_mut())
                        .ok_or_else(|| Error::Invalid("missing header".into()))?;
                    ensure(
                        header.get("schema_version").and_then(|v| v.as_u64()) == Some(2),
                        "unsupported schema 2 entity header",
                    )?;
                    header.insert("schema_version".into(), 3.into());
                    if collection == "views" {
                        let params = entity
                            .get_mut("parameters")
                            .and_then(|v| v.as_object_mut())
                            .ok_or_else(|| Error::Invalid("missing view parameters".into()))?;
                        ensure(
                            !params.contains_key("plan")
                                && !params.contains_key("settings_revision"),
                            "ambiguous schema 2 view settings",
                        )?;
                        let settings =
                            if params.get("kind").and_then(|v| v.as_str()) == Some("Plan") {
                                let mut settings =
                                    serde_json::to_value(os_model::PlanSettings::default())
                                        .map_err(storage)?;
                                let plan = settings.as_object_mut().unwrap();
                                plan.remove("target_phase");
                                plan.remove("phase_filter");
                                plan.insert("schema_version".into(), 2.into());
                                let visibility =
                                    plan.get_mut("visibility").unwrap().as_object_mut().unwrap();
                                visibility.remove("doors");
                                visibility.remove("windows");
                                settings
                            } else {
                                serde_json::Value::Null
                            };
                        params.insert("plan".into(), settings);
                        params.insert("settings_revision".into(), 0.into());
                    }
                }
            }
            object.insert("schema_version".into(), 3.into());
            Ok(())
        }
        1 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            ensure(
                !object.contains_key("extensions") && !object.contains_key("plugin_requirements"),
                "ambiguous schema 1 extension fields",
            )?;
            object.insert("extensions".into(), serde_json::json!({}));
            object.insert("plugin_requirements".into(), serde_json::json!({}));
            object.insert("schema_version".into(), 2.into());
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "materials",
                "views",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    let header = entity
                        .get_mut("header")
                        .and_then(|v| v.as_object_mut())
                        .ok_or_else(|| Error::Invalid("missing header".into()))?;
                    ensure(
                        header.get("schema_version").and_then(|v| v.as_u64()) == Some(1),
                        "unsupported schema 1 entity header",
                    )?;
                    header.insert("schema_version".into(), 2.into());
                }
            }
            Ok(())
        }
        0 => {
            let object = value
                .as_object_mut()
                .ok_or_else(|| Error::Invalid("model must be an object".into()))?;
            object.insert("schema_version".into(), 1.into());
            for collection in [
                "project",
                "sites",
                "buildings",
                "levels",
                "walls",
                "materials",
                "views",
            ] {
                let data = object
                    .get_mut(collection)
                    .ok_or_else(|| Error::Invalid(format!("missing {collection}")))?;
                let entities: Vec<&mut serde_json::Value> = if collection == "project" {
                    vec![data]
                } else {
                    data.as_object_mut()
                        .ok_or_else(|| Error::Invalid("invalid entity map".into()))?
                        .values_mut()
                        .collect()
                };
                for entity in entities {
                    let header = entity
                        .get_mut("header")
                        .and_then(|h| h.as_object_mut())
                        .ok_or_else(|| Error::Invalid("missing header".into()))?;
                    header.insert("schema_version".into(), 1.into());
                    header
                        .entry("properties")
                        .or_insert_with(|| serde_json::json!({}));
                    header
                        .entry("relationships")
                        .or_insert_with(|| serde_json::json!({}));
                    if collection == "levels" {
                        let p = entity
                            .get_mut("parameters")
                            .and_then(|p| p.as_object_mut())
                            .ok_or_else(|| Error::Invalid("missing level parameters".into()))?;
                        let z = p
                            .remove("z")
                            .ok_or_else(|| Error::Invalid("schema 0 level is missing z".into()))?;
                        ensure(!p.contains_key("elevation"), "ambiguous schema 0 level")?;
                        p.insert("elevation".into(), z);
                    }
                }
            }
            Ok(())
        }
        version => Err(Error::Unsupported(format!("model schema {version}"))),
    }
}

#[cfg(test)]
#[path = "../tests/common/mod.rs"]
mod migration_test_common;

#[cfg(test)]
fn remove_phase_fields_from_legacy_fixture(value: &mut serde_json::Value) {
    migration_test_common::reverse_wall_paths(value);
    if let Some(types) = value["opening_types"].as_object_mut() {
        for ty in types.values_mut() {
            let family = &mut ty["parameters"]["family"];
            if family["version"] == 6 {
                family["version"] = 5.into();
                family.as_object_mut().unwrap().remove("door_leaves");
            }
            if family["version"] == 5 {
                family["version"] = 4.into();
                family.as_object_mut().unwrap().remove("side_lite");
            }
        }
    }
    if let Some(views) = value["views"].as_object_mut() {
        for view in views.values_mut() {
            if let Some(plan) = view["parameters"]["plan"].as_object_mut() {
                plan.remove("target_phase");
                plan.remove("phase_filter");
                if let Some(visibility) = plan
                    .get_mut("visibility")
                    .and_then(serde_json::Value::as_object_mut)
                {
                    visibility.remove("doors");
                    visibility.remove("windows");
                }
                if plan["schema_version"] == 3 || plan["schema_version"] == 4 {
                    plan.insert("schema_version".into(), 2.into());
                }
            }
        }
    }
    if let Some(object) = value.as_object_mut() {
        object.remove("phases");
        object.remove("element_lifecycles");
        // Fixtures are serialized from the current `Model`; rewind collections
        // introduced after each fixture's source schema before testing history.
        object.remove("railings");
        object.remove("railing_types");
        object.remove("casework_types");
        object.remove("casework");
        object.remove("sheet_sets");
        object.remove("drawing_issues");
        // Schema-74 links must stay absent until their own strict migration.
        object.remove("plan_callouts");
        object.remove("section_callouts");
        object.remove("text_notes");
        object.remove("plan_hidden_openings");
        object.remove("plan_element_graphics_overrides");
        object.remove("plan_graphics_rules");
        object.remove("opening_marks");
    }
    if let Some(sheets) = value
        .get_mut("sheets")
        .and_then(serde_json::Value::as_object_mut)
    {
        for sheet in sheets.values_mut() {
            if let Some(viewports) = sheet
                .get_mut("parameters")
                .and_then(|p| p.get_mut("viewports"))
                .and_then(serde_json::Value::as_array_mut)
            {
                for viewport in viewports {
                    if let Some(viewport) = viewport.as_object_mut() {
                        viewport.remove("detail_number");
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/openings.rs"]
mod opening_tests;

#[cfg(test)]
#[path = "tests/floors.rs"]
mod floor_tests;

#[cfg(test)]
#[path = "tests/columns.rs"]
mod column_tests;

#[cfg(test)]
#[path = "tests/stairs.rs"]
mod stair_tests;

#[cfg(test)]
#[path = "tests/ramps.rs"]
mod ramp_tests;

#[cfg(test)]
#[path = "tests/casework.rs"]
mod casework_tests;

#[cfg(test)]
#[path = "tests/roofs.rs"]
mod roof_tests;

#[cfg(test)]
#[path = "tests/ceilings.rs"]
mod ceiling_tests;

#[cfg(test)]
fn reverse_schema_38_plan_settings(value: &mut serde_json::Value) {
    if let Some(views) = value
        .get_mut("views")
        .and_then(serde_json::Value::as_object_mut)
    {
        for view in views.values_mut() {
            if let Some(plan) = view
                .get_mut("parameters")
                .and_then(|parameters| parameters.get_mut("plan"))
                .filter(|plan| !plan.is_null())
            {
                plan["schema_version"] = 1.into();
                if let Some(settings) = plan.as_object_mut() {
                    settings.remove("view_type");
                    settings.remove("target_phase");
                    settings.remove("phase_filter");
                }
                if let Some(visibility) = plan
                    .get_mut("visibility")
                    .and_then(serde_json::Value::as_object_mut)
                {
                    visibility.remove("ceilings");
                    visibility.remove("doors");
                    visibility.remove("windows");
                }
            }
        }
    }
}

#[cfg(test)]
fn apply_schema_38_plan_settings(value: &mut serde_json::Value) {
    migration_test_common::apply_wall_paths(value);
    let latest = value["phases"]
        .as_object()
        .and_then(|phases| {
            phases
                .values()
                .max_by_key(|p| p["parameters"]["order"].as_u64())
        })
        .map(|p| p["header"]["id"].clone())
        .unwrap_or(serde_json::Value::Null);
    if let Some(views) = value
        .get_mut("views")
        .and_then(serde_json::Value::as_object_mut)
    {
        for view in views.values_mut() {
            if let Some(plan) = view
                .get_mut("parameters")
                .and_then(|parameters| parameters.get_mut("plan"))
                .filter(|plan| !plan.is_null())
            {
                plan["schema_version"] = 4.into();
                plan["target_phase"] = latest.clone();
                plan["phase_filter"] = "ShowAll".into();
                plan["view_type"] = "FloorPlan".into();
                plan["visibility"]["ceilings"] = true.into();
                plan["visibility"]["doors"] = true.into();
                plan["visibility"]["windows"] = true.into();
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/sheets.rs"]
mod sheet_tests;

#[cfg(test)]
mod tests {
    #[test]
    fn migrate_group_templates_advances_only_native_headers() {
        let slot = serde_json::json!({"header": {"schema_version": 86}});
        let mut model = serde_json::json!({
            "schema_version": 86,
            "group_definitions": {"g": {
                "header": {"schema_version": 86},
                "parameters": {"template": {
                    "walls": {"w": slot}, "openings": {"o": slot},
                    "joins": {"j": slot}, "opening_tags": {"t": slot}
                }},
                "extensions": {"opaque": slot}
            }}
        });
        let mut invalid = model.clone();
        invalid["group_definitions"]["g"]["parameters"]["template"]["walls"]["w"] =
            serde_json::json!({"header": {"schema_version": 85}});
        assert!(migrate_step(&mut invalid, 86).is_err());
        migrate_step(&mut model, 86).unwrap();
        let group = &model["group_definitions"]["g"];
        assert_eq!(group["header"]["schema_version"], 87);
        for collection in group["parameters"]["template"]
            .as_object()
            .unwrap()
            .values()
        {
            for entity in collection.as_object().unwrap().values() {
                assert_eq!(entity["header"]["schema_version"], 87);
            }
        }
        assert_eq!(group["extensions"]["opaque"], slot);
    }

    #[test]
    fn migrated_model_budget_matches_the_native_writer_without_an_extra_buffer() {
        let model = os_model::Model::new("Budget");
        let length = serde_json::to_vec_pretty(&model).unwrap().len() as u64;
        assert!(super::validate_serialized_model_size(&model, length).is_ok());
        assert!(super::validate_serialized_model_size(&model, length - 1).is_err());
        assert!(super::validate_serialized_model_size(&model, 0).is_err());
    }
    use super::*;
    fn archive(path: &Path, manifest: &Manifest, model: &serde_json::Value, extra: bool) {
        let mut zip = ZipWriter::new(File::create(path).unwrap());
        let options = SimpleFileOptions::default();
        zip.start_file("manifest.toml", options).unwrap();
        zip.write_all(toml::to_string(manifest).unwrap().as_bytes())
            .unwrap();
        let data = serde_json::to_vec(model).unwrap();
        zip.start_file("model.json", options).unwrap();
        zip.write_all(&data).unwrap();
        if extra {
            zip.start_file("model.copy", options).unwrap();
            zip.write_all(&data).unwrap();
        }
        zip.finish().unwrap();
    }
    fn manifest(model: &serde_json::Value) -> Manifest {
        Manifest {
            format: "OpenStructure".into(),
            container_version: 1,
            schema_version: model["schema_version"].as_u64().unwrap() as u32,
            project_id: serde_json::from_value(model["project"]["header"]["id"].clone()).unwrap(),
            model_entry: "model.json".into(),
            units: "metres".into(),
        }
    }
    #[test]
    fn old_container_opens_migrates_and_resaves_as_current_schema() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("old.osb");
        let value: serde_json::Value =
            serde_json::from_str(include_str!("../../../fixtures/schema-0-model.json")).unwrap();
        let old_manifest = manifest(&value);
        archive(&path, &old_manifest, &value, false);
        let document = ZipJsonStorage.open(&path).unwrap();
        assert_eq!(document.model().project.id(), old_manifest.project_id);
        assert_eq!(document.model().schema_version, SCHEMA_VERSION);
        assert_eq!(
            document
                .model()
                .levels
                .values()
                .next()
                .unwrap()
                .parameters
                .elevation,
            2.5
        );
        ZipJsonStorage.save(&document, &path).unwrap();
        assert_eq!(
            ZipJsonStorage.open(&path).unwrap().model(),
            document.model()
        );
        let mut zip = ZipArchive::new(File::open(path).unwrap()).unwrap();
        let manifest: Manifest =
            toml::from_str(&read_entry(&mut zip, "manifest.toml", MAX_MANIFEST_BYTES).unwrap())
                .unwrap();
        assert_eq!(manifest.schema_version, SCHEMA_VERSION);
    }
    #[test]
    fn all_entity_types_and_extension_data_survive_storage() {
        use os_core::Point2;
        use os_model::{Material, MaterialParams, Wall, WallParams};
        let mut model = Model::new("All entities");
        let material = Material::new(
            "core.material",
            MaterialParams {
                cut_pattern: None,
                name: "Timber".into(),
                density_kg_m3: 500.0,
                color: [180, 180, 180],
            },
        );
        let material_id = material.id();
        model.materials.insert(material_id, material);
        let level = *model.levels.keys().next().unwrap();
        let mut wall = Wall::new(
            "org.openstructure.walls.wall",
            WallParams {
                name: "Wall".into(),
                path: os_model::WallPath::Straight {
                    start: Point2::new(1.0, 2.0),
                    end: Point2::new(6.0, 2.0),
                },
                thickness: 0.2,
                height: 3.0,
                level,
                material: Some(material_id),
            },
        );
        wall.header.properties.insert(
            "example.fire-rating".into(),
            serde_json::json!({"minutes":60,"notes":["test fixture"]}),
        );
        wall.header
            .relationships
            .insert("example.reference".into(), vec![material_id, level]);
        model.walls.insert(wall.id(), wall);
        let document = Document::from_model(model).unwrap();
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("complete.osb");
        ZipJsonStorage.save(&document, &path).unwrap();
        assert_eq!(
            ZipJsonStorage.open(&path).unwrap().model(),
            document.model()
        );
    }
    #[test]
    fn corrupt_versions_identity_and_relationships_fail_at_the_open_boundary() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("bad.osb");
        for case in [
            "container",
            "future",
            "mismatch",
            "project",
            "units",
            "backend",
            "entity_schema",
            "relationship",
        ] {
            let mut model = serde_json::to_value(Model::new("Test")).unwrap();
            let mut metadata = manifest(&model);
            match case {
                "container" => metadata.container_version = 999,
                "future" => {
                    metadata.schema_version = 999;
                    model["schema_version"] = 999.into();
                }
                "mismatch" => model["schema_version"] = 0.into(),
                "project" => metadata.project_id = Id::new(),
                "units" => metadata.units = "feet".into(),
                "backend" => metadata.model_entry = "model.sqlite".into(),
                "entity_schema" => model["project"]["header"]["schema_version"] = 999.into(),
                "relationship" => {
                    model["project"]["header"]["relationships"] =
                        serde_json::json!({"missing":[Id::new()]})
                }
                _ => unreachable!(),
            }
            archive(&path, &metadata, &model, false);
            assert!(
                ZipJsonStorage.open(&path).is_err(),
                "accepted corrupt {case}"
            );
        }
    }
    #[test]
    fn duplicate_model_entries_are_not_silently_deduplicated() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("duplicate.osb");
        let model = serde_json::to_value(Model::new("Test")).unwrap();
        archive(&path, &manifest(&model), &model, true);
        // The ZIP writer forbids duplicates. Rename the second entry in both
        // its local and central headers to create an independently malformed ZIP.
        let mut bytes = std::fs::read(&path).unwrap();
        let matches: Vec<_> = bytes
            .windows(10)
            .enumerate()
            .filter_map(|(i, b)| (b == b"model.copy").then_some(i))
            .collect();
        assert_eq!(matches.len(), 2);
        for i in matches {
            bytes[i..i + 10].copy_from_slice(b"model.json");
        }
        std::fs::write(&path, bytes).unwrap();
        let error = ZipJsonStorage
            .open(&path)
            .err()
            .expect("duplicate model accepted");
        assert!(
            error.to_string().contains("duplicate archive entry"),
            "{error}"
        );
    }
    #[test]
    fn save_reopen_and_replace() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.osb");
        let mut doc = Document::new("Original").unwrap();
        ZipJsonStorage.save(&doc, &path).unwrap();
        doc.execute(
            "rename",
            vec![os_document::Command::RenameProject("Changed".into())],
        )
        .unwrap();
        ZipJsonStorage.save(&doc, &path).unwrap();
        let opened = ZipJsonStorage.open(&path).unwrap();
        assert_eq!(doc.model(), opened.model());
        assert!(!opened.can_undo());
    }
    #[test]
    fn migration_fixture_and_future_rejection() {
        let mut v: serde_json::Value =
            serde_json::from_str(include_str!("../../../fixtures/schema-0-model.json")).unwrap();
        migrate(&mut v, 0).unwrap();
        let model: Model = serde_json::from_value(v).unwrap();
        model.validate().unwrap();
        assert_eq!(
            model.levels.values().next().unwrap().parameters.elevation,
            2.5
        );
        assert!(migrate(&mut serde_json::json!({}), SCHEMA_VERSION + 1).is_err());
    }
    #[test]
    fn malformed_archives_are_errors() {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), b"not a zip").unwrap();
        assert!(ZipJsonStorage.open(file.path()).is_err());
    }
}
