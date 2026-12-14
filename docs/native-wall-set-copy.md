# Native wall-set copy

## Exact points for wall assemblies

Choose **Move walls**, **Copy walls** or **Array walls**, then **X,Y**.
You can also use this field when moving a curved wall, positioning a pasted
assembly or duplicating a group. Type signed metre pairs such as `2.5, -1`.
**Plan XY** follows the drawing axes and origin. **World XY** uses model axes.

For a translation, enter a base point and press **Enter** or **Set point**.
Choose **ΔXY** to enter an offset along the plan axes, or enter an absolute
destination. A linear array repeats this displacement for each copy.
For example, a count of three with base `0, 0` and offset `0, 1.5` produces
two copies at 1.5 m and 3 m along plan Y. The plan previews the result before
**Apply XY** or Enter commits the whole operation. You can also snap the base
first, then enable **X,Y** for the destination.

For **Radial**, enter the count and signed angular step, then use **X,Y** to
enter the pivot in plan or world coordinates. Inspect the preview and choose
**Apply array** or press Enter in the coordinate field. Switching Linear and
Radial clears the previous point. Typed points must be inside the active crop.
Correct invalid input in place or press Escape to discard the operation.

## Workflow

On a floor plan, select 1–64 visible native straight or circular walls on the same level and
choose **Copy walls**. Pick a base point, then place the copy using plan snaps or
an exact metric distance and angle. The selected source stays in place; the
committed copy becomes the current selection. Split 2D/3D refreshes after the
single undoable commit, not during preview.

On circular walls, the copy translates the center while retaining radius, start
angle and signed sweep. Each hosted opening keeps its station and local
orientation. Its active-plan tag translates with the wall, and clearance locks
follow the new opening IDs. If the wall carries an equal-spacing series, its
anchors map to the new opening IDs in the same copy. Desktop tests cover a mixed straight and clockwise
major-arc copy with a typed window, a tag and a lock at both DPI settings.

A wall with an opening that follows a reference on another wall requires
that reference wall in the same copy. The copied lock points to the new
reference. To copy the following wall alone, first unlock the alignment in
the opening properties. Copying the reference alone creates no followers.

This also applies to locked jambs and references to a wall centerline
or finished face. A same-position **Copy to level** preserves the original
building grid for a grid-aligned opening. A subsequent grid edit updates
both levels. Displaced and rotated copies require releasing the grid lock.
The test `opening_alignment_copy_rebinds_wall_face_and_preserves_grid_on_level_transfer`
covers partial selections, complete copies and shared grid updates.

### Move aligned to another level

Select 1–64 visible native walls in a floor plan and choose **Move to level…**. Pick a
destination floor plan on another level in the same building. Walls retain
their plan position, height, type, and identity. Hosted doors and windows carry
their local positions and clearance locks with them. Select every member of a
join to move it intact.

Opening tags in the active floor plan follow their doors and windows to the
destination plan. Each tag keeps its identity, label preset, and world XY
position, including when the destination plan is rotated. A dimension in the
active floor plan follows when every referenced wall or opening moves. It
keeps its identity, references, layout, and placement. A tag or dimension
owned by another view blocks the move, as does a dimension that references
objects inside and outside the selection.

Enable **Include enclosed rooms** to move rooms with at least one wall
in the accepted boundary when every boundary wall is selected. Supporting
room-separation lines follow the rooms. Every room that uses a moved line
must move with it. Rooms,
separation lines, active-plan room tags, and linked ceilings keep their IDs.
Room tags follow the destination plan and keep their world XY positions.
Linked ceilings keep their openings and level-relative underside heights.
The option is off by default. Partial enclosures, room tags owned by
another view, and room numbers already in use on the destination level
block the move.
The moved room and ceiling must still resolve in their physical phases.
The linked ceiling also needs a valid live shell in the unphased 3D scene.

The destination preview uses the destination plan's visibility and crop.
The tool checks both plans for room changes and checks the destination for
wall overlaps. Applying the move opens the destination plan with the same
walls selected and adds one undo step. Headless egui tests at both desktop
DPI settings cover preview, tag and witness placement in a rotated
destination, refusal of partial or other-view dependencies, and restoration
of both drawings on undo and redo. The enclosed-room regression also checks
shared separation lines, the room, tag and ceiling identities, and both
reflected ceiling plans.

### Copy aligned to another level

