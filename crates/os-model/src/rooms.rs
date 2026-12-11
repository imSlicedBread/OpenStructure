//! Persistent room intent. Boundaries and areas are always derived, never stored.
use crate::{Entity, Model, WallPath};
use os_core::{Id, Point2, Result, ensure};
use serde::de::{Error, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeSet;

/// A persisted boundary identity. Host sources serialize exactly as the legacy
/// UUID string; linked sources are qualified by attachment and source project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum RoomBoundarySource {
    Host(Id),
    Linked {
        link: Id,
        source_project: Id,
        source_entity: Id,
    },
    /// Direct placement followed by up to three nested attachments.
    NestedLinked {
        link_path: [Option<Id>; 4],
        source_project: Id,
        source_entity: Id,
    },
}

impl RoomBoundarySource {
    pub fn host_id(self) -> Option<Id> {
        match self {
            Self::Host(id) => Some(id),
            Self::Linked { .. } | Self::NestedLinked { .. } => None,
        }
    }
}
impl From<Id> for RoomBoundarySource {
    fn from(id: Id) -> Self {
        Self::Host(id)
    }
}

pub type RoomBoundarySignature = Vec<(RoomBoundarySource, bool)>;

pub fn host_room_boundary_signature(sides: &[(Id, bool)]) -> RoomBoundarySignature {
    sides
        .iter()
        .map(|(id, direction)| ((*id).into(), *direction))
        .collect()
}

/// Validate only persisted identity/topology shape. Detached link instances and
/// deleted source entities remain repairable room intent, not model errors.
pub fn is_valid_qualified_room_boundary_signature(sides: &[(RoomBoundarySource, bool)]) -> bool {
    (3..=1024).contains(&sides.len())
        && sides.iter().all(|(source, _)| match source {
            RoomBoundarySource::Host(id) => !id.0.is_nil(),
            RoomBoundarySource::Linked {
                link,
                source_project,
                source_entity,
            } => !link.0.is_nil() && !source_project.0.is_nil() && !source_entity.0.is_nil(),
            RoomBoundarySource::NestedLinked {
                link_path,
                source_project,
                source_entity,
            } => {
                link_path[0].is_some()
                    && link_path[1].is_some()
                    && link_path.iter().flatten().all(|id| !id.0.is_nil())
                    && link_path
                        .windows(2)
                        .all(|slot| slot[0].is_some() || slot[1].is_none())
                    && !source_project.0.is_nil()
                    && !source_entity.0.is_nil()
            }
        })
        && sides.first() != sides.last()
        && sides.windows(2).all(|pair| pair[0] != pair[1])
        && sides.iter().collect::<BTreeSet<_>>().len() >= 3
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomParams {
    pub number: String,
    pub name: String,
    /// Optional finish codes, not physical material assignments.
    #[serde(deserialize_with = "Option::<String>::deserialize")]
    pub floor_finish: Option<String>,
    #[serde(deserialize_with = "Option::<String>::deserialize")]
    pub wall_finish: Option<String>,
    #[serde(deserialize_with = "Option::<String>::deserialize")]
    pub ceiling_finish: Option<String>,
    /// Stable project material assignments, independent of the legacy finish codes.
    #[serde(deserialize_with = "Option::<Id>::deserialize")]
    pub floor_material: Option<Id>,
    #[serde(deserialize_with = "Option::<Id>::deserialize")]
    pub wall_material: Option<Id>,
    #[serde(deserialize_with = "Option::<Id>::deserialize")]
    pub ceiling_material: Option<Id>,
    pub level: Id,
    pub seed: Point2,
    /// Accepted ordered boundary entity UUID/orientation cycle from `FaceKey::as_signature`.
    /// Orientation follows lexicographically increasing quantized endpoints.
    /// A directed source can occur in multiple runs separated by other boundaries.
    /// This is topology, not geometry. Sources may refer to deleted walls, separators or detached links: unresolved
    /// enclosure is a derived diagnostic and never a model validation failure.
    pub boundary_signature: RoomBoundarySignature,
}
pub type Room = Entity<RoomParams>;
pub type RoomBoundaryPath = (Id, WallPath);

/// Validate the stored cycle of directed runs without consulting model geometry.
pub fn is_valid_room_boundary_signature(sides: &[(Id, bool)]) -> bool {
    (3..=1024).contains(&sides.len())
        && sides.iter().all(|(id, _)| !id.0.is_nil())
        && sides.first() != sides.last()
        && sides.windows(2).all(|pair| pair[0] != pair[1])
        && sides.iter().collect::<BTreeSet<_>>().len() >= 3
}

impl RoomParams {
    /// Validate intent only. Loss of enclosure must never prevent a wall edit.
    pub fn validate(&self) -> Result<()> {
        for code in [&self.floor_finish, &self.wall_finish, &self.ceiling_finish]
            .into_iter()
            .flatten()
        {
            ensure(
                !code.is_empty()
                    && code.len() <= 128
                    && code.trim() == code
                    && !code.chars().any(char::is_control),
                "room finish code must be trimmed, nonempty, and at most 128 bytes without control characters",
            )?;
        }
        for (value, field) in [(&self.number, "number"), (&self.name, "name")] {
            ensure(
                !value.trim().is_empty()
                    && value.len() <= 256
                    && !value.chars().any(char::is_control),
                format!("room {field} must be 1-256 bytes without control characters"),
            )?;
        }
        ensure(
            self.seed.is_finite() && self.seed.x.abs() <= 1e6 && self.seed.y.abs() <= 1e6,
            "room seed must be finite and within +/- 1000000 metres",
        )?;
        ensure(
            is_valid_qualified_room_boundary_signature(&self.boundary_signature),
            "room boundary signature needs 3-1024 directed runs with non-nil IDs, at least 3 distinct sides, and no adjacent repeats",
        )
    }
}

const MAX_NON_BOUNDING_WALLS: usize = 1_000_000;

pub(crate) fn deserialize_non_bounding_walls<'de, D: Deserializer<'de>>(
    d: D,
) -> std::result::Result<BTreeSet<Id>, D::Error> {
    struct Walls;
    impl<'de> Visitor<'de> for Walls {
        type Value = BTreeSet<Id>;

        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("a bounded array of unique wall IDs")
        }

        fn visit_seq<A: SeqAccess<'de>>(
            self,
            mut seq: A,
        ) -> std::result::Result<Self::Value, A::Error> {
            let mut walls = BTreeSet::new();
            while let Some(id) = seq.next_element::<Id>()? {
                if walls.len() == MAX_NON_BOUNDING_WALLS || id.0.is_nil() || !walls.insert(id) {
                    return Err(A::Error::custom(
                        "invalid, duplicate or excessive non-room-bounding walls",
                    ));
                }
            }
            Ok(walls)
        }
    }
    d.deserialize_seq(Walls)
}

