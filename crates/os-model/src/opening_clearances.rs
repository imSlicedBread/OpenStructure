//! Persistent distances from native host endpoints, measured along the analytic path.
use crate::*;
mod alignment;
mod solve;
pub use alignment::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClearanceEnd {
    Start,
    End,
    /// The two outer jambs have the same station distance to their respective wall ends.
    Equal,
    /// Member of a persistent series of equal clear distances between jambs.
    EqualGaps(GapMember),
    /// Project the reference opening's center onto this opening's host.
    AlignedTo(Id),
    /// Opening jambs, architectural grids and straight or curved wall datums.
    Align(OpeningAlignment),
}

/// Members are ordered by station when the constraint is authored. Each host
/// has at most one wall-wide series and at most one per ordered anchor pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GapMember {
    /// None measures to both wall ends. Otherwise measure to the facing jambs.
    pub anchors: Option<[Id; 2]>,
    /// Zero-based index among the openings whose positions are solved.
    pub index: u16,
    pub count: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GapExtent {
    WallEnds,
    OuterOpenings,
}

impl GapMember {
    /// Changing one width consumes that much area from the available clear
    /// distance. Every gap changes by the same share. Invert this relation
    /// so the grabbed jamb follows the pointer after the entire series solves.
    pub fn resized_width(self, offset: f64, width: f64, target: f64, start: bool) -> Result<f64> {
        self.clearance().validate()?;
        let gaps = f64::from(self.count) + 1.;
        let delta = if start {
            (offset - target) * gaps / (f64::from(self.index) + 1.)
        } else {
            (target - offset - width) * gaps / f64::from(self.count - self.index)
        };
        let result = width + delta;
        ensure(
            result.is_finite() && result > 0.,
            "Equal spacing requires a positive opening width",
        )?;
        Ok(result)
    }

