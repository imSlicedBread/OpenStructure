//! View-only, oriented clipping of committed meshes. Source geometry, entity
//! identities and the analytic plan/section pipelines stay independent.
use super::{Camera, Id, Mesh, Scene, Triangle, Vec3, project_scene};
use os_core::{Result, ensure};
use os_geometry::SurfaceIdentity;

mod caps;

type Point = [f64; 3];
const MAX_TRIANGLES: usize = 500_000;
const EPS: f64 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SectionBox {
    center: Vec3,
    size: Point,
    yaw: f64,
    sin: f64,
    cos: f64,
}

impl SectionBox {
    /// Dimensions in metres. Rotation is counterclockwise about world Z.
    pub fn new(center: Vec3, size: Point, yaw: f64) -> Result<Self> {
        ensure(
            center.is_finite()
                && yaw.is_finite()
                && [center.x, center.y, center.z]
                    .iter()
                    .all(|v| v.abs() <= 1e6)
                && size.iter().all(|v| (0.001..=4e6).contains(v)),
            "Use finite section box dimensions of at least 1 mm within the model limits",
        )?;
        let (sin, cos) = yaw.sin_cos();
        Ok(Self {
            center,
            size,
            yaw,
            sin,
            cos,
        })
    }

    pub fn around<'a>(
        meshes: impl IntoIterator<Item = &'a Mesh>,
        yaw: f64,
        margin: f64,
    ) -> Result<Self> {
        ensure(margin.is_finite() && margin >= 0., "Invalid section margin")?;
        let frame = Self::new(Vec3::default(), [1.; 3], yaw)?;
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for p in meshes.into_iter().flat_map(|m| m.vertices.iter()) {
            ensure(p.is_finite(), "Invalid 3D bounds")?;
            let q = frame.local(*p);
            for a in 0..3 {
                lo[a] = lo[a].min(q[a]);
                hi[a] = hi[a].max(q[a]);
            }
        }
        ensure(lo[0].is_finite(), "No 3D geometry to frame")?;
        let mid = std::array::from_fn(|i| (lo[i] + hi[i]) / 2.);
        Self::new(
            frame.world(mid),
            std::array::from_fn(|i| (hi[i] - lo[i] + 2. * margin).max(0.001)),
            yaw,
        )
    }

    pub fn center(self) -> Vec3 {
        self.center
    }
    pub fn size(self) -> Point {
        self.size
    }
    pub fn yaw(self) -> f64 {
        self.yaw
    }
    pub fn world(self, [x, y, z]: Point) -> Vec3 {
        Vec3::new(
            self.center.x + x * self.cos - y * self.sin,
            self.center.y + x * self.sin + y * self.cos,
            self.center.z + z,
        )
    }
    fn local(self, p: Vec3) -> Point {
        let (x, y) = (p.x - self.center.x, p.y - self.center.y);
        [
            x * self.cos + y * self.sin,
            -x * self.sin + y * self.cos,
            p.z - self.center.z,
        ]
    }

    /// Faces are -X, +X, -Y, +Y, -Z, +Z in the box frame. Positive
    /// offsets expand the volume with the opposite face held fixed.
    pub fn offset(self, face: usize, outward: f64) -> Result<Self> {
        ensure(face < 6 && outward.is_finite(), "Invalid section face")?;
        let mut size = self.size;
        size[face / 2] += outward;
        let mut delta = [0.; 3];
        delta[face / 2] = sign(face) * outward / 2.;
        Self::new(self.world(delta), size, self.yaw)
    }

    pub fn corners(self) -> [Vec3; 8] {
        std::array::from_fn(|i| {
            self.world(std::array::from_fn(|a| {
                self.size[a] * if i & (1 << a) == 0 { -0.5 } else { 0.5 }
            }))
        })
    }

    // Fit the actual oriented silhouette and leave space for the grips.
    pub fn fit(self, camera: &mut Camera, width: f32, height: f32) {
        camera.target = self.center;
        camera.pixels_per_metre = 1.;
        let mut radius = [0.0001_f32; 2];
        for p in self.corners() {
            let q = camera.project(p, 0., 0.);
            radius[0] = radius[0].max(q.x.abs());
            radius[1] = radius[1].max(q.y.abs());
        }
        let extent = |v: f32| (v / 2. - 34.).max(v * 0.25);
        camera.pixels_per_metre =
            f64::from((extent(width) / radius[0]).min(extent(height) / radius[1]))
                .clamp(0.001, 10000.);
    }
}

fn sign(face: usize) -> f64 {
    if face & 1 == 0 { -1. } else { 1. }
}

/// A clipped display list can be projected again after orbit or zoom.
#[derive(Default)]
pub struct SectionScene {
    faces: Scene,
    caps: Scene,
    open: usize,
}

