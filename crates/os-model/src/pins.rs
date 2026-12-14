//! Native placement pins live on the project so copies get independent IDs.
//! The existing relationship store serializes UUIDs in the project archive.
use super::*;

const PINS: &str = "org.openstructure.position_pins";

impl Model {
    pub fn position_pins(&self) -> &[Id] {
        self.project
            .header
            .relationships
            .get(PINS)
            .map_or(&[], Vec::as_slice)
    }

    pub fn is_pinned(&self, id: Id) -> bool {
        self.position_pins().binary_search(&id).is_ok()
    }

    pub fn can_pin(&self, id: Id) -> bool {
        self.walls.contains_key(&id)
            || self.openings.contains_key(&id)
            || self.floors.contains_key(&id)
            || self.roofs.contains_key(&id)
            || self
                .ceilings
                .get(&id)
                .is_some_and(|c| c.parameters.boundary_room.is_none())
            || self.columns.contains_key(&id)
            || self.casework.contains_key(&id)
            || self.grids.contains_key(&id)
            || self.detail_lines.contains_key(&id)
            || self.room_separation_lines.contains_key(&id)
            || self.room_tags.contains_key(&id)
            || self.opening_tags.contains_key(&id)
            || self.text_notes.contains_key(&id)
            || self.group_instances.contains_key(&id)
            || self.curtain_systems.contains_key(&id)
            || self.stairs.contains_key(&id)
            || self.ramps.contains_key(&id)
    }

    pub(crate) fn validate_position_pins(&self) -> Result<()> {
        if let Some(ids) = self.project.header.relationships.get(PINS) {
            let grouped: BTreeSet<_> = self
                .group_instances
                .values()
                .flat_map(|g| g.parameters.members.values().copied())
                .collect();
            ensure(
                !ids.is_empty() && ids.windows(2).all(|p| p[0] < p[1]),
                "Position pins must be nonempty, sorted and unique",
            )?;
            ensure(
                ids.iter()
                    .all(|&id| self.can_pin(id) && !grouped.contains(&id)),
                "Position pin targets a missing, grouped or unsupported element. Unpin individual members before grouping.",
            )?;
        }
        Ok(())
    }

    pub fn set_position_pins(&mut self, ids: &BTreeSet<Id>, pinned: bool) -> Result<()> {
        ensure(
            !ids.is_empty() && ids.iter().all(|&id| self.can_pin(id)),
            "Select supported elements to pin or unpin",
        )?;
        let mut pins: BTreeSet<_> = self.position_pins().iter().copied().collect();
        if pinned {
            pins.extend(ids);
        } else {
            pins.retain(|id| !ids.contains(id));
        }
        let relationships = &mut self.project.header.relationships;
        if pins.is_empty() {
            relationships.remove(PINS);
        } else {
            relationships.insert(PINS.into(), pins.into_iter().collect());
        }
        Ok(())
    }

    /// Compare the final solved model, including edits driven by host geometry,
    /// shared types, level elevations and other opening constraints.
    pub fn check_position_pins(&self, before: &Model) -> Result<()> {
        for &id in before.position_pins() {
            if self.is_pinned(id) {
                ensure(
                    self.same_placement(before, id),
                    format!("Element {id} is pinned. Unpin it before moving or deleting it."),
                )?;
            }
        }
        Ok(())
    }

    fn same_placement(&self, before: &Model, id: Id) -> bool {
        let same_level = |id: Id| {
            self.levels
                .get(&id)
                .zip(before.levels.get(&id))
                .is_some_and(|(a, b)| a.parameters.elevation == b.parameters.elevation)
        };
        macro_rules! placement {
            ($map:ident,[$($level:ident),*],$($field:ident),+) => {
                if let Some(old)=before.$map.get(&id){
                    let Some(new)=self.$map.get(&id) else {return false;};
                    let (a,b)=(&old.parameters,&new.parameters);
                    return $(a.$level==b.$level && same_level(a.$level) &&)* $(a.$field==b.$field)&&+;
                }
            };
        }
        placement!(walls, [level], path);
        placement!(columns, [level], center, base_offset);
        placement!(casework, [level], center, base_offset, yaw);
        placement!(
            curtain_systems,
            [level],
            start,
            end,
            base_offset,
            normal_flip
        );
        placement!(floors, [level], boundary, holes, top_offset);
        placement!(
            roofs,
            [level],
            boundary,
            holes,
            top_offset,
            slope_start,
            slope_end,
            rise_per_run
        );
        placement!(
            ceilings,
            [level],
            boundary_room,
            boundary,
            holes,
            elevation_offset
        );
        placement!(stairs, [lower_level, upper_level], start, end);
        placement!(ramps, [lower_level, upper_level], start, end);
        placement!(room_separation_lines, [level], start, end);
        placement!(grids, [], building, start, end);
        placement!(detail_lines, [], view, start, end);
        placement!(text_notes, [], view, position, leader);
        placement!(opening_tags, [], view, position, opening);
        placement!(room_tags, [], view, position, room);
        placement!(group_instances, [], transform, definition);
        if let Some(old) = before.openings.get(&id) {
            let Some(new) = self.openings.get(&id) else {
                return false;
            };
            let (Ok(a), Ok(b)) = (
                before.resolve_opening(&old.parameters),
                self.resolve_opening(&new.parameters),
            ) else {
                return false;
            };
            if a.host != b.host || a.sill != b.sill || a.width != b.width {
                return false;
            }
            let (Some(x), Some(y)) = (before.walls.get(&a.host), self.walls.get(&b.host)) else {
                return false;
            };
            let (x, y) = (&x.parameters, &y.parameters);
            if x.level != y.level || !same_level(x.level) {
                return false;
            }
            if x.path == y.path {
                return a.offset == b.offset;
            }
            // An extension past the opening may change path length without
            // changing either jamb. Check the midpoint too for circular hosts.
            return [0., 0.5, 1.].into_iter().all(|fraction| {
                let s = a.offset + a.width * fraction;
                let t = b.offset + b.width * fraction;
                x.path.point(s).distance(y.path.point(t)) <= 1e-9
                    && x.path.tangent(s).distance(y.path.tangent(t)) <= 1e-10
            });
        }
        false
    }
}
