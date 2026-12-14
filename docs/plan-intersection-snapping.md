# Finite line and arc intersection snapping

The [circular wall update](plan-snap-controls.md) extends the same local search
and pair identities to finite line–arc and arc–arc intersections. The 256
nearby features share one budget across both kinds.

## Initial line implementation (2026-09-12)

Shared host snap queries support intersections of the finite
semantic segments supplied to the plan drawing. The bundled wall pointer tools
enable this query kind and display the Intersection marker. This is not an
alignment constraint, wall join, infinite-axis intersection or plugin wire API.

Both `(entity UUID, feature key)` references are retained, canonically ordered
for input-order-independent tie breaking. Endpoints outrank intersections
unless a one-pick override is active. Screen distance and semantic
keys break ties within a kind. Query settings, excluded entity, document/view
context and camera remain part of result validity. Excluding an edited entity
also excludes intersections involving it; crop boundaries never invent features.

## Numerical and resource policy

Intersection uses normalized directions and local differences, not squared
world coordinates. Parallel/collinear segments have no unique intersection.
Pairs with absolute unit-direction determinant at most `1e-12` are considered
ill-conditioned and omitted. Parameters must lie on both finite segments;
screen acquisition tolerance does not extend them. Finite-value failures reject
the query. Existing scene maximum is 10,000 segments.

A query checks at most 256 nearby lines and arcs (32,640 pairs) within the
pointer's acquisition radius. Exceeding that limit returns a zoom-in diagnostic.
Disabling intersections bypasses this search. Spatial indexing and sustained
dense-model timing qualification remain open.

Follow-up: [plan snap controls](plan-snap-controls.md) now expose the enable
switches in the desktop toolbar, including disabling intersections. Broader
priority customization and performance qualification remain open.

[Exact-input precedence](exact-input-snap-precedence.md) now bypasses acquisition
when an anchored gesture has a complete exact destination. The local segment
limit still applies whenever the draft requires pointer snapping.

## Evidence

- Renderer tests cover crossing lines, canonical pair identity, input ordering,
  crop exclusion, excluded editing targets, collinear/parallel/disjoint and
  near-parallel pairs, translated diagonal crossings at a million-metre origin,
  and explicit dense-query failure.
- Desktop egui input test `pointer_wall_acquires_semantic_intersection_of_two_walls`
  creates two crossing walls, clicks off their intersection to acquire it, then
  creates a third wall from that exact point and undoes it as one transaction.
- Full offline all-feature workspace tests, strict all-target/all-feature Clippy,
  formatting and default workspace build pass.

- `crates/os-render/tests/snapping/arcs.rs` covers both possible crossings,
  finite limits, tangency, exclusion, crop handling and the shared search bound.
- `crates/os-ui/src/plan_workspace/arc_snap_tests.rs` commits endpoint grip
  edits to line–arc and arc–arc intersections at both desktop DPI profiles.

Native-window inspection, other curve types, infinite intersections, independent
plugin contributions and adjustable priority remain open.
