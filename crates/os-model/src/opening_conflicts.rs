//! Physical phase membership and hosted opening station conflicts.
use crate::{ElementLifecycle, MAX_PHASES, Model};
use os_core::{Error, Id, Result, ensure};
use std::collections::BTreeMap;

/// One bounded catalog check per preflight; lifetime masks use interval arithmetic.
struct PhaseMasks {
    orders: BTreeMap<Id, u32>,
    identities: [Option<Id>; MAX_PHASES],
    earliest: Id,
    all: u64,
}
impl PhaseMasks {
    fn new(model: &Model) -> Result<Self> {
        let count = model.phases.len();
        ensure(
            (1..=MAX_PHASES).contains(&count),
            "project requires 1 to 64 phases",
        )?;
        let mut orders = BTreeMap::new();
        let mut identities = [None; MAX_PHASES];
        for (id, phase) in &model.phases {
            ensure(*id == phase.id(), "phase map key does not match identity")?;
            let order = phase.parameters.order;
            ensure(
                (order as usize) < count,
                "phase order must be contiguous starting at zero",
            )?;
            let slot = &mut identities[order as usize];
            ensure(slot.is_none(), "duplicate phase order")?;
            *slot = Some(*id);
            orders.insert(*id, order);
        }
        let earliest =
            identities[0].ok_or_else(|| Error::Invalid("earliest phase is missing".into()))?;
        let all = if count == MAX_PHASES {
            u64::MAX
        } else {
            (1u64 << count) - 1
        };
        Ok(Self {
            orders,
            identities,
            earliest,
            all,
        })
    }

    fn mask(&self, model: &Model, id: Id) -> Result<u64> {
        ensure(
            model.is_phaseable_element(id),
            "element is missing or cannot be phased",
        )?;
        let lifecycle = model
            .element_lifecycles
            .get(&id)
            .copied()
            .unwrap_or(ElementLifecycle {
                created_in: self.earliest,
                demolished_in: None,
            });
        let start = *self
            .orders
            .get(&lifecycle.created_in)
            .ok_or_else(|| Error::Invalid("element creation phase is missing".into()))?;
        let from_creation = u64::MAX << start;
        let Some(demolished) = lifecycle.demolished_in else {
            return Ok(self.all & from_creation);
        };
        let end = *self
            .orders
            .get(&demolished)
            .ok_or_else(|| Error::Invalid("element demolition phase is missing".into()))?;
        ensure(
            start <= end,
            "element cannot be demolished before it is created",
        )?;
        if start == end {
            return Ok(1u64 << start);
        }
        Ok(from_creation & ((1u64 << end) - 1))
    }
}

struct Interval {
    id: Id,
    start: f64,
    end: f64,
    phases: u64,
}

impl Model {
    /// Physical presence at phase-order bits: Existing/New/Temporary only.
    /// Demolition is exclusive, except a same-phase temporary lifetime is a
    /// singleton. Missing lifecycle data inherits earliest creation without writing
    /// a record. Host dependencies are not implicit in this element-level mask.
    /// Checks at most 64 catalog entries; lifetime construction never sorts phases
    /// or evaluates phase_status once per phase.
    pub fn physical_phase_mask(&self, id: Id) -> Result<u64> {
        PhaseMasks::new(self)?.mask(self, id)
    }

    /// Validate a fully prepared candidate after intended lifecycles and
    /// station/width edits are present. This method does not assign document
    /// defaults or settle clearance locks.
    /// Each host is station-sorted; furthest prior ends per phase detect all
    /// conflicting pairs, including nonadjacent/nested intervals, in O(n log n + 64n).
    pub fn validate_temporal_opening_conflicts(&self) -> Result<()> {
        // Preserve shared lifecycle/host compatibility errors ahead of conflicts.
        self.validate_phases()?;
        self.validate_opening_conflicts_after_phases()
    }

    pub(crate) fn validate_opening_conflicts_after_phases(&self) -> Result<()> {
        let masks = PhaseMasks::new(self)?;
        let mut host_masks = BTreeMap::new();
        let mut hosts = BTreeMap::<Id, Vec<Interval>>::new();
        for (id, opening) in &self.openings {
            ensure(
                *id == opening.id(),
                "opening map key does not match identity",
            )?;
            let parameters = &opening.parameters;
            let host = self
                .walls
                .get(&parameters.host)
                .ok_or_else(|| Error::Invalid("opening host wall is missing".into()))?;
            ensure(
                host.id() == parameters.host,
                "wall map key does not match identity",
            )?;
            parameters.validate(self)?;
            let width = self.resolve_opening(parameters)?.width;
            let end = parameters.offset + width;
            ensure(end.is_finite(), "opening station interval is not finite")?;
            let host_mask = match host_masks.get(&parameters.host) {
                Some(mask) => *mask,
                None => {
                    let mask = masks.mask(self, parameters.host)?;
                    host_masks.insert(parameters.host, mask);
                    mask
                }
            };
            let phases = masks.mask(self, *id)? & host_mask;
            hosts.entry(parameters.host).or_default().push(Interval {
                id: *id,
                start: parameters.offset,
                end,
                phases,
            });
        }
        // All intervals and references are checked before reporting any conflict.
        for intervals in hosts.values_mut() {
            intervals.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.id.cmp(&b.id)));
            let mut furthest: [Option<(f64, Id)>; MAX_PHASES] = [None; MAX_PHASES];
            for interval in intervals {
                let mut phases = interval.phases;
                while phases != 0 {
                    let bit = phases.trailing_zeros() as usize;
                    phases &= phases - 1;
                    if let Some((end, prior)) = furthest[bit] {
                        // Keep the exact established station comparison: no extra epsilon.
                        if end + 0.001 > interval.start {
                            let phase = masks.identities[bit]
                                .ok_or_else(|| Error::Invalid("phase index is missing".into()))?;
                            return Err(Error::Invalid(format!(
                                "openings {prior} and {} require at least 1 mm separation along host while physically present in phase {phase}",
                                interval.id
                            )));
                        }
                    }
                    if furthest[bit].is_none_or(|(end, _)| interval.end > end) {
                        furthest[bit] = Some((interval.end, interval.id));
                    }
                }
            }
        }
        Ok(())
    }
}
