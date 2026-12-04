//! Host-owned clipping/drawing/picking of checked semantic provider lines.
use super::*;
use crate::snapping::SnapSegment;

/// Native analytic curves may need bounded tessellation beyond a single
/// provider-authored feature's conservative line budget.
pub const MAX_NATIVE_PLAN_LINES_PER_ELEMENT: usize = 4096;

#[derive(Clone, Debug, PartialEq)]
pub struct PlanLine {
    pub entity: Id,
    pub feature: u32,
    pub start: Point2,
    pub end: Point2,
    pub role: PlanRole,
}

impl PlanDrawing {
    /// Host symbols use the same checked clipping and line geometry as providers,
    /// but draw/pick above projected host sills.
    pub fn with_native_lines(mut self, lines: BTreeMap<Id, Vec<PlanLine>>) -> Result<Self> {
        self.native_line_ids.extend(lines.keys().copied());
        self.attach_lines(lines, MAX_NATIVE_PLAN_LINES_PER_ELEMENT)
    }

    /// Mark lower-priority native identities for coincident pick and snap ties.
    /// Attach after native lines and before snaps; drawing order is unchanged.
    pub fn with_secondary_native_lines(mut self, ids: BTreeSet<Id>) -> Result<Self> {
        ensure(
            self.snaps.is_none(),
            "attach secondary native lines before snap features",
        )?;
        ensure(
            ids.is_subset(&self.native_line_ids),
            "secondary line identity is not native",
        )?;
        self.secondary_native_lines = ids;
        Ok(self)
    }

    pub fn is_native_line(&self, entity: Id) -> bool {
        self.native_line_ids.contains(&entity)
    }
    /// Resolve unavailable entities only after provider results have passed the
    /// host's document/view/activation checks. Empty output is a valid invisible
    /// representation. Native polygon/grid identities cannot be overwritten.
    /// Attach before snaps; original semantic endpoints are kept independently
    /// from clipped drawing endpoints. No plugin/runtime dependency enters render.
    pub fn with_provider_lines(self, providers: BTreeMap<Id, Vec<PlanLine>>) -> Result<Self> {
        self.attach_lines(providers, 256)
    }

    fn attach_lines(
        mut self,
        providers: BTreeMap<Id, Vec<PlanLine>>,
        per_element_limit: usize,
    ) -> Result<Self> {
        ensure(
            self.snaps.is_none(),
            "attach provider lines before snap features",
        )?;
        let count = providers
            .values()
            .fold(0usize, |n, lines| n.saturating_add(lines.len()));
        ensure(
            count
                .saturating_add(self.provider_segment_count)
                .saturating_add(self.grid_segment_count)
                .saturating_add(self.detail_segment_count)
                .saturating_add(self.separator_segment_count)
                <= MAX_PLAN_ELEMENTS,
            "plan provider lines exceed 10000 segments",
        )?;
        self.provider_segment_count += count;
        for (entity, lines) in providers {
            ensure(
                self.unavailable.contains(&entity),
                "provider target is not unavailable",
            )?;
            ensure(
                lines.len() <= per_element_limit,
                "plan element exceeds its line limit",
            )?;
            let mut features = BTreeSet::new();
            for mut line in lines {
                ensure(
                    line.entity == entity && features.insert(line.feature),
                    "invalid or duplicate provider feature",
                )?;
                let raw = SnapSegment {
                    entity,
                    feature: line.feature,
                    start: line.start,
                    end: line.end,
                };
                if let Some((start, end)) = grids::clip(line.start, line.end, self.context.crop)? {
                    if line.role != PlanRole::Overhead {
                        self.line_segments.push(raw);
                    }
                    line.start = start;
                    line.end = end;
                    self.lines.push(line);
                }
            }
            self.unavailable.retain(|id| *id != entity);
        }
        self.lines.sort_by_key(|line| {
            (
                match line.role {
                    PlanRole::Depth => 0,
                    PlanRole::Projected => 1,
                    PlanRole::Overhead => 2,
                    PlanRole::Cut => 3,
                },
                line.entity,
                line.feature,
            )
        });
        Ok(self)
    }

