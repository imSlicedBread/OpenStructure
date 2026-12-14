//! Checked semantic snapping in view-plane metres, acquired in logical pixels.
mod arcs;
use crate::plan::{MAX_PLAN_ELEMENTS, PlanCamera, PlanContext};
use arcs::contains;
use os_core::{Id, Point2, Result, ensure};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug)]
pub struct SnapSegment {
    pub entity: Id,
    /// Stable semantic feature key supplied by the host/provider, never a pixel index.
    pub feature: u32,
    pub start: Point2,
    pub end: Point2,
}

/// Analytic circular feature in view-plane metres, independent of display sampling.
#[derive(Clone, Copy, Debug)]
pub struct SnapArc {
    pub entity: Id,
    pub center: Point2,
    pub radius: f64,
    pub start_angle_rad: f64,
    pub signed_sweep_rad: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapKind {
    Endpoint,
    Intersection,
    Perpendicular,
    Tangent,
    Midpoint,
    Center,
    Quadrant,
    GridAxis,
    Nearest,
    AxisExtension,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapQuery {
    pub camera: PlanCamera,
    pub viewport: [f64; 2],
    pub pointer: Point2,
    pub radius_pixels: f64,
    pub endpoints: bool,
    pub midpoints: bool,
    pub intersections: bool,
    /// Gesture anchor in view-plane metres; None disables perpendicular acquisition.
    pub perpendicular_from: Option<Point2>,
    pub nearest: bool,
    /// Optional construction axes beyond finite segment endpoints, not geometry picking.
    pub axis_extensions: bool,
    /// Editing targets are excluded after acquiring a base point. Part of query identity.
    pub exclude_entity: Option<Id>,
}
/// Optional arc targets for free-point tools. A plain SnapQuery retains the
/// original targets for host-constrained tools such as door and window placement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapRequest {
    pub query: SnapQuery,
    pub centers: bool,
    pub quadrants: bool,
    /// External anchor in view-plane metres. None disables tangent acquisition.
    pub tangent_from: Option<Point2>,
}

impl From<SnapQuery> for SnapRequest {
    fn from(query: SnapQuery) -> Self {
        Self {
            query,
            centers: false,
            quadrants: false,
            tangent_from: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapCandidate {
    pub entity: Id,
    pub feature: u32,
    /// Second semantic feature for an intersection, ordered after the first key.
    pub other: Option<(Id, u32)>,
    pub kind: SnapKind,
    /// 0 = start, 1 = end for endpoint snaps; zero for other kinds.
    pub endpoint: u8,
    pub point: Point2,
    pub distance_pixels: f64,
}
/// Legal acquisition line in view-plane metres. Filtering precedes ranking.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapAxis {
    pub origin: Point2,
    pub direction: Point2,
}

pub struct SnapResult {
    context: PlanContext,
    request: SnapRequest,
    excluded_entities: BTreeSet<Id>,
    axis: Option<SnapAxis>,
    candidate: Option<SnapCandidate>,
}
impl SnapResult {
    pub fn candidate(
        &self,
        context: PlanContext,
        query: impl Into<SnapRequest>,
    ) -> Result<Option<SnapCandidate>> {
        ensure(
            self.context == context
                && self.request == query.into()
                && self.excluded_entities.is_empty()
                && self.axis.is_none(),
            "snap result is stale for this view or navigation query",
        )?;
        Ok(self.candidate)
    }

    /// Read a result produced with the same explicit multi-entity exclusions.
    pub fn candidate_excluding(
        &self,
        context: PlanContext,
        query: impl Into<SnapRequest>,
        excluded_entities: &BTreeSet<Id>,
    ) -> Result<Option<SnapCandidate>> {
        ensure(
            self.context == context
                && self.request == query.into()
                && self.excluded_entities == *excluded_entities,
            "snap result is stale for this view or navigation query",
        )?;
        ensure(
            self.axis.is_none(),
            "snap result requires its acquisition axis",
        )?;
        Ok(self.candidate)
    }

    pub fn candidate_on_axis(
        &self,
        context: PlanContext,
        query: impl Into<SnapRequest>,
        excluded_entities: &BTreeSet<Id>,
        axis: SnapAxis,
    ) -> Result<Option<SnapCandidate>> {
        ensure(
            self.context == context
                && self.request == query.into()
                && self.excluded_entities == *excluded_entities
                && self.axis == Some(axis),
            "snap result is stale for this acquisition axis",
        )?;
        Ok(self.candidate)
    }
}

pub struct SnapScene {
    context: PlanContext,
    segments: Vec<PreparedSegment>,
    grids: BTreeSet<Id>,
    arcs: Vec<SnapArc>,
    annotations: BTreeSet<Id>,
    secondary_entities: BTreeSet<Id>,
}

/// Immutable derived geometry, rebuilt with the revision-bound scene. In particular,
/// the local intersection pair loop must not normalize both lines for every pair.
struct PreparedSegment {
    segment: SnapSegment,
    length: f64,
    ux: f64,
    uy: f64,
}
type FeatureKey = (Id, u32);

#[derive(Clone, Copy)]
enum Nearby<'a> {
    Segment(&'a PreparedSegment),
    Arc(&'a SnapArc),
}

impl Nearby<'_> {
    fn key(self) -> FeatureKey {
        match self {
            Self::Segment(line) => (line.segment.entity, line.segment.feature),
            Self::Arc(arc) => (arc.entity, 0),
        }
    }

    fn intersections(self, other: Self) -> Result<[Option<Point2>; 2]> {
        match (self, other) {
            (Self::Segment(a), Self::Segment(b)) => Ok([intersection(a, b)?, None]),
            (Self::Segment(line), Self::Arc(arc)) | (Self::Arc(arc), Self::Segment(line)) => {
                arc.intersect_line(line)
            }
            (Self::Arc(a), Self::Arc(b)) => a.intersect_arc(*b),
        }
    }
}

impl SnapScene {
    pub(crate) fn retain_entities(&mut self, keep: &impl Fn(Id) -> bool) {
        self.segments.retain(|s| keep(s.segment.entity));
        self.arcs.retain(|arc| keep(arc.entity));
        self.grids.retain(|id| keep(*id));
        self.annotations.retain(|id| keep(*id));
        self.secondary_entities.retain(|id| keep(*id));
    }

    pub(crate) fn with_secondary_entities(mut self, entities: BTreeSet<Id>) -> Self {
        self.secondary_entities = entities;
        self
    }

    pub fn with_annotation_entities(mut self, entities: BTreeSet<Id>) -> Self {
        self.annotations = entities;
        self
    }
    fn crop_for(&self, id: Id) -> Option<os_geometry::plan::PlanCrop> {
        if self.annotations.contains(&id) {
            self.context.annotation_bounds()
        } else {
            self.context.crop
        }
    }
    pub fn new(context: PlanContext, segments: Vec<SnapSegment>) -> Result<Self> {
        ensure(
            segments.len() <= MAX_PLAN_ELEMENTS,
            "snap scene exceeds 10000 segments",
        )?;
        ensure(
            !context.session_id.0.is_nil() && !context.view_id.0.is_nil(),
            "invalid snap context identity",
        )?;
        context.basis.validate()?;
        context.range.validate()?;
        if let Some(crop) = context.crop {
            crop.validate()?;
        }
        ensure(
            context.scale_denominator.is_finite()
                && (0.001..=1_000_000.0).contains(&context.scale_denominator),
            "invalid snap context scale",
        )?;
        let mut keys = BTreeSet::new();
        for segment in &segments {
            let length = segment.start.distance(segment.end);
            ensure(
                !segment.entity.0.is_nil() && keys.insert((segment.entity, segment.feature)),
                "invalid or duplicate snap feature",
            )?;
            ensure(
                segment.start.is_finite()
                    && segment.end.is_finite()
                    && length.is_finite()
                    && length > 1e-9,
                "snap segment must have finite nonzero length",
            )?;
        }
        Ok(Self {
            context,
            segments: segments
                .into_iter()
                .map(|segment| {
                    let length = segment.start.distance(segment.end);
                    PreparedSegment {
                        ux: (segment.end.x - segment.start.x) / length,
                        uy: (segment.end.y - segment.start.y) / length,
                        segment,
                        length,
                    }
                })
                .collect(),
            grids: BTreeSet::new(),
            arcs: Vec::new(),
            annotations: BTreeSet::new(),
            secondary_entities: BTreeSet::new(),
        })
    }

    pub fn with_arcs(mut self, arcs: Vec<SnapArc>) -> Result<Self> {
        ensure(
            arcs.len() + self.segments.len() <= MAX_PLAN_ELEMENTS,
            "snap feature limit exceeded",
        )?;
        let mut ids: BTreeSet<_> = self
            .segments
            .iter()
            .filter(|s| s.segment.feature == 0)
            .map(|s| s.segment.entity)
            .collect();
        for arc in &arcs {
            ensure(
                !arc.entity.0.is_nil()
                    && ids.insert(arc.entity)
                    && arc.center.is_finite()
                    && arc.radius.is_finite()
                    && arc.radius > 0.0
                    && (arc.center.x.abs() + arc.radius).is_finite()
                    && (arc.center.y.abs() + arc.radius).is_finite()
                    && arc.start_angle_rad.is_finite()
                    && arc.signed_sweep_rad.is_finite()
                    && arc.signed_sweep_rad.abs() > 1e-6
                    && arc.signed_sweep_rad.abs() < std::f64::consts::TAU,
                "invalid arc snap feature",
            )?;
        }
        self.arcs = arcs;
        Ok(self)
    }

    /// Host classification, not a provider-controlled arbitrary priority.
    pub fn with_grid_entities(mut self, grids: BTreeSet<Id>) -> Result<Self> {
        let entities: BTreeSet<_> = self.segments.iter().map(|s| s.segment.entity).collect();
        ensure(grids.is_subset(&entities), "grid snap identity missing")?;
        self.grids = grids;
        Ok(self)
    }

    pub fn query(&self, current: PlanContext, query: impl Into<SnapRequest>) -> Result<SnapResult> {
        self.query_excluding(current, query, &BTreeSet::new())
    }

    /// Query semantic snaps while excluding multiple edited entities. The set is
    /// part of the result identity and must be supplied again to read the result.
    pub fn query_excluding(
        &self,
        current: PlanContext,
        query: impl Into<SnapRequest>,
        excluded_entities: &BTreeSet<Id>,
    ) -> Result<SnapResult> {
        self.query_constrained(current, query.into(), excluded_entities, None)
    }

    pub fn query_on_axis(
        &self,
        current: PlanContext,
        query: impl Into<SnapRequest>,
        excluded_entities: &BTreeSet<Id>,
        axis: SnapAxis,
    ) -> Result<SnapResult> {
        ensure(
            axis.origin.is_finite()
                && axis.direction.is_finite()
                && (axis.direction.x.hypot(axis.direction.y) - 1.0).abs() <= 1e-9,
            "snap axis must have a finite origin and unit direction",
        )?;
        self.query_constrained(current, query.into(), excluded_entities, Some(axis))
    }

    fn query_constrained(
        &self,
        current: PlanContext,
        request: SnapRequest,
        excluded_entities: &BTreeSet<Id>,
        axis: Option<SnapAxis>,
    ) -> Result<SnapResult> {
        ensure(
            self.context == current,
            "snap scene is stale for this document/view/settings",
        )?;
        let query = request.query;
        ensure(
            request.tangent_from.is_none_or(|p| p.is_finite()),
            "invalid tangent anchor",
        )?;
        ensure(
            query.pointer.is_finite()
                && query.radius_pixels.is_finite()
                && query.radius_pixels > 0.0
                && query.radius_pixels <= 64.0,
            "snap radius must be within (0,64] logical pixels",
        )?;
        let pointer = query.camera.unproject(query.pointer, query.viewport)?;
        ensure(
            query.perpendicular_from.is_none_or(|p| p.is_finite()),
            "invalid perpendicular anchor",
        )?;
        let mut best: Option<SnapCandidate> = None;
        let mut offer = |(entity, feature): FeatureKey,
                         other: Option<FeatureKey>,
                         kind,
                         endpoint,
                         point: Point2|
         -> Result<()> {
            ensure(point.is_finite(), "snap geometry overflow")?;
            if axis.is_some_and(|a| {
                ((point.x - a.origin.x) * a.direction.y - (point.y - a.origin.y) * a.direction.x)
                    .abs()
                    > 1e-9
            }) {
                return Ok(());
            }
            if !contains(self.crop_for(entity), point)
                || other.is_some_and(|(id, _)| !contains(self.crop_for(id), point))
            {
                return Ok(());
            }
            let screen = query.camera.project(point, query.viewport)?;
            let distance = screen.distance(query.pointer);
            ensure(distance.is_finite(), "snap screen distance overflow")?;
            if distance > query.radius_pixels {
                return Ok(());
            }
            let candidate = SnapCandidate {
                entity,
                feature,
                other,
                kind,
                endpoint,
                point,
                distance_pixels: distance,
            };
            if best.is_none_or(|old| {
                kind.cmp(&old.kind)
                    .then_with(|| distance.total_cmp(&old.distance_pixels))
                    .then_with(|| {
                        self.secondary_entities
                            .contains(&candidate.entity)
                            .cmp(&self.secondary_entities.contains(&old.entity))
                    })
                    .then_with(|| {
                        (
                            candidate.entity,
                            candidate.feature,
                            candidate.other,
                            endpoint,
                        )
                            .cmp(&(
                                old.entity,
                                old.feature,
                                old.other,
                                old.endpoint,
                            ))
                    })
                    .is_lt()
            }) {
                best = Some(candidate);
            }
            Ok(())
        };
        let radius = query.radius_pixels / query.camera.pixels_per_metre;
        let mut nearby = Vec::new();
        let mut acquire = |feature| -> Result<()> {
            ensure(
                nearby.len() < 256,
                "intersection acquisition exceeds 256 nearby segments or arcs; zoom in",
            )?;
            nearby.push(feature);
            Ok(())
        };
        for arc in &self.arcs {
            if query.exclude_entity == Some(arc.entity) || excluded_entities.contains(&arc.entity) {
                continue;
            }
            let key = (arc.entity, 0);
            let crop = self.crop_for(arc.entity);
            let distance = pointer.distance(arc.center);
            ensure(distance.is_finite(), "arc acquisition overflow")?;
            // Keep the broad phase conservative after unprojecting to metres.
            // Only offer() decides inclusion at the exact logical-pixel boundary.
            let search_radius = radius
                + 8.0
                    * f64::EPSILON
                    * (pointer.x.abs() + pointer.y.abs() + arc.radius + distance + 1.0);
            let center = request.centers && distance <= search_radius && contains(crop, arc.center);
            if !center && (distance - arc.radius).abs() > search_radius {
                continue;
            }
            let start = arc.point(arc.start_angle_rad);
            let end = arc.point(arc.start_angle_rad + arc.signed_sweep_rad);
            if query.intersections || query.nearest || center {
                let Some(closest) = arc.nearest_visible(pointer, crop, start, end) else {
                    continue;
                };
                if center {
                    offer(key, None, SnapKind::Center, 0, arc.center)?;
                }
                if closest.distance(pointer) > search_radius {
                    continue;
                }
                if query.nearest {
                    offer(key, None, SnapKind::Nearest, 0, closest)?;
                }
                if query.intersections {
                    acquire(Nearby::Arc(arc))?;
                }
            }
            if query.endpoints {
                offer(key, None, SnapKind::Endpoint, 0, start)?;
                offer(key, None, SnapKind::Endpoint, 1, end)?;
            }
            if query.midpoints {
                offer(
                    key,
                    None,
                    SnapKind::Midpoint,
                    0,
                    arc.point(arc.start_angle_rad + arc.signed_sweep_rad / 2.0),
                )?;
            }
            if request.quadrants {
                let r = arc.radius;
                for (index, (x, y)) in [(r, 0.), (0., r), (-r, 0.), (0., -r)]
                    .into_iter()
                    .enumerate()
                {
                    if arc.on_sweep(index as f64 * std::f64::consts::FRAC_PI_2) {
                        offer(
                            key,
                            None,
                            SnapKind::Quadrant,
                            0,
                            Point2::new(arc.center.x + x, arc.center.y + y),
                        )?;
                    }
                }
            }
            if let Some(anchor) = request.tangent_from {
                for p in arc.tangents(anchor)?.into_iter().flatten() {
                    offer(key, None, SnapKind::Tangent, 0, p)?;
                }
            }
            if let Some(anchor) = query.perpendicular_from
                && anchor.distance(arc.center) > 1e-9
            {
                let a = (anchor.y - arc.center.y).atan2(anchor.x - arc.center.x);
                for a in [a, a + std::f64::consts::PI] {
                    let point = arc.point(a);
                    if arc.on_sweep(a) && point.distance(anchor) > 1e-9 {
                        offer(key, None, SnapKind::Perpendicular, 0, point)?;
                    }
                }
            }
        }
        for prepared in &self.segments {
            let segment = &prepared.segment;
            let key = (segment.entity, segment.feature);
            if query.exclude_entity == Some(segment.entity)
                || excluded_entities.contains(&segment.entity)
            {
                continue;
            }
            let dx = segment.end.x - segment.start.x;
            let dy = segment.end.y - segment.start.y;
            let (length, ux, uy) = (prepared.length, prepared.ux, prepared.uy);
            if query.axis_extensions {
                let along = (pointer.x - segment.start.x) * ux + (pointer.y - segment.start.y) * uy;
                ensure(along.is_finite(), "axis extension projection overflow")?;
                if along < 0.0 || along > length {
                    let point =
                        Point2::new(segment.start.x + ux * along, segment.start.y + uy * along);
                    offer(key, None, SnapKind::AxisExtension, 0, point)?;
                }
            }
            if let Some(anchor) = query.perpendicular_from {
                let along = (anchor.x - segment.start.x) * ux + (anchor.y - segment.start.y) * uy;
                ensure(along.is_finite(), "perpendicular projection overflow")?;
                // Do not clamp: a foot outside the finite feature is not supported.
                if (0.0..=length).contains(&along) {
                    let point =
                        Point2::new(segment.start.x + ux * along, segment.start.y + uy * along);
                    ensure(point.is_finite(), "perpendicular point overflow")?;
                    if point.distance(anchor) > 1e-9 {
                        offer(key, None, SnapKind::Perpendicular, 0, point)?;
                    }
                }
            }
            if query.intersections {
                let along = (pointer.x - segment.start.x) * ux + (pointer.y - segment.start.y) * uy;
                ensure(along.is_finite(), "intersection acquisition overflow")?;
                let along = along.clamp(0.0, length);
                let closest =
                    Point2::new(segment.start.x + ux * along, segment.start.y + uy * along);
                if closest.distance(pointer) <= radius {
                    acquire(Nearby::Segment(prepared))?;
                }
            }
            if query.endpoints {
                offer(key, None, SnapKind::Endpoint, 0, segment.start)?;
                offer(key, None, SnapKind::Endpoint, 1, segment.end)?;
            }
            if query.midpoints {
                offer(
                    key,
                    None,
                    SnapKind::Midpoint,
                    0,
                    Point2::new(segment.start.x + dx * 0.5, segment.start.y + dy * 0.5),
                )?;
            }
            if query.nearest {
                // Unit direction avoids squaring large coordinates/lengths.
                let distance =
                    (pointer.x - segment.start.x) * ux + (pointer.y - segment.start.y) * uy;
                ensure(distance.is_finite(), "snap nearest-point overflow")?;
                let mut lo: f64 = 0.0;
                let mut hi: f64 = length;
                if let Some(crop) = self.crop_for(segment.entity) {
                    for (origin, direction, min, max) in [
                        (segment.start.x, ux, crop.min.x, crop.max.x),
                        (segment.start.y, uy, crop.min.y, crop.max.y),
                    ] {
                        if direction == 0.0 {
                            if origin < min || origin > max {
                                hi = -1.0;
                            }
                        } else {
                            let a = (min - origin) / direction;
                            let b = (max - origin) / direction;
                            lo = lo.max(a.min(b));
                            hi = hi.min(a.max(b));
                        }
                    }
                }
                if lo <= hi {
                    let distance = distance.clamp(lo, hi);
                    let mut point = Point2::new(
                        segment.start.x + ux * distance,
                        segment.start.y + uy * distance,
                    );
                    // Remove rounding overshoot at a clipped boundary, without inventing an endpoint.
                    if let Some(crop) = self.crop_for(segment.entity) {
                        point.x = point.x.clamp(crop.min.x, crop.max.x);
                        point.y = point.y.clamp(crop.min.y, crop.max.y);
                    }
                    let kind = if self.grids.contains(&segment.entity) {
                        SnapKind::GridAxis
                    } else {
                        SnapKind::Nearest
                    };
                    offer(key, None, kind, 0, point)?;
                }
            }
        }
        // Bounded local pair search; never truncate to a misleading partial result.
        nearby.sort_by_key(|s| s.key());
        for (index, a) in nearby.iter().enumerate() {
            for b in &nearby[index + 1..] {
                for point in a.intersections(*b)?.into_iter().flatten() {
                    offer(a.key(), Some(b.key()), SnapKind::Intersection, 0, point)?;
                }
            }
        }
        Ok(SnapResult {
            context: current,
            request,
            excluded_entities: excluded_entities.clone(),
            axis,
            candidate: best,
        })
    }
}

/// Finite segment intersections only. Collinear overlaps have no unique point.
/// Unit-vector determinant avoids squared lengths and defines a 1e-12 angular
/// conditioning threshold; endpoints are never extended by acquisition tolerance.
fn intersection(a: &PreparedSegment, b: &PreparedSegment) -> Result<Option<Point2>> {
    let (al, ax, ay) = (a.length, a.ux, a.uy);
    let (bl, bx, by) = (b.length, b.ux, b.uy);
    let (a, b) = (&a.segment, &b.segment);
    let determinant = ax * by - ay * bx;
    if determinant.abs() <= 1e-12 {
        return Ok(None);
    }
    let dx = b.start.x - a.start.x;
    let dy = b.start.y - a.start.y;
    let t = (dx * by - dy * bx) / determinant;
    let u = (dx * ay - dy * ax) / determinant;
    ensure(
        t.is_finite() && u.is_finite(),
        "intersection geometry overflow",
    )?;
    if t < 0.0 || t > al || u < 0.0 || u > bl {
        return Ok(None);
    }
    let point = Point2::new(a.start.x + ax * t, a.start.y + ay * t);
    ensure(point.is_finite(), "intersection point overflow")?;
    Ok(Some(point))
}

#[cfg(test)]
mod axis_tests {
    use super::*;

    #[test]
    fn graph_axis_query_checks_axis_exclusion_context_and_preserves_legacy_ranking() {
        let context = PlanContext {
            annotation_crop: None,
            session_id: Id::new(),
            model_revision: 0,
            view_id: Id::new(),
            settings_revision: 0,
            basis: Default::default(),
            range: Default::default(),
            crop: None,
            scale_denominator: 100.0,
            show_walls: true,
            show_extensions: true,
        };
        let ids = [Id::new(), Id::new(), Id::new()];
        let scene = SnapScene::new(
            context,
            vec![
                SnapSegment {
                    entity: ids[0],
                    feature: 0,
                    start: Point2::new(0.0, 0.01),
                    end: Point2::new(0.0, 1.0),
                },
                SnapSegment {
                    entity: ids[1],
                    feature: 0,
                    start: Point2::new(0.04, 0.0),
                    end: Point2::new(0.04, 1.0),
                },
                SnapSegment {
                    entity: ids[2],
                    feature: 0,
                    start: Point2::new(0.0, 0.0),
                    end: Point2::new(-1.0, 0.0),
                },
            ],
        )
        .unwrap();
        let camera = PlanCamera {
            center: Point2::default(),
            pixels_per_metre: 100.0,
        };
        let query = SnapQuery {
            camera,
            viewport: [800.0, 600.0],
            pointer: Point2::new(400.0, 300.0),
            radius_pixels: 12.0,
            endpoints: true,
            midpoints: false,
            intersections: false,
            perpendicular_from: None,
            nearest: false,
            axis_extensions: false,
            exclude_entity: None,
        };
        let excluded = BTreeSet::from([ids[2]]);
        let axis = SnapAxis {
            origin: Point2::default(),
            direction: Point2::new(1.0, 0.0),
        };
        assert_eq!(
            scene
                .query_excluding(context, query, &excluded)
                .unwrap()
                .candidate_excluding(context, query, &excluded)
                .unwrap()
                .unwrap()
                .entity,
            ids[0]
        );
        let hit = scene
            .query_on_axis(context, query, &excluded, axis)
            .unwrap();
        assert_eq!(
            hit.candidate_on_axis(context, query, &excluded, axis)
                .unwrap()
                .unwrap()
                .entity,
            ids[1]
        );
        assert!(hit.candidate(context, query).is_err());
        assert!(hit.candidate_excluding(context, query, &excluded).is_err());
        assert!(
            hit.candidate_on_axis(context, query, &BTreeSet::new(), axis)
                .is_err()
        );
        assert!(
            hit.candidate_on_axis(
                context,
                query,
                &excluded,
                SnapAxis {
                    origin: Point2::new(0.1, 0.0),
                    ..axis
                }
            )
            .is_err()
        );
        assert!(
            hit.candidate_on_axis(
                PlanContext {
                    model_revision: 1,
                    ..context
                },
                query,
                &excluded,
                axis
            )
            .is_err()
        );
        assert!(
            scene
                .query_on_axis(
                    context,
                    query,
                    &excluded,
                    SnapAxis {
                        direction: Point2::default(),
                        ..axis
                    }
                )
                .is_err()
        );
    }
}
