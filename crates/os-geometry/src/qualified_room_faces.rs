//! Qualified source identities around the existing measured room topology.
use super::{BoundaryDiagnostic, FaceKey, MAX_ROOM_SEGMENTS, RoomFaces, derive_paths};
use os_core::Id;
use os_model::{RoomBoundarySignature, RoomBoundarySource, WallPath};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct QualifiedRoomFaces {
    pub faces: RoomFaces,
    by_source: BTreeMap<RoomBoundarySource, Id>,
    by_id: BTreeMap<Id, RoomBoundarySource>,
}

impl QualifiedRoomFaces {
    /// Translate a measured face key to persistable identities. A key containing
    /// an unknown runtime ID produces an empty (invalid) signature.
    pub fn signature(&self, key: &FaceKey) -> RoomBoundarySignature {
        key.as_signature()
            .iter()
            .map(|(id, forward)| Some((*self.by_id.get(id)?, *forward)))
            .collect::<Option<_>>()
            .unwrap_or_default()
    }

    /// Recover the canonical key for seed resolution. Missing source paths
    /// leave the room unresolved even if another instance has the same geometry.
    pub fn key(&self, sides: &[(RoomBoundarySource, bool)]) -> Option<FaceKey> {
        if !(3..=MAX_ROOM_SEGMENTS).contains(&sides.len()) {
            return None;
        }
        let raw = sides
            .iter()
            .map(|(source, forward)| Some((*self.by_source.get(source)?, *forward)))
            .collect::<Option<Vec<_>>>()?;
        FaceKey::from_signature(&raw)
    }
}

fn runtime_id(source: RoomBoundarySource) -> Result<Id, BoundaryDiagnostic> {
    let (domain, path, source_project, source_entity) = match source {
        RoomBoundarySource::Host(id) if !id.0.is_nil() => return Ok(id),
        RoomBoundarySource::Host(id) => return Err(BoundaryDiagnostic::InvalidSegment(id)),
        RoomBoundarySource::Linked {
            link,
            source_project,
            source_entity,
        } => (
            b"OpenStructure linked room boundary v1",
            [Some(link), None, None, None],
            source_project,
            source_entity,
        ),
        RoomBoundarySource::NestedLinked {
            link_path,
            source_project,
            source_entity,
        } => (
            b"OpenStructure linked room boundary v2",
            link_path,
            source_project,
            source_entity,
        ),
    };
    let mut bytes = domain.to_vec();
    for id in path
        .into_iter()
        .flatten()
        .chain([source_project, source_entity])
    {
        if id.0.is_nil() {
            return Err(BoundaryDiagnostic::InvalidSegment(id));
        }
        bytes.extend_from_slice(id.0.as_bytes());
    }
    let digest = os_model::sha256(&bytes);
    let id = Id(digest[..32]
        .parse()
        .expect("32 SHA-256 hex digits form a UUID"));
    if id.0.is_nil() {
        return Err(BoundaryDiagnostic::InvalidSegment(id));
    }
    Ok(id)
}

/// Inputs are paths in a common host coordinate system. Only identity is adapted:
/// lattice tolerance, path orientation, analytic area and work limits are shared.
pub fn derive_qualified_path_faces(
    paths: &[(RoomBoundarySource, WallPath)],
) -> Result<QualifiedRoomFaces, BoundaryDiagnostic> {
    if paths.len() > MAX_ROOM_SEGMENTS {
        return Err(BoundaryDiagnostic::ResourceLimit);
    }
    let mut by_source = BTreeMap::new();
    let mut by_id = BTreeMap::new();
    let mut raw = Vec::with_capacity(paths.len());
    for &(source, path) in paths {
        let id = runtime_id(source)?;
        // Includes repeated sources and linked-ID collisions with a host or another link.
        if by_id.insert(id, source).is_some() {
            return Err(BoundaryDiagnostic::DuplicateBoundary(id));
        }
        by_source.insert(source, id);
        raw.push((id, path));
    }
    Ok(QualifiedRoomFaces {
        faces: derive_paths(raw.into_iter())?,
        by_source,
        by_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use os_core::Point2;

    #[test]
    fn twin_link_instances_round_trip_disjoint_faces_without_aliasing() {
        let project = Id::new();
        let entities = [Id::new(), Id::new(), Id::new(), Id::new()];
        let links = [Id::new(), Id::new()];
        let mut paths = Vec::new();
        for (instance, link) in links.into_iter().enumerate() {
            let x = 10.0 * instance as f64;
            let points = [
                Point2::new(x, 0.),
                Point2::new(x + 3., 0.),
                Point2::new(x + 3., 2.),
                Point2::new(x, 2.),
            ];
            for (i, source_entity) in entities.into_iter().enumerate() {
                paths.push((
                    RoomBoundarySource::Linked {
                        link,
                        source_project: project,
                        source_entity,
                    },
                    WallPath::Straight {
                        start: points[i],
                        end: points[(i + 1) % 4],
                    },
                ));
            }
        }
        let topology = derive_qualified_path_faces(&paths).unwrap();
        assert_eq!(topology.faces.faces.len(), 2);
        paths.reverse();
        let reordered = derive_qualified_path_faces(&paths).unwrap();
        let mut signatures = Vec::new();
        for (instance, link) in links.into_iter().enumerate() {
            let seed = Point2::new(10. * instance as f64 + 1., 1.);
            let face = topology.faces.assign_seed(seed).unwrap();
            assert_eq!(face.area_m2, 6.);
            let signature = topology.signature(&face.key);
            assert_eq!(signature.len(), 4);
            assert!(signature.iter().all(|(s,_)|matches!(s,RoomBoundarySource::Linked {link:id,source_project,..} if *id==link && *source_project==project)));
            assert!(FaceKey::from_host_signature(&signature).is_none());
            let mut rotated = signature.clone();
            rotated.rotate_left(1);
            assert_eq!(reordered.key(&rotated).as_ref(), Some(&face.key));
            assert_eq!(
                reordered.signature(&reordered.faces.assign_seed(seed).unwrap().key),
                signature
            );
            signatures.push(signature);
        }
        assert_ne!(signatures[0], signatures[1]);
        let only_first = derive_qualified_path_faces(&paths[4..]).unwrap();
        assert!(only_first.key(&signatures[1]).is_none());
    }

    #[test]
    fn host_collision_is_rejected_in_both_input_orders() {
        let linked = RoomBoundarySource::Linked {
            link: Id::new(),
            source_project: Id::new(),
            source_entity: Id::new(),
        };
        let id = runtime_id(linked).unwrap();
        let path = WallPath::Straight {
            start: Point2::new(0., 0.),
            end: Point2::new(1., 0.),
        };
        let mut paths = [(linked, path), (RoomBoundarySource::Host(id), path)];
        for _ in 0..2 {
            assert_eq!(
                derive_qualified_path_faces(&paths),
                Err(BoundaryDiagnostic::DuplicateBoundary(id))
            );
            paths.reverse();
        }
    }
}