    /// Draw in this order above grids and below polygon bodies. Screen picking
    /// gives polygon interiors precedence, then reverse provider-line order,
    /// then grid acquisition. This is the initial fixed composition policy.
    pub fn provider_lines(&self, current: PlanContext) -> Result<&[PlanLine]> {
        self.items(current)?;
        Ok(&self.lines)
    }

    pub(super) fn pick_provider_line(
        &self,
        current: PlanContext,
        camera: PlanCamera,
        viewport: [f64; 2],
        pointer: Point2,
        radius: f64,
        native_only: bool,
    ) -> Result<Option<Id>> {
        let mut first: Option<(Id, PlanRole, Point2)> = None;
        for line in self.provider_lines(current)?.iter().rev() {
            if native_only && !self.native_line_ids.contains(&line.entity) {
                continue;
            }
            let a = camera.project(line.start, viewport)?;
            let b = camera.project(line.end, viewport)?;
            let length = a.distance(b);
            ensure(length.is_finite(), "provider pick projection overflow")?;
            let closest = if length == 0.0 {
                a
            } else {
                let (ux, uy) = ((b.x - a.x) / length, (b.y - a.y) / length);
                let along = ((pointer.x - a.x) * ux + (pointer.y - a.y) * uy).clamp(0.0, length);
                Point2::new(a.x + ux * along, a.y + uy * along)
            };
            let distance = pointer.distance(closest);
            ensure(distance.is_finite(), "provider pick distance overflow")?;
            if distance > radius {
                continue;
            }
            if let Some((_, role, first_point)) = first {
                if line.role == role
                    && self.native_line_ids.contains(&line.entity)
                    && !self.secondary_native_lines.contains(&line.entity)
                    && closest.distance(first_point) <= 1e-6
                {
                    return Ok(Some(line.entity));
                }
            } else if !self.secondary_native_lines.contains(&line.entity) {
                return Ok(Some(line.entity));
            } else {
                first = Some((line.entity, line.role, closest));
            }
        }
        Ok(first.map(|(id, _, _)| id))
    }
}

#[cfg(test)]
mod secondary_tests {
    use super::*;
    use crate::snapping::SnapQuery;

    fn ids() -> [Id; 2] {
        [
            Id("00000000-0000-0000-0000-000000000001".parse().unwrap()),
            Id("00000000-0000-0000-0000-000000000002".parse().unwrap()),
        ]
    }

    fn context() -> PlanContext {
        PlanContext {
            session_id: Id::new(),
            model_revision: 0,
            view_id: Id::new(),
            settings_revision: 0,
            basis: Default::default(),
            range: Default::default(),
            crop: None,
            annotation_crop: None,
            scale_denominator: 100.0,
            show_walls: true,
            show_extensions: true,
        }
    }

    fn drawing(context: PlanContext, y: [f64; 2], roles: [PlanRole; 2]) -> PlanDrawing {
        let ids = ids();
        PlanDrawing::from_layered_footprints(context, &BTreeMap::new(), ids.to_vec())
            .unwrap()
            .with_native_lines(
                ids.into_iter()
                    .enumerate()
                    .map(|(i, id)| {
                        (
                            id,
                            vec![PlanLine {
                                entity: id,
                                feature: 0,
                                start: Point2::new(0.0, y[i]),
                                end: Point2::new(1.0, y[i]),
                                role: roles[i],
                            }],
                        )
                    })
                    .collect(),
            )
            .unwrap()
    }

    fn query() -> SnapQuery {
        SnapQuery {
            camera: PlanCamera {
                center: Point2::default(),
                pixels_per_metre: 100.0,
            },
            viewport: [800.0, 600.0],
            pointer: Point2::new(400.0, 300.0),
            radius_pixels: 8.0,
            endpoints: true,
            midpoints: false,
            intersections: false,
            perpendicular_from: None,
            nearest: false,
            axis_extensions: false,
            exclude_entity: None,
        }
    }

