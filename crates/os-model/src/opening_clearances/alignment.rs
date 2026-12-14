//! Analytic opening alignment used by interactive previews and document edits.
use super::*;
use os_core::Error;
use std::f64::consts::TAU;

/// Project onto the selected centerline without endpoint or sweep clamping.
fn project_station(path: WallPath, point: Point2) -> Result<f64> {
    let station = match path {
        WallPath::Straight { start, .. } => {
            let tangent = path.tangent(0.);
            (point.x - start.x) * tangent.x + (point.y - start.y) * tangent.y
        }
        WallPath::CircularArc {
            center,
            radius,
            start_angle_rad,
            signed_sweep_rad,
        } => {
            let dx = point.x - center.x;
            let dy = point.y - center.y;
            let radial_length = dx.hypot(dy);
            ensure(
                radial_length.is_finite() && radial_length > 1e-9,
                "Reference point has no defined radial projection onto the selected arc",
            )?;
            let angle = dy.atan2(dx);
            let travel = ((angle - start_angle_rad) * signed_sweep_rad.signum()).rem_euclid(TAU);
            let sweep = signed_sweep_rad.abs();
            ensure(
                travel <= sweep + 1e-10,
                "Reference point projects outside the selected arc sweep",
            )?;
            radius * travel.min(sweep)
        }
    };
    ensure(station.is_finite(), "Projected station is not finite")?;
    Ok(station)
}

/// Aperture station relative to the stored direction of the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpeningAnchor {
    Start,
    Center,
    End,
}

