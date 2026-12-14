# Wall move and endpoint resize checkpoint

## Choose plan units

On the plan toolbar, open **Units** beside **Split 2D / 3D**. Select a
format to preview it across views of the current project. A preview leaves
the document, zoom, undo history and sheet output alone.

| Setting | How a 2 m wall appears |
| --- | --- |
| Metres | `2.000 m` |
| Millimetres | `2000 mm` |
| Decimal feet | `6.562 ft` |
| Feet and inches (1/16) | `6'-6 3/4"` |

The rounding applies to labels only. Plan dimensions, live wall lengths,
rectangular spans, offsets, opening placement and temporary spacing use
the chosen units. Room area readouts use square metres or square feet.
Read-only dimensions in Properties follow the setting. Editable fields
retain their labelled units. A selection remains clickable across the
width of its dimension label.

## Save project units

Reopen **Units** after choosing a format. **Use for project** makes it the
project default and updates linear and arc length dimensions on sheets
and in PDF output. Save the project to keep this preference. One undo
restores the previous format. Geometry and numeric coordinates stay in
metres. Older projects without a stored preference open in metres.

To discard a temporary preview, choose **Units → Restore project units**.
Opening another project also resets the preview. With an annotation crop,
the plan uses the preview format while sheet labels use the project format.
The crop still clips individual characters. Opening tags,
[door/window schedules](native-hosted-openings.md#door-and-window-schedule-units),
[Room Finish schedules and room areas on sheets](native-rooms.md#room-measurement-units)
use the saved project format. Angular dimensions, schedule CSV and IFC
units keep their existing formats.

## Enter feet and inches

Plain lengths use metres in every display mode. To enter decimal or
fractional imperial values, include a unit on each imperial length.

| Input | Interpreted length |
| --- | --- |
| `3.5 ft` | 1.0668 m |
| `32 in` | 0.8128 m |
| `2'-8 1/2"` or `2 ft 8 1/2 in` | 0.8255 m |
| `-1' 6"` | −0.4572 m |

Use one leading sign for the whole distance. For compound measurements,
use whole feet and fewer than 12 inches. Fractions need a numerator smaller
than the denominator. Enter `1/2"` for half an inch. A bare `1/2` is ambiguous
and rejected. Use a comma between X and Y if either value includes units.
For example, `8'-2 1/2", 0` in **ΔXY** moves 2.5019 m along plan X.

This works for wall points, lengths and offsets, split stations, fillet
radii, wall dimensions in Properties and [opening measurements](native-hosted-openings.md#enter-opening-dimensions).
Click a draggable dimension to type. Press **Enter** to apply it to the
draft or **Escape** to abandon the text. Angles retain their labelled units.

## Draw a wall chain

Choose **Draw wall in plan → Chain** with the bundled Wall provider. Click
the start and the end of the first wall. The pointer follows the nearer
plan axis. Each subsequent wall turns 90° from the previous one. These
axes rotate with the floor plan. With endpoint snapping on, **Align to start**
shows where to turn to return to the first corner.

- **Undo side** removes the last accepted wall from the preview.
- **Finish chain** commits the accepted walls. If the final point is the
  first corner, it joins those ends too.
- **Close chain** adds a final perpendicular wall back to the start and
  commits. If the points do not line up, adjust the draft with **Undo side**.
- **Escape** drops the entire draft. A completed chain takes one undo step.

For a six-wall L-shaped enclosure, pick the first corner and choose
**X,Y → ΔXY**. Enter each pair in metres and press **Enter** after each one.
Use `6,0`, `0,2`, `-2,0`, `0,3`, then `-4,0`. Choose **Close chain**.
With room bounding on, this encloses 24 m² between wall axes in an empty plan.

A chain accepts up to 256 straight walls. Each side must exceed the wall
thickness. The chain cannot cross itself. Exact input must lie on the
allowed axis. All accepted sides stay in the plan preview until commit.
The resulting individual walls support hosted doors and windows.

## Draw a wall rectangle

In a floor plan, choose **Draw wall in plan → Rectangle** with the bundled
Wall provider. Pick two opposite corners. The preview shows the spans
between wall axes along the current plan axes, including in a rotated plan.
For a 4 m by 3 m perimeter, pick the first corner, choose **X,Y → ΔXY**,
enter `4, 3` and press **Enter**. Negative offsets draw in the other direction.

Both spans must exceed the wall thickness. Retry a narrow second pick or
press **Escape** to discard the preview. Corner conflicts and coordinates
that cannot preserve perpendicular joins prevent the whole edit.

A successful pick selects four straight walls with four corner joins.
They share the current wall settings, including room bounding. Undo removes
the perimeter in one step. The walls can host doors and windows individually.
With room bounding enabled, place a room inside to use the enclosure.
Drawing the perimeter alone creates no room record. The rectangle option
is specific to bundled straight wall creation.

## Enter exact wall coordinates

Start **Wall**, **Arc wall**, **Move wall**, **Resize start** or **Resize end**
in a floor plan. Choose **X,Y** in the wall toolbar. Enter a pair of signed
metre values such as `2.5, -1` or `2.5 -1`. Use a decimal point. Press
**Enter** or choose **Set point** for an intermediate pick and **Apply XY**
for the final point. The field takes focus again for the next point.

- **Plan XY** measures from the plan origin along its rotated axes.
- **World XY** uses absolute model coordinates. The picked world endpoint
  is retained directly, including in plans with a rotated basis.
- **ΔXY** becomes available after the first pick. Enter a displacement on
  the plan axes from the previous point. For a resize, the opposite endpoint
  is the base. For a three-point arc the final offset starts at the point
  on the curve.

For example, snap the first point to a wall end, choose **X,Y → ΔXY**,
enter `0, 3` and press **Enter** to draw three metres along plan Y. To move
a wall by a known displacement, pick a base, then enter the offset with
**ΔXY**. For a fully typed move you can enter `0, 0` as the plan base.

The plan previews the typed point while the pointer is over the toolbar.
A canvas click accepts the typed point even over a snap target. Incomplete
or invalid pairs cannot fall back to a pointer pick. Toggle **X,Y** off to
resume picking. Turning it on clears length and angle overrides. Escape or
**Cancel wall** discards the gesture. The model and 3D view change on commit.

Use the toolbar resize tools for numeric endpoint placement. Direct handle
drags retain their pointer workflow. Trim and offset use their own reference
and distance controls. Installed Wall providers retain their bounded worker
route for supported straight edits. Three-point arcs require the native provider.

For [wall assemblies](native-wall-set-copy.md#exact-points-for-wall-assemblies),
the same field supports linear moves, copies, repeat spacing and radial pivots.

## Pinned endpoints

Choose **Pin** in Properties. The wall's endpoint handles disappear. A press at
the former handle cannot start a resize. **Unpin** restores the handles.
A [pinned door or window](native-position-pins.md) can independently prevent
an edit that would move its jambs.

## Check a hosted wall in isolation

Open the [Courtyard studios inspection](native-3d-visibility.md) for D03.
Choose **Show host walls**, then **Fit plan**. Pick the horizontal foyer
partition on the plan. Drag its right endpoint a short distance beyond
the outer wall. The right pane should keep showing the committed wall
until release. Undo once to restore the partition. Reset the 3D pane
separately. See the [recorded result](native-wall-edits.md#foyer-partition-in-split-view).

## Opening alignment

In a floor plan, select a door or window and choose **Architecture → Align
opening**. Choose the moving jamb or center, then select an opening feature,
grid, wall centerline or wall face in the **To** menu. Select **Lock alignment**
to keep the relationship. Toolbar clicks leave the tool active. A canvas
press owns the pointer until release or cancellation.

When another level has a floor plan, use **From active plan** to choose
a [reference floor](native-hosted-openings.md#align-across-floors). The
native drawing worker prepares the overlay while keeping the active
drawing and camera in place. Picks use the selected floor's visible symbols
and wall outlines within both crops. A canceled request cannot replace the
active drawing or a newer reference. Changing the plan, document or provider
during a claimed press cancels the draft.

Moving a reference previews its affected openings and visible wall cuts.
Wall endpoint edits check linked openings on other hosts and draw affected
symbols using the active view's phase and visibility. The scene updates
after commit. An incompatible host angle, invalid sweep or aperture
collision cancels the edit. See [lock behavior and test coverage](native-hosted-openings.md#align-jambs-centers-and-datums-schema-118).

**Align opening** also accepts a circular reference wall. Hover over any
visible part of the wall to preview its selected axis or outer face.
The guide follows the curve through the plan crop. The underlying crossing
uses both finite paths. A second crossing remains ambiguous even when
cropped out. Mirroring the reference preserves the physical face in the
same transaction. See [curved references](native-hosted-openings.md#align-to-a-curved-wall).

## Circular reference geometry

In **Snaps**, centers, tangents and quadrants are independent switches.
A straight wall grip uses its fixed endpoint as the anchor. **ST** while
dragging requests the tangent for this release. **SS** restores the usual
priority. The grip can also acquire both finite intersections of two
circular axes or a straight and a circular axis. Each accepted edit uses the
existing wall transaction. See [snap controls](plan-snap-controls.md) for
keyboard scope, missed picks and geometry limits.

Implemented 2026-09-12. This extends the bundled-provider two-point wall tool;
it does not complete milestone D or the production editing capability group.

Select a visible native wall in a floor plan, then choose **Move wall**,
**Resize start** or **Resize end**. Move takes a base-point click followed by a
destination click. Resize takes one destination click and preserves the opposite
endpoint exactly. Distance/length is in metres; angle is in degrees relative to
the active plan basis. Escape or Cancel wall discards the draft.

Exact length, angle and offset inputs stay with their labels at the start of
the wall toolbar. A fully specified edit bypasses snap acquisition. The plan
shows the exact preview even when nearby intersections exceed the snap budget.

Previews are transient plan axes, not committed walls or live 3D solids. The
original wall remains until a valid click-tool commit or endpoint-drag release. Snapping excludes the edited wall
after choosing the move base, and throughout resize. The exclusion is part of
the snap query identity, so a result cannot be reused under another exclusion.

Click tools and endpoint handles use the existing provider-routing entry points:
the bundled Wall provider's EditWall request or the installed Wall command worker.
UUID, header, level, material, height and thickness are retained. Move rotates
the displacement without a large-origin roundtrip; it does not assign the wall
to the current plan's level. Each non-noop commit is one transaction/history
entry and regenerates shared geometry. Raw zero-displacement move is a noop.
Document, view, provider activation and session changes invalidate drafts.
Hidden/out-of-crop targets and invalid or collapsing endpoints are rejected.

## Verification

- `os-ui/tests/plan_gesture.rs`: exact move/resize, preserved identity/properties,
  fixed endpoints, rotated large-coordinate plans, level preservation,
  non-mutating previews, single history steps, undo/redo, save/open, invalid and
  stale drafts, hidden targets and noop history.
- `os-render/tests/snapping.rs`: excluded targets are not acquired; changing
  exclusion invalidates a previous snap result.
- `os-ui` desktop input test `pointer_wall_edits_preserve_identity_preview_and_undo`:
  actual egui pointer/button events create and select a wall, move it, resize its
  end, undo/redo each edit and cancel another move. Runs at 1280×800/100% and
  1000×650/150%, with preview/model and shared-scene assertions.
- Full all-feature offline workspace tests passed; strict all-target/all-feature
  Clippy, formatting and default workspace build passed.

[Native edit inspection](native-wall-edits.md) now covers move, exact resize-end,
undo/redo, resize-start cancellation, split updates and save/reopen. It also
records the original untitled quick-Save path defect (subsequently corrected).
General copy, multi-entity transforms, constraints, group editing,
general-entity gestures and independent callable plugin plan gestures remain
unimplemented. Plan-only
Shift-drag window/crossing selection is covered by [the linked workspace evidence](native-plan-workspace.md).
No dependency, API or file-format version changed in this checkpoint.

## Endpoint handle slice — 2026-09-20 automated evidence

Selected native straight walls expose start/end circles only when the wall is in
the checked visible drawing and that endpoint is inside both crop and canvas.
The gesture controls share the plan toolbar's wrapping layout to keep the
canvas in place during endpoint drags on compact displays.
Circle radius is 6.0 logical points; hit testing uses a 10.0 logical-point
Euclidean radius, choosing the nearest endpoint and then start on a tie.

A primary handle press starts the existing `begin_plan_wall_edit` route. Dragging
shares `WallGesture` snapping, source exclusion, exact input, validation and stale
checks. Only transient accent previews change during the drag. A moved, valid release
inside the canvas calls `commit_plan_wall`; the opposite endpoint, identity and
wall properties are preserved. Installed submission ends the local drag and the
existing worker lifecycle owns completion/cancellation; handles never invoke the
bundled provider directly.

Input precedence is Escape/stale cancellation, active endpoint drag, new handle
press, existing click wall gesture, pan, then selection. Clicks without movement
(including stationary long presses), invalid drafts and releases outside cancel.
One cancellation helper clears the endpoint draft and wall gesture. A claimed
press stays reserved until button-up after cancellation so it cannot become a
pan or selection. Ordinary body/empty-canvas drags still pan; body clicks select.

`crates/os-ui/src/plan_workspace/endpoint_tests.rs` feeds real egui events through
the desktop frame at 1280×800/1.0 and 1000×650/1.5. Assertions cover rendered
circle shapes; exact Euclidean hit boundaries and nearest/start ties; selected,
visible, cropped, off-canvas and checked-drawing eligibility; both endpoint
previews/commits; unchanged model/history/scene during preview; preserved header,
name, material, level, height, thickness and fixed endpoint; single-step undo/redo;
snap and exact-input precedence; click/outside/invalid/Escape, revision/settings,
view, selection, provider and session cancellation; cleared interaction state;
and body/empty-canvas pan precedence.

The installed endpoint test was explicitly run against the existing unchanged
`outputs/rust-wall-install` guest. Both endpoints and profiles passed preview,
pending submission without immediate model mutation, worker completion, preserved
properties, undo/redo and pending Escape cancellation.

Validation commands (from the project root):

```powershell
cargo test -p os-ui --all-features --locked --offline --target-dir work/endpoint-handles-astra
$env:OPENSTRUCTURE_WALL_TEST_PLUGIN = Join-Path (Get-Location) 'outputs/rust-wall-install'
cargo test -p os-ui --all-features --locked --offline --target-dir work/endpoint-handles-astra --lib -- --ignored --nocapture
```

The first command passes 86 tests; two installed-guest tests are ignored by
default. The second explicitly passes both installed tests (the new endpoint
test and the existing click-tool regression), so default skips are not counted
as evidence. egui input/response/options APIs were
checked against the pinned 0.33.3 local crate source. No endpoint-handle native
manual inspection was performed. This bounded slice does not complete D or
general graphical editing, and changes no schema or protocol.

The schema 89 desktop snapshot passed
`endpoint_installed_drag_submits_and_worker_owns_completion` against the
independent installed Wall guest. This exercises submission and completion
through the bounded worker.

The schema 90 desktop executable passed the 11 selected endpoint tests,
including logical-pixel hit testing, viewport and pan precedence, cancellation,
physical-phase replacement fit checks, and installed-worker completion.

The schema 91 desktop suite passed 786 tests with eight opt-in tests skipped.
Three installed Wall checks were run explicitly and passed, covering endpoint
drag completion, atomic alignment, and phased door/window aperture and panel
parity. The endpoint and hosted opening checks use the two desktop profiles
listed above.

## Hosted door/window endpoint preview — 2026-10-06

Start/end handle and toolbar resizes now build a disposable candidate when the
host has doors or windows. A door or window with **Keep centered** follows the
new midpoint during preview and commit. Other openings retain their original
host-relative offsets. Candidate opening symbols are overlaid in the plan during drag. Before preview or commit, the
whole candidate model, wall cut mesh and every hosted component mesh are
validated, including openings hidden in the current plan. A host-fit,
overlap, geometry or clearance-lock conflict marks the preview invalid and
rejects the release atomically. The live model, history and 3D scene remain
unchanged until commit; the shared regeneration path updates split 2D/3D after
commit. Installed Wall edits still use the bounded worker and receive the same
opening preflight; no provider is bypassed.

`endpoint_resize_previews_and_commits_hosted_doors_and_windows` covers typed
and legacy doors/windows, both endpoint modes and both DPI profiles, preview
immutability, one-step history, and undo/redo scene restoration. Separate
regressions verify that category- or phase-hidden symbols stay hidden while
those openings still participate in fit validation.
`endpoint_resize_rejects_fit_and_clearance_conflicts_for_hosted_openings`
covers clearance locks and hidden opening fit failure without mutation.
`equal_clearance_endpoint_preview_and_commit_follow_the_host_in_split_view`
checks the centered opening, both grips and split-view scene restoration.
`equal_gaps_wall_drag_resolves_all_openings_and_rejects_insufficient_length`
checks a pair of openings, the changed wall cut and both meshes. If the
new wall cannot accommodate all gaps, the entire resize is discarded.
`endpoint_installed_drag_submits_and_worker_owns_completion` exercises
**Keep centered** with the installed independent Wall guest. It verifies
both endpoint modes, deferred worker commit, cancellation, and history at
both display scales.
This remains native straight-wall endpoint editing: no automatic constraint
settlement or annotation/join repair is added, and native-window visual
qualification remains open.

## Native wall rotate/mirror — 2026-09-27 automated evidence

The **Snaps → Wall transforms** controls rotate or mirror exactly one selected,
visible native straight wall. Rotate uses the wall midpoint as its pivot and
accepts either pointer direction or an exact angle in degrees. Mirror uses two
plan clicks to define the reflection axis. The disposable candidate includes
hosted door/window geometry; preview remains transient and does not mutate the
model, history, or 3D scene. A valid release commits one transaction and
regenerates shared plan/3D geometry. Wall and hosted-opening identities,
wall metadata, opening dimensions/host offsets, and window placement remain
stable. Mirroring also flips typed wall-layer side and swaps hosted door swing
handedness.

Escape, pointer loss, changed document/session/revision, selection, view,
drawing, provider signature, or pending provider work cancels the draft. The
installed Wall provider uses the existing bounded worker command path for
single-wall rotations and compatible mirrors. Mirrors needing companion door
swing or typed-layer-side edits are rejected for that provider because its
command contract cannot express the atomic batch. Joined walls, walls with
attached dimensions/opening tags, and mirrors of off-center typed window panes
are also rejected; no annotation relocation or join-graph policy is introduced.

`crates/os-ui/src/plan_workspace/transforms.rs` and
`crates/os-ui/src/plan_workspace/endpoint_tests.rs` cover pointer and exact
rotation, horizontal/vertical/diagonal mirror math, rotated plan basis at large
coordinates, hosted door/window and typed-layer preservation, preview
non-mutation, commit/undo/redo, stale and Escape cancellation, unsupported
geometry, menu/canvas precedence, and split 2D/3D regeneration at
1280×800/1.0 and 1000×650/1.5. The focused command
`cargo test -p os-ui --all-features wall_ -- --nocapture` passed 32 unit tests
plus its matching filtered integration tests. This is headless egui evidence;
native visual acceptance has not been performed. It is a single-wall editing
slice, not Revit parity or completion of milestone D.

## Native wall trim/extend — 2026-09-27 automated evidence

Select a visible native straight wall and choose **Trim/Extend start** or
**Trim/Extend end** in the wall toolbar, then click a visible straight boundary
wall on the same level. The edited endpoint is placed at the exact intersection
of the source wall axis and the finite boundary-wall axis. The opposite source
endpoint remains fixed; a result that reverses/collapses the wall, misses the
boundary segment, is parallel, falls outside the crop, or fails hosted-opening
validation does not commit. Joined source walls are rejected rather than
silently invalidating their explicit topology.

Preview changes only the highlighted wall axis. A moving start updates every
hosted opening offset by the signed along-wall displacement, keeping each
door/window at its existing world location; end edits leave offsets unchanged.
The complete `UpdateWall` plus any `UpdateOpening` commands are validated and
committed as one history step. If a door/window no longer fits, the whole edit
is rejected. Installed Wall end edits use the existing bounded command worker.
The installed API cannot atomically update the hosted-opening offsets needed by
a start edit, so installed start trim/extend is unavailable on walls with
openings. This slice does not trim both walls, chain multiple boundaries, or
create an automatic join.

`trim_extend_start_and_end_keep_hosted_openings_and_commit_once_at_both_dpis`
uses real egui toolbar and pointer input at 1280×800/1.0 and 1000×650/1.5. It
checks preview non-mutation, stable wall/opening identity and properties,
world-position preservation for typed doors/windows, split-scene regeneration,
and one-step undo/redo. The invalid-fit test confirms no partial model/history
change; the installed guest test covers a bounded-worker Trim/Extend-end commit
and Escape cancellation. These are headless UI assertions, not native-window
visual inspection.

### Two-wall corner trim and extend

Use **Snaps → Wall transforms → Trim/Extend to Corner**. Each click chooses
the part of its wall to keep. The tool intersects both infinite centerlines,
moves the opposite endpoints to that point, and preserves the stored wall
directions. Both walls can extend to reach a corner beyond their current ends.
Compatible right-angle walls receive a native corner join in the same
transaction, with the first wall as owner. Other angle or profile combinations
share the centerline endpoint. Existing joints at untouched ends are preserved.
The preview uses the same candidate as the commit, including hosted opening
positions and clearance locks. Phase-excluded openings are omitted from both
the preview cuts and symbols. Category and per-opening hiding suppress the
symbols while retaining the cuts. Escape cancels the preview.

The geometry regression covers trim/trim, extend/extend, mixed edits, reversed
axes, and degenerate or parallel inputs. The desktop regression uses the
menu and both canvas clicks at 1280×800/100% and 1000×650/150%. It checks scene
and history isolation during preview, Escape and stale-drawing cancellation,
split 2D/3D regeneration after commit, and one-step undo/redo. An invalid
hosted-opening fit rejects both wall edits in the same transaction.
The joined preview suppresses the contact seam in the accent outline. The
join UUID stays stable from preview through undo/redo. Regressions also cover
an existing join at the opposite end, shared-endpoint fallback for oblique
or unequal walls, and rejection for a third contact, short wall or opening
inside the join trim.

E01.18 remains partial. This workflow covers one pair of native straight walls
per operation. Repeated boundaries, other entity types, arbitrary-angle
junction geometry, installed providers, and native visual acceptance remain open.

### Trim or extend several walls to one boundary

**Snaps → Wall transforms → Trim/Extend Multiple** freezes one visible finite
straight or circular-arc boundary. Each source click chooses the part to keep.
A second click on a staged source removes it. **Apply** commits the preview in
a single undo step.
Escape, a changed drawing, or a changed document cancels the draft.

The desktop tests use the real menu and canvas at both DPI profiles. They
stage a trim and an extension, remove and add a source, reject a finite
boundary miss, and verify preview isolation and undo/redo. A separate test
verifies that an opening hidden in the plan still blocks an invalid trim.

On a curved boundary, the first pick selects the nearest valid crossing by
distance along the arc. A two-DPI test selects each crossing in turn with the
same source pick and checks exact endpoints, preview isolation and undo. The
geometry regression covers both sweep directions, tangency, endpoint crossings,
equal-distance picks, and crossings outside the finite sweep.

A curved source can meet a straight or curved boundary. It retains the same
circle, sweep direction, and opposite endpoint. Moving the start adjusts
unlocked opening offsets by signed arc length. The both-DPI regression verifies
unchanged door and window jambs, locked-opening settlement, and one-step undo.
The geometry tests cover source extension, circle-to-circle intersections,
and a pair of nearly concentric circles with two distinct crossings.

Batch edits can trim a wall tail while preserving the authored room, its seed,
tags, and linked ceiling. The candidate checks all rooms on the edited level
in applicable phases. Trimming away a room side or extending an unrelated
wall across an enclosure rejects the pick and preserves the staged preview.
An extension can close an unassigned enclosure on the same level as an
authored room. Tests verify that the new enclosure can receive a room and that
the existing room's seed, boundary, and stored properties stay intact.

### Create T-junctions during batch trim or extend

**Snaps → Wall transforms → Trim/Extend and Join** stages native Tee joins at
the boundary's exact host stations. Compatible straight branch walls meet the
interior of the straight host, whose authored path stays fixed. The preview
uses both the host and branch geometry from the candidate. Apply commits all
endpoint and join changes in one undo step.

The desktop regression stages two branches and compares the host's preview
with the committed drawing. It checks stable join IDs, exact contact on a
rotated host, and one-step undo/redo at both DPI profiles. A competing branch
and a branch that would intersect a hidden host door both leave the accepted
preview intact.

### Native wall fillet

**Snaps → Wall transforms → Fillet** uses an exact centerline radius and the
same two retained-side picks as the corner tool. The draft previews the
shortened or extended straight walls and the tangent circular wall. One
transaction creates the arc and updates both hosts and any opening offsets.

The geometry test covers acute and obtuse tangency in both sweep directions
and the radius limits. The desktop test enters the radius through the
toolbar at 1280×800/100% and 1000×650/150%, checks the candidate and committed
model, and verifies one-step undo/redo. The typed-wall fixture checks the
resolved thickness, layer orientation, and atomic rejection when a setback
would cut into a hosted door. See the [wall editing guide](native-wall-edits.md#fillet-walls).

Room tests verify the rounded area, stable room identity and seed, retained
tags, linked ceiling regeneration, and undo/redo. Two rooms sharing a partition
both use the new arc, each in its own direction. A consumed room seed or ceiling
opening rejects the entire transaction.

## Native wall Align — 2026-09-27 automated evidence

Select exactly one visible native straight wall, choose **Snaps → Wall transforms
→ Align wall**, then click a visible same-level reference wall. Its infinite
centerline determines the perpendicular translation; its visible footprint
determines picking. Parallel and antiparallel axes are accepted within 1e-8
radians. Shifts of 1e-6 metres or less, skew targets, self-picks and targets
outside the crop are rejected. The wall retains its direction, length, axial
position, UUID, properties and type assignment. Hosted doors/windows retain all
parameters and translate with it. The reference wall stays fixed.

Preview uses an isolated validated Document and does not change history or 3D.
Release commits once and regenerates the plan and scene. Active Align claims
pointer input before grips, selection and pan. Escape, pointer loss, stale
document/view/drawing/selection/provider context or pending plugin work cancels
the draft. Joined sources and sources with dimensions/opening tags are rejected.
The existing WallGesture adapter routes installed edits through the bounded
worker; preview never submits a guest command.

`cargo test -p os-ui --all-features --lib wall_ -- --nocapture` passed 36 tests
with one installed Align test ignored. Coverage includes both desktop DPI
profiles, menu/picking, preview isolation, full-model preservation apart from
the translated endpoints, one-step undo/redo, split regeneration, ordinary pan,
stale cancellation, rejected targets, angular tolerance and rotated plan basis
at large coordinates. The installed Align test was added but not executed in
this pass. Touched Rust files passed `rustfmt --check` with `skip_children=true`.
E01.16 remains partial. Wall-to-wall locks, general constraints and native
visual acceptance remain open.

## Native wall Split — 2026-09-27 automated evidence

Select one visible native straight or circular wall and choose **Snaps → Wall
transforms → Split wall**. Click inside the wall's visible footprint to cut at
the projected centerline station. To cut at an exact distance, enter **Split
station (m)** before clicking the wall. The distance follows the centerline
from the stored start, including arc length on circular walls. Clear the field
to return to pointer placement. Both segments must exceed 1 mm, and both the
pick and the cut must be inside the crop. The start segment retains the original UUID;
exactly one new wall receives the end segment, copied header metadata, wall
parameters, and type assignment including `flipped`.

The isolated candidate validates the complete Document transaction. Openings
before the cut stay unchanged; openings after it retain their UUID and parameters
except for the new host and local offset. An End lock follows an opening onto
the end segment, and a Start lock stays with an opening on the start segment.
Release **Keep centered**, **Equal spacing** or a following opening's
**Lock alignment** before splitting its wall.
Wall-wide spacing otherwise uses the original two ends. Cuts through openings, their 1 mm
end clearance, or between an opening and its locked end are rejected. Opening tags retain their UUID target
and independent world position. Every source-End dimension reference, including
additional chain/baseline anchors, maps to new-wall End; source-Start references
remain. Affected dimensions must resolve before and after, retain physical
anchors, and have valid layouts; angular geometry is also compared.

Circular splits use an analytic centerline station and retain the original
circle and signed sweep direction on both fragments. The preview and commit
check both host meshes and their openings. A dimension that measures the
whole arc blocks the split so its measurement cannot silently shrink.

For each affected room, the source directed edge becomes the two segment edges
in traversal order. Directions follow quantized coordinate order, not wall
start/end order. `FaceKey` canonicalizes the new signature. The seed must resolve
uniquely to the expected face before and after; face count, boundary geometry,
and area are checked within the room geometry lattice tolerance. An unresolved
or unsupported room/dimension remap rejects the whole candidate.

Preview paints both candidate segments without changing the document, history,
or scene. Release commits one native transaction and regenerates 2D/3D. The
transform claims input before grips, selection, and pan. Escape, pointer loss,
and stale selection/view/document/drawing/provider context cancel. Straight
splits retain existing Butt, Corner, and Tee joins and connect the fragments
with a Butt join. Installed Wall providers cannot submit the compound split
through their single-command protocol. No schema or protocol
changes were made. Multi-wall and general entity splits remain open.

`cargo test -p os-ui --all-features --lib wall_split -- --nocapture` passes six
tests. Headless egui input at 1280×800/1.0 and 1000×650/1.5 covers preview
isolation, pointer precedence, full-model dependency preservation, both wall
directions, all four dimension layouts, room area/signatures, invalid release,
stale/cancel behavior, undo/redo, save/reopen, and split 2D/3D regeneration.
Additional checks cover rotated plan basis at large coordinates, legacy walls,
source visibility/crop, joins, and the installed-provider rejection guard
without an external guest. E01.19 remains partial. Native-window visual
acceptance has not been performed.

## Native multi-wall move — 2026-09-29 automated evidence

Select 2–64 visible native straight walls on the active floor-plan level and
use **Move walls**. Two clicks specify a base and snapped destination; metric
distance and angle fields can override the vector. Snap queries exclude the
entire edited set. Candidates are disposable and validate the full document
plus only affected wall/opening meshes and room faces on each preview frame.
Commit changes every selected wall in one transaction while preserving IDs,
properties, levels, hosted opening parameters, and associative dimensions.
Opening tags move with their hosts. Complete room boundaries move their seed
and tags; partial boundaries and partial explicit joins reject. The scope is
intentionally native straight walls, not arbitrary/plugin entities.

Headless desktop tests at 1280×800/1.0 and 1000×650/1.5 cover selection bounds,
visibility, exact vectors, snapping/exclusion, preview non-mutation, one-step
undo/redo, split plan/3D redraw, room/join safety, Escape/invalid/stale
cancellation, and ordinary canvas pan. Focused validation passed:
`cargo test -p os-ui --all-features --locked --offline wall_set_move --lib --
--test-threads=1`. Native visual acceptance has not been performed; general
multi-entity move/copy and Revit parity remain open.

## Wall assembly Rotate/Mirror — 2026-10-23 implementation evidence

The existing Wall transforms menu now accepts 2–64 selected visible native
straight walls on the active floor-plan level. Assembly Rotate first picks an
explicit pivot, then a direction or exact relative degrees; Mirror retains the
two-point axis. Single-wall midpoint rotation and installed-worker routing stay
on their existing paths. Assembly snapping excludes selected walls/openings.

The disposable candidate includes all walls, hosted openings, opening tags in
every owning view, room seeds, and room tags. Room faces are rederived and their
new canonical signatures accepted only for the same UUID boundary sets; partial
joins and wall/separation-line loops reject. Identity-based dimension references
remain unchanged and are validated in their owning supported views. Reflection
changes instance swing, pane side, and wall layer order. Commit preflights scene
regeneration and affected drawings in an isolated editor before one transaction.
Installed Wall providers fail closed for assembly batches without a protocol change.

Rigid transforms preserve the stored tee station. The candidate assigns the
transformed branch endpoint from the transformed host's exact station point,
avoiding last-bit disagreement between two independent floating-point
evaluations under non-cardinal rotation.

Final validation in `E:\fkey labs second drive\OpenStructure`:

```powershell
$env:CARGO_TARGET_DIR='E:\fkey labs second drive\OpenStructure\target'
$env:CARGO_INCREMENTAL='0'
$env:TMP=$env:CARGO_TARGET_DIR
$env:TEMP=$env:TMP
$env:OPENSTRUCTURE_WALL_TEST_PLUGIN='E:\fkey labs second drive\OpenStructure\outputs\rust-wall-install'
rustfmt --check --edition 2024 --config skip_children=true crates/os-ui/src/plan_workspace/transforms.rs crates/os-ui/src/plan_workspace/transforms/assembly.rs crates/os-ui/src/plan_workspace/wall_assembly_transform_tests.rs
cargo test -p os-ui --all-features --lib --locked --offline wall_assembly_transform -- --include-ignored --test-threads=1
cargo check -p os-ui --all-features --locked --offline
```

Scoped rustfmt check and all-feature check pass. Focused tests: **8 passed,
0 failed, 0 ignored**, including the installed Wall guest. They cover both egui DPI profiles, explicit pivot,
exact rotation, horizontal/vertical/diagonal mirror axes, complete corner loops,
cross-view room/opening tags, room area/signature/seed, typed door/window meshes
and pins, semantic Plan/Elevation dimensions, Section reference acceptance and
rejection, immutable preview, one-step undo/redo/save-reopen, split scene,
partial-loop/join rejection, genuinely invalid junction geometry, Escape/stale/
pan, rotated-plan snaps, and the actual installed guest's batch refusal plus
single-wall Rotate/Mirror worker commits. The full workspace and existing full
single-wall regression suites were not run. A broader `wall_` library filter
had 70 passed, 0 failed, and 3 ignored on the follow-up run. The earlier failure
was a test-coordinate error: the 2 m endpoint was 13 logical pixels outside the
1000×650 canvas. The test now uses an in-canvas 1 m endpoint and passes at both
profiles; ignored cases require an explicitly installed guest.
Native-window qualification remains open. Git status/diff still fails with the
pre-existing checkout metadata error;
metadata was not repaired. No schema or plugin protocol changed.

## Static radial wall arrays — 2026-10-23

The **Array walls** draft now offers Linear/Radial modes. Radial uses the existing
plan snap query to choose its pivot even when exact angular input is present;
the signed angle controls the repeat transform independently of pointer position.
Switching modes clears the prior base/pivot. A second canvas release commits the
validated preview. Invalid release, Escape, lost pointer or stale document/view/
drawing/selection/provider context preserves the original model. Active drafts
claim pointer input, preventing simultaneous canvas pan.

Every repeat transforms the original source and remaps dependencies through the
existing wall-copy identity maps. The candidate includes earlier repeats for
collision/room validation; commit uses isolated regeneration and drawing preflight.
There is no live scene mutation during preview. Bounds and dependency policy are
documented in [native wall-set copy](native-wall-set-copy.md#static-radial-wall-assembly-arrays--2026-10-23).
The new `wall_assembly_radial_array_tests.rs` covers both headless egui DPI profiles,
signed steps/snapped pivot, metadata and tag behavior, history/save-reopen/split,
large coordinates, exact Tee stations, rejection/cancellation/pan, room protection
and opt-in installed-provider refusal. Native-window visual QA remains open.
