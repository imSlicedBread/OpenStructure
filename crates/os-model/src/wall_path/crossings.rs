//! Analytic crossings shared by trim/extend and opening constraints.
use super::*;
use os_core::Error;

impl WallPath {
    /// Intersect supporting curves, before clipping to either finite path.
    /// At least one axis must be circular. A tangency gives one point.
    /// Trim can accept that point while an alignment requires a crossing.
    pub fn circular_intersections(self, other: Self) -> Result<Vec<Point2>> {
        use WallPath::{CircularArc, Straight};
        match (self, other) {
            (Straight { .. }, Straight { .. }) => {
                Err(Error::Invalid("Expected at least one circular path".into()))
            }
            (line @ Straight { .. }, CircularArc { center, radius, .. })
            | (CircularArc { center, radius, .. }, line @ Straight { .. }) => {
                line_circle(line, center, radius)
            }
            (
                CircularArc {
                    center: a,
                    radius: r,
                    ..
                },
                CircularArc {
                    center: b,
                    radius: s,
                    ..
                },
            ) => circle_circle(a, r, b, s),
        }
    }
}

fn chord_roots(foot: Point2, tangent: Point2, half_chord: f64) -> Vec<Point2> {
    if half_chord == 0. {
        return vec![foot];
    }
    [-half_chord, half_chord]
        .into_iter()
        .map(|s| Point2::new(tangent.x.mul_add(s, foot.x), tangent.y.mul_add(s, foot.y)))
        .collect()
}

fn line_circle(line: WallPath, center: Point2, radius: f64) -> Result<Vec<Point2>> {
    let u = line.tangent(0.);
    let start = line.start();
    let dx = center.x - start.x;
    let dy = center.y - start.y;
    let offset = u.x.mul_add(dy, -u.y * dx);
    let gap = radius - offset.abs();
    let roundoff = 16. * f64::EPSILON * (radius + dx.abs() + dy.abs());
    ensure(
        gap >= -roundoff,
        "Source axis misses the finite boundary circle or line",
    )?;
    let foot = Point2::new(center.x + u.y * offset, center.y - u.x * offset);
    let half = (gap.max(0.) * (radius + offset.abs())).sqrt();
    Ok(chord_roots(foot, u, half))
}

fn circle_circle(a: Point2, r: f64, b: Point2, s: f64) -> Result<Vec<Point2>> {
    let d = a.distance(b);
    ensure(
        d != 0. || r != s,
        "Coincident circles have no unique crossing",
    )?;
    let outer = r + s;
    let inner = (r - s).abs();
    let outer_tol = 16. * f64::EPSILON * (d + outer);
    let inner_tol = 16. * f64::EPSILON * (d + inner);
    ensure(
        d > 0. && d <= outer + outer_tol && d >= inner - inner_tol,
        "Source circle misses the boundary circle",
    )?;
    let u = Point2::new((b.x - a.x) / d, (b.y - a.y) / d);
    let along = 0.5 * (d + (r - s) / d * outer);
    let foot = Point2::new(u.x.mul_add(along, a.x), u.y.mul_add(along, a.y));
    // Factored triangle altitude avoids subtracting nearly equal squared radii.
    let half = 0.5
        * ((outer - d).max(0.) * (outer + d) * ((d - inner).max(0.) / d) * ((d + inner) / d))
            .sqrt();
    Ok(chord_roots(foot, Point2::new(-u.y, u.x), half))
}