pub(crate) fn validate_non_bounding_walls(model: &Model) -> Result<()> {
    ensure(
        model.non_room_bounding_walls.len() <= MAX_NON_BOUNDING_WALLS
            && model
                .non_room_bounding_walls
                .iter()
                .all(|id| model.walls.contains_key(id)),
        "invalid or excessive non-room-bounding walls",
    )
}

impl Model {
    pub fn wall_is_room_bounding(&self, id: Id) -> bool {
        !self.non_room_bounding_walls.contains(&id)
    }
    /// Physical room boundaries at an explicit project phase, sorted by UUID.
    /// Existing, new and temporary boundaries enclose space; demolished, future
    /// and previously demolished boundaries do not. This deliberately does not
    /// accept a graphic `PhaseFilter`: drawing visibility cannot change topology.
    /// Invalid phase/lifecycle references or ordering are errors, not empty rooms.
    pub fn room_boundary_segments_at_phase(
        &self,
        level: Id,
        target: Id,
    ) -> Result<Vec<(Id, Point2, Point2)>> {
        Ok(straight_segments(
            self.room_boundary_paths_at_phase(level, target)?,
        ))
    }

    pub fn room_boundary_paths_at_phase(
        &self,
        level: Id,
        target: Id,
    ) -> Result<Vec<RoomBoundaryPath>> {
        self.validate_phases()?;
        ensure(
            self.phases.contains_key(&target),
            "room boundary phase reference is missing",
        )?;
        let mut paths = Vec::new();
        for path in self.room_boundary_paths(level)? {
            if matches!(
                self.phase_status(path.0, target)?,
                crate::PhaseStatus::Existing
                    | crate::PhaseStatus::New
                    | crate::PhaseStatus::Temporary
            ) {
                paths.push(path);
            }
        }
        Ok(paths)
    }

    /// Straight-only inputs for existing segment consumers.
    pub fn room_boundary_segments(&self, level: Id) -> Result<Vec<(Id, Point2, Point2)>> {
        Ok(straight_segments(self.room_boundary_paths(level)?))
    }