impl OpeningAnchor {
    pub fn fraction(self) -> f64 {
        match self {
            Self::Start => 0.,
            Self::Center => 0.5,
            Self::End => 1.,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlignmentTarget {
    Opening(OpeningAnchor),
    Grid,
    WallAxis,
    LeftFace,
    RightFace,
}

impl AlignmentTarget {
    pub fn is_wall(self) -> bool {
        matches!(self, Self::WallAxis | Self::LeftFace | Self::RightFace)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpeningAlignment {
    pub anchor: OpeningAnchor,
    pub reference: Id,
    pub target: AlignmentTarget,
}

impl OpeningAlignment {
    pub fn centers(reference: Id) -> Self {
        Self {
            anchor: OpeningAnchor::Center,
            reference,
            target: AlignmentTarget::Opening(OpeningAnchor::Center),
        }
    }

    /// Preserve the original center-to-center record for existing projects.
    pub fn clearance(self) -> OpeningClearance {
        if self == Self::centers(self.reference) {
            OpeningClearance::aligned_to(self.reference)
        } else {
            OpeningClearance {
                end: ClearanceEnd::Align(self),
                distance: 0.,
            }
        }
    }
}

/// Transient geometry for the plan guide. Preserve the actual reference
/// arc, including which face the user selected, until display sampling.
#[derive(Clone, Copy, Debug)]
pub enum AlignmentReference {
    Opening(Point2),
    Datum(WallPath),
}

#[derive(Clone, Copy, Debug)]
pub struct OpeningProjection {
    pub offset: f64,
    pub point: Point2,
    pub reference: AlignmentReference,
}

/// Positive offsets lie to the left along the reference wall. Reversing
/// the sweep swaps the inner and outer faces of a circular wall.
fn wall_datum(path: WallPath, left: f64) -> WallPath {
    match path {
        WallPath::Straight { .. } => WallPath::Straight {
            start: path.offset_point(0., left),
            end: path.offset_point(path.length(), left),
        },
        WallPath::CircularArc {
            center,
            radius,
            start_angle_rad,
            signed_sweep_rad,
        } => WallPath::CircularArc {
            center,
            radius: radius - signed_sweep_rad.signum() * left,
            start_angle_rad,
            signed_sweep_rad,
        },
    }
}

/// A straight wall face can extend across a corridor. A grid or circular
/// wall must cross within its authored extent. Never select a branch by
/// the current offset or pointer, which would make persisted locks drift.
fn datum_station(host: WallPath, axis: WallPath, bounded: bool) -> Result<f64> {
    if host.is_straight() && axis.is_straight() {
        let origin = host.start();
        let start = axis.start();
        let tangent = axis.tangent(0.);
        let t = host.tangent(0.);
        let cross = t.y * tangent.x - t.x * tangent.y;
        ensure(
            cross.abs() > 1e-8,
            "Reference line is parallel to the opening host",
        )?;
        let station = ((start.y - origin.y) * tangent.x - (start.x - origin.x) * tangent.y) / cross;
        ensure(
            station.is_finite() && (0.0..=host.length()).contains(&station),
            "Reference line misses the opening host",
        )?;
        let point = host.point(station);
        ensure(
            !bounded || point.distance(axis.point(axis.project(point))) <= 1e-8,
            "Grid ends before the opening host",
        )?;
        return Ok(station);
    }
    let roots = host.circular_intersections(axis)?;
    ensure(roots.len() == 2, "A tangent cannot drive opening alignment")?;
    let mut crossing = None;
    for point in roots {
        let station = host.project(point);
        if point.distance(host.point(station)) > 1e-8
            || (bounded && point.distance(axis.point(axis.project(point))) > 1e-8)
        {
            continue;
        }
        ensure(
            crossing.is_none(),
            "Two arc crossings. Choose a reference that crosses the host once",
        )?;
        crossing = Some(station);
    }
    crossing.ok_or_else(|| {
        Error::Invalid("Reference misses the finite opening host or arc sweep".into())
    })
}

impl Model {
    pub fn alignment_offset(&self, follower: Id, reference: Id) -> Result<f64> {
        Ok(self
            .opening_projection(follower, OpeningAlignment::centers(reference))?
            .offset)
    }

    pub fn opening_projection(
        &self,
        follower: Id,
        rule: OpeningAlignment,
    ) -> Result<OpeningProjection> {
        self.project_alignment_at(follower, rule, None)
    }

    pub(super) fn project_alignment_at(
        &self,
        follower: Id,
        rule: OpeningAlignment,
        solved: Option<f64>,
    ) -> Result<OpeningProjection> {
        let reference = rule.reference;
        ensure(follower != reference, "Choose a distinct reference opening")?;
        let resolve = |id| {
            let opening = self.openings.get(&id).ok_or_else(|| {
                Error::Invalid(
                    "Alignment reference missing. Unlock alignment before deleting its reference"
                        .into(),
                )
            })?;
            self.resolve_opening(&opening.parameters)
        };
        let source = resolve(follower)?;
        let host = self
            .walls
            .get(&source.host)
            .ok_or_else(|| Error::Invalid("Opening alignment host missing".into()))?;
        let host = &host.parameters;
        let datum = |axis: WallPath, bounded: bool| -> Result<OpeningProjection> {
            let station = datum_station(host.path, axis, bounded)?;
            Ok(OpeningProjection {
                offset: station - rule.anchor.fraction() * source.width,
                point: host.path.point(station),
                reference: AlignmentReference::Datum(axis),
            })
        };
        // Project in building XY. The reference level is implicit in its host,
        // so the rule keeps working after its source plan is closed or removed.
        let building = |level| {
            self.levels
                .get(&level)
                .map(|l| l.parameters.building)
                .ok_or_else(|| Error::Invalid("Opening alignment level missing".into()))
        };
        let host_building = building(host.level)?;
        let check_level = |level| {
            ensure(
                building(level)? == host_building,
                "Choose an alignment reference in the same building",
            )
        };
        if rule.target == AlignmentTarget::Grid {
            let grid = &self
                .grids
                .get(&reference)
                .ok_or_else(|| {
                    Error::Invalid(
                        "Grid missing. Unlock dependent openings before deleting the grid".into(),
                    )
                })?
                .parameters;
            ensure(
                host_building == grid.building,
                "Choose an architectural grid in the same building",
            )?;
            grid.validate()?;
            return datum(
                WallPath::Straight {
                    start: grid.start,
                    end: grid.end,
                },
                true,
            );
        }
        if rule.target.is_wall() {
            ensure(
                reference != source.host,
                "Choose a different reference wall",
            )?;
            let other = self.resolve_wall(reference)?.parameters;
            check_level(other.level)?;
            let left = match rule.target {
                AlignmentTarget::LeftFace => other.thickness * 0.5,
                AlignmentTarget::RightFace => -other.thickness * 0.5,
                _ => 0.,
            };
            return datum(wall_datum(other.path, left), !other.path.is_straight());
        }
        let target = resolve(reference)?;
        ensure(
            target.host != source.host,
            "Choose an opening on a different host wall",
        )?;
        let other = &self
            .walls
            .get(&target.host)
            .ok_or_else(|| Error::Invalid("Opening alignment host missing".into()))?
            .parameters;
        check_level(other.level)?;
        if host.path.is_straight() && other.path.is_straight() {
            let axis = host.path.tangent(0.);
            let other_axis = other.path.tangent(0.);
            ensure(
                (axis.x * other_axis.y - axis.y * other_axis.x).abs() <= 1e-8,
                "Reference wall must be parallel to the selected host",
            )?;
        }
        let AlignmentTarget::Opening(anchor) = rule.target else {
            return Err(Error::Invalid(
                "Unsupported opening alignment target".into(),
            ));
        };
        let point = other
            .path
            .point(solved.unwrap_or(target.offset) + target.width * anchor.fraction());
        let station = project_station(host.path, point)?;
        Ok(OpeningProjection {
            offset: station - source.width * rule.anchor.fraction(),
            point: host.path.point(station),
            reference: AlignmentReference::Opening(point),
        })
    }
}