Select 1–64 visible native walls, straight or circular, on the active floor plan
and choose **Copy to level…**. Choose a floor plan on another level in the
same building. Use **Additional destinations** to include more levels, with
one plan per level. Each destination gets its own wall assembly and remapped
dependencies. Applying the copy publishes all destinations in one undoable
transaction and opens the primary plan.
Use the **Preview** picker to inspect any selected destination. If a target's
copy fails or overlaps a copy on another level, the dialog names the affected
plan and leaves the entire batch unapplied.
The dependency summary lists the walls, hosted openings, internal joins,
clearance locks and annotations in the copy. The destination preview uses
that plan's basis, range, visibility and crop. Accent lines show the copies
and gray lines show existing geometry. The visible wall count makes hidden
or cropped copies apparent before applying.

**Apply copy to level** preserves world XY, height, thickness, material, name,
wall-type assignment and lifecycle, and changes the copied walls' level. Doors,
windows, instance overrides, clearance locks and complete internal joins receive
new IDs and remapped hosts/members. Source-level header references on copied
entities follow the destination level. After one transaction, the destination
plan opens and the new wall set is selected, including in split 2D/3D.

Circular walls keep their exact center, radius, start angle and signed sweep.
Preview framing includes the curved wall's full span in the destination basis.
Desktop tests at both DPI settings cover a mixed straight and clockwise major-arc selection,
a typed window and its clearance lock, a rotated destination plan, and rejection
of an arc copy that would overlap the source vertically.

Active-plan opening tags copy with their hosted openings. Active-plan
dimensions copy when every wall or opening they reference is included.
The annotations receive new IDs, refer to the copied entities, and keep
their placement in world XY. The source keeps its original annotations.
Annotations in other views, group-owned opening tags, and dimensions with
references outside the copy stay in the source.
The 4,096 dependent limit counts openings, joins, tags, dimensions,
optional rooms, and their supporting separation lines and copied ceilings.
Copies to multiple levels share a limit of 31 destinations, 64 total added
walls, and 4,096 total dependents including opening clearance locks.
Both desktop DPI tests cover switching the preview, independent annotation IDs
and ownership on each level, cross-copy collision refusal, and one-step undo/redo.
Tests at both desktop DPI settings cover annotation preview and remapping
in a rotated destination, including chain dimensions with opening-jamb
witnesses, source preservation, undo/redo, and save/reopen.

Enable **Include enclosed rooms** to copy authored rooms with at least one
boundary wall and every boundary wall selected. Supporting room-separation
lines copy with the rooms. Rooms that share a line reference a single copy
of it. The copy keeps the room number, name, finishes, materials, seed,
and lifecycle. Room tags from the active plan point to the new room and
retain their world XY placement. The destination must resolve the same
enclosure in every phase when the room exists. Room numbers must be unique
on the destination level. Room tags in other views stay with the source room.

With **Include enclosed rooms** enabled, choose **Include room-linked ceilings**
to copy ceilings attached to those rooms. Each ceiling points to its copied
room and keeps its material, thickness, level-relative underside height,
openings, and lifecycle. The source ceiling stays attached to the source room.
The ceiling must still resolve against its room, including its openings, in
each physical phase in which it exists and in the unphased 3D scene. The
modal lists the ceilings included in the copy. Use a reflected ceiling plan
on the destination level to see their outlines and openings.
Tests at both desktop DPI settings verify the copied ceiling in 3D and
the destination reflected ceiling plan, undo/redo, save/reopen, and
rejection when an opening falls outside the live room boundary.

The draft and its cached destination preview are model-neutral. Apply publishes
only after candidate validation, collision and room-boundary checks, full native
3D regeneration and destination drawing preflight in a disposable editor.
Cancel, Escape, source selection/view/document/provider changes revoke the draft.
Same-level targets, other buildings, missing/invalid views and installed Wall
providers are rejected. Vertical overlap with walls on adjacent levels is also
a collision, even when their level IDs differ. No schema, storage or plugin
protocol changes are involved.

### Paste on the same floor or another level

After **Copy assembly**, choose **Paste at point** on a floor plan on the
same level. Pick a base point and its destination with the plan's snaps.
Opening tags from the source plan move with the new openings and belong to
the plan where you paste. Positioned paste also carries complete internal
joins and opening clearance locks. Use an alternate plan on the same level
to place a copy outside the source plan's crop.
Positioned paste carries source-plan dimensions whose referenced walls
and openings all belong to the assembly. Each copied dimension uses the
destination plan and keeps its layout and offset. Its references point to
the copied elements. Partial dimensions and authored rooms stay with
the source.
The headless desktop regression exercises the dimension preview and copied
references in a cropped, rotated alternate plan at 100% and 150% scaling.
The preview leaves the model unchanged until a valid placement. Escape
cancels the placement and leaves the assembly on the project clipboard.

