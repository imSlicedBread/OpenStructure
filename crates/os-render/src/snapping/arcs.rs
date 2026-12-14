//! Finite circular features in view-plane metres. Never intersect display chords.
use super::{PreparedSegment, SnapArc};
use os_core::{Point2, Result, ensure};
use os_geometry::plan::PlanCrop;
use std::f64::consts::TAU;

/// Half the chord length at a signed distance from the center.
fn chord(radius: f64, offset: f64) -> Option<f64> {
    let d = offset.abs();
    (d <= radius).then(|| (radius - d).sqrt() * (radius + d).sqrt())
}

pub(super) fn contains(crop: Option<PlanCrop>, p: Point2) -> bool {
    crop.is_none_or(|c| (c.min.x..=c.max.x).contains(&p.x) && (c.min.y..=c.max.y).contains(&p.y))
}

impl SnapArc {
    pub(super) fn point(self, angle: f64) -> Point2 {
        Point2::new(
            self.center.x + self.radius * angle.cos(),
            self.center.y + self.radius * angle.sin(),
        )
    }

    fn bearing(self, p: Point2) -> f64 {
        (p.y - self.center.y).atan2(p.x - self.center.x)
    }

    pub(super) fn on_sweep(self, angle: f64) -> bool {
        let travel =
            ((angle - self.start_angle_rad) * self.signed_sweep_rad.signum()).rem_euclid(TAU);
        // The same start bearing may wrap just below 2π after atan2.
        travel <= self.signed_sweep_rad.abs() + 1e-12 || TAU - travel <= 1e-12
    }

    /// If the radial foot is outside the visible sweep, the minimum must
    /// occur at a real endpoint or at one of the four crop edges.
    pub(super) fn nearest_visible(
        self,
        pointer: Point2,
        crop: Option<PlanCrop>,
        start: Point2,
        end: Point2,
    ) -> Option<Point2> {
        let bearing = self.bearing(pointer);
        if pointer != self.center && self.on_sweep(bearing) {
            let foot = self.point(bearing);
            if contains(crop, foot) {
                return Some(foot);
            }
        }
        let mut best: Option<Point2> = None;
        let mut consider = |p| {
            if contains(crop, p) && best.is_none_or(|b| pointer.distance(p) < pointer.distance(b)) {
                best = Some(p);
            }
        };
        consider(start);
        consider(end);
        if let Some(c) = crop {
            for x in [c.min.x, c.max.x] {
                if let Some(h) = chord(self.radius, x - self.center.x) {
                    for y in [self.center.y - h, self.center.y + h] {
                        let p = Point2::new(x, y);
                        if self.on_sweep(self.bearing(p)) {
                            consider(p);
                        }
                    }
                }
            }
            for y in [c.min.y, c.max.y] {
                if let Some(h) = chord(self.radius, y - self.center.y) {
                    for x in [self.center.x - h, self.center.x + h] {
                        let p = Point2::new(x, y);
                        if self.on_sweep(self.bearing(p)) {
                            consider(p);
                        }
                    }
                }
            }
        }
        best
    }

    pub(super) fn tangents(self, anchor: Point2) -> Result<[Option<Point2>; 2]> {
        let distance = anchor.distance(self.center);
        ensure(distance.is_finite(), "tangent anchor distance overflow")?;
        if distance <= self.radius {
            return Ok([None; 2]);
        }
        let a = self.bearing(anchor);
        let delta = (self.radius / distance).acos();
        Ok([a - delta, a + delta].map(|angle| {
            self.on_sweep(angle)
                .then(|| self.point(angle))
                .filter(|p| p.distance(anchor) > 1e-9)
        }))
    }

    pub(super) fn intersect_line(self, line: &PreparedSegment) -> Result<[Option<Point2>; 2]> {
        let start = line.segment.start;
        let dx = self.center.x - start.x;
        let dy = self.center.y - start.y;
        let along = dx * line.ux + dy * line.uy;
        let offset = dx * line.uy - dy * line.ux;
        ensure(
            along.is_finite() && offset.is_finite(),
            "line-arc projection overflow",
        )?;
        let Some(h) = chord(self.radius, offset) else {
            return Ok([None; 2]);
        };
        ensure(h.is_finite(), "line-arc intersection overflow")?;
        let mut points = [None; 2];
        for (index, t) in [along - h, along + h].into_iter().enumerate() {
            if (index == 0 || h > 0.0) && (0.0..=line.length).contains(&t) {
                let p = Point2::new(start.x + t * line.ux, start.y + t * line.uy);
                ensure(p.is_finite(), "line-arc point overflow")?;
                if self.on_sweep(self.bearing(p)) {
                    points[index] = Some(p);
                }
            }
        }
        Ok(points)
    }

    pub(super) fn intersect_arc(self, other: Self) -> Result<[Option<Point2>; 2]> {
        let d = self.center.distance(other.center);
        let sum = self.radius + other.radius;
        let diff = self.radius - other.radius;
        ensure(
            d.is_finite() && sum.is_finite(),
            "arc intersection overflow",
        )?;
        // Coincident circles have no unique crossing. Never extend the
        // circles or their finite sweeps by the screen acquisition radius.
        if d == 0.0 || d > sum || d < diff.abs() {
            return Ok([None; 2]);
        }
        let ux = (other.center.x - self.center.x) / d;
        let uy = (other.center.y - self.center.y) / d;
        // Radical axis distance and factored half-chord, avoiding r² - a²
        // cancellation where the circles just touch.
        let along = d * 0.5 + diff / d * (sum * 0.5);
        let h = (sum - d).sqrt()
            * (sum * 0.25 + d * 0.25).sqrt()
            * ((d - diff.abs()) / d * (1.0 + diff.abs() / d)).sqrt();
        let base = Point2::new(self.center.x + along * ux, self.center.y + along * uy);
        let mut points = [None; 2];
        for (index, offset) in [-h, h].into_iter().enumerate() {
            let p = Point2::new(base.x - offset * uy, base.y + offset * ux);
            ensure(p.is_finite(), "arc intersection point overflow")?;
            if (index == 0 || h > 0.0)
                && self.on_sweep(self.bearing(p))
                && other.on_sweep(other.bearing(p))
            {
                points[index] = Some(p);
            }
        }
        Ok(points)
    }
}
