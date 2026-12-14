//! Solve related opening positions in dependency order without recursion.
use super::*;
use os_core::Error;
type Member = (GapMember, Id, f64);

/// A whole EQ span solves together, so shared anchors and long chains do not
/// require repeated scans of the document.
enum Rule {
    Align {
        follower: Id,
        alignment: OpeningAlignment,
    },
    Gaps {
        host: Id,
        anchors: Option<[Id; 2]>,
        members: Vec<Member>,
    },
}

impl Rule {
    fn inputs(&self) -> &[Id] {
        match self {
            Self::Align { alignment, .. } => std::slice::from_ref(&alignment.reference),
            Self::Gaps {
                anchors: Some(pair),
                ..
            } => pair,
            Self::Gaps { anchors: None, .. } => &[],
        }
    }
}

impl Model {
    pub(super) fn clearance_targets(&self) -> Result<BTreeMap<Id, f64>> {
        let mut targets = BTreeMap::new();
        let mut series = BTreeMap::<_, Vec<Member>>::new();
        let mut rules = Vec::new();
        let mut owner = BTreeMap::new();
        for (&id, &lock) in &self.opening_clearances {
            if let Some(alignment) = lock.alignment_rule() {
                lock.validate()?;
                owner.insert(id, rules.len());
                rules.push(Rule::Align {
                    follower: id,
                    alignment,
                });
            } else if let Some(member) = lock.gap_member() {
                lock.validate()?;
                let p = &self
                    .openings
                    .get(&id)
                    .ok_or_else(|| Error::Invalid("Equal spacing member missing".into()))?
                    .parameters;
                let width = self.resolve_opening(p)?.width;
                series
                    .entry((p.host, member.anchors))
                    .or_default()
                    .push((member, id, width));
            } else {
                targets.insert(id, self.clearance_offset(id, lock)?);
            }
        }
        for ((host, anchors), mut members) in series {
            members.sort_by_key(|(m, ..)| m.index);
            for &(_, id, _) in &members {
                owner.insert(id, rules.len());
            }
            rules.push(Rule::Gaps {
                host,
                anchors,
                members,
            });
        }

        let mut successors = vec![Vec::new(); rules.len()];
        let mut pending = vec![0; rules.len()];
        let mut ready = Vec::new();
        for (i, rule) in rules.iter().enumerate() {
            for input in rule.inputs() {
                if let Some(&driver) = owner.get(input) {
                    successors[driver].push(i);
                    pending[i] += 1;
                }
            }
            if pending[i] == 0 {
                ready.push(i);
            }
        }
        while let Some(i) = ready.pop() {
            match &rules[i] {
                Rule::Align {
                    follower,
                    alignment,
                } => {
                    let projection = self.project_alignment_at(
                        *follower,
                        *alignment,
                        targets.get(&alignment.reference).copied(),
                    )?;
                    targets.insert(*follower, projection.offset);
                }
                Rule::Gaps {
                    host,
                    anchors,
                    members,
                } => {
                    self.solve_gaps(*host, *anchors, members, &mut targets)?;
                }
            }
            for &next in &successors[i] {
                pending[next] -= 1;
                if pending[next] == 0 {
                    ready.push(next);
                }
            }
        }
        ensure(
            pending.iter().all(|&n| n == 0),
            "Circular opening alignment or spacing dependency",
        )?;
        Ok(targets)
    }

    fn solve_gaps(
        &self,
        host: Id,
        anchors: Option<[Id; 2]>,
        members: &[Member],
        targets: &mut BTreeMap<Id, f64>,
    ) -> Result<()> {
        ensure(
            members.iter().enumerate().all(|(i, (m, ..))| {
                usize::from(m.index) == i && usize::from(m.count) == members.len()
            }),
            "Incomplete or duplicate equal spacing members. Release equal spacing before removing one opening",
        )?;
        let anchor = |id: Id| -> Result<(f64, f64)> {
            let p = &self.openings.get(&id).ok_or_else(|| os_core::Error::Invalid("Equal spacing anchor missing. Release the spacing before deleting its anchor".into()))?.parameters;
            ensure(
                p.host == host,
                "Equal spacing anchors must stay on the same wall",
            )?;
            ensure(
                self.opening_clearances
                    .get(&id)
                    .is_none_or(|lock| lock.gap_member().is_none()),
                "An equal spacing member cannot also drive another series",
            )?;
            let offset = targets.get(&id).copied().unwrap_or(p.offset);
            Ok((offset, self.resolve_opening(p)?.width))
        };
        let (start, end) = if let Some([first, last]) = anchors {
            let (offset, width) = anchor(first)?;
            (offset + width, anchor(last)?.0)
        } else {
            let wall = self
                .walls
                .get(&host)
                .ok_or_else(|| os_core::Error::Invalid("Equal spacing host missing".into()))?;
            (0., wall.parameters.length())
        };
        let occupied: f64 = members.iter().map(|(_, _, width)| width).sum();
        let gap = (end - start - occupied) / (members.len() + 1) as f64;
        ensure(
            gap.is_finite() && gap >= 0.001,
            "Equal spacing needs at least 1 mm clear in each gap. Enlarge the span or reduce the widths",
        )?;
        let mut station = start + gap;
        for &(_, id, width) in members {
            targets.insert(id, station);
            station += width + gap;
        }
        Ok(())
    }
}