Select walls in the source floor plan and choose **Copy assembly**. Open a
floor plan on another level in the same building and choose **Paste aligned**.
The preview uses the destination plan. Choose any optional room and ceiling
dependencies, then apply the paste to create a new assembly at the source
world XY in one undoable step.

The assembly clipboard belongs to the open project session. Each paste
allocates new IDs and remaps annotation and hosted-element references.
With the pointer over the idle floor-plan canvas or focus on the canvas,
use **Ctrl+C** and **Ctrl+V** on Windows and Linux or **Command+C** and
**Command+V** on macOS. Paste starts point placement on the same level and
an aligned preview on another level. Text fields and active tools retain their keyboard
input. With an empty system clipboard, keep Ctrl or Command held until
you release V. The toolbar actions are also available.
The clipboard survives switching plans and pasting to multiple levels.
Changes to the source level, its plan settings, or shared project definitions
can require copying the assembly again before pasting.
Both desktop DPI tests exercise paste after a plan switch, repeated pastes
with fresh IDs, source-change rejection, undo/redo, and document replacement.

## Copied assembly

- Selected wall geometry and metadata, including wall-type assignments and
  effective lifecycle.
- Every hosted opening, including one not currently visible in the plan. Typed
  definitions, instance overrides, swing/hinge, pane settings, open state, and
  clearance locks are retained. Legacy openings with an implicit phase keep it
  implicit so a copied opening on a newer wall remains valid.
- Wall joins only when every member is selected. Join IDs and wall references
  are remapped to the copied assembly.
- Opening tags associated with the copied openings in the active plan. Their
  IDs, opening references, label presets, and positions are remapped/translated.

IDs are allocated once when the draft begins, so repeated pointer previews use
the same identities. Preview candidates are isolated and disposable. Commit
preflights the document, native wall/opening geometry, collision envelopes,
room-boundary preservation, and plan regeneration before publishing one
transaction.

## Limits

Copy is deliberately narrower than general CAD/BIM duplication:

- Copy operates on native straight and circular walls on one active floor-plan level.
  Aligned cross-level copy uses one existing floor plan per destination level.
- The source walls must be visible and inside the plan crop; joined walls must
  be selected as a complete group.
- Copies that overlap existing walls or one another are rejected. Hosted
  openings must remain valid on the translated hosts.
- Aligned cross-level copy supports eligible dimensions and optional rooms
  with active-plan room tags. Existing room boundaries must remain valid.
- Mixed-level selections, arbitrary plugin entities, and copies
  routed through an installed Wall worker are unsupported.
- At most 4,096 dependent openings, joins, annotations, and rooms are accepted.
  Coordinates are bounded to ±1,000,000 m.

## Automated evidence

`crates/os-ui/src/plan_workspace/wall_set_copy_tests.rs` exercises real egui
frames at 1280×800/100% and 1000×650/150%. It verifies preview isolation and
stable IDs; joined geometry; typed doors/windows, type assignments, tags,
clearance locks, and implicit lifecycle; collision/partial-join rejection;
snapping; cancellation and stale-selection revocation; one-step undo/redo; and
save/reopen. These tests do not constitute native-window visual or production
workflow qualification, and the feature does not imply Revit parity.

`crates/os-ui/src/plan_workspace/wall_level_copy_tests.rs` adds two real-egui
acceptance tests at both profiles. These use the visible toolbar action, chooser,
destination preview and Apply/Cancel controls with a joined enclosure, typed door
and window, instance overrides and clearance locks. They check exact source
preservation, aligned geometry, destination selection and plan picking, split
scene regeneration, remapped dependencies, excluded annotations, history and
save/reopen. Rejection coverage includes invalid/missing/same-level/other-building
targets, reflected ceiling plans, partial joins, occupied destination geometry,
vertical overlap, Escape and changed selection/view/document. An opt-in installed
guest test checks provider rejection and revocation of an already prepared copy.

The source-preservation test exposed clearance settlement rewriting an untouched,
valid source offset due to floating-point rounding. Settlement now preserves
unchanged accepted offsets; host-length, width and lock edits still solve their
constraints. `crates/os-document/tests/opening_clearances.rs` covers that regression.

## Linear wall-assembly arrays — 2026-10-23

Choose **Array walls** with 1–64 selected visible native straight or circular walls on one
floor-plan level. The total instance count includes the source and is limited to
2–32, further bounded so no more than 64 walls or 4096 dependent openings, joins,
active-plan tags and clearance locks are added. Two clicks define the per-instance
spacing vector; the existing exact distance/angle fields and plan snaps apply.
Repeat *n* is translated by *n* times that vector.

