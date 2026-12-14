//! Fill a face from intersections with the original solid, then clip the
//! resulting trapezoids by the other five planes. This also works when
//! the entire box is inside a solid and none of its outside faces survive.
use super::*;
use os_geometry::section::{MAX_SECTION_INPUT_TRIANGLES, MAX_SECTION_SEGMENTS};

pub(super) fn closed(mesh: &Mesh) -> Result<bool> {
    ensure(
        mesh.triangles.len() <= MAX_SECTION_INPUT_TRIANGLES,
        "Section mesh triangle limit exceeded",
    )?;
    let mut edges = Vec::with_capacity(mesh.triangles.len() * 3);
    for &[a, b, c] in &mesh.triangles {
        for (p, q) in [(a, b), (b, c), (c, a)] {
            edges.push((p.min(q), p.max(q), p < q));
        }
    }
    edges.sort_unstable();
    Ok(edges.chunks_exact(2).remainder().is_empty()
        && edges.chunks_exact(2).all(|pair| {
            let (a, b, dir) = pair[0];
            pair[1] == (a, b, !dir)
        }))
}

#[derive(Default)]
pub(super) struct Budget(usize);
impl Budget {
    fn charge(&mut self, n: usize) -> Result<()> {
        self.0 = self.0.saturating_add(n);
        ensure(
            self.0 <= 12_000_000,
            "Section box intersection budget exceeded",
        )
    }
}

#[derive(Clone, Copy)]
struct Edge {
    lo: [f64; 2],
    hi: [f64; 2],
    winding: i32,
}
impl Edge {
    fn y(self, x: f64) -> f64 {
        let t = ((x - self.lo[0]) / (self.hi[0] - self.lo[0])).clamp(0., 1.);
        self.lo[1] + t * (self.hi[1] - self.lo[1])
    }
}

impl Clip<'_> {
    pub(super) fn cap(
        &mut self,
        out: &mut Mesh,
        points: &[Point],
        mesh: &Mesh,
        face: usize,
        budget: &mut Budget,
    ) -> Result<()> {
        let a = face / 2;
        let (u, v) = ((a + 1) % 3, (a + 2) % 3);
        let plane = self.half[a] * sign(face);
        let inside = |p: Point| (p[a] - plane) * sign(face) < 0.;
        let mut edges = Vec::new();
        let mut xs = vec![-self.half[u], self.half[u]];
        for t in &mesh.triangles {
            let tri = t.map(|i| points[i as usize]);
            let mut ends = [[0.; 2]; 2];
            let mut hits = 0;
            for i in 0..3 {
                let (p, q) = (tri[i], tri[(i + 1) % 3]);
                if inside(p) != inside(q) {
                    let cut = crossing(p, q, a, plane);
                    ends[usize::from(inside(p))] = [cut[u], cut[v]];
                    hits += 1;
                }
            }
            if hits != 2 || ends[0][0] == ends[1][0] {
                continue;
            }
            let winding = if ends[0][0] < ends[1][0] {
                1
            } else {
                ends.swap(0, 1);
                -1
            };
            let [lo, hi] = ends;
            if lo[0] >= self.half[u] || hi[0] <= -self.half[u] {
                continue;
            }
            ensure(
                edges.len() < MAX_SECTION_SEGMENTS,
                "Section box segment limit exceeded",
            )?;
            edges.push(Edge { lo, hi, winding });
            xs.extend([lo[0].max(-self.half[u]), hi[0].min(self.half[u])]);
        }
        // Split at crossings as well as endpoints. Different extrusions
        // of a single insert can overlap or meet along a shared edge.
        for (i, &e) in edges.iter().enumerate() {
            budget.charge(i)?;
            for &f in &edges[..i] {
                let x0 = e.lo[0].max(f.lo[0]).max(-self.half[u]);
                let x1 = e.hi[0].min(f.hi[0]).min(self.half[u]);
                if x0 >= x1 {
                    continue;
                }
                let (l, r) = (e.y(x0) - f.y(x0), e.y(x1) - f.y(x1));
                if l * r < 0. {
                    ensure(
                        xs.len() < MAX_SECTION_SEGMENTS * 4,
                        "Section box intersection limit exceeded",
                    )?;
                    xs.push(x0 + (x1 - x0) * l / (l - r));
                }
            }
        }
        xs.sort_unstable_by(f64::total_cmp);
        xs.dedup_by(|a, b| (*a - *b).abs() < EPS);
        let mut active = Vec::new();
        for pair in xs.windows(2) {
            let (l, r) = (pair[0], pair[1]);
            let mid = (l + r) / 2.;
            budget.charge(edges.len())?;
            active.clear();
            active.extend(
                edges
                    .iter()
                    .copied()
                    .filter(|e| e.lo[0] <= mid && mid < e.hi[0]),
            );
            active.sort_unstable_by(|a, b| a.y(mid).total_cmp(&b.y(mid)));
            let mut winding = 0;
            for (i, &bottom) in active.iter().enumerate() {
                winding += bottom.winding;
                if winding == 0 {
                    continue;
                }
                let Some(&top) = active.get(i + 1) else { break };
                if top.y(mid) - bottom.y(mid) < EPS {
                    continue;
                }
                let pt = |x: f64, e: Edge| {
                    let mut p = [0.; 3];
                    p[a] = plane;
                    p[u] = x;
                    p[v] = e.y(x);
                    p
                };
                let quad = [pt(l, bottom), pt(r, bottom), pt(r, top), pt(l, top)];
                for mut triangle in [[quad[0], quad[1], quad[2]], [quad[0], quad[2], quad[3]]] {
                    if sign(face) < 0. {
                        triangle.swap(1, 2);
                    }
                    self.polygon(out, triangle, SurfaceIdentity::default())?;
                }
            }
            ensure(winding == 0, "Inconsistent section box contour")?;
        }
        Ok(())
    }
}