impl SectionScene {
    pub fn clip<'a>(
        bounds: SectionBox,
        meshes: impl IntoIterator<Item = (&'a Id, &'a Mesh)>,
    ) -> Result<Self> {
        let mut out = Self::default();
        let mut budget = MAX_TRIANGLES;
        let mut work = caps::Budget::default();
        for (&id, mesh) in meshes {
            ensure(
                mesh.triangles.len() <= MAX_TRIANGLES && mesh.vertices.len() <= MAX_TRIANGLES * 3,
                "Section mesh input limit exceeded",
            )?;
            let mut local = Vec::with_capacity(mesh.vertices.len());
            let mut low = [f64::INFINITY; 3];
            let mut high = [f64::NEG_INFINITY; 3];
            let half = bounds.size.map(|n| n / 2.);
            for &p in &mesh.vertices {
                ensure(p.is_finite(), "Invalid vertex in section box")?;
                let mut v = bounds.local(p);
                for i in 0..3 {
                    if (v[i].abs() - half[i]).abs() < EPS {
                        v[i] = v[i].signum() * half[i];
                    }
                    low[i] = low[i].min(v[i]);
                    high[i] = high[i].max(v[i]);
                }
                local.push(v);
            }
            if (0..3).any(|a| low[a] > half[a] || high[a] < -half[a]) {
                continue;
            }
            if (0..3).all(|a| low[a] >= -half[a] && high[a] <= half[a]) {
                ensure(
                    budget >= mesh.triangles.len(),
                    "Section box triangle limit exceeded",
                )?;
                budget -= mesh.triangles.len();
                out.faces.insert(id, mesh.clone());
                continue;
            }
            if (0..3).any(|a| low[a] < high[a] && (low[a] >= half[a] || high[a] <= -half[a])) {
                continue;
            }
            let mut clip = Clip {
                bounds,
                half,
                budget: &mut budget,
            };
            let closed = caps::closed(mesh)?;
            let mut faces = Mesh::default();
            for (index, t) in mesh.triangles.iter().enumerate() {
                let [Some(a), Some(b), Some(c)] = t.map(|i| local.get(i as usize).copied()) else {
                    return Err(os_core::Error::Invalid(
                        "Invalid triangle in section box".into(),
                    ));
                };
                // An exterior cell can end exactly on the clipping plane
                // while another cell of this mesh crosses it. Keep only
                // coincident faces whose material is on the retained side.
                if closed
                    && (0..3).any(|i| {
                        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
                        a[i].abs() == half[i]
                            && b[i] == a[i]
                            && c[i] == a[i]
                            && a[i]
                                * ((b[j] - a[j]) * (c[k] - a[k]) - (b[k] - a[k]) * (c[j] - a[j]))
                                < 0.
                    })
                {
                    continue;
                }
                let surface = mesh.surfaces.get(index).copied().unwrap_or_default();
                clip.polygon(&mut faces, [a, b, c], surface)?;
            }
            let mut caps = Mesh::default();
            if closed {
                for face in 0..6 {
                    let a = face / 2;
                    if (sign(face) < 0. && low[a] < -half[a])
                        || (sign(face) > 0. && high[a] > half[a])
                    {
                        clip.cap(&mut caps, &local, mesh, face, &mut work)?;
                    }
                }
            } else if !faces.triangles.is_empty() {
                out.open += 1;
            }
            if !faces.triangles.is_empty() {
                out.faces.insert(id, faces);
            }
            if !caps.triangles.is_empty() {
                out.caps.insert(id, caps);
            }
        }
        Ok(out)
    }

    /// Open surfaces are clipped without synthesizing interior material.
    pub fn open_surfaces(&self) -> usize {
        self.open
    }
    pub fn project(&self, camera: &Camera, width: f32, height: f32) -> Vec<Triangle> {
        let mut triangles = project_scene(&self.faces, camera, width, height);
        let cut = project_scene(&self.caps, camera, width, height);
        triangles.extend(cut.into_iter().map(|mut t| {
            t.shade *= 0.68;
            t
        }));
        triangles
    }
}

struct Clip<'a> {
    bounds: SectionBox,
    half: Point,
    budget: &'a mut usize,
}

// Always interpolate in the same order across a shared triangle edge.
fn crossing(mut p: Point, mut q: Point, a: usize, plane: f64) -> Point {
    if p[a] > q[a] {
        std::mem::swap(&mut p, &mut q)
    }
    if plane == p[a] {
        return p;
    }
    if plane == q[a] {
        return q;
    }
    let t = (plane - p[a]) / (q[a] - p[a]);
    let mut r = std::array::from_fn(|i| p[i] + t * (q[i] - p[i]));
    r[a] = plane;
    r
}

impl Clip<'_> {
    /// Sutherland-Hodgman clipping. A clipped triangle has at most nine
    /// corners. Strict crossings avoid duplicating points on the plane.
    fn polygon(
        &mut self,
        out: &mut Mesh,
        points: [Point; 3],
        surface: SurfaceIdentity,
    ) -> Result<()> {
        let mut poly = [[0.; 3]; 10];
        let mut tmp = poly;
        poly[..3].copy_from_slice(&points);
        let mut n = 3;
        for face in 0..6 {
            let a = face / 2;
            let s = sign(face);
            let plane = s * self.half[a];
            let mut len = 0;
            let mut prev = poly[n - 1];
            let dist = |v: Point| s * (v[a] - plane);
            for &p in &poly[..n] {
                let (d, e) = (dist(prev), dist(p));
                if (d < 0. && e > 0.) || (d > 0. && e < 0.) {
                    tmp[len] = crossing(prev, p, a, plane);
                    len += 1;
                }
                if e <= 0. {
                    tmp[len] = p;
                    len += 1;
                }
                prev = p;
            }
            if len < 3 {
                return Ok(());
            }
            std::mem::swap(&mut poly, &mut tmp);
            n = len;
        }
        for i in 1..n - 1 {
            let tri = [poly[0], poly[i], poly[i + 1]];
            let [a, b, c] = tri;
            if (0..3).all(|j| {
                let k = (j + 1) % 3;
                (b[j] - a[j]) * (c[k] - a[k]) == (b[k] - a[k]) * (c[j] - a[j])
            }) {
                continue;
            }
            ensure(*self.budget > 0, "Section box triangle limit exceeded")?;
            *self.budget -= 1;
            let base = out.vertices.len() as u32;
            out.vertices.extend(tri.map(|p| self.bounds.world(p)));
            out.triangles.push([base, base + 1, base + 2]);
            out.surfaces.push(surface);
        }
        Ok(())
    }
}