    #[test]
    fn coincident_native_ties_prefer_primary_for_either_uuid_order_without_reordering_lines() {
        let context = context();
        let ids = ids();
        let q = query();
        for secondary in ids {
            let primary = ids.into_iter().find(|id| *id != secondary).unwrap();
            let original = drawing(context, [0.0; 2], [PlanRole::Cut; 2]);
            let order = original.provider_lines(context).unwrap().to_vec();
            assert_eq!(
                original
                    .pick_screen(context, q.camera, q.viewport, q.pointer, 8.0)
                    .unwrap(),
                Some(ids[1])
            );
            let marked = original
                .with_secondary_native_lines(BTreeSet::from([secondary]))
                .unwrap();
            assert_eq!(marked.provider_lines(context).unwrap(), order.as_slice());
            assert_eq!(
                marked
                    .pick_screen(context, q.camera, q.viewport, q.pointer, 8.0)
                    .unwrap(),
                Some(primary)
            );
            let marked = marked.with_snap_segments(vec![]).unwrap();
            assert_eq!(
                marked
                    .snap(context, q)
                    .unwrap()
                    .candidate(context, q)
                    .unwrap()
                    .unwrap()
                    .entity,
                primary
            );
            let excluded = BTreeSet::from([primary]);
            assert_eq!(
                marked
                    .snap_excluding(context, q, &excluded)
                    .unwrap()
                    .candidate_excluding(context, q, &excluded)
                    .unwrap()
                    .unwrap()
                    .entity,
                secondary
            );
        }
    }

    #[test]
    fn pick_retains_first_for_separated_points_or_different_roles() {
        let context = context();
        let ids = ids();
        let q = query();
        for (y, roles) in [
            ([0.0, 0.02], [PlanRole::Cut; 2]),
            ([-0.02, 0.02], [PlanRole::Cut; 2]),
            ([0.0, 2e-8], [PlanRole::Cut; 2]),
            ([0.0; 2], [PlanRole::Projected, PlanRole::Cut]),
        ] {
            let marked = drawing(context, y, roles)
                .with_secondary_native_lines(BTreeSet::from([ids[1]]))
                .unwrap();
            assert_eq!(
                marked
                    .pick_screen(context, q.camera, q.viewport, q.pointer, 8.0)
                    .unwrap(),
                Some(ids[1])
            );
        }
    }

    #[test]
    fn pick_coincidence_epsilon_is_in_logical_pixels() {
        let context = context();
        let ids = ids();
        let q = query();
        let marked = drawing(context, [0.0, 1e-9], [PlanRole::Cut; 2])
            .with_secondary_native_lines(BTreeSet::from([ids[1]]))
            .unwrap();
        assert_eq!(
            marked
                .pick_screen(context, q.camera, q.viewport, q.pointer, 8.0)
                .unwrap(),
            Some(ids[0])
        );
    }

    #[test]
    fn snap_distance_precedes_secondary_priority_and_metadata_requires_native_before_snaps() {
        let context = context();
        let ids = ids();
        let q = query();
        let marked = drawing(context, [0.02, 0.0], [PlanRole::Cut; 2])
            .with_secondary_native_lines(BTreeSet::from([ids[1]]))
            .unwrap()
            .with_snap_segments(vec![])
            .unwrap();
        assert_eq!(
            marked
                .snap(context, q)
                .unwrap()
                .candidate(context, q)
                .unwrap()
                .unwrap()
                .entity,
            ids[1]
        );
        assert!(marked.with_secondary_native_lines(BTreeSet::new()).is_err());
        assert!(
            drawing(context, [0.0; 2], [PlanRole::Cut; 2])
                .with_secondary_native_lines(BTreeSet::from([Id::new()]))
                .is_err()
        );
    }
}
