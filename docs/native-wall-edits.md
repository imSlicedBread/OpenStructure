# Native wall edit inspection

## Check project units and paper output

Dimension a 2 m wall. Preview **Feet and inches (1/16)** in **Units**.
The plan should say `6'-6 3/4"` while a sheet still shows `2.000 m` in
a default project. Choose **Units → Use for project**, save, reopen and
confirm the sheet dimension and exported PDF now match the plan. Preview
millimetres and choose **Restore project units** to return to the saved
format without changing the drawing.

## Check mixed-unit entry

Choose **Draw wall in plan → X,Y** and enter `-1' 6", 0.5`. Switch to
**ΔXY** and enter `8'-2 1/2", 0`. Verify the preview, commit and check
a 2.5019 m wall starting at plan X −0.4572 m. Undo once. Try `1' 6"`
alone in the coordinate field. It must remain uncommitted because it is
a single distance. See [length input](plan-wall-edit-gestures.md#enter-feet-and-inches).

## Check coordinate entry

Select a horizontal straight wall. Choose **Resize end → X,Y → ΔXY**.
Enter `3, 0` and check the plan preview before pressing Enter. The start
stays fixed. In split view the committed wall remains visible in 3D until
Apply. Undo once. Repeat with **World XY** in a rotated plan to check a
known project endpoint. See [coordinate entry](plan-wall-edit-gestures.md#enter-exact-wall-coordinates).

## Check placement protection

[Pin a wall](native-position-pins.md) in Properties and check that its endpoint
grips disappear. Unpin it, then pin a hosted window with an end clearance lock.
Extending that end would move the window. The transaction must fail without
changing the wall, the window or undo history.

## Foyer partition in split view

On 2026-12-12 a headless desktop check opened `outputs/courtyard-studios.osb`
at 1280×800 and 100% scaling. It picked the revealed D03 symbol in Entry,
chose [Inspect in 3D](native-3d-visibility.md), showed the host wall and
selected the partition on the plan. Both endpoint grips appeared.

Dragging the right grip 30 logical pixels to the right left model, revision,
history, committed meshes and 3D pixels unchanged during preview. Release
advanced the revision once, changed the wall and the rendered host, and
preserved all opening records. Undo and redo each recovered the corresponding
model and 3D pixels exactly. The check left the sample unsaved. Native-window
acceptance remains open.

## Wall edits with aligned openings

A door or window can [follow a center, jamb, grid, wall axis or finished face](native-hosted-openings.md#align-jambs-centers-and-datums-schema-118).
A wall edit resolves the linked stations and checks host fit before commit.
Resizing a reference wall can move openings on another wall even if the
reference itself has no openings. Changes to a compound wall's thickness
update its outer face references. Two straight walls hosting an
opening-to-opening projection must stay parallel or antiparallel.
Release the lock before splitting the wall that carries the following
opening. Whole-wall Align remains a one-time operation.

[Reference plans](native-hosted-openings.md#align-across-floors) can
supply a door, window, wall axis or face from another level in the same
building. When editing a wall, check the affected openings on every linked
floor. A blocked opening on a different floor rejects the originating edit.
The transient drawing respects the active plan's range. After release,
both host meshes and following panels update together.

A circular axis or outer face must cross the opening host exactly once
within the stored sweep. The plan uses the effective thickness and the
wall's travel direction to identify the face. Reflecting the reference swaps
Left and Right, even when the following opening is outside the selection.
The installed provider cannot apply that companion edit in a single wall
request. Use the native Wall provider for this mirror.

## Circular references in wall edits

[Wall snap controls](plan-snap-controls.md) list the additional targets and
one-pick overrides. The automated checks in
`crates/os-ui/src/plan_workspace/arc_snap_tests.rs` exercise the existing endpoint
grip through egui frames at 1280×800/100% and 1000×650/150%. The earlier native
window observations below predate these changes. Native-window inspection of
the new controls remains open.

## Earlier native inspection

2026-09-12, current default desktop build, native window 11535656, 1280×800
client area. Computer-use skill drove actual pointer and keyboard input; no
synthetic controller calls were used for this checkpoint.

## Observed workflow

1. Created the default 5 m wall and Floor plan 1. Selected-wall toolbar exposed
   Move wall, Resize start and Resize end.
2. Move acquired the original start endpoint, then a destination 65 logical
   pixels right and up. The wall moved without changing its 5 m length.
   Undo restored its original position; Redo restored the moved position.
3. Enabled Split 2D / 3D. Resize end accepted exact length 3 and angle 90.
   The destination click committed the exact perpendicular wall; both views
   changed together and Properties showed 3 m length and 1.800 m³ volume.
4. Undo restored the moved 5 m wall in both views; Redo restored the 3 m wall.
   Started Resize start and pressed Escape; the committed wall stayed intact.
5. Saved a new `outputs/native-wall-edits.osb`, reopened it through File/Open,
   selected the saved floor plan and observed the same selected perpendicular
   wall in both views with the same Properties values. Closed the clean window.

## Independently inspected saved data

Read `model.json` directly from the saved ZIP after native Save:

- Model schema 4, one wall, no grids or extensions.
- Wall UUID `77008e45-cfd6-48be-b5b0-77717c7bd539`.
- Start `(1, 1)`, end `(1.0000000000000002, 4)` metres.
- Height 3, thickness 0.2, material null.
- Ground level `4bb1ffba-690f-4fb4-876e-4d53588bf763`.
- Plan `0f8f63d4-fcc1-479d-ba0e-f1c40df62a71`, associated with that level,
  default basis/range, settings version 1 and revision 0.

Identity across edits is proven by the controller/input regression tests, not
by comparing before/after ZIPs in this native run. Resize-start commit, invalid
drafts and rotated plans remain automated-test evidence rather than native
inspection evidence. This checkpoint does not qualify production editing.

## Discovered save-path defect

The initial quick Save on an untitled project used relative `project.osb`.
Launching through the desktop tool inherited the Codex application directory,
so the attempted temporary save in Program Files failed with access denied.
The application retained the unsaved model and displayed the error. Entering
the explicit workspace output path in File and saving succeeded. No existing
artifact was overwritten.

Untitled Save should request a destination instead of silently relying on the
process working directory. This remains an open usability defect for the next
implementation pass. The skill-based inspection exposed it; no permissions or
system settings were changed to work around it.

Follow-up: [untitled quick-Save correction](untitled-save-destination.md) now
implements destination prompting and routing with passing desktop input tests.
The observations above describe the original inspected build, not the correction.

## Endpoint handles — automated follow-up, 2026-09-20

The [endpoint handle slice](plan-wall-edit-gestures.md#endpoint-handle-slice--2026-09-20-automated-evidence)
adds direct start/end dragging for selected visible native straight walls.
Headless egui desktop tests at 1280×800/1.0 and 1000×650/1.5 verify 6-point
circles, 10-point Euclidean hits, nearest/start tie handling, transient previews,
preserved identity/properties/fixed endpoints, one-step undo/redo, cancellation
and ordinary pan/selection precedence. Visibility and stale-drawing guards, snap
and exact-input reuse, invalid/outside release and cleared state are asserted.
An explicitly executed test with the existing installed Rust Wall guest also
verifies deferred worker submission/completion and pending Escape cancellation
for both endpoints at both profiles.

The all-feature locked offline `os-ui` tests pass using
`--target-dir work/endpoint-handles-astra`; commands and counts are recorded in
the linked slice document. These are automated input/shape/model assertions,
not native visual inspection. The earlier 2026-09-12 observations do not verify
the new handles. Native manual endpoint-handle acceptance remains open.

The schema 91 desktop suite passed 786 tests. The installed Wall endpoint
drag, alignment, and phased door/window geometry checks also passed in a
separate opt-in run against the independent guest.

## Compact wall gesture controls

The wall gesture controls wrap with the plan toolbar so starting a resize does
not consume the drawing area on compact displays. The headless egui endpoint
suite verifies preview, snapping, exact input, hosted door and window fit,
cancel, history and ordinary panning at 1280×800 / 100% and 1000×650 / 150%.
Nine endpoint tests passed with the bundled Wall provider. The ignored
installed endpoint case also passed when run explicitly against a freshly
built independent Wasm Wall guest. The host's 26 Wasm transport tests passed.
The installed endpoint drag passed again on schema 89 with the existing
independent guest fixture.

The schema 90 endpoint run passed 11 tests, including resize previews and
single-step history with hosted doors and windows. The two desktop DPI
profiles exercised the existing grip input workflow.

## Hosted opening endpoint preflight — 2026-10-06

Direct start/end handle and toolbar resizes now preview hosted door/window plan
symbols from the edited wall candidate. Openings with **Keep centered** follow
the new wall midpoint. All others keep their original host-relative offsets.
Every attached opening is checked, even when hidden in the active view.
The candidate model, host cut and component meshes are preflighted together.
Invalid fit, overlap, geometry or clearance-lock states reject the full edit
without changing model, scene or history. A valid commit remains one Wall edit;
the installed provider's bounded worker path is retained. Undo/redo regenerates
the same host/opening geometry in split 2D/3D.

Focused egui tests exercise typed and legacy doors/windows on both endpoint
grips and DPI profiles, unchanged parameters, preview isolation,
category/phase visibility, history and regeneration, plus hidden-fit and
clearance-lock rejection. The EQ split-view regression also checks recentering
and undo/redo of both scene meshes. Native visual QA, general constraints and
annotation/join repair remain open.

## Rotate/mirror — automated follow-up, 2026-09-27

The [wall transform slice](plan-wall-edit-gestures.md#native-wall-rotatemirror--2026-09-27-automated-evidence)
adds midpoint rotation and two-click-axis mirroring for one selected, visible
native straight wall. Headless egui tests exercise preview isolation,
hosted-door/window preservation, mirrored door/layer handedness, atomic
history, stale/cancel behavior, and regenerated split 2D/3D at both supported
DPI profiles. Joined walls, attached dimensions/opening tags, off-center typed
window panes, and installed-provider mirrors requiring companion edits are
explicitly rejected. This is not native visual inspection and does not imply
Revit parity.

## Trim/Extend — automated follow-up, 2026-09-27

The [wall gesture evidence](plan-wall-edit-gestures.md#native-wall-trimextend--2026-09-27-automated-evidence)
adds start/end trim or extend to a picked same-level wall-axis intersection.
Hosted doors/windows keep their world position when the start moves, and an
opening-fit failure rejects the complete edit. Headless UI tests cover both
desktop DPI profiles, preview isolation, one-step history and split 2D/3D
regeneration; the installed Wall guest exercises End through its bounded worker.
Joined walls and installed Start edits with hosted openings are rejected. This
is partial drafting coverage, not native visual acceptance or Revit parity.

### Trim/Extend to Corner

Open **Snaps → Wall transforms → Trim/Extend to Corner** in a floor plan.
Click the portion of the first wall to keep, then point to the portion of the
second wall to keep. Both walls preview at their centerline intersection.
Click the second wall to apply both endpoint edits in one undo step, or press
Escape to cancel.

The tool accepts visible native straight walls on the same level. It can shorten
either wall or extend it beyond its existing end. A right-angle corner with
matching resolved wall heights and thicknesses also gets a native corner join
in the same undo step. The first wall you pick owns the corner's material. At
an oblique angle or with unequal profiles, the edits share a centerline endpoint.

Existing joins can stay at a fixed endpoint, so you can draft successive
corners. Unlocked doors and windows keep their world positions, and clearance
locks follow their wall ends. If the resulting corner cuts into a hosted
opening or conflicts with an existing join, the entire edit is rejected.

### Edit selected wall heights

Select multiple native walls and use **Set height**, **Adjust height**, or
**Set top elevation** in Properties. Enter an exact value in metres, then
click **Apply height**. An adjustment adds a signed distance to each wall's
existing height. Top elevation is measured from project zero, so walls on
different levels can meet the same elevation.

The batch checks joined walls and hosted doors and windows before applying
the edit in one undo step. Each wall keeps its path, type, and level. The tool
requires the bundled Wall provider.

### Trim/Extend Multiple

Open **Snaps → Wall transforms → Trim/Extend Multiple** and pick a straight or
curved boundary wall. Click the part of each source wall you want to keep.
Straight and circular-arc sources can be used together. The plan previews each
source at its intersection with the finite boundary. When there are two
crossings, the tool uses the one nearest to the initial pick along the boundary.
An equal-distance pick requires choosing the boundary again, closer to the
intended crossing.

Click a staged source again to remove it. The **Apply** button shows the number
of staged walls and commits them together. Escape cancels the draft.

The tool handles up to 64 native source walls on the boundary's level. It keeps
the boundary and each source wall's fixed endpoint in place. A curved source
keeps its center, radius, and direction. A crossing outside its current sweep
extends the nearer end along the same circle. Hosted
openings retain their identities and must fit, including openings hidden in
the active view. A rejected source leaves the existing preview and model
unchanged. The tool rejects grouped sources and occupied edited endpoints.

A room-bound wall can be trimmed back to its boundary. The edit keeps the
room's ID, seed, tags, and linked ceilings. Other unassigned enclosures on the
same level can be created or reshaped in the same batch. The tool rejects a
pick if it would open an authored room, change its boundary cycle in a relevant
phase, or leave a linked ceiling opening outside the room.

### Trim/Extend and Join

Choose **Snaps → Wall transforms → Trim/Extend and Join** to create native
T-junctions as part of a batch. Pick the straight wall that will stay continuous,
then click the part of each branch wall you want to keep. **Apply** commits the
endpoint edits and joins together in one undo step.

Each branch must be straight and perpendicular to the host, meet its interior,
and match its resolved height and thickness. The host retains its authored path.
The preview uses the trimmed branch geometry and clean contact with the host.
An occupied branch end, competing contact, or an opening that conflicts with a
join rejects that pick and leaves the existing staged preview intact.

### Fillet walls

In a floor plan, open **Snaps → Wall transforms → Fillet**. Enter the
centerline radius in metres, then click the part of each wall you want to keep.
The radius starts at 0.5 m.
The preview shows the two revised straight walls and the tangent arc. The
second click applies all three changes in one undo step. Escape cancels.

The two native straight walls need the same level, resolved height and
thickness, and phase lifecycle. The curved wall takes the first wall's material
or assigned type, with its layer orientation matched at the tangent. The
existing walls keep their IDs and hosted openings. If a door or window would
no longer fit, neither wall changes. The operation keeps valid joins at the
fixed ends and uses tangent endpoint contact at the new arc.

Fillet can round a boundary formed by the selected walls while keeping the
room's identity, seed, tags, and linked ceilings. Its area updates to the rounded
shape. The edit is rejected if it would cut off a room's seed, split or merge an
enclosure, require different stored boundaries across phases, or invalidate a
linked ceiling.

## Align — automated follow-up, 2026-09-27

The [Align evidence](plan-wall-edit-gestures.md#native-wall-align--2026-09-27-automated-evidence)
covers one-shot parallel wall centerline alignment from the Wall transforms
menu. The source and hosted doors/windows translate together; identity,
properties, opening offsets and type assignments remain stable. Headless tests
at both DPI profiles cover transient preview, one-step history, split 2D/3D
regeneration and pointer precedence. Geometry and stale-context checks pass.
The installed-worker test is present but was not executed in this pass.
Joined or annotated sources and persistent wall-to-wall locks remain unsupported.

## Split — automated follow-up, 2026-09-27

The [Split evidence](plan-wall-edit-gestures.md#native-wall-split--2026-09-27-automated-evidence)
covers one interior station on a selected visible native straight or circular
wall. Enter **Split station (m)** to specify the centerline distance from the
stored wall start, then click the visible host to apply it. Leaving the field
blank uses the pointer station. The cut must be within the plan crop.
The original UUID remains on the start segment; one new wall receives the end
segment and copied metadata/type assignment. Hosted openings, dimension anchors,
and room signatures are preserved or remapped in one validated transaction.
Start and End clearance locks stay with the openings on the segments that
contain those original endpoints. A split that separates an opening from its
locked end or leaves dimension/room dependencies unresolved is rejected.
Release **Keep centered** or **Equal spacing** before splitting a wall with
an EQ constraint. Resizing the wall by its endpoint solves wall-wide equal
gaps on the candidate, then checks all openings before a single commit.
Tags keep their opening target and world position.

Native circular walls can also split at an interior centerline station.
Both resulting walls retain the original circle, direction, and layer types.
An accepted room boundary can follow the fragments when the same seed still
resolves to the same directed cycle and the derived boundary stays within the
curve tessellation tolerance. The split is rejected if the room would require
different replacement signatures across phases.
Hosted openings keep their jamb positions and remain with the appropriate
arc. Clearance locks follow their original endpoints. A dimension measuring
the whole arc blocks subdivision until the dimension is removed.

Joined straight walls retain existing Butt, Corner, and Tee junctions at their
original positions. Their join IDs stay the same. Both fragments stay connected
through a new Butt join at the cut. The full transaction is checked for opening
fit, junction clearance, and competing wall contacts before it can apply.

Automated checks cover both desktop DPI profiles, preview isolation,
stale/cancel behavior, one-step undo/redo, save/reopen, and split 2D/3D updates.
Typed stations are exercised on reversed straight and clockwise circular walls.
Invalid text and cuts outside the crop preserve the model and history.
Installed Wall providers are rejected. E01.19 remains partial:
multi-wall/general entity splitting and native visual acceptance are open.

## Multi-wall translation — 2026-09-29 automated evidence

Select 2–64 visible native straight or circular walls on the active floor-plan level and
choose **Move walls**. A snapped or exact metric base-to-destination vector
translates the selection in one validated transaction. Selected entities are
excluded from snap candidates so the set cannot snap back to itself. Every wall
keeps its UUID, level, dimensions, material, and metadata; hosted doors/windows
keep their instance parameters. Opening tags translate with their hosted
openings. Associative dimensions continue resolving from moved wall anchors.
Room seeds and room tags translate only when every entity in the room boundary
signature is selected; partial room boundaries reject rather than silently
opening the room. Explicit joins likewise require every joined wall.

For a single circular wall, choose **Move wall**. The same translation keeps
the radius, start angle and signed sweep and moves the center. A hosted
opening stays at its original station and retains its lock. Existing arc-length
dimensions translate with the wall and keep their measurement.

The isolated candidate validates the full document and meshes only the moved
walls/openings plus affected room faces during pointer preview. Preview does
not mutate the live document, 3D scene, history, or plan camera. Invalid
release, Escape, pointer loss, stale document/view/drawing/selection/provider
context, or pending plugin work cancels without model changes. Apply validates
regeneration and the drawing in an isolated editor before publishing one undo
step. Headless egui tests at 1280×800/1.0 and
1000×650/1.5 cover exact vectors, semantic snap/exclusion,
tags/dimensions/rooms/joins, stale and invalid cancellation, split redraw,
ordinary pan, and undo/redo.
The curved cases test a mixed selection with hosted openings and a single
clockwise arc with an associative arc-length dimension.

Validation: `cargo test -p os-ui --all-features --locked --offline wall_set_move
--lib -- --test-threads=1` passes six tests. The single curved move is exercised
in `arc_dimension_tests.rs`. Native-window visual acceptance
has not been performed. This bounded native translation does not provide
general multi-entity transforms, attached constraint solving, or Revit parity.

## Copy wall assembly — 2026-10-02 automated evidence

Select 1–64 visible native straight or circular walls on one active floor-plan level and
choose **Copy walls**. The operation copies every hosted door/window (including
hosted openings outside the current view), complete internal wall joins, and
opening tags attached in the active plan. IDs and intra-assembly references are
remapped once at draft creation; wall type assignments, instance overrides,
open states, clearance locks, lifecycle, and source metadata are retained.
Snapped or exact metric displacement is previewed without changing the model,
scene, history, or camera. A validated commit adds the entire assembly in one
undo step and regenerates the plan/3D scene.

When historical door or window replacements share a station, move and copy
preserve every opening and its lifecycle. The preview cuts the wall using the
target phase, and the plan's phase and category settings control its symbols.
Preflight checks that the relocated assembly can be built in each physical
phase before committing.

Copy requires complete join membership and rejects wall collisions, invalid
opening geometry, stale contexts, and out-of-bounds coordinates. It does not
duplicate rooms, room tags, dimensions, or tags in other views. Curved/mixed-
level walls, partial join groups, and an installed Wall worker provider are not
supported. No schema, storage, or plugin protocol changed.

`wall_set_copy_tests.rs` covers real-egui placement at 1280×800/1.0 and
1000×650/1.5, rotated-plan exact displacement, stable draft IDs, model/scene/
history isolation, typed door/window instance data, internal joins, tag and
clearance remapping, implicit lifecycle preservation, collision and partial-join
rejection, snapping, Escape/stale selection, one-step undo/redo, and save/reopen.
These are automated assertions, not native-window visual qualification. See
[native wall-set copy](native-wall-set-copy.md) for behavior and limits.

## Wall assembly Rotate/Mirror — 2026-10-23 verified evidence

The plan menu has a native assembly path for 2–64 visible same-level straight
or circular walls, and for a single circular wall. Choose an explicit pivot
for Rotate or two points on the reflection axis for Mirror. Complete corner
loops preserve wall/opening identities, types and instance data, transform tags
across owning views and room seeds, and rederive accepted room signatures against
the same boundary UUID set. Dimensions retain semantic references and must resolve
in their owning Plan/Section/Elevation views. Candidate drawings are disposable;
scene/drawing preflight precedes one document transaction. Installed assembly
batches reject; compatible single-wall worker operations retain their path.

Circular walls retain their radius and directed opening stations. Pointer
rotation follows the primary arc's start tangent, and exact degrees override
the pointer. Mirror reverses the sweep and flips physical wall layer sides,
door swing and window pane side. Arc-length dimensions keep their radial
offset and measured length. Tests at both desktop DPI settings cover a
single arc and a mixed straight/arc selection with hosted openings, a tag
and a clearance lock.

The focused all-feature `wall_assembly_transform` run, including the installed E:
Wall guest, reports **8 passed, 0 failed, 0 ignored**. A non-cardinal tee test
initially exposed last-bit disagreement at the stored host station; the
candidate now derives the branch endpoint from that transformed host station.
Scoped rustfmt and `cargo check -p os-ui --all-features --locked --offline` pass.
See [exact commands and evidence](plan-wall-edit-gestures.md#wall-assembly-rotatemirror--2026-10-23-implementation-evidence).
The first broader all-feature `wall_` run exposed a test-coordinate issue: the
2 m endpoint in `plan_grid_selection_and_wall_axis_snap_use_semantic_datum` fell
13 logical pixels outside the 1000×650 canvas. The test now uses an in-canvas
1 m endpoint and passes at both profiles. The follow-up `wall_` filter reports
**70 passed, 0 failed, 3 ignored**; ignored tests require an explicitly installed
guest. The full workspace, native-window qualification and physical printing
remain unverified; no schema or plugin protocol changed.

## Static radial wall arrays — 2026-10-23

**Array walls → Radial** adds snapped-pivot placement and an exact signed angular
step to the existing bounded assembly-copy workflow. Each independent repeat
rotates the original source; active-plan opening tags rotate with the copied
walls and hosted doors/windows. Counts, dependency limits, collision checks,
room preservation, provider refusal and one-step preflighted commit match linear
arrays. The total sweep must be below 360°. Preview leaves model/scene/history
unchanged; committed edits regenerate 2D/3D. No schema/storage/protocol changes.

See [radial behavior and evidence](native-wall-set-copy.md#static-radial-wall-assembly-arrays--2026-10-23)
and `wall_assembly_radial_array_tests.rs`. This increment implements static copies;
associative Revit array constraints and native-window qualification remain open.
