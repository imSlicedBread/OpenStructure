//! Persistent distances from native host endpoints, measured along the analytic path.
use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClearanceEnd {
    Start,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpeningClearance {
    pub end: ClearanceEnd,
    pub distance: f64,
}

impl OpeningClearance {
    pub fn offset(self, length: f64, width: f64) -> Result<f64> {
        ensure(
            self.distance.is_finite() && self.distance >= 0.,
            "Clearance must be finite and nonnegative",
        )?;
        ensure(
            length.is_finite() && width.is_finite() && length > 0. && width > 0.,
            "Invalid host length or opening width",
        )?;
        Ok(match self.end {
            ClearanceEnd::Start => self.distance,
            ClearanceEnd::End => length - width - self.distance,
        })
    }
}

impl Model {
    fn preserves_end_lock_on_split(&self, before: &Model, old: &Opening, new: &Opening) -> bool {
        let id = old.id();
        let Some(lock) = before.opening_clearances.get(&id) else {
            return false;
        };
        let old_host = old.parameters.host;
        let new_host = new.parameters.host;
        let assignment = before.wall_type_assignments.get(&old_host);
        if lock.end != ClearanceEnd::End
            || self.opening_clearances.get(&id) != Some(lock)
            || before.walls.contains_key(&new_host)
            || self.wall_type_assignments.get(&old_host) != assignment
            || self.wall_type_assignments.get(&new_host) != assignment
        {
            return false;
        }
        let (Some(original), Some(start), Some(end)) = (
            before.walls.get(&old_host),
            self.walls.get(&old_host),
            self.walls.get(&new_host),
        ) else {
            return false;
        };
        let original = &original.parameters;
        let start = &start.parameters;
        let end = &end.parameters;
        let station = match (original.path, start.path, end.path) {
            (WallPath::Straight { .. }, WallPath::Straight { .. }, WallPath::Straight { .. }) => {
                if start.start() != original.start()
                    || end.end() != original.end()
                    || start.end() != end.start()
                {
                    return false;
                }
                // Projection can round at large world coordinates. The outer
                // endpoints and shared cut still have to be exactly retained.
                let cut = start.end();
                let station = original.path.project(cut);
                let coordinate_scale = [original.start(), original.end()]
                    .into_iter()
                    .map(|point| point.x.abs().max(point.y.abs()))
                    .fold(0.0, f64::max);
                let tolerance = (4. * f64::EPSILON * coordinate_scale).max(1e-8);
                let distance = original.path.point(station).distance(cut);
                if !distance.is_finite() || distance > tolerance {
                    return false;
                }
                station
            }
            (
                WallPath::CircularArc {
                    center,
                    radius,
                    start_angle_rad: original_angle,
                    signed_sweep_rad: original_sweep,
                },
                WallPath::CircularArc {
                    center: start_center,
                    radius: start_radius,
                    start_angle_rad: start_angle,
                    signed_sweep_rad: start_sweep,
                },
                WallPath::CircularArc {
                    center: end_center,
                    radius: end_radius,
                    start_angle_rad: end_angle,
                    signed_sweep_rad: end_sweep,
                },
            ) => {
                if center != start_center
                    || center != end_center
                    || radius != start_radius
                    || radius != end_radius
                    || original_angle != start_angle
                    || !(radius.is_finite() && radius > 0.)
                    || ![
                        original_angle,
                        original_sweep,
                        start_sweep,
                        end_angle,
                        end_sweep,
                    ]
                    .iter()
                    .all(|value| value.is_finite())
                    || start_sweep.signum() != original_sweep.signum()
                    || end_sweep.signum() != original_sweep.signum()
                    || start_sweep.abs() >= original_sweep.abs()
                    || end_sweep.abs() >= original_sweep.abs()
                {
                    return false;
                }
                // Compare analytic angles, not projected world points: atan2
                // loses precision for small arcs at large world coordinates.
                // The suffix start may be normalized across the +/-tau seam.
                let tau = std::f64::consts::TAU;
                let angle_tolerance = 32. * f64::EPSILON * tau;
                let delta = (end_angle - (start_angle + start_sweep)).rem_euclid(tau);
                if (start_sweep + end_sweep - original_sweep).abs() > angle_tolerance
                    || delta.min(tau - delta) > angle_tolerance
                {
                    return false;
                }
                radius * start_sweep.abs()
            }
            _ => return false,
        };
        if !(station > 0.001 && original.length() - station > 0.001) {
            return false;
        }
        let same_wall = |wall: &WallParams| {
            let mut expected = original.clone();
            expected.path = wall.path;
            expected == *wall
        };
        if !same_wall(start) || !same_wall(end) {
            return false;
        }
        let mut expected = old.parameters.clone();
        expected.host = new_host;
        expected.offset = new.parameters.offset;
        let (Ok(old_resolved), Ok(new_resolved)) = (
            before.resolve_opening(&old.parameters),
            self.resolve_opening(&new.parameters),
        ) else {
            return false;
        };
        expected == new.parameters
            && old_resolved.width == new_resolved.width
            && old_resolved.offset >= station + 0.001
            && lock
                .offset(end.length(), new_resolved.width)
                .is_ok_and(|offset| (offset - new.parameters.offset).abs() <= 1e-8)
    }

    fn clearance_offset(&self, id: Id, lock: OpeningClearance) -> Result<f64> {
        let opening = self
            .openings
            .get(&id)
            .ok_or_else(|| os_core::Error::Invalid("Clearance opening missing".into()))?;
        let host = self
            .walls
            .get(&opening.parameters.host)
            .ok_or_else(|| os_core::Error::Invalid("Clearance host missing".into()))?;
        lock.offset(
            host.parameters.length(),
            self.resolve_opening(&opening.parameters)?.width,
        )
    }

    pub fn validate_opening_clearances(&self) -> Result<()> {
        for (&id, &lock) in &self.opening_clearances {
            let expected = self.clearance_offset(id, lock)?;
            ensure(
                (self.openings[&id].parameters.offset - expected).abs() <= 1e-8,
                format!(
                    "Opening {id} conflicts with its {:?} clearance lock; edit the clearance or unlock before moving",
                    lock.end
                ),
            )?;
        }
        Ok(())
    }

    /// Prepare a disposable candidate before validation/history or preview.
    /// Callers must discard the candidate on error. No live model is mutated.
    pub fn settle_opening_clearances(&mut self, before: &Model) -> Result<BTreeSet<Id>> {
        // Rehost rejects locked openings even if the same edit clears the lock.
        // An analytic subdivision can retain the original End on a new piece.
        self.opening_clearances
            .retain(|id, _| self.openings.contains_key(id));
        for id in before.opening_clearances.keys() {
            if let (Some(old), Some(new)) = (before.openings.get(id), self.openings.get(id)) {
                ensure(
                    old.parameters.host == new.parameters.host
                        || self.preserves_end_lock_on_split(before, old, new),
                    format!(
                        "Opening {id} has a clearance lock; the edit must preserve its locked host end"
                    ),
                )?;
            }
        }
        let mut changed = BTreeSet::new();
        for (&id, &lock) in &self.opening_clearances {
            // Group members are materialized from their shared definition. A
            // newly duplicated opening can be within the accepted clearance
            // tolerance while differing by one floating-point bit; normalizing
            // it here would make the live member diverge from its canonical
            // template. Group edits must update the definition transactionally.
            if self.group_instance_for_member(id).is_some() {
                continue;
            }
            let expected = self.clearance_offset(id, lock)?;
            let new = &self.openings[&id].parameters;
            // Unrelated transactions (including copying a host to another level)
            // must not normalize an already accepted source offset. Re-solve only
            // when the lock, its resolved target, or the instance offset changes.
            if let Some(old) = before.openings.get(&id)
                && before.opening_clearances.get(&id) == Some(&lock)
                && new.offset == old.parameters.offset
                && before.clearance_offset(id, lock)? == expected
            {
                continue;
            }
            if let Some(old) = before.openings.get(&id)
                && before.opening_clearances.get(&id) == Some(&lock)
                && (new.offset - old.parameters.offset).abs() > 1e-8
            {
                ensure(
                    (new.offset - expected).abs() <= 1e-8,
                    format!(
                        "Opening {id} conflicts with its {:?} clearance lock; edit the clearance or unlock before moving",
                        lock.end
                    ),
                )?;
            }
            if new.offset != expected {
                changed.insert(id);
            }
        }
        // Compute first, then write, so one constraint cannot affect another's math.
        for id in &changed {
            let offset = self.clearance_offset(*id, self.opening_clearances[id])?;
            self.openings.get_mut(id).unwrap().parameters.offset = offset;
        }
        Ok(changed)
    }
}
