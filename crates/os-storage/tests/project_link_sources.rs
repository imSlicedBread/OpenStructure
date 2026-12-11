use os_document::{Command, Document};
use os_storage::{StorageBackend, ZipJsonStorage, read_project_link_source};

#[test]
fn project_link_digest_describes_the_same_checked_bytes_as_the_source_document() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("source.osb");
    let mut source = Document::new("Source before reload").unwrap();
    ZipJsonStorage.save(&source, &path).unwrap();

    let original = std::fs::read(&path).unwrap();
    let (snapshot, digest) = read_project_link_source(&path).unwrap();
    assert_eq!(snapshot.model(), source.model());
    assert_eq!(digest, os_model::sha256(&original));
    let size = original.len() as u64;
    let (bounded, bounded_digest, consumed) =
        os_storage::read_project_link_source_bounded(&path, size).unwrap();
    assert_eq!(bounded.model(), snapshot.model());
    assert_eq!(bounded_digest, digest);
    assert_eq!(consumed, size);
    assert!(os_storage::read_project_link_source_bounded(&path, size - 1).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), original);

    source
        .execute(
            "Rename source",
            vec![Command::RenameProject("Source after reload".into())],
        )
        .unwrap();
    ZipJsonStorage.save(&source, &path).unwrap();
    let (reloaded, new_digest) = read_project_link_source(&path).unwrap();
    assert_eq!(reloaded.model(), source.model());
    assert_eq!(
        snapshot.model().project.parameters.name,
        "Source before reload"
    );
    assert_ne!(digest, new_digest);
}

#[test]
fn unreadable_or_invalid_source_cannot_be_published_as_a_link_snapshot() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("invalid.osb");
    assert!(read_project_link_source(&path).is_err());
    std::fs::write(&path, b"invalid native project").unwrap();
    assert!(read_project_link_source(&path).is_err());
}

#[test]
fn failed_archive_reads_consume_the_shared_budget() {
    use os_storage::read_project_link_source_against_budget;

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("malformed.osb");
    let malformed = b"invalid zip archive";
    let size = malformed.len() as u64;
    let mut remaining = size * 2 + 1;
    assert!(read_project_link_source_against_budget(&path, &mut remaining).is_err());
    assert_eq!(remaining, size * 2 + 1);

    std::fs::write(&path, malformed).unwrap();
    for expected in [size + 1, 1, 1] {
        assert!(read_project_link_source_against_budget(&path, &mut remaining).is_err());
        assert_eq!(remaining, expected);
    }
}