    pub fn clearance(self) -> OpeningClearance {
        OpeningClearance {
            end: ClearanceEnd::EqualGaps(self),
            distance: 0.,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpeningClearance {
    pub end: ClearanceEnd,
    pub distance: f64,
}

impl OpeningClearance {
    /// For equal ends the stored distance is the fixed difference between the two gaps.
    pub const EQUAL: Self = Self {
        end: ClearanceEnd::Equal,
        distance: 0.,
    };

    pub fn aligned_to(reference: Id) -> Self {
        Self {
            end: ClearanceEnd::AlignedTo(reference),
            distance: 0.,
        }
    }

    pub fn alignment(self) -> Option<Id> {
        self.alignment_rule().map(|rule| rule.reference)
    }

    pub fn alignment_rule(self) -> Option<OpeningAlignment> {
        match self.end {
            ClearanceEnd::AlignedTo(id) => Some(OpeningAlignment::centers(id)),
            ClearanceEnd::Align(rule) => Some(rule),
            _ => None,
        }
    }

    pub fn gap_member(self) -> Option<GapMember> {
        match self.end {
            ClearanceEnd::EqualGaps(member) => Some(member),
            _ => None,
        }
    }

    /// Copying a complete wall assembly must never bind it to the source jambs.
    pub fn remap(self, ids: &BTreeMap<Id, Id>) -> Result<Self> {
        let mut lock = self;
        if let Some(mut rule) = self.alignment_rule() {
            ensure(
                rule.target != AlignmentTarget::Grid,
                "Unlock grid alignment before copying or grouping this wall",
            )?;
            let reference = &mut rule.reference;
            *reference = *ids.get(reference).ok_or_else(|| {
                os_core::Error::Invalid(
                    "Include the alignment reference wall or unlock alignment before copying"
                        .into(),
                )
            })?;
            lock = rule.clearance();
        }
        if let ClearanceEnd::EqualGaps(GapMember {
            anchors: Some(pair),
            ..
        }) = &mut lock.end
        {
            for anchor in pair {
                *anchor = *ids.get(anchor).ok_or_else(|| {
                    os_core::Error::Invalid("Missing equal spacing anchor in wall copy".into())
                })?;
            }
        }
        Ok(lock)
    }

    pub fn validate(self) -> Result<()> {
        if let Some(rule) = self.alignment_rule() {
            ensure(
                !rule.reference.0.is_nil(),
                "Invalid opening alignment reference",
            )?;
            ensure(
                self.end == rule.clearance().end,
                "Noncanonical opening alignment record",
            )?;
        }
        if let Some(member) = self.gap_member() {
            let size = usize::from(member.count);
            ensure(
                member.index < member.count
                    && match member.anchors {
                        None => (2..=256).contains(&size),
                        Some([a, b]) => {
                            a != b && !a.0.is_nil() && !b.0.is_nil() && (1..=254).contains(&size)
                        }
                    },
                "Invalid equal spacing member order or anchor pair",
            )?;
        }
        ensure(
            self.distance.is_finite() && self.distance >= 0.,
            "Clearance must be finite and nonnegative",
        )?;
        ensure(
            matches!(self.end, ClearanceEnd::Start | ClearanceEnd::End)
                || self.distance.to_bits() == 0,
            "Derived opening locks require a zero distance",
        )
    }

    pub fn offset(self, length: f64, width: f64) -> Result<f64> {
        self.validate()?;
        ensure(
            length.is_finite() && width.is_finite() && length > 0. && width > 0.,
            "Invalid host length or opening width",
        )?;
        Ok(match self.end {
            ClearanceEnd::Start => self.distance,
            ClearanceEnd::End => length - width - self.distance,
            ClearanceEnd::Equal => (length - width) * 0.5,
            ClearanceEnd::AlignedTo(_) | ClearanceEnd::Align(_) => {
                return Err(os_core::Error::Invalid(
                    "Alignment requires a reference".into(),
                ));
            }
            ClearanceEnd::EqualGaps(_) => {
                return Err(os_core::Error::Invalid(
                    "Equal spacing requires the entire series".into(),
                ));
            }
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

    /// Author locks in the original Start-to-End order, independent of selection
    /// order, UUID order and later width edits. Existing anchors keep their locks.
    pub fn equal_gap_locks(
        &self,
        selection: &BTreeSet<Id>,
        extent: GapExtent,
    ) -> Result<BTreeMap<Id, OpeningClearance>> {
        ensure(
            (2..=256).contains(&selection.len()),
            "Select 2–256 openings on one wall",
        )?;
        let mut ids = Vec::with_capacity(selection.len());
        let mut host = None;
        for &id in selection {
            let p = &self
                .openings
                .get(&id)
                .ok_or_else(|| os_core::Error::Invalid("Select only doors and windows".into()))?
                .parameters;
            ensure(
                host.is_none_or(|h| h == p.host),
                "All equal spacing members must share a wall",
            )?;
            ensure(
                self.group_instance_for_member(id).is_none(),
                "Edit the group before changing equal spacing",
            )?;
            host = Some(p.host);
            ids.push(id);
        }
        ids.sort_by(|a, b| {
            self.openings[a]
                .parameters
                .offset
                .total_cmp(&self.openings[b].parameters.offset)
        });
        let (anchors, driven) = match extent {
            GapExtent::WallEnds => (None, ids.as_slice()),
            GapExtent::OuterOpenings => {
                ensure(
                    ids.len() >= 3,
                    "Select at least three openings for equal gaps between the outer openings",
                )?;
                let last = ids.len() - 1;
                (Some([ids[0], ids[last]]), &ids[1..last])
            }
        };
        let count = driven.len() as u16;
        driven
            .iter()
            .enumerate()
            .map(|(index, &id)| {
                let lock = GapMember {
                    anchors,
                    index: index as u16,
                    count,
                }
                .clearance();
                ensure(
                    self.opening_clearances
                        .get(&id)
                        .is_none_or(|old| *old == lock),
                    "Release the existing opening lock before applying equal spacing",
                )?;
                Ok((id, lock))
            })
            .collect()
    }

    /// IDs controlled by the same equal-spacing constraint. The two optional
    /// anchor openings remain free to move or carry their own fixed locks.
    pub fn gap_members(&self, id: Id) -> BTreeSet<Id> {
        let Some(member) = self
            .opening_clearances
            .get(&id)
            .and_then(|c| c.gap_member())
        else {
            return BTreeSet::new();
        };
        let Some(opening) = self.openings.get(&id) else {
            return BTreeSet::new();
        };
        self.opening_clearances
            .iter()
            .filter_map(|(&other, lock)| {
                (lock.gap_member()?.anchors == member.anchors
                    && self.openings.get(&other)?.parameters.host == opening.parameters.host)
                    .then_some(other)
            })
            .collect()
    }

    pub fn validate_opening_clearances(&self) -> Result<()> {
        for (id, expected) in self.clearance_targets()? {
            let lock = self.opening_clearances[&id];
            ensure(
                (self.openings[&id].parameters.offset - expected).abs() <= 1e-8,
                if let Some(reference) = lock.alignment() {
                    format!(
                        "Opening {id} is out of alignment with reference {reference}. Unlock alignment before moving this opening"
                    )
                } else {
                    format!(
                        "Opening {id} conflicts with its {:?} clearance lock; edit the clearance or unlock before moving",
                        lock.end
                    )
                },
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
        let targets = self.clearance_targets()?;
        let previous = before.clearance_targets()?;
        for (&id, &lock) in &self.opening_clearances {
            // Group members are materialized from their shared definition. A
            // newly duplicated opening can be within the accepted clearance
            // tolerance while differing by one floating-point bit; normalizing
            // it here would make the live member diverge from its canonical
            // template. Group edits must update the definition transactionally.
            if self.group_instance_for_member(id).is_some() {
                continue;
            }
            let expected = targets[&id];
            let new = &self.openings[&id].parameters;
            // Unrelated transactions (including copying a host to another level)
            // must not normalize an already accepted source offset. Re-solve only
            // when the lock, its resolved target, or the instance offset changes.
            if let Some(old) = before.openings.get(&id)
                && before.opening_clearances.get(&id) == Some(&lock)
                && new.offset == old.parameters.offset
                && previous.get(&id) == Some(&expected)
            {
                continue;
            }
            if let Some(old) = before.openings.get(&id)
                && before.opening_clearances.get(&id) == Some(&lock)
                && (new.offset - old.parameters.offset).abs() > 1e-8
            {
                ensure(
                    (new.offset - expected).abs() <= 1e-8,
                    if lock.alignment().is_some() {
                        "Unlock alignment before moving this opening".into()
                    } else if lock.gap_member().is_some() {
                        "Release equal spacing before moving this opening".into()
                    } else {
                        format!(
                            "Opening {id} conflicts with its {:?} clearance lock; edit the clearance or unlock before moving",
                            lock.end
                        )
                    },
                )?;
            }
            if new.offset != expected {
                changed.insert(id);
            }
        }
        // Compute first, then write, so one constraint cannot affect another's math.
        for id in &changed {
            self.openings.get_mut(id).unwrap().parameters.offset = targets[id];
        }
        Ok(changed)
    }
}
