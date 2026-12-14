# D: two-point native wall gestures

[Next wall point](plan-snap-controls.md) lets a wall draft acquire a specific
target for one pick. After the first point, **ST** and **SP** use it as the
anchor. The existing exact length and angle controls still take precedence.

The active plan now offers **Draw wall in plan**. It snapshots Properties wall
defaults (including height/thickness), uses the plan's associated level, and waits
for start/end clicks. The canvas shows a transient axis preview and semantic
snap markers. Dragging a selected endpoint resizes the wall. Dragging the
canvas pans and scrolling zooms.

Optional **Length (m)** and **Angle (deg)** constrain the endpoint. Angle is
counterclockwise from the persisted view-plane +X axis. Blank fields use the
pointer/snapped geometry. Exact input takes precedence and is labeled as exact,
not falsely labeled as the overridden snap. Invalid text stays in the gesture
without a commit. This is an axis preview, not a full material/layer wall preview.

The second click prevalidates parameters and prism geometry, then routes creation
through the existing trusted bundled Wall command. One gesture creates one normal
history entry and regenerates the wall in plan and 3D. Previews and the first click
do not alter model/history/dirty state. Gestures bind document session/revision,
view/settings and provider activation; stale/replayed commits fail. Escape,
Cancel wall, selection/level/view changes and opening settings cancel. Model edits
and Undo invalidate the baseline; navigation retains the model-space start point.

## Evidence and limits

- `os-ui/tests/plan_gesture.rs`: independent exact length/angle expectation,
  read-only previews, one commit/Undo/Redo, replay rejection, invalid numeric
  input, inactive view and intervening model changes.
- Real egui frame/input test: draw one wall, acquire its endpoint from a nearby
  second start click, draw a second wall with exactly the shared endpoint, verify
  both 3D meshes, Undo only the second wall, then Escape another draft unchanged.
- Full locked/offline all-feature workspace suite: 197 tests including the
  doctest. Strict Clippy, formatting and default build pass. The subsequent
  [native pointer checkpoint](native-pointer-walls.md) verifies two snapped exact
  walls in split view, cancellation, save/reopen and selection on Windows.

The initial pointer route requires the bundled Wall provider. It does not invoke
Wasm synchronously or claim independent API-2 pointer-tool acceptance. The external
Wall numeric workflow remains unchanged. No format/API versions, dependencies or
unsafe-code policies changed.

Later [wall edits](plan-wall-edit-gestures.md) and [snap controls](plan-snap-controls.md)
cover move, resize, offsets and temporary overrides. Broader native acceptance,
constraint tools and independent plugin plan tools remain open.