    /// Native same-level centerline paths sorted by source UUID. Thickness,
    /// openings, crop and view visibility do not change the room boundary.
    pub fn room_boundary_paths(&self, level: Id) -> Result<Vec<RoomBoundaryPath>> {
        ensure(
            self.levels.contains_key(&level),
            "room boundary level missing",
        )?;
        let mut paths: Vec<_> = self
            .walls
            .values()
            .filter(|w| w.parameters.level == level && self.wall_is_room_bounding(w.id()))
            .map(|w| (w.id(), w.parameters.path))
            .chain(
                self.room_separation_lines
                    .values()
                    .filter(|line| line.parameters.level == level)
                    .map(|line| {
                        (
                            line.id(),
                            WallPath::Straight {
                                start: line.parameters.start,
                                end: line.parameters.end,
                            },
                        )
                    }),
            )
            .collect();
        paths.sort_by_key(|path| path.0);
        Ok(paths)
    }
}

fn straight_segments(paths: Vec<RoomBoundaryPath>) -> Vec<(Id, Point2, Point2)> {
    paths
        .into_iter()
        .filter_map(|(id, path)| match path {
            WallPath::Straight { start, end } => Some((id, start, end)),
            WallPath::CircularArc { .. } => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boundary_signature_accepts_separate_runs_and_rejects_malformed_cycles() {
        let a = (Id::new(), true);
        let b = (Id::new(), false);
        let c = (Id::new(), true);
        let d = (Id::new(), false);
        assert!(is_valid_room_boundary_signature(&[a, b, a, c]));
        assert!(!is_valid_room_boundary_signature(&[a, a, b, c]));
        assert!(!is_valid_room_boundary_signature(&[a, b, c, a]));
        assert!(!is_valid_room_boundary_signature(&[a, b, a, b]));
        assert!(!is_valid_room_boundary_signature(&[
            a,
            b,
            (Id(Default::default()), true),
        ]));
        let mut oversized = [a, b, a, c].repeat(256);
        assert!(is_valid_room_boundary_signature(&oversized));
        oversized.push(d);
        assert!(!is_valid_room_boundary_signature(&oversized));
    }

    #[test]
    fn room_intent_validates_without_enclosure_and_rejects_invalid_data() {
        let mut model = Model::new("Rooms");
        let room = Room::new(
            "core.room",
            RoomParams {
                floor_material: None,
                wall_material: None,
                ceiling_material: None,
                floor_finish: None,
                wall_finish: None,
                ceiling_finish: None,
                number: "101".into(),
                name: "Office".into(),
                level: *model.levels.keys().next().unwrap(),
                seed: Point2::new(1.0, 1.0),
                boundary_signature: crate::host_room_boundary_signature(&[
                    (Id::new(), true),
                    (Id::new(), true),
                    (Id::new(), false),
                ]),
            },
        );
        model.rooms.insert(room.id(), room.clone());
        model.validate().unwrap();
        for case in 0..7 {
            let mut bad = model.clone();
            let entity = bad.rooms.get_mut(&room.id()).unwrap();
            match case {
                0 => entity.parameters.number = " ".into(),
                1 => entity.parameters.name = "bad\nname".into(),
                2 => entity.parameters.seed.x = f64::NAN,
                3 => entity.parameters.level = Id::new(),
                4 => entity.header.id = Id::new(),
                5 => entity.parameters.name = "x".repeat(257),
                _ => entity.parameters.seed.y = 1e7,
            }
            assert!(bad.validate().is_err());
        }
        let value = serde_json::to_value(&model.rooms[&room.id()]).unwrap();
        assert!(value["parameters"].get("boundary").is_none());
        assert!(value["parameters"].get("area").is_none());
        let mut frozen = value;
        frozen["parameters"]["boundary"] = serde_json::json!([]);
        assert!(serde_json::from_value::<Room>(frozen).is_err());
    }

    #[test]
    fn room_numbers_are_unique_per_level_but_not_globally() {
        let mut model = Model::new("Rooms");
        let level = *model.levels.keys().next().unwrap();
        let room = |number: &str| {
            Room::new(
                "core.room",
                RoomParams {
                    floor_material: None,
                    wall_material: None,
                    ceiling_material: None,
                    floor_finish: None,
                    wall_finish: None,
                    ceiling_finish: None,
                    number: number.into(),
                    name: format!("Room {number}"),
                    level,
                    seed: Point2::new(1.0, 1.0),
                    boundary_signature: crate::host_room_boundary_signature(&[
                        (Id::new(), true),
                        (Id::new(), false),
                        (Id::new(), true),
                    ]),
                },
            )
        };
        let first = room("101");
        let second = room("101");
        model.rooms.insert(first.id(), first);
        model.rooms.insert(second.id(), second.clone());
        assert!(model.validate().is_err());
        model.rooms.get_mut(&second.id()).unwrap().parameters.number = "102".into();
        model.validate().unwrap();
    }
}