Each copy receives independent IDs and remapped wall/opening/join/tag references.
The source stays unchanged; typed opening data, assignments, lifecycle and
clearance locks are retained. Preview draws every copy without mutating the model,
scene or history. A checked isolated regeneration and drawing preflight precede
one undoable transaction. Collisions between repeats or with existing geometry,
partial joins, room-boundary changes, invalid spacing and stale/cancelled contexts
reject the whole array. Copied tee branches are derived from the copied host's
exact station point. Installed Wall-provider batches are not supported; no schema
or protocol changed.

`crates/os-ui/src/plan_workspace/wall_assembly_array_tests.rs` covers the two
desktop DPI profiles, typed doors/windows, active-plan tags, locks, stable preview,
one-step undo/redo, save/reopen, split 2D/3D regeneration, exact non-cardinal tee
contacts, aggregate budgets, late-copy collision, room-boundary protection,
snapping, Escape/stale-selection cancellation and ordinary canvas panning. This
is automated headless evidence, not native-window visual qualification. The array
is static rather than a persistent associative Revit array, and other entity kinds
remain outside its scope.

## Static radial wall-assembly arrays — 2026-10-23

Choose **Array walls → Radial**, set the total count and signed **Angular step
(°, signed)**, then click a snapped pivot in the plan. The next canvas click
applies the preview. Positive angles rotate counterclockwise in world XY;
negative angles rotate clockwise. Switching Linear/Radial clears the base/pivot
so the next click defines it again. Escape cancels; array input owns the pointer
until completion or cancellation, after which ordinary canvas dragging pans.

Repeat *i* rotates the original assembly by *i × step* around the pivot. The
step must be finite and nonzero, and `(count − 1) × abs(step) < 360°`. Existing
eligibility and budgets apply: 1–64 visible native straight or circular walls on one level,
complete joins, 2–32 total instances, at most 64 added walls and 4096 added
openings/joins/active-plan opening tags/clearance locks. Each repeat has stable
fresh IDs throughout preview; each transformation starts from the source rather
than accumulating the previous rotation. Active-plan opening tag positions
rotate too. Tee branch contacts use the transformed host's exact stored station.

A circular repeat rotates its center and start angle about the pivot while
carrying its radius, signed sweep and hosted opening stations through unchanged.
The tested clockwise major arc crosses the start-angle wrap and keeps its
hosted windows at the rotated positions in both desktop DPI profiles.

The full candidate retains the copy dependency policy: source elements and
metadata remain intact, rooms/room tags/dimensions/other-view tags are not
cloned, and accepted room boundaries must remain unchanged. Existing-wall and
repeat-to-repeat collisions, including a collision in the last repeat, reject
the entire candidate. Preview is isolated from the live model, scene and history.
Commit preflights regeneration and drawing budgets, applies one transaction and
regenerates committed 2D/3D. Installed Wall-provider batches fail closed, including
revocation of a draft after provider replacement. No schema, storage or plugin
protocol changed. These are static independent copies; associative array
constraints, curved/mixed-level hosts and arbitrary entity arrays remain
outside this array increment. Native same-level wall assembly groups now have
separate, partial document/model support; see [native model groups](native-model-groups.md).

`wall_assembly_radial_array_tests.rs` adds headless real-egui acceptance at
1280×800/100% and 1000×650/150% for signed steps, a snapped pivot in a rotated
plan, preview isolation/stable IDs, typed doors/windows and overrides, wall
assignments/lifecycle, clearance locks, tag rotation/exclusion, source preservation,
pointer ownership, cancellation/stale context, invalid release, one-step history,
save/reopen and split scene regeneration. Additional cases cover large coordinates,
invalid angles/counts, overlapping copies, late-repeat collision, exact non-cardinal
Tee contacts and room protection. An opt-in installed-guest test exercises batch
refusal and provider-change revocation. Native-window visual QA remains open.

Prior copy/level-copy validation (before this radial increment):

- `cargo test -p os-ui --lib --all-features --locked --offline wall_set -- --test-threads=1` — 9 passed. The installed-provider test was ignored in that run and passed separately with `OPENSTRUCTURE_WALL_TEST_PLUGIN` pointing to `outputs/rust-wall-install` and `--ignored`.
- The document opening-clearance suite passed all 5 tests.
- `cargo test --workspace --all-features --locked --offline --target-dir work/completion-build -- --test-threads=1` passed after integration.
- Workspace Clippy with all targets/features and warnings denied, formatting, and `git diff --check` passed.

Native-window visual or production workflow qualification is not claimed.
