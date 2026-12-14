# Native hosted doors and windows

## Enter opening dimensions

Choose [plan units](plan-wall-edit-gestures.md#choose-plan-units) to
change door and window width, host offset and clear spacing readouts.
For example, `0.8255` displays as `2'-8 1/2"` in feet and inches.

For a door or window, enable **Exact width** and type `2'-8 1/2"`.
Choose **Exact position → From end**, enter `2.5 ft` and enable
**Lock clearance**. The opening is 0.8255 m wide with a 0.762 m gap
from the far jamb to the wall end. Preview on a wall before clicking.
Undo removes the opening and its lock together.

[Feet and inches](plan-wall-edit-gestures.md#enter-feet-and-inches) also
work in instance and type dimensions, batch size and station adjustments,
editable spacing and array distances. Enter a plain number for metres.
Swing angles, sliding fractions and array counts retain their existing units.

## Locate an opening

Press **Ctrl+F** and enter a mark to [locate a door or window](native-project-browser.md#from-a-mark-to-a-drawing).
The opening result centers a visible symbol. If every floor plan on
the host level hides it, the visibility review opens on that instance.
Tag results open the owning drawing. Flip controls move clear of visible
opening tags where space permits.

Select an opening and type **BX** to [clip the surrounding wall and
floor in 3D](native-selection-box.md#inspect-an-opening-with-its-surroundings).
For a missing plan symbol, **Why hidden? → Selection box** works directly
from the review.

Use [Inspect in 3D](native-3d-visibility.md) to see an opening alone or
with its wall, face either side and read the resolved dimensions. This
also works from the review of a missing plan symbol.

[Isolate a door or window](native-temporary-visibility.md#try-it-with-doors-and-windows)
to edit it in a busy plan. For a missing symbol, **Hide/Isolate → Why hidden?**
checks the active floor against the current drawing. To pick the missing
symbol first, use [Reveal hidden openings](native-temporary-visibility.md#reveal-hidden-openings-on-the-plan).

## Direct linked-elevation head and sill handles

Linked Elevations now offer an explicit **Move opening** button for one selected,
visible native rectangular opening on a straight host. Body dragging preserves
the grab offset and dimensions: doors move horizontally, windows horizontally
and vertically. Only changed typed-window sill is pinned; existing width/height
pins and all other instance properties are retained. Exact no-op preserves
serialized parameters/history. Resize grips win their hit disks; canvas pan
remains available. Full disposable previews and guarded single-command release
share the existing validation and stale-context contracts. See
[Move opening](native-elevations.md#move-opening) for scope and test coverage.
The prior full-suite 547 passed / 18 failed / 5 ignored result predates jamb
handles and this move tool; no full-suite rerun is claimed here.
Move validation on E: (offline/locked, incremental=false): default-feature
`elevation_` filter **21/21 passed**, all-feature os-ui compile check passed,
and scoped rustfmt check passed. This includes four move test functions and
the existing jamb/head/sill regression tests.

Linked Elevations also expose Start/End jamb grips on visible nominal vertical
edges (10 logical px hit, 6 px visual), suppressed where grip hit areas overlap.
Horizontal drag keeps the opposite jamb and height/sill fixed; Start edits
offset+width and End edits width only. Typed edits pin only changed width; legacy
edits retain their existing definition. Exact return-to-origin is a no-op.
Visible other jambs and wall ends use the existing snap preferences and 12 px
tolerance. Invalid host fit, overlap, clearance locks or component geometry
reject the candidate without correction. The guarded disposable preview and
atomic release path are shared with head/sill edits. Both-DPI jamb tests are in
`elevation_resize_tests.rs`. On 2026-10-23 the all-feature `elevation_` filter
passed 17/17 and `plan_workspace::elevations::tests` passed 11/11. An earlier
full serial `os-ui` run on the head/sill-only baseline had 18 failures among 570
tests; it was not rerun after adding jamb handles. See the
[validation record](native-elevations.md#start-and-end-jamb-handles).

In a linked wall Elevation, select one visible native opening and drag its head
handle to change height while keeping sill fixed. Windows also expose a sill
handle that keeps head fixed; doors remain level-bound. The disposable preview
rebuilds the host aperture, component geometry and elevation dimensions without
changing the document or 3D. Valid release commits one `UpdateOpening`, preserving
identity and untouched properties. Typed edits pin only changed dimensions;
returning to the starting geometry preserves exact inheritance/pins and history.

Visible nominal head/sill and host base/top elevations support 12-logical-pixel
snapping under the shared controls, including midpoint-only snapping. The edited
opening and cropped references are excluded. Invalid candidates and stale or
canceled drags leave the opening unchanged; canvas body dragging still pans.
This requires a straight host and rectangular aperture. Schema/storage/plugin
contracts are unchanged. See [interaction, guards, tests and remaining limits](native-elevations.md#direct-head-and-sill-handles).

## Direct plan pose handles (schema 80 / API 61, unchanged)

Select one visible opening in an authored FloorPlan and choose **Adjust opening
pose** at the upper-right of the canvas. A single transient handle replaces center/jamb
and flip controls: the free door/casement edge or the moving Start sash edge.
Drag for a disposable preview and release to apply one **UpdateOpening** and exit
the mode. Escape exits without an edit. Numeric pose entry and **Reset to
Default** remain in Properties. The handle is not an exported mark or a semantic
pick/snap target.

The bounded scope is rectangular Single/Paired doors and Casement/Sliding windows on
straight native hosts, following `supports_open_state`. Production primary-bay,
frame, pane/track and side-lite geometry determines the pivot, free edge and
travel; nominal width is never substituted. Door hinge/swing, reversed or rotated
hosts, dimension pins and supported moving accessories retain their existing
meaning. Angular drag accumulates unwrapped signed changes between pointer
samples, so crossing the opposite ray does not jump between clamped endpoints.
It uses a captured grab offset; Sliding
projects displacement onto its movement axis. Angles clamp to 0–90° and travel
to 0–1. Shift quantizes to 15° or 0.1. Endpoint/intersection snaps are not used.
Acquisition and release too close to an angular pivot are rejected.

Only `open_state` changes. Returning to the initial effective pose preserves the
original representation, including `Default`, without adding history. Each
candidate validates the disposable model and production component/accessory
meshes. Preview replaces only that opening's plan symbol; model, cached drawing,
apertures, dimensions, schedules, materials, history and 3D remain untouched until
commit. Committed state follows existing plan/cross-view/sheet/PDF regeneration.

The Rehost snapshot guard binds selection/opening, document session/revision,
view/settings, provider activation/signature and drawing identity. Camera,
canvas and pointer-to-handle offset are captured at press. Escape, focus/pointer
loss, hidden/stale selection, competing tools/modals and camera/layout changes
cancel without a pose edit. Pointer ownership survives cancellation through
release. Category, phase, instance hiding, range, crop and canvas visibility
govern eligibility.

For paired doors, **Active leaf** and **Inactive leaf** select the free-edge handle
before acquisition, including when both leaves are closed and their free edges
coincide. Active/inactive identity follows the production clear leaf geometry
through hinge reversal, frame deductions and either side lite. The selection is
captured at press; switching leaves discards the drag and requires a fresh press.
The selector stays within the canvas without changing its bounds. Releasing onto
it cancels the pending pose edit. The acquisition radius remains 10 logical px.

Only the chosen effective angle changes. A changed `Default` or shared
`DoorAngle` becomes `DoorPairAngles`, preserving the other leaf's effective angle.
Returning to the original pose retains the exact original state representation
and creates no history. Existing ActiveLeaf/InactiveLeaf accessories retain their
identities and follow committed geometry. Model, host aperture, dimension pins,
materials and 3D stay unchanged during preview; one guarded release regenerates
committed geometry. No schema, native API, package or provider protocol changes.

Paired-leaf acceptance adds equal/unequal leaf geometry, closed-pair selection,
both display profiles, independent/default/shared states, accessorized preview,
undo/redo/reopen, Shift quantization, angular crossings/retracing, hit radius and
split canvas ownership. The cancellation and visibility matrices now exercise
paired doors alongside existing single doors and operable windows. Paired
windows, curved/profiled pairs, dual-leaf dragging, collision solving, animation,
family constraints and IFC changes remain outside this increment.

Evidence: `os-ui/src/plan_workspace/opening_pose_tests.rs` uses real egui events at
1280×800/100% and 1000×650/150% for rotated/reversed hosts and handing,
frames/lites/pins/accessories, painted preview versus committed symbols, solid
edge agreement, Default/explicit/no-op, endpoints/intermediate values, grab
offset, Shift, opposite-ray crossings in both directions and retracing,
stale/cancel/invalid input, eligibility and one-step
undo/redo/reopen. `pose_handle_analytic_clear_bays_tracks_frames_and_all_door_handings`
in `os-geometry/src/openings.rs` independently checks angular and sliding math
with and without frames and either side lite.

M01.10 remains partial. Curved/profiled paired-leaf handles, multi-selection,
animation, collision/clash solving, persisted constraints, native-window visual
acceptance and physical-print qualification are excluded. This increment changes
no schema, native/generic API, family/package, container or issue-bundle version
and makes no Revit-parity claim.

Paired-leaf validation (2026-10-24, E: checkout):

- Build environment: `CARGO_TARGET_DIR=E:\fkey labs second drive\OpenStructure\target-overhead`,
  `CARGO_INCREMENTAL=0`; `TEMP` and `TMP` point to that target directory's `tmp`.
- `cargo test --offline --locked -p os-geometry --lib openings::tests -- --test-threads=1`:
  **12 passed**, including paired handle/panel-edge agreement and Single/Casement/Sliding regressions.
- `cargo test --offline --locked -p os-geometry --test paired_leaf_accessories -- --test-threads=1`:
  **1 passed**, including both leaf attachments, handings, host directions and side lites.
- Coordinator rerun: `cargo test --offline --locked -p os-ui --lib paired_pose_ -- --test-threads=1`:
  **4 passed**, including both DPI profiles, selector cancellation, preview isolation,
  independent leaf angles, one-step history, save/reopen and accessory motion.
- `rustfmt --check --edition 2024 --config skip_children=true` for the geometry
  pose and UI pose/test files: passed.
- `cargo clippy --offline --locked -p os-geometry -p os-ui --lib -- -D warnings
  -A clippy::suspicious-assignment-formatting -A clippy::collapsible-if
  -A clippy::large-enum-variant -A clippy::manual-checked-ops`: passed. These are
  four unrelated existing lint classes.
- Scoped `git diff --check`: passed. Workspace-wide tests were not rerun.
- Pointer acceptance compares the committed free edge with the requested pose to
  **0.001 logical px**. A 37-degree inactive-leaf target produced 37.000106 degrees
  through f32 egui pointer coordinates; imposing an absolute 0.0001-degree
  tolerance incorrectly rejected that subpixel-equivalent result. The untouched
  leaf angle, instance fields, no-op representation and history remain exact checks.

Validation (2026-10-11):

- `cargo test -p os-ui --lib plan_workspace::opening_tests --locked --offline -- --test-threads=1`:
  final feature-enabled run: 86 passed, 13 failed, 0 ignored (165.62 seconds).
  All five pose tests passed; the 13 failures exactly match the isolated baseline
  below, including failure locations and canvas coordinates.
- `cargo test -p os-ui --lib opening_pose_tests --locked --offline -- --test-threads=1`:
  5 passed, including continuous-angle retracing, endpoint release and unchanged
  canvas bounds at both DPI profiles.
- `cargo test -p os-ui --lib pose_handles_unwrap_opposite_ray_both_directions_handing_and_shift --locked --offline -- --test-threads=1`:
  1 passed independently.
- `cargo test -p os-geometry --lib pose_handle_analytic_clear_bays_tracks_frames_and_all_door_handings --locked --offline`:
  1 passed.
- `cargo check -p os-ui --all-features --locked --offline`: passed.
- `cargo clippy -p os-ui -p os-geometry --all-targets --all-features --locked --offline --no-deps -- -D warnings`:
  blocked by six existing warnings in text-note/section-drafting tests,
  `opening_lengths.rs`, the drafting snapshot enum in `plan.rs`, and the
  annotation-crop block in `plan_workspace.rs`; none in the pose code.

Baseline: the existing opening suite independently
reproduced 13 failures with pose validation, input and the canvas action disabled
in a temporary build. Those hooks were restored after that build. The command
was `cargo test -p os-ui --lib plan_workspace::opening_tests --locked --offline -- --test-threads=1 --skip opening_pose_tests`:
81 passed, 13 failed. Only the five new pose tests were excluded from this
baseline; no existing assertions or fixtures were changed. Runs use workspace
`TEMP`/`TMP` for archive tests and execute serially to avoid Windows linker locks.

The baseline failures are listed below relative to `plan_workspace::opening_tests`.
Seven fail because fixture points fall outside the 150% canvas; six cannot find
the expected painted controls or spacing labels.

- `arc_opening_tests::arc_window_flip_fields_geometry_and_history_both_dpis`
- `draw_opening_width_invalid_release_and_stale_press_ownership`
- `opening_jamb_hidden_crop_and_host_level_visibility`
- `opening_jamb_preview_aperture_and_single_update_history`
- `opening_jamb_rejects_effective_frame_fit_and_start_side_overlap`
- `opening_rehost_preview_commit_history_and_both_host_regeneration`
- `opening_spacing_tests::clearance_lock_spacing_ui_geometry_history_unlock_and_neighbor_guard`
- `opening_spacing_tests::opening_spacing_arc_cancel_invalid_and_stale_context`
- `opening_spacing_tests::opening_spacing_arc_exact_station_graphic_commit_and_history`
- `opening_spacing_tests::opening_spacing_editor_stale_context_and_changed_reference`
- `opening_spacing_tests::opening_spacing_exact_preserved_fields_history_all_profiles_and_references`
- `placement_orientation_tests::copied_orientation_is_relative_preserves_source_and_double_toggle_keeps_nullable_pins`
- `placement_width_tests::exact_width_type_change_repeat_and_snapped_center`

Schema 77 / family 10 adds bounded Length/Scalar project formulas for shared
type dimensions and authored extrusion X/Y/depth/normal offset. Instance pins,
host restrictions and stable solid ownership remain in force. See
[typed parameter formulas](native-parameter-formulas.md) for migration, editor,
package and cross-view evidence and remaining M02/M03 scope.

## Paired-leaf accessories (schema 73 / family 9)

The Solids editor offers **Active leaf** and **Inactive leaf** for rectangular
paired doors on straight hosts. Each profile uses its leaf's clear width after
outer frame and side-lite insets and the clear door height. X runs from hinge
to free edge; positive normal follows that directed axis's left normal. Exact
position, depth and normal offset follow the existing independent leaf poses.
Changing handedness swaps host ends while preserving active/inactive identity.
Opening-fixed solids remain stationary. PrimaryPanel remains single-leaf only;
changing Single/Paired requires explicit accessory reassignment before Apply.

The 16-solid budget, material provenance and opening-owner picking are retained.
Draft preview never mutates the model or live scene; Apply preflights all instances,
including hidden and dimension-pinned placements, as one undoable type edit.
Plan, 3D, section, elevation, facade and linked sheet/PDF share the resulting geometry.
Schema 72→73 and package 8→9 advance family 8→9 without changing old attachment
values, identities or poses. New leaf attachments or paired accessory definitions
disguised as legacy wires are rejected. Native transport requires API 54/schema 73;
container 2 and generic API 2 stay unchanged.

No curved hosts, nonrectangular parents/cuts, nested families, voids, formulas,
hardware catalog or clash solving are added. IFC still rejects authored solids.
Focused checks and exact commands: [paired-leaf validation](paired-leaf-validation.md).

## Moving-sash accessories (schema 72 / family 8)

The Solids editor now offers **Moving sash** for rectangular Casement windows
and **Moving Start sash** for rectangular Sliding windows on straight hosts.
The normalized profile uses the clear sash frame after frame and side-lite
insets. Casement accessories rotate about the same Start hinge as the sash;
Sliding accessories use track 0's width, normal centre and committed travel.
The entire solid, including metric depth and normal offset, follows that pose.
Parent effective depth and pane position remain authoritative with narrow lites
and dimension pins. Opening-fixed accessories stay stationary; `PrimaryPanel`
retains its existing single-door / Fixed-window meaning and is not silently
converted when changing operation. An incompatible attachment blocks Apply.

Accessories remain type-owned; committed opening state remains instance-owned.
The existing 16-solid budget, profile/depth/offset bounds, all-instance preflight,
single undo transaction and draft Escape/session/revision guards are unchanged.
A hidden invalid placement blocks the whole type update. Opening UUIDs, pins,
apertures and nominal schedule dimensions are unchanged. Shared production solids
feed 3D/section/elevation/facade and plan contours feed linked sheet/vector PDF,
retaining solid/material provenance and opening-owner picking.

Schema 71→72 and package 7→8 explicitly advance family 7→8 without changing old
attachment values. New attachment/operation semantics in old-version payloads
are rejected. That increment required API 53/schema 72; container 2 and
generic API 2 are unchanged. Family 9 adds paired leaves above. End-sash attachments, curved hosts,
nonrectangular parents and IFC family export remain unsupported. This is bounded
accessory authoring, not Revit parity or general constrained family modelling.

Focused validation: 12 new tests, including 864 analytic poses and both-DPI egui
acceptance; the all-feature opening UI regression selection passed 241 tests.
Model/document/geometry/storage checks, native API gates, warning-denied Clippy
and changed-file formatting passed. Exact commands/results, changed files and
limits are in [moving-sash validation](moving-sash-validation.md). Full-workspace
validation is intentionally reserved for the coordinator.

## Authored additive profile solids (schema 67 / family 7)

In the opening type editor choose **Solids…**. Add, duplicate, rename or delete up
to 16 independently closed extrusions. Each has a type-local stable UUID, a simple
3–32-vertex width/height-fraction profile, metric X/Z position, exact 1–500 mm
depth, centre-plane normal offset within ±500 mm and optional project material.
Drag profile vertices or edit their fractions numerically; insert/remove vertices
with the existing profile tools. Depth is exact, not capped to the host. Every
resolved edge must be at least 1 mm and the positioned profile must fit its frame.

**Opening fixed** uses the full opening's start-jamb/sill frame and wall-left
normal, independent of leaf pose. **Primary panel** uses its clear primary panel
frame, including frame/lite insets and pane position; for a door it follows the
actual hinge-to-free-edge direction, swing and committed angle. Positive normal
is the directed panel's left normal. The parent effective depth is shared with
two-bay pane geometry, including narrow lites and instance size overrides.

The initial family-7 increment supports single rectangular doors and Fixed
rectangular windows on straight native hosts; family 8 adds the moving-sash scope
above and family 9 adds paired leaves. Curved hosts and nonrectangular parent panels are explicitly
rejected when additions are present. Additions neither enlarge the host cut nor change nominal schedule
dimensions. They are independent solids, not Boolean unions; touching/overlap is
not a constraint or clash-solving system. No nested families, void operations,
revolves, sweeps, lofts, formulas or constrained sketches are introduced.

Preview is draft-only. Apply preflights every affected placement (including hidden
ones), then changes the type in one transaction. Invalid Apply keeps the draft
and leaves model/history/3D untouched. Escape, Cancel and stale document revisions
discard drafts. Instance UUIDs, hosts, dimension pins and clearance locks remain
unchanged. Type duplication and package import allocate fresh solid identities.

The shared closed-solid evaluator supplies 3D, section, wall-local elevation and
world facade. Plan derives bounded cut/projected contours from those solids,
including concave profiles; material and solid provenance accompany owner-level
opening selection. Linked sheet/PDF uses the same vectors. Native per-opening and
view-wide geometry budgets fail closed. IFC explicitly rejects authored additions,
even on unused types, rather than omitting them.

Evidence: model/document/storage `tests/opening_extrusions.rs`, frozen schema-66
and package-5 fixtures, `os-geometry/src/openings_section_tests.rs`,
`os-ui/src/opening_extrusion_tests.rs` and the package-import collision test.
Egui authoring is exercised at 1280×800/100% and 1000×650/150%; numeric values in
the harness are partly assigned to drafts, so this is not full keyboard-entry or
native-window/physical-print qualification. General family authoring remains partial.

Doors and windows host on straight native walls and native circular-arc walls.
Curved hosts use analytic centerline stations and radial per-layer apertures,
not chord approximations. Splines and plugin-defined host paths remain
unsupported. See [native wall paths](native-wall-types.md#circular-wall-centerlines-schema-54).

## Paired hinged doors (schema 58)

Native door types may use either `Single` or `Paired` hinged leaves. For a pair,
the type editor accepts the active leaf's width in metres; the model stores its
fraction of the clear primary bay so the split follows dimension changes. Each
leaf must resolve to at least 1 mm. Paired doors require a straight native wall,
a rectangular component, and a full rectangular host cut. Windows remain
single-leaf. Side-lite composition remains independent: the pair splits only
the clear primary bay after the lite, mullion, and frame regions are resolved.
The two leaves meet without an added central mullion or gap and share the door
panel material.

Each leaf has an independent 0–90° instance angle. The existing single-door
`DoorAngle` state maps to both leaves when a type is changed to paired; new
paired instances default to both leaves at 90°. Hinge reversal exchanges which
end hosts the active and inactive leaf; swing reversal applies to both. The
plan swing lines/arcs and generated 3D panels use the same resolved leaf
geometry. Preview remains model-neutral and 3D regenerates after commit.

Changing a paired type back to `Single` must explicitly reset affected
paired-angle instance states to `Default`; that reset and the type edit are one
undoable operation. Curved-host, sculpted-component, partial-cut, and window
pairing are rejected rather than approximated. IFC import/export explicitly
reject paired doors because this exchange subset does not preserve two-leaf
identity and independent angles.

Schema 57→58 adds `OpeningFamily.door_leaves` in family version 6. Existing
types migrate to `Single`, preserving placed poses. Native guests require API
39/schema 58; `.osot` packages advance to version 5, migrating v4 types to
`Single`. Container 2, generic API 2, and the IFC dialect version are unchanged.

## Per-instance opening poses (schema 57)

Select an eligible native opening and use **Edit opening properties → Opening
state**. Door angle is 0–90°; Sliding fraction is 0–1; Casement angle is 0–90°.
Default retains the prior door pose (90°) and closed window geometry. Sliding
moves the Start sash toward End, leaving the End sash in place. Casement hinges
at the clear Start jamb and rotates toward the host's local positive normal.
These are static committed poses, not animation.

Poses are supported for doors and for Sliding/Casement windows with rectangular
components on straight native hosts. Fixed windows, curved hosts, legacy or
custom-profile components remain at their existing pose; the editor reports
unsupported cases. The plan symbol and generated 3D sash share the same pose
math. Preview is disposable; Apply preflights geometry and commits one undoable
transaction. Cancel, Escape, stale-document context and invalid geometry leave
model/history unchanged. Applying a pose retains the opening UUID, dimensions,
host cut, wall quantities and assignments; 3D regenerates on commit. The model
schema and full-model plugin API advance; the container, opening-family package
format and generic-plugin protocol are unchanged.

Schema 56→57 inserts `Default` for existing instances. Full-model native guests
require API 38/schema 57; generic API 2, container 2 and package formats remain
unchanged. Focused evidence is in `os-storage/tests/opening_states.rs`,
`os-geometry/src/openings.rs`, `os-ui/src/opening_tools.rs`, and the desktop
acceptance `opening_pose_editor_apply_cancel_and_history_at_both_dpis`.
`opening_copy_preserves_instance_and_type_on_another_wall` also verifies that
non-default door and Sliding poses survive copy.

Validation for the pose increment: `cargo test --workspace --all-features
--locked --offline --quiet` passed (427 `os-ui` library tests, 4 ignored, plus
the remaining workspace tests and doctests); warning-denied workspace Clippy,
formatting and diff checks passed. The desktop egui acceptance ran at both DPI
profiles stated above. Coordinate-by-coordinate plan-symbol/mesh assertions,
direct non-default rehost pose, and native visual/print QA remain follow-up
coverage.

## Shared project Length parameters (schema 56)

Open **Manage → Project Length parameters…** to create, rename, edit,
duplicate or delete named metre values. The manager lists affected types and
dimensions, counts placed uses and previews effective changes. Apply commits all
staged edits in one transaction; Cancel/Escape or a changed document discards the
draft. Referenced deletion is rejected with use information. Duplicate makes a
new UUID; rename keeps the existing UUID. The project limit is 64 parameters.

In **Manage opening type… → Lengths…**, each width/height and window-sill selector chooses
a project parameter or a type literal. The effective value appears beside the
selector. Doors keep zero sill. A shared value can drive several types and
dimensions. Resolution is `instance pin → project parameter → type literal`;
equal-default instance pins remain pins and Reset resumes inheritance. Unbinding
freezes the current resolved value; type duplication retains bindings. Inactive
type literals remain stored and are not used to validate family proportions.

Preview and Apply use the document candidate evaluator. Candidates resolve all
types, including unplaced ones, settle host-end clearance locks, and validate
placements before publication. The UI preflights component and host meshes.
Invalid size, family, host-fit, overlap or clearance changes leave model/history
unchanged. Parameter-only edits invalidate dependent types, openings, hosts,
drawings, tags, schedules and sheets; preview leaves the live scene unchanged.

Native persistence uses schema 56 and full-model plugin API 37 at that feature
milestone; current persistence is schema 74/API 55. Generic API 2
stays unchanged. Package v4 preserves referenced shared parameters with visible
copy/remap previews. IFC export rejects these semantics explicitly. Formulas,
reporting parameters, other categories, arbitrary instance bindings and package
dependency reuse controls remain outside this increment. See the coverage ledger
for exact automated evidence and remaining visual/print QA.

Implementation files for this increment (paths relative to the repository):

- Model/resolution/accounting: `crates/os-model/src/opening_lengths.rs`,
  `crates/os-model/src/lib.rs`, `crates/os-model/src/openings.rs`,
  `crates/os-model/src/memory.rs`, `crates/os-constraints/src/lib.rs`.
- Candidate transactions: `crates/os-document/src/lib.rs`,
  `crates/os-document/tests/opening_lengths.rs`.
- Persistence/packages: `crates/os-storage/src/lib.rs`,
  `crates/os-storage/src/opening_type_package.rs`,
  `crates/os-storage/tests/opening_lengths.rs`,
  `crates/os-storage/tests/opening_type_package.rs`,
  `crates/os-storage/tests/opening_clearances.rs`,
  `crates/os-storage/tests/common/mod.rs`, `crates/os-storage/tests/room_materials.rs`.
- Desktop: `crates/os-ui/src/opening_lengths.rs`,
  `crates/os-ui/src/opening_type_tools.rs`, `crates/os-ui/src/opening_family_editor.rs`,
  `crates/os-ui/src/opening_tools.rs`, `crates/os-ui/src/opening_type_package_ui.rs`,
  `crates/os-ui/src/palettes.rs`, `crates/os-ui/src/ribbon.rs`, `crates/os-ui/src/lib.rs`,
  `crates/os-ui/src/desktop_tests/opening_length_tests.rs`,
  `crates/os-ui/src/desktop_tests/opening_type_package_tests.rs`,
  `crates/os-ui/src/desktop_tests/opening_tag_tests.rs`.
  The full-suite floor-pan test also waits for its asynchronous redraw in
  `crates/os-ui/src/plan_workspace/floor_tests.rs`.
- Compatibility: `crates/os-ifc/src/writer.rs`, `crates/os-plugin-api/src/lib.rs`,
  `crates/os-plugin-host/src/lib.rs`, `crates/os-plugin-host/tests/wasm_transport.rs`,
  `plugins/walls/src/lib.rs`, `plugins/walls/plugin.toml`,
  `fixtures/wasm-probe/plugin.toml`, `fixtures/wasm-probe/probe.wat`.
- Documentation: this file, `docs/native-opening-type-packages.md`,
  `docs/2d-coverage.md`, `docs/file-format.md`, `docs/plugin-api.md`.

This list identifies the shared-Length changes; the checkout also contains
earlier uncommitted work in several of these files.

## Equal spacing across multiple openings (schema 116)

Select **2–256 doors or windows** on one straight or circular wall in a
floor plan. The selection can mix doors and windows, typed and legacy
instances, and different widths. In **Properties → Equal spacing…**, choose
how to measure the span.

| Choice | What moves | What stays fixed |
| --- | --- | --- |
| Include both wall ends | All selected openings | The two wall ends define the available length. |
| Between outer openings | The selected openings inside the span | The first and last openings act as anchors. Select at least three openings. |
| Release equal spacing | No geometry changes | The current positions remain when the selected series are released. |

The preview shows the number and length of the equal gaps. **Apply spacing**
saves the relationship in one undo step. Escape or a stale selection cancels
the draft. Changes to the host length, effective widths or anchor positions
then update the affected openings in the same transaction. An opening's
identity, type, handing and existing tag reference remain intact. The 3D
scene updates after commit.

For example, two 1.2 m windows and a 0.9 m door occupy 3.3 m of a 9.3 m
wall. **Include both wall ends** leaves four gaps of 1.5 m. A 1 m extension
adds 0.25 m to each gap. On a circular wall the same measurement follows
the signed centerline from Start to End, including major arcs.

**Editing a series**

- Drag a jamb in plan or on a supported elevation. The other openings
  redistribute so the dragged jamb reaches the selected station.
- For **Between outer openings**, move an anchor or select it and click
  the temporary EQ dimension facing the adjacent member. Enter a clear
  distance in metres and press Enter. A free anchor moves by the change
  in gap multiplied by the number of gaps. The opposite anchor stays put.
- Interior EQ dimensions are read-only. A reference to a hidden or
  unrelated jamb does not qualify for an EQ label. Each member retains
  its original position in the series when widths change.
- To remove the relationship from one selection, open a driven member's
  **Edit opening properties**, check **Release equal spacing** and apply.
  This releases the entire series. A multi-selection can release several
  series using **Equal spacing…**. Independent anchor locks remain.
- **Edit selected instances → Space evenly along host** remains a one-time
  operation. **Keep centered** handles a single opening.

The model reserves at least 1 mm in each gap. An opening outside the
selection stays where it was. Overlap, insufficient span, a conflicting lock,
an incomplete series or an attempt to drive another series from a driven
member rejects the edit. Release the series before moving its interior
members independently, rehosting them or splitting their wall. Grouped
members cannot be edited independently. Copying a complete wall assembly
or capturing a group remaps the anchor identities.

The `equal_gaps_` tests cover both span choices, conflict rollback, type and
instance widths, host edits, typed anchor distances, group remapping,
save/reopen and IFC metadata. Headless desktop cases use 1280×800 at 100%
and 1000×650 at 150%. Arbitrary dimension chains, cross-host equality,
a general constraint solver and native-window visual review remain open.

## Keep centered on the wall (schema 115)

A centered opening keeps equal clearances between its jambs and the two
ends of its host. On an 8 m wall, a 1.2 m window has 3.4 m clear at each
end. Lengthening that wall to 9 m gives 3.9 m on each side. Widening the
window to 1.4 m leaves 3.8 m on each side.

- During **Door**, **Window** or **Copy opening**, choose **Placement snap →
  Keep centered**, then pick a visible wall. The EQ mark previews the lock.
  The next placement returns to the previous snap settings.
- For an existing opening, use **Edit opening properties → Host-end
  clearance → Keep centered**, or click a temporary dimension measured to
  a wall end, check **Keep centered (EQ)** and press Enter. The lock
  replaces any previous fixed endpoint distance.
- Drag either jamb in plan or straight-wall elevation to resize both sides
  symmetrically. Crossing the midpoint cancels the resize. A center grip
  move, rehost or split requires first releasing the lock.
- Choose **Unlocked** in properties or clear **Keep centered (EQ)** on
  either endpoint dimension and press Enter. The opening stays in place.

The gap equals `(host length - effective opening width) / 2` in metres along
the stored centerline. Clockwise and counterclockwise arcs use their full
travel. Visible endpoint measurements show EQ. A neighboring jamb still
shows the measured gap to that neighbor. Hidden openings participate in fit
and overlap checks. A conflict rejects the entire initiating edit. Plan and
elevation previews leave the live document and 3D scene unchanged.

[Autodesk describes equality between dimension segments](https://help.autodesk.com/cloudhelp/2021/ENU/RevitLT-Model/files/GUID-08891DA1-73C1-45D3-9DE2-DAB016763AB6.htm).
For more than one opening use [Equal spacing](#equal-spacing-across-multiple-openings-schema-116).
Native files store the relationship. The supported
straight-wall IFC subset also carries it in OpenStructure metadata.

The `equal_clearance_` tests cover document rollback, save/reopen, IFC,
properties, placement, plan and elevation grips, spacing labels, and wall
endpoint changes in split view. The installed Wall guest test covers EQ
resize and cancellation. The independent IFC4 validator checks the end
gaps on reversed hosts for typed and legacy openings. Desktop tests use egui frames at 1280×800
and 100% and at 1000×650 and 150%. Native-window visual review remains open.

## Persistent host-end clearance locks (schema 55)

An opening may lock one clearance to its native host's stored Start or End.
Use **Edit opening properties → Host-end clearance**, or explicitly check
**Lock to host Start/End** in an endpoint spacing editor. Neighbor-jamb spacing
never becomes an endpoint lock; use Properties to choose an actual host end.
Distances are metres along the analytic centerline, including circular arcs:
Start uses `offset = d`; End uses `offset = L - width - d`.

The document settles offsets in its disposable transaction candidate before
validation and history. Host length, effective type/instance width and batch
width edits retain the lock, including hidden placements. Fit still requires
1 mm at host ends; overlap or invalid fit rejects the entire transaction.
One initiating edit produces one undo step. Conflicting explicit moves report
the lock, including moves combined with host edits. Unlock preserves geometry;
the spacing distance field is disabled while unlocking. Rehost requires
unlocking first. Splitting a native straight or circular wall preserves the clearance when
the opening stays on the segment containing its original locked end. A cut
between the opening and its locked end is rejected. IDs, instance settings and
associative references remain intact. Copy creates an unlocked placement by default.
**Exact position → Lock clearance** can set a new lock on the copy.

Type, property, batch and opening-grip candidate previews use the same settlement
method. Direct wall endpoint previews solve equal end gaps and retain the
existing offset check for fixed locks. Native `.osb` persists locks. Schema
54→55 adds an empty lock map. See the [plugin protocols](plugin-api.md) for
the current full-model version. Generic API 2 is unchanged.
Bounded IFC4 preserves host-end locks for supported straight-wall openings.
Reimport checks the lock against the placement and restores native settlement
on later host or effective-width edits.

Focused evidence: model/document/storage `tests/opening_clearances.rs` and
`clearance_lock_spacing_ui_geometry_history_unlock_and_neighbor_guard` in
`crates/os-ui/src/plan_workspace/opening_spacing_tests.rs`. These cover analytic
math, transaction conflict/rollback/history, migration/reopen, and headless egui
spacing controls with basic plan, scene and schedule propagation. Native-window
visual qualification and exhaustive sheet/PDF combinations remain open.

Validation for this increment: `cargo test --workspace --all-features --locked
--offline --quiet` passed (4 installed-provider tests ignored), Clippy with
warnings denied passed, and formatting/diff checks passed.

## Edit selected instance properties

Select 2–256 visible native doors or windows of the same kind in one active
floor plan, then use **Properties → Edit selected instances…**. For a single
opening, or as an alternate group entry point, use Architecture → **Edit
selected openings…**. Properties shows common effective
dimensions or **Mixed**, alongside **Inherited**, **Pinned**, **Legacy**, or
**Mixed** value sources. A group has no invented primary instance. Different
assigned types and mixed typed/legacy instances are supported.

After **Select all instances → Entire project**, choose **Properties → Edit
instances across project…** to use the same controls on up to 256 selected
openings, including hidden instances and instances on other levels. The editor
validates every affected host before the batch can apply. In a floor plan,
the preview shows changed wall apertures and visible opening symbols without
revealing hidden symbols. The editor also works from 3D.

Each width, height, and window-sill field starts at **Keep unchanged**.
**Set value** accepts decimal or scientific-notation metres (64 characters,
finite values; width/height at least 1 mm and sill at least zero). For typed
instances it writes an override, even when equal to the assigned type default.
For legacy instances it edits only that dimension in the existing definition.
**Inherit assigned type** clears only the chosen override and is available
when every selected member is typed. If any member is legacy, the dialog
disables Inherit and explains why. Entering a value never changes a shared type.

**Adjust by** adds a signed distance in metres to each instance's effective
width, height, or window sill. Different starting dimensions stay different.
Nonzero changes pin the adjusted dimension on typed instances and update the
legacy dimension on legacy instances. A zero adjustment preserves the stored
value or inheritance. The batch rejects any result that fails host fit, overlap,
or dimension validation. Width changes follow existing host-end clearance locks.

For windows, **Set sill elevation** and **Set head elevation** take metres from
project zero. The editor computes each sill from its host level. Head alignment
uses the effective height after staged height edits, so it can line up windows
with different heights without resizing them. A window already at the target
keeps its existing sill setting. If any window would cross its host's base or
top, the entire edit is rejected.

Door hinge and swing are independent absolute choices in each host's stored
Start → End frame, including reversed straight hosts and both arc directions.
They default to Keep unchanged. Unchosen fields, IDs, hosts, offsets, tags,
material settings and other metadata survive the edit.

Choose **Flip hinge** or **Flip swing** to reverse each door's own stored
orientation. Mixed selections retain their differences. For typed windows,
**Flip pane side** swaps each left or right pane and preserves centered panes
with their existing inheritance. **Flip lite side** swaps each effective fixed
lite position when every selected opening has a fixed lite. Flipped panes and
lites get instance overrides. Apply commits the validated batch in one undo step.

**Pane position** is available when every selected opening is a typed window.
Choose **Center**, **Left face**, or **Right face** relative to each host.
**Fixed lite side** is available when every selected door or window has a
fixed sidelight. **Start** and **End** refer to each wall's own direction,
including circular hosts. Both controls start at **Keep unchanged**.
An explicit choice pins the value even when it matches the type default.
**Use type default** clears the chosen override on each instance so it follows
its own assigned type.

Enter **Move along host (m)** to shift the selected openings by a signed
distance on each host's centerline. Positive moves toward each wall's End.
Negative moves toward its Start. On curved walls the value is an arc length.
Leave the field blank or enter zero to keep the current stations. A locked
host-end clearance, out-of-bounds placement or overlap rejects the entire move.

With three or more doors or windows selected on the same wall, check **Space
evenly along host**. The first and last selected openings set the span. The
editor moves the openings between them to create equal jamb-to-jamb gaps.
It uses the effective widths after any staged dimension edits and measures
along the wall centerline, including on arcs. A locked opening that would need
to move, an overlap with another opening, or insufficient clearance rejects
the batch. **Apply instances** saves the spacing in one undo step. To keep
the gaps equal through later edits, use **Properties → Equal spacing…**.

**Opening pose → Close openings** sets the operating leaf or sash to zero
degrees or zero travel. Both leaves of a paired door and both sashes of a
paired casement close. Every selected opening must support pose editing.
**Use default pose** clears explicit poses, including a pose stored on a host
or profile that currently cannot display it. The default opens doors to 90°
and closes windows. **Keep unchanged** preserves each stored pose.

The dialog builds and validates a disposable whole-document candidate,
including affected panels, wall apertures, fit, clearance and overlap. The plan
paints its candidate symbols and apertures while model, history, cached drawing
and 3D remain unchanged. An invalid member blocks the whole batch with its ID.
Apply revalidates and sends only changed instance commands in one transaction;
plan and 3D regenerate, selection remains, and one undo/redo restores the batch.
Apply and Cancel stay visible while the edit fields scroll.
No chosen fields or identical results add no history. Cancel/Escape discard the
draft. Selection, session, revision, view, provider or drawing changes cancel
it; its pointer press stays owned through release.

Evidence: `crates/os-ui/src/plan_workspace/opening_batch_edit_tests.rs` runs
real egui frames at 1280×800/100% and 1000×650/150%, covering common/Mixed
Properties, heterogeneous types, mixed legacy instances, Set/Keep/Inherit,
equal-default pins, absolute handing, preview immutability, atomic history,
plan/scene regeneration, keyboard focus, stale contexts, fit/overlap rejection,
and the 256-member bound. The same profiles exercise pane and sidelight pins,
restore distinct assigned defaults, and reject selections with ineligible
members. Relative flip tests cover opposite handing in a typed and legacy pair,
inherited centered panes, and one-step undo/redo at both display scales.
Batch pose tests cover single and paired doors, sliding and single or
paired casements, rejection of a mixed-eligibility close, and reset of a dormant
pose. Native-window visual qualification remains open.

## Draw opening width in plan

Activate Door or Window in a native floor plan, then check **Draw opening width**
 beside Fit plan. Press at the first jamb, drag along one visible native straight
or circular-arc wall, and release at the second jamb. On arcs, measured width is
centerline travel. Either drag direction is supported. The
preview displays the measured width, opening symbol, and replacement wall
aperture. Both jambs use the existing host-axis opening snap preferences.

Release recomputes the candidate and uses the existing host-fit, family,
end-clearance, overlap, and atomic creation validation. A typed opening receives
an instance width override; its shared type remains unchanged. If a default type
is needed, it and the opening are created in the same undoable transaction.
The model, history, cached plan, and 3D scene remain unchanged during preview;
commit regenerates the plan and scene through the existing creation path.

Escape, pointer loss, or stale document/view/provider/drawing context cancels the
draft. Camera or canvas changes also discard the active drag. The press remains
owned through release, including invalid acquisition, so cancellation cannot
turn into canvas panning or selection. An invalid final position creates nothing.
Unchecking the control restores ordinary click placement; existing jamb resize
and click-to-copy retain their behavior.

Evidence: `draw_opening_width_preview_commit_history_and_apertures`,
`draw_opening_width_invalid_release_and_stale_press_ownership`, and
`draw_opening_width_visibility_snapping_and_return_to_pan` in
`crates/os-ui/src/plan_workspace/opening_tests.rs`. Real egui frames cover doors
and windows at 1280×800/100% and 1000×650/150%, horizontal and rotated hosts in
both axis directions, both drag directions, preview immutability and painted
apertures, shared-type preservation, default-type atomic creation, one-step
undo/redo, split-view scene regeneration, short spans, overlap, clearance,
hidden/cropped hosts, stale cancellation, snapping, and return to ordinary pan.

Limits: one native straight or circular-arc wall host; the pointer must remain within
the existing wall acquisition tolerance and visible crop at the final jamb.
This is egui interaction evidence, not native-window screenshot or print QA.
No schema, storage, plugin protocol, or 3D operation geometry changes are involved.

## Centering a door or window in plan

Choose **Door**, **Window** or **Copy opening**. Open **Placement snap** or
type a shortcut with the pointer over the plan. For example, to center a new
window in the gap between a door and the end of the wall, press **S2**, click
the facing door jamb, then click the wall end. The first click only records
a reference. The second click places the window with equal clearances.

| Placement snap | Keys | Result |
| --- | --- | --- |
| Wall midpoint | SM | Pick a visible host to center the opening halfway along the entire wall. |
| Keep centered | Menu | Attach an [equal-end lock](#keep-centered-on-the-wall-schema-115) to the centered opening. |
| Between two points | S2 | Pick two distinct locations on the same host. The numbered marks identify the references. |
| Use pointer | SO | Project the pointer directly onto the host, bypassing the exact-width station snaps for this placement. |
| Restore settings | SS | Discard the temporary choice and any first reference. |

The [Autodesk Snaps dialog](https://help.autodesk.com/cloudhelp/2026/ENU/Revit-Customize/files/GUID-3C6FDBDC-8FCC-4CEA-A887-C1FDD189D81C.htm)
describes SM for wall inserts and S2 for a midpoint between two picks.
Here both picks stay on a single native wall. Circular walls use half the
distance traveled along the signed arc between the two references. SM uses
the entire modeled wall length even when the active plan shows only part of
it. Placement requires the resulting center inside the visible plan.

S2 uses the existing 10-logical-pixel host snapping settings for both picks.
The center choices work with **Exact width**. **Exact position** and
**Draw opening width** clear the temporary choice and own their input.
The two keys must be pressed within two seconds. Text fields and popups retain
keyboard input. A successful placement restores the previous snap settings
for repeats. Escape cancels the tool. Changing the document or losing the
pointer after the first pick invalidates the pending pair.

Valid previews display read-only clearances to the nearest visible jamb or
wall end when the witnesses and labels fit. Signed arc dimensions follow the
wall. Select the placed instance to edit spacing or lock an end clearance.
SM and S2 compute the placement once. Choose **Keep centered** to follow
the host midpoint through later edits. The first pick and preview leave the
model, history and 3D geometry unchanged.

The cases in `crates/os-ui/src/plan_workspace/placement_snap_tests.rs`
exercise both 1280×800/100% and 1000×650/150% egui frames. They include
signed major arcs, copying from a reversed sloping wall, visible jamb and
end picks, spacing feedback, same-wall checks, cropped centers, cancellation,
keyboard focus, exact modes, repeat placement and history. Native-window
inspection remains open.

## Exact width in placement and copy

While Door or Window placement (including **Copy opening**) is active, enable
**Exact width** and enter **Width (m)**. The field accepts a decimal or
scientific-notation number in metres, up to 64 characters; unit suffixes,
fractions and decimal commas are not parsed. Width must be finite and at least
1 mm. Exact width is transient and starts from the effective base width: the
selected type default for a new typed opening, or the source instance's current
effective width for a copy. The default click centers the opening on the snapped
host station. The [placement snap choices](#centering-a-door-or-window-in-plan)
can override this for one placement. Circular wall widths use centerline travel.

With exact width off, typed placement inherits its type width and Copy retains
the source's original nullable width override. Editing an exact typed width pins
only the new instance or copy; it never edits the shared type or source. An
explicit value equal to the type default remains a pin. **Reset width** exits
exact mode and restores the current base parameters, including an existing copy
pin. Editing a legacy copy changes only that copy's legacy width. When no type
is selected, a new placement still creates the standard reusable type; the
entered width is stored as an instance override rather than changing the type's
standard width.

**Exact width** and **Draw opening width** are mutually exclusive modes; turning
one on clears the other's pending intent. Draw mode remains authoritative and
uses the existing two-jamb gesture. Invalid/incomplete input is shown in the
toolbar and cannot commit. Fit, family, clearance, overlap and mesh checks still
run on the candidate before commit. Text entry and toolbar actions do not place
or pan; Escape cancels the placement tool. Preview does not mutate the model,
history, cached drawing or 3D scene. Each valid placement is one undoable
transaction, and the exact-width choice persists across repeats until the tool
exits.

Evidence: `placement_width_tests.rs` contains seven real-egui acceptance groups
at 1280×800/100% and 1000×650/150%, covering typed inheritance/custom/reset,
new default types, typed and legacy copies, mode exclusivity, invalid input and
overlap, snapped center placement, type changes, repeat history, keyboard
ownership, and both signed major-arc directions. This remains automated
headless evidence; native-window visual and physical-print qualification are
open.

## Exact position while placing or copying

Enable **Exact position** in the placement controls and choose **From start**
or **From end**. Enter the clearance from that wall end to the nearest jamb in
metres. Hover over a visible wall to choose the host and preview the opening at
the entered distance. On a circular wall, the clearance follows the analytic
centerline arc. **Exact width** can be used at the same time.

An opening that overlaps another opening, fails to fit on the wall, or has its
center outside the plan crop cannot be placed. Click the host to apply the
preview in one undo step. The clearance sets the initial position by default.
Enable **Lock clearance** to keep that distance on later wall or opening
edits. The opening and lock are created and undone together. Copy starts
with locking off, and enabling it applies the entered distance to the new
opening. The setting stays active for repeat placement.
Turn off **Exact position** to return to pointer positioning, or enable
**Draw opening width** to use a drag for both position and width.

## Placement in earlier phases

In a plan pinned to an earlier project phase, placing or copying a door or
window creates the new instance in that phase. If its host wall has a later
demolition phase, the new opening inherits that demolition phase. Placement requires a
wall that exists in the plan's phase and a phase filter that shows the new
opening. The preview explains when either condition prevents placement. The
opening and its phase are saved together in one undo step.

A replacement door or window can occupy the former opening's station once
their physical lifetimes are disjoint. The original retains its ID and
historical phase. An opening stops occupying its station at the start of its
demolition phase. A temporary opening occupies its single creation and
demolition phase. Openings that coexist in any physical phase still require
1 mm of separation along the host.

A named phase shows the wall with its active opening. For an ambiguous host,
**All phases** in 3D omits that wall and its panels and prompts the user to
select a phase. Set a physical phase for a section or IFC export that includes
those historical alternatives. The project uses existing lifecycle and opening
fields. Older releases that require separation across the entire history can
reject projects containing replacements.

On a plan, a live native symbol takes precedence when its line and demolition
line coincide at the click. Snaps of the same kind and distance favor the live
geometry. The **Show Demolished** filter gives direct access to the old opening
when the two symbols are identical.

## Orientation while placing or copying

Door and Window placement, including **Copy opening**, exposes applicable
orientation toggles beside **Draw opening width**. Doors offer **Flip hinge**
and **Flip swing**. Typed windows whose effective pane is off-center offer
**Flip side**; typed doors/windows with a side-lite offer **Flip lite**. Centered
windows and legacy windows have no pane-side or lite controls. The toolbar shows
the effective orientation while the tool is active.

While hovering a valid door placement or door copy preview, press **Space** to
flip its swing at the current position. Click to place the preview. Text fields,
modified or held keys, and pointer gestures retain their usual behavior.

These toggles change transient placement intent, not an existing instance, the
shared type, model, history, cached drawing, or 3D scene. A click or drawn-width
release creates the opening with that orientation. The choice remains active
across repeated placements until the tool exits; starting the tool again resets
it. Copy starts from the source's parameters. Each toggle is relative to that
base, so toggling twice restores the exact original parameters, including null
pane/lite overrides. If the selected type changes and a pane/lite action is no
longer applicable, that transient toggle is cleared. Hinge and swing intent
remain available for door types.

Preview and commit use the same oriented parameters and preflight the candidate
model, host wall mesh, and opening panel mesh before the one placement/copy
transaction. Host-local Start/End and Left/Right semantics are preserved on
rotated/reversed straight walls and both signed circular arcs. Toolbar clicks
remain separate from canvas placement. Escape, pointer loss, stale view/document
or provider context discard the intent under the existing placement ownership
rules. No schema, storage, or plugin protocol change is involved.

Evidence: `crates/os-ui/src/plan_workspace/placement_orientation_tests.rs`
uses real egui frames at 1280×800/100% and 1000×650/150%. It covers independent
door flips, repeated clicks, drawn-width placement, Copy for typed and legacy
doors/windows, source preservation, window pane/lite applicability, type-change
clearing, exact null-override restoration after double toggles, undo/redo, and
preview/commit geometry on signed major arcs. This is automated headless egui
evidence, not native-window visual or physical-print qualification.

## Window operation plan symbols (schema 52)

Reusable window types carry `Fixed`, `Sliding`, or `Casement` operation metadata.
The type editor exposes the choice only for windows; legacy windows and migrated
types default to Fixed. Sliding adds opposing overlap/track marks, while Casement
adds a diagonal opening mark using the host's stored Start-side convention.
Fixed retains the existing plan symbol. The plan marks remain unchanged by the
closed-sash increment below; operation never changes the outer wall cut or
opening instance parameters.

Schema 51→52 adds the required type field and advances all native headers.
`.osot` v3 persists the enum; v1/v2 packages import as Fixed. Native full-model
plugins required API 33/schema 52 at that milestone, while generic API 2 and container 2 are
unchanged. Focused model, package, migration, and plan-symbol tests cover the
default, compatibility, distinct marks and rotated hosts. The original symbol-only
3D limitation is superseded for eligible windows below.

### Static closed window sashes (2026-10-01)

The existing Window operation selector now drives the production 3D component
evaluator for native windows on straight hosts with rectangular component and
cut profiles. Fixed keeps its previous mesh exactly. Sliding generates two
closed glazed sashes with overlapping meeting rails on separate depth tracks;
Casement generates one closed sash with perimeter rails and inset glazing.
These are static construction representations. There is no opening angle,
sliding travel, animation, hardware authoring or new door behavior.

Sash rail width is bounded by 50 mm and 10% of each effective clear-bay dimension.
Sliding tracks each occupy 45% of the existing pane depth, separated by a 10%
gap. Glazing occupies 40% of its sash depth. The complete sash envelope retains
the existing Center/LeftFace/RightFace alignment; glass is inset within it.
Pane material applies to glass and frame material to sash rails. Instance pins
and shared Length parameters resolve before evaluation. In two-bay types only
the primary window bay changes; the fixed side lite, mullion and outer frame
retain their prior geometry and materials. Wall cuts, wall quantities, plan
symbols/feature identities, placement and entity IDs are unchanged by this
geometry increment.

Circular-arc hosts and authored nonrectangular component or cut profiles retain
their previous extrusion. The type editor explicitly states that operation
affects only the plan symbol for those cases. No schema, family version, package
version or plugin protocol changes are needed. Existing persisted operations
regenerate the new eligible assemblies on reopen.

Type preview uses the production evaluator on a disposable candidate. Apply
preflights the component and host mesh for **every** affected placed instance
before its single document transaction, then regenerates the committed scene.
`closed_sash_geometry_failure_preflights_every_instance_before_type_commit`
exercises a model-valid extreme-elevation case where a pinned small sash loses
precision: geometry failure rejects Apply with model, revision, history and
scene untouched. Successful preview/apply/cancel/stale/undo/redo, all-instance
regeneration, unchanged doors/host quantities and save/reopen are covered in
`os-ui/src/opening_profile_tests.rs`. Geometry tests in
`os-geometry/src/openings.rs` cover positive component volumes, bounded tracks,
materials, rotated/reversed hosts, pane positions, tiny legal dimensions,
side-lite preservation, Fixed regression and curve/custom-profile fallbacks.
The integration test in `os-ui/tests/openings.rs` retains the existing plan-mark
assertions while checking changed eligible meshes and an unchanged host.

The desktop type-editor acceptance also drives the Window operation selector
at 1280×800/100% and 1000×650/150%, covering Casement cancel and Sliding
apply/undo/redo with unchanged host geometry.

Dedicated package-transfer geometry assertions, native visual/print
qualification and export/section consumer qualification remain open. Mesh
consumers receive the new components;
this does not establish IFC manufacturing semantics or sash quantities. General
family authoring, formulas, sash hardware and curved/profiled sashes remain
outside this increment.

## Fixed side-lite two-bay families (schema 50)

Reusable door/window types can optionally split their full rectangular opening
into a primary panel/pane and a fixed side lite at the type's Start or End. The
lite width is a normalized fraction of the overall opening width; the physical
mullion is 1–300 mm. Any outer frame width is reserved first, and validation
requires at least 1 mm of usable clear width in each bay. Both bays share the
type's height and the existing rectangular host-wall cut. The authored
component/cut profiles must remain rectangular while the two-bay option is on.

For doors, only the primary bay is the leaf: the existing Start/End hinge and
Left/Right swing orient that leaf within its bay, while the lite and mullion
remain fixed. Windows show both panes and the divider. The lite can reference a
separate project material; when unset it inherits the panel/pane material.
Existing frame material behavior is unchanged. The type editor exposes side,
lite-width, mullion-width and lite-material controls with the production 3D
preview. Plan symbols include the divider. Editing is draft-only until Apply;
the shared-type transaction preflights all affected instances, preserves their
UUIDs and pinned instance dimensions, and regenerates the committed 3D/plan
representation in one undoable step. The full outer opening width, jambs, host
cut, schedule/tag dimensions and outer-jamb dimension references do not change.

Schema 49→50 strictly advances each opening family from version 4 to 5 and
adds required nullable `side_lite`; existing families migrate to null, preserving
their previous single-panel geometry. Migration validates the whole copy before
adoption and advances all native headers. At schema 50, native full-model
plugins used API 31/schema 50; schema 51 used API 32. Current native full-model plugins require
API 56/schema 75.
Generic API 2 and container 2 are unchanged. `.osot` package
version 2 carries the optional lite material dependency; version 3 adds window
operation metadata; version-1 packages import as single-panel version-5 families.
Evidence includes `two_bay_families.rs`, `two_bay_packages_v1_v2_upgrade_to_v3_strict_and_three_materials`,
`two_bay_preview_all_instances_history_host_cut_and_leaf_hinges`, and
`two_bay_controls_apply_cancel_and_history_at_both_dpis`.

The fixed two-bay composition round-trips through bounded IFC4 with its lite
and mullion dimensions, material, authored primary operation and instance pins.
General nested family authoring remains outside this scope. See the [IFC roadmap](ifc-roadmap.md).

## Per-instance lite side (schema 51)

A typed two-bay door or window can inherit its family's Start/End lite side or
pin either side independently. The selected opening exposes **Flip lite** in
the plan; the control pins the opposite effective side without editing the
reusable type. The Edit opening form can also inherit, select Start/End, or
reset to the type default. Equal-to-default pins are retained as explicit intent.
Copy and Rehost preserve the instance setting. Wall reflection retains the
endpoint-relative Start/End identity while pane-side reflection remains a
separate operation.

Schema 50→51 adds required nullable `OpeningParams.lite_side_override` to every
opening. Existing instances migrate to null; malformed, ambiguous, or
type-incompatible values reject atomically. Schema 51 used API 32/schema 51 and
`.osot` version 2; schema 52 uses API 33 and package version 3 for window
operation symbols. Generic API 2 and container 2 remain unchanged. Focused coverage is in
`crates/os-storage/tests/lite_handedness.rs`,
`crates/os-model/src/openings.rs`,
`crates/os-ui/src/plan_workspace/lite_handedness_tests.rs`, and the plan copy,
rehost, and mirror tests.

## Door and window schedule units

Choose a format on the plan toolbar under **Units**. Reopen the menu and
choose **Use for project**. The host project's format applies to opening
dimensions on tags, schedule rows, quantity groups, calculated totals
and sheets, including linked rows. A temporary screen preview leaves
these published values alone.

Open **View → Door/window schedule**. A saved schedule with an editable
width, height or window sill accepts plain metres or explicit feet and
inches. For example, enter `2'-8 1/2"` and press **Enter** to store
0.8255 m. Reopening an editable cell shows its full metric value so that
accepting an unchanged cell preserves precision. **Undo** restores the
previous opening and its dependent labels in one step.

- Decimal columns use their saved precision. Defaults are three decimal
  places for metres and decimal feet, and whole millimetres. Feet and
  inches round to the nearest 1/16 inch.
- Comparisons, group membership, highlighting and calculations use the
  underlying metric values. The formatter converts calculated results
  after aggregation. Exact quantity keys that round to the same text
  show the original metre measurement in brackets.
- CSV reports retain their existing metric values, column headings and
  precision rules. [Room Finish schedules](native-rooms.md#room-measurement-units) also follow project units. Review
  sheet placement after switching units, since longer labels may need
  wider columns.

## Phase-aware saved schedules (schema 48)

Saved Door, Window and All opening schedules carry their own optional pinned
phase UUID or dynamic Latest target, plus one of the five phase filters. Newly
created schedules pin the latest phase with ShowAll. A row appears only when
both the opening and its host wall pass the filter at that target. Schedule
phase is independent of view/sheet phase, crop, range and category visibility.
RoomFinish schedules remain unphased.

The required `ScheduleParams.phase` field is migrated by 47→48. Existing
definitions migrate as `LegacyUnphased`, preserving historical rows and flat
instance CSV bytes until explicitly switched to phase-aware mode in Configure.
Pinned UUID references block phase deletion atomically; Latest follows phase
ordering changes. UI rows, placed sheet/PDF tables and instance/quantity CSV
share the same filtered row derivation. See [native phase coverage](native-phases.md).

## Per-plan door/window visibility (schema 49)

Plan settings expose independent **Show doors** and **Show windows** controls.
They are saved per view, default on for existing and new plans, and apply to the
same plan drawing used by the canvas and placed sheet/vector-PDF views. Hiding a
category hides its symbol, tag and dimensions that reference those openings; its
symbols are not pickable/snappable, and opening-specific grips/actions are
suppressed. Wall centerline snaps and unrelated annotations remain available.
Schedules keep their own category/phase rules and are not filtered by a plan's
visibility settings.

The aperture remains in a visible wall when a category toggle or graphic phase
filter hides its door or window symbol. The target phase determines whether the
aperture exists. A demolished opening can still show a dashed symbol at
demolition, after its aperture has been filled. Hiding the Walls category also
hides hosted opening symbols. Apply saves both controls
in the plan's existing single undoable settings transaction; Cancel, Escape and
stale drafts do not change the view.

Plan-settings schema 3→4 adds required `visibility.doors` and
`visibility.windows` booleans, both true. Native model schema 48→49 performs a
strict atomic migration and advances all native headers; native Model API 30
requires schema 49. Generic API 2 and container 2 are unchanged. Focused tests
cover independent plan settings, wall-cut preservation, hidden interaction and
sheet/PDF parity at 1280×800/100% and 1000×650/150%. This is limited to native
door/window categories; it is not a complete Revit visibility/detail system.

## Linked openings in saved schedules

Enable **Include project links** in a saved Door, Window, or All openings
schedule to include openings from accepted direct links and nested
**Attachments**. An **Overlay** supplies openings in the project that owns
the link. Add the **Source** column to see the placement chain for each row.
Each placement contributes its own read-only rows, even when several
placements share a source archive. Grouped quantities count each occurrence.

A phased schedule maps its target through every link in the placement chain
and applies the opening and host-wall eligibility rules in the source model.
Lifecycle filters follow the same chain. A source without a mapping for a
filter’s selected phase contributes no matching rows. Dimensions,
levels, and other reported values come from the source model. The schedule
window, sheet tables, vector PDFs, and both CSV reports share that derivation.
An unavailable archive or missing target mapping in an included chain blocks
the schedule and its totals, sheets, and exports. Host-only schedules can
still be used.

In **Configure**, enable **Include project links** and expand **Project link
visibility**. Clear a link’s checkbox and save the definition to exclude its
rows and descendants from that schedule. Repeated placements can be selected
independently. An excluded branch with an unavailable source or missing phase
mapping is omitted from the table, quantities, and exports. Hiding a parent
preserves any exclusions saved for its children. Use **Remove exclusion** to
clear a saved path that can no longer be resolved. Floor plan and reflected
ceiling plan visibility apply to their own drawings.

## Opening schedule CSV reports

Saved Door, Window and All schedules support up to four ordered grouping
keys from Level, Kind, Type, Width, Height and Sill. Check or clear a key to
add or remove it. Use **Swap grouping order** with two keys and **Move up**
with more keys. Saving commits one undoable definition edit. Detached or stale
drafts use the existing schedule definition guards.

The read-only summary, sheet and vector PDF table, and quantity CSV share counts
for the deepest groups, subtotals at each enclosing level, and a grand count.
By default an empty result shows a grand count of zero. In **Group formatting**,
show headers or insert blank rows between sibling groups, and toggle enclosing
subtotals and the grand count. Group headers and blank rows have no instance
selection action. The grouped CSV includes the displayed rows. Only selected
keys split groups:
Level uses its UUID, Type uses its UUID, and Legacy Door/Legacy Window are separate
Type buckets. Legacy dimensions split only when a dimension key is selected.

In a saved schedule, **Select instances** selects the independent openings
counted by a default quantity row or a configured Group, Subtotal, or Grand
count row. A default quantity row matches kind, type ID and exact effective
width, height and sill. Selection follows the schedule's filters and includes
matching openings on other levels and hidden in the current view. OpenStructure reports any
group-owned instances it skips. The action keeps the current view and creates
no undo entry. A same-kind selection within the batch editor's limit can be
edited through Properties.
Numeric keys compare exact effective f64 values; signed zero compares equal.
Group order defaults to ascending UUID or numeric value, Door before Window,
and Legacy before typed UUIDs. Toggle descending for each group key independently.
Instance rows use the saved row direction and UUID tie-break inside groups. UUID-bearing labels and
round-trip dimension text distinguish groups despite short instance formatting.

Grouped sheet placements show the count summary by default. Enable
**Itemize every instance** to keep the selected instance columns on desktop,
sheets and PDF. The instance rows follow the saved group keys and sort order.
Configured headers, spacing and subtotals appear between instance rows, and the
grand total follows the groups. The flat instance CSV follows that order in
itemized mode and keeps one record per opening. Quantity CSV still exports the
grouped summary. Enable **Collapse matching instances** to keep the chosen
columns and show a row per matching group. With no keys, all matched openings
share a single row. Add **Count** for the number of openings. Shared values
appear normally, and differing values use the schedule's **Mixed values**
setting: `<varies>`, blank, or custom text. Effective dimensions compare before
rounding, and identities distinguish same-name levels, types and walls.
Open **Column formatting** beside the column choices. Give a field a custom
heading, choose left, center or right alignment, or set the decimal places
for Width, Height or Sill. These settings apply to the selected instance
columns in the schedule window, sheets, and PDF. CSV carries the headings
and formatted values. Collapsed schedules also support per-field mixed-value
text and **Total**, **Minimum**, **Maximum** and **Min–max** for measurements. Calculations use full-precision measurements, and the result
uses the field's display precision. The same calculation applies to the
displayed group and its enabled subtotals and grand total. **Export collapsed
CSV** follows the displayed columns and values. **Export CSV** still writes
one record per opening. The ungrouped quantity
report uses the exact-variant summary described below.

In **Conditional formatting**, choose a target column, a text, dimension or
lifecycle condition, and a fill color. The first matching rule for a cell
wins. In collapsed rows, a calculated condition field uses its unrounded
result, and a range matches when both endpoints satisfy the condition.
Other conditions match when every member of the group qualifies.
Enable **Show conditional formatting on sheets** to print the fills in
instance, itemized and collapsed tables. CSV exports carry the cell values. Paper retains the eight-column,
10,000-row, rectangle/text/mark limits and reports overflow; long identity labels
may require a larger placement. [Split & Place](native-sheet-preview.md#split-a-schedule-across-sheets)
distributes live rows across paper frames. Arbitrary subtotals and opening
dimension sums remain open. Room Finish schedules have their
own [grouped totals](native-rooms.md#room-finish-schedules).

Saved Door, Window and All schedules also show a read-only **Quantity summary**
after the instance table and offer a separate **Export quantity CSV** action.
Both use the current committed `defined_rows` after category and AND filters.
When no configurable keys are selected, groups key on kind, stable opening-type UUID (or an explicit Legacy bucket), and
exact effective width, height and sill. Distinct same-name types stay separate;
dimension overrides split groups when their effective values differ. Equal-value
pins share a group until a type edit changes inherited dimensions. Legacy rows
combine only for matching kind and dimensions. Order is Door then Window, Legacy
then ascending type UUID, then ascending width/height/sill using f64 total order.
No cached model data or history is written; edits, undo/redo and reopen refresh it.

Quantity columns are Kind, Type, Type ID, Width (m), Height (m), Sill (m), Count.
Dimensions use three decimal places when that represents the exact f64 value;
otherwise they use shortest round-trip decimals, so nearby exact variants remain
distinguishable. Grouping never rounds values. The summary and quantity CSV share
these cells and deterministic order independently of the instance sort/columns.
Empty ungrouped quantity results export headers only. Quantity export uses the same preview,
cancel/stale checks, formula protection, 16 MiB cap and atomic replacement flow
described below. Preview/status identify quantity groups separately from instances.
Neither summary nor export is available for unsaved All-openings-live or RoomFinish.
This is a count report only: no dimension sums, descending group sort or lossless interchange.

Saved Door, Window and All opening schedules expose **Export CSV**. All contains
door/window openings only. The unsaved “All openings (live)” view and RoomFinish
schedules do not export. The dialog previews the saved name, ordered columns and
matching row count, and accepts a `.csv` path. Rows come from the same committed
flat instance derivation: configured filters, sort, effective dimensions and
stable IDs are preserved. Pending name, dimension and definition edits are absent.
Zero matches still writes the single header row; no title row is included.

Both reports use UTF-8 without BOM, comma delimiters, CRLF record endings, and
double-quote escaping for commas, quotes and embedded line breaks. Width, Height
and Sill headers carry `(m)`. Instance values retain three locale-independent
decimals; quantity values use the exact-value formatting described above.
This is a report, not lossless model interchange. For spreadsheet safety, text
whose first non-whitespace character is `=`, `+`, `-` or `@` receives an apostrophe
prefix before CSV quoting. Numeric dimensions are unchanged. The dialog discloses
both transformations. Encoded output is limited to 16 MiB; no CSV import is provided.

Cancel, Escape or closing the dialog/schedule writes nothing. Pending exports bind
to the document session/revision and selected schedule ID/definition; stale
contexts cancel before writing. Export leaves model, history and dirty state
unchanged. Existing destinations require explicit replacement consent, cleared
by any path edit. Writes use a synced temporary sibling and atomic persistence;
without consent, a destination appearing during export is never overwritten.
Failures retain the dialog for correction/consent and preserve prior destination
contents. Temporary files are cleaned up on failure.

Evidence: `cargo test -p os-ui --all-features opening_schedule -- --test-threads=1`;
CSV tests in `crates/os-ui/src/opening_schedule/csv_export/tests.rs` cover parsing,
Unicode, escaping, formula safety, units, empty results, category/filter/sort/report
parity, committed values, stale/cancel guards and atomic filesystem behavior.
Custom fields and automatic sheet creation remain open.

Quantity increment validation: 37 focused schedule tests passed with
`cargo test -p os-ui --all-features --locked --offline opening_schedule -- --test-threads=1`.
Targeted `cargo clippy -p os-ui --all-features --all-targets --locked --offline -- -D warnings`
and `cargo fmt --all -- --check` passed. Quantity tests cover exact nearby variants,
same-name type identities, legacy buckets, filtered counts, UI ordering/suppression,
CSV parity, history/reopen, read-only state and shared export safeguards. UI evidence
is headless egui; native-window visual acceptance remains open.

## Instance window pane position (schema 46)

Typed windows store required nullable `pane_position_override`. Null inherits
the shared type's pane position; Center, LeftFace and RightFace pin the instance,
including a value equal to the current default. Doors and legacy openings require
null. Type pane edits affect inheriting windows; pinned windows keep their position.
Edit opening in Properties/Exact Edit offers the three positions, inheritance,
effective/default values and **Reset pane to type default**.

A selected typed window with an effective LeftFace or RightFace exposes **Side**
in plan. It pins the opposite face in one undoable instance update. Center has no
flip control. Preview, Escape, pointer loss, drag and stale context retain the
existing cancellation rules. Copy and rehost retain the stored override.

Native straight-wall mirror swaps each hosted off-center typed window's effective
face into an instance override in the same transaction as the wall. This reflects
pane/frame geometry without changing shared types or windows on other walls.
Centered and legacy windows retain their parameters. Installed Wall providers
reject mirrors requiring these companion edits. Rotate, schedules and IFC are
outside this change.

Schema 45→46 validates native collections and header versions, then adds explicit
null to every opening. Missing current fields, malformed values and partial
migrations fail atomically. Native full-model API is 27; generic API 2 and container
2 are unchanged. Evidence: model pane override tests, storage `window_panes.rs`
with frozen schema-45 fixture, and real egui form/side-flip/mirror tests at both
desktop DPI profiles. These are headless tests, not native-window visual QA.

## Instance window sill

Typed windows inherit their type's **Default sill** unless **Override sill** is
selected in Edit opening. The form displays the effective value and offers
**Reset sill to type default**. An override equal to the default remains pinned
across later type edits. Width and height independently inherit or override type defaults. Legacy
windows retain their own sill; converting one to a type uses it as the default.
Duplicating a type from an overridden instance retains the source type default.
New typed windows inherit. Selected schedule windows expose **Edit window
properties** through the same instance form; schedule values and sorting use
the effective sill. Preview and cancellation leave model/history unchanged;
commit regenerates the host through the existing atomic opening transaction.

Native schema 29 introduced explicit `sill_override: null` or a number. IFC v3
preserves inheritance and pinned values in the bounded OpenStructure dialect;
see [IFC roadmap](ifc-roadmap.md). Native visual QA remains separate from the
headless egui tests.

This is a bounded native-model slice, not a production architectural profile.
Doors and windows are `core.opening` instances hosted by native walls. The
schema-7 straight-host baseline is extended to circular-arc hosts in the
no-schema-change section below.
Instances keep their UUID, name, host, first-jamb offset, hinge and swing; project-owned
`core.opening_type` entities own the kind, width, height and default sill, measured in
metres. Typed instances reference the type and can independently pin width,
height and (windows only) sill. Schema 30 adds required nullable width/height
overrides; atomic 29→30 migration leaves existing openings inheriting. The form
shows effective/default dimensions, independent Inherit/Override selectors and
reset actions. Disabled fields are not parsed. New typed openings inherit;
legacy conversion uses legacy dimensions as defaults. Deriving/duplicating a
type from a pinned instance uses source type defaults, not effective dimensions.
Effective dimensions drive geometry, schedules/sorting and quantity consumers.
Type edits update inherited values on assigned openings. Schema 7 projects migrate
to schema 8 by wrapping each existing opening as an independent legacy definition;
its identity and geometry remain unchanged.

Schema 9→10 adds required `hinge` (`Start`/`End`) and `swing` (`Left`/`Right`)
instance fields. Both migrated and new openings use **Start / Left**. On straight
hosts, this retains the existing door leaf exactly: its local hinge is
`(offset, -thickness/2)` and its open tip is `(offset, width-thickness/2)`.
Migration advances every native
entity header to 10, preserving IDs, type references, dimensions, metadata and
opaque extensions. Earlier schema migrations chain through this step.

Hinge Start is the opening jamb at `offset`; End is at `offset+width`. Swing is
relative to the wall's stored start→end direction: Left is the positive local
normal and Right is negative. The right-side leaf mirrors the transverse hinge
position to `+thickness/2` and extends toward decreasing local y. The leaf opens
90° toward the selected side. Reversing host endpoints reverses this local frame:
the offset is measured from the new start and Left/Right follow the new direction;
orientation is not automatically adjusted to preserve a world-space swing.
Windows require Start/Left and retain their existing pane and plan symbol.

Selected doors also expose [direct plan controls](#direct-plan-door-controls)
for each orientation field.

Schema 22→23 adds `pane_position` to reusable opening types. Existing types
migrate to **Center**, which preserves their previous centered pane. Window types
can instead place the pane flush to the host wall's **Left face** or **Right
face**, named relative to the host's stored start→end direction. The wall opening,
jambs, and host cells do not move; plan and 3D pane geometry share the same
calculated offset. Legacy windows remain independent and centered. Door types
require Center. The window type editor exposes the three choices; a shared type
edit updates inheriting instances in one transaction, with Cancel and stale
document guards unchanged. At schema 23, native full-model plugins used API 5 /
schema 23; the
generic DTO protocol is unchanged.

Schema 23→24 adds a version-1 declarative `OpeningFamily` to each reusable
opening type. Existing types migrate to the full rectangular profile extrusion,
preserving their previous leaf/pane geometry, stable IDs, metadata and opaque
extensions. The family currently supports one simple closed elevation profile
(3–32 vertices expressed as width/height fractions) and one positive extrusion;
depth is bounded to 1–200 mm and further capped to 20% of host thickness and
opening width. On straight hosts the wall void remains rectangular. The type editor supports
dragging, inserting/removing vertices, numeric vertex edits, reset-to-rectangle,
depth edits, plus draft 3D and plan previews through the production evaluators.
Invalid/self-intersecting profiles cannot apply; shared type changes validate all
placed instances and commit once. That milestone used native full-model API 6 / schema 24.

Schema 24→25 advances `OpeningFamily` to version 2 with optional frame width and
depth. Existing schema-24 families migrate with frame width zero, retaining their
exact prior panel/pane geometry. **Add frame** creates separate closed jamb/head
solids for doors, and jamb/head/sill solids for windows; the editable panel/pane
is inset to meet those members. Frame width must leave at least 1 mm of component
clearance and is shared by every instance of the type. Frame depth is capped by
the host thickness. The type editor previews the combined assembly; normal plan
cuts keep the host jamb convention and use the same inset panel spans as 3D.
On straight hosts the wall void remains rectangular and the frame members are generated from fixed
profiles rather than independently sketched family components. Native full-model
plugins at this stage use API 7 / schema 25.

Schema 25→26 advances `OpeningFamily` to version 3 and adds a separate normalized
`cut_profile`, independent of the positive leaf/pane profile. Existing types
migrate to the full rectangle, so their wall mesh, plan and section geometry are
unchanged. `Rectangular` keeps the legacy cut; `Profile` uses the authored simple
polygon to cut the straight host wall. The exact piecewise-linear wall partition
feeds 3D meshes, plan cut/projection footprints and picking, vertical sections,
net volume, per-layer quantities and density-based mass. No boolean kernel or
stair-step approximation is used. The 3–32-vertex polygon must pass the same
bounded topology checks as the component, and the component must fit inside the
cut. Generated rectangular frame rails are currently supported only with a
rectangular host cut; incompatible edits are rejected before transaction commit.
Profiled cuts cannot be represented by the legacy vertical rectangular `Solid`
API, so those consumers return an explicit unsupported-geometry error instead
of exporting a false rectangle. Current native full-model plugins use API 55 /
schema 74.

Linear plan dimensions may reference either jamb of a native door or window,
including circular-arc hosts. Arc jamb anchors follow the analytic centerline;
wall-face offsets and angular wall dimensions remain straight-only.
The reference is associative: the jamb resolves from the current host, offset,
and effective typed/legacy width, so rehost, resize, type edits and undo/redo do
not leave cached measurement coordinates. Dimension pick/repair only accepts
opening jambs whose native symbol lines are visible in the current plan range
and crop. See [native dimensions](native-dimensions.md).

The same positive component evaluator feeds 3D scenes and linked sections.
Leaves, sashes, panes, side-lites and frame members are cut independently so
touching solids do not become an invalid section union. Resulting contours keep
the opening UUID and component material and flow through section picking, crop,
sheet and vector-PDF output; host reveal contours remain wall-owned. See
[native linked sections](native-sections.md).

Use an active floor plan on the host wall's level. The Architecture ribbon's Door
or Window action starts a repeatable pointer tool: choose a saved type from its
type picker, hover a visible straight or circular-arc wall for a transient
symbol/offset preview, then click to place. If no type exists for that kind, the first valid placement
creates a default reusable type and its first instance in one history transaction.
Each click is independently undoable; continue on other walls or press Escape to
exit. Default dimensions are 0.90 × 2.10 m for a door and 1.20 × 1.20 m with a
0.90 m sill for a window. Invalid overlap or clearance previews in error color
and cannot commit.

The ribbon type menus create or select reusable types. The type editor supports
rename, dimension edits, duplicate and deletion when unused; dimension changes
validate all assigned instances atomically and regenerate their plan and 3D host
geometry. `Exact new…` retains numeric placement; its instance form edits name,
host and offset, while type dimensions are edited through the assigned type.
For doors, `Edit opening` / `Edit opening properties` and `Exact new…` also expose
Hinge (Wall start/end) and Swing (Left/right of wall). A validated plan-symbol
preview is shown in the form without changing the document. Apply updates the
instance through `UpdateOpening` in one undoable entry; Cancel/Escape discards the
draft. Session, revision, view, selection or provider activation changes invalidate
the draft. Invalid edits leave model and history unchanged.
Existing legacy openings remain independent until explicitly converted with
“Create reusable type from this opening”. Apply, edit, delete, conversion, and
host-with-openings deletion each use one history transaction. Invalid dimensions,
insufficient clearances, overlaps, non-floor doors, referenced type deletion, and
host edits that no longer fit are rejected atomically.

Select a visible door or window in its host-level floor plan to show one center
grip. Drag that grip to move the opening along its current straight or circular-
arc native wall. Pointer motion is projected onto the analytic host path and
measured from its stored start; the press position is retained so grabbing near
the grip does not jump the opening. The offset is the only edited value: UUID, name,
host, type/family, width, height, sill, hinge and swing are preserved. Enabled
semantic snaps are acquired at the candidate opening center after correcting
for the press offset. Use the separate Rehost action below to change its host.

At sufficient zoom, the selected opening also shows two diamond jamb resize
handles. **Resize opening** moves the grabbed jamb along the host axis while
keeping the opposite jamb fixed. The initial press station is retained, so an
off-center grab does not jump. Typed resizing pins width; legacy resizing edits
the legacy width. Height, sill, identity, host, type/family and orientation remain
unchanged. A no-op does not create a pin or history entry. Crossing, sub-millimetre
width, frame/profile fit, clearance and overlap failures cancel the release.
Acquisition uses a 10 logical-pixel radius. Both jambs are
suppressed when their acquisition discs overlap each other or the center grip.
Active tools, wall handles and Rehost precede jambs; jambs precede the center
grip and selection/pan. Axis-oriented resize cursors and diamond hover/active
labels distinguish resize from the center grip's fixed-width move.

Select a visible hosted door or window and choose **Copy opening** in Properties
to start a repeatable plan placement tool. Click any other visible wall on the
same level to create a distinct opening instance. It preserves the source name,
legacy or typed definition, type/family assignment, dimension and sill overrides,
and door hinge/swing; only host and first-jamb offset change. The source remains
the copy template for subsequent clicks. Existing host-fit and overlap checks
apply, including rejection of placement over the source. Each valid click is a
single AddOpening history transaction; preview is disposable and does not update
3D until commit. Escape exits; stale view/document/provider context cancels.
General-purpose copy/array tools and copying non-opening entities are not implied.

`opening_copy_preserves_instance_and_type_on_another_wall` exercises doors and
windows, typed and legacy sources, both desktop DPI profiles, preview immutability,
overlap rejection, cross-wall placement, property/type preservation, regeneration,
and one-step undo/redo. Native-window visual qualification remains open.

Center and jamb snapping share the existing snap solver with enabled endpoint, midpoint,
intersection and nearest preferences, restricted to the host axis and other
visible same-host jamb segments. The edited symbol and aperture are excluded.
The resulting whole opening must still pass clearance and overlap validation.
Both grip paths use disposable previews and one changed valid release transaction;
session/revision, drawing, view/settings, selection and provider checks cancel
stale edits. Pointer loss cancels even if the pointer later returns before release.
Cancelled presses remain claimed until pointer-up.

Focused `opening_jamb_*` egui tests extend center-grip coverage to both jambs,
doors/windows, typed/legacy definitions, reversed hosts and both DPI profiles,
including preview/history/regeneration, invalid final release, cancellation,
snapping, hit radius, collision suppression, visibility and tool precedence.
These are headless tests; manual native visual qualification remains open.

Focused `opening_center_snap_*` tests cover acquisition at the corrected center,
edited-aperture exclusion, snap preferences, cropped targets, final-release
clearance/overlap validation, immutable preview/model/history/scene, and one-step
undo/redo. They exercise doors/windows, typed/legacy instances and reversed hosts
at 1280×800/100% and 1000×650/150%. Existing `opening_drag_*` tests cover
cancellation after snap acquisition and selection/pan precedence. This uses the
existing same-host snap references and adds no snap kinds or schema changes.

Native straight-wall Start/End endpoint resize also preflights hosted openings.
Each typed or legacy door/window keeps its instance identity, dimensions and
host-relative offset; it follows the resized wall axis. Candidate opening
symbols preview in the plan, while the host cut and every hosted component mesh
are validated without mutating the live model. Hidden openings are included.
Invalid fit, overlap, geometry or clearance-lock candidates cancel atomically;
clearance constraints are not automatically settled by endpoint editing. The
installed Wall provider remains on its bounded worker route. Focused endpoint
tests cover both handle directions and DPI profiles, both opening kinds and
definitions, category/phase visibility, undo/redo and 2D/3D regeneration. See
[wall endpoint evidence](plan-wall-edit-gestures.md#hosted-doorwindow-endpoint-preview--2026-10-06).

The separate **Rehost** action in the Architecture ribbon moves the selected
door or window to a different visible native straight or circular-arc wall on the active plan
level. It uses the same wall hits and crop checks as pointer placement. Hover
centers the opening at the projected wall station and previews both host
apertures and the selected symbol; the old host closes and the new host opens.
Only the paint stream is replaced. Model, history, cached drawing, picking and
3D scene remain unchanged until commit.

Enable **Exact position**, choose **From start** or **From end**, and enter the
jamb clearance in metres. The distance follows the target wall's centerline,
including on arcs, and uses the opening's effective width for end clearance.
Click the visible target wall to apply the preview. The resulting opening center
must be within the plan crop. Rehost requires unlocking an existing clearance
constraint before moving the opening.

Click recomputes and validates the final candidate, then submits one
`Command::UpdateOpening`. Only host and first-jamb offset change; UUID, name,
typed or legacy definition, hinge/swing and all other instance properties remain.
Undo/redo restores both host walls and the opening in plan and 3D. An absent
target, same host, invalid fit or overlap displays an error and leaves Rehost
active after a click. Escape, lost pointer, loss of window focus, a canvas press
released outside, or changed document session/revision, view/settings,
selection, provider activation/signature or drawing identity cancels the tool.
A claimed canvas press stays owned until pointer-up,
preventing delayed pan or selection; pointer-up clears ownership even outside
the canvas or after leaving the plan.

Headless egui Rehost evidence in `crates/os-ui/src/plan_workspace/opening_tests.rs`:
`opening_rehost_preview_commit_history_and_both_host_regeneration`,
`opening_rehost_invalid_absent_target_and_final_click_revalidation`,
`opening_rehost_cancel_stale_and_pointer_ownership`, and
`opening_rehost_target_visibility_level_crop_and_fit`. These exercise doors and
windows at 1280x800/100% and 1000x650/150%, including typed/legacy definitions,
reversed target walls, painted preview geometry, unchanged picking/cache/scene,
one-entry history, both-host regeneration, fit/overlap, and cancellation guards.
The exact-clearance regression exercises a door on a clockwise arc and a
window on a reversed straight wall at both DPI settings. It checks toolbar
press ownership, overlap rejection, preview isolation, and single-step undo.
This adds no schema/protocol changes or plugin-host support. Native manual
visual qualification remains open.

## Align jambs, centers and datums (schema 118)

1. In a floor plan, select the door or window you want to move. Choose
   **Architecture → Align opening**.
2. Open **Align Center** and choose **Start jamb**, **Center** or **End jamb**.
   Start and End follow this opening's host wall direction.
3. Open **To Opening center** and choose the reference feature from the
   table. Check **Lock alignment** to follow later edits, or leave it off to
   reposition once.
4. Hover over the reference to preview the guide and aperture. Click to
   apply. Escape cancels. The default is center to center.

| Reference | What to pick | How the station is determined |
| --- | --- | --- |
| Opening start, center or end | A door or window on a different host in the chosen plan | The chosen station on the reference wall projects onto the moving opening's host. The two feature choices are independent. |
| Grid axis | A building grid, including where it crosses a wall | The finite grid must cross the host once. You can shorten a grid that crosses a circular host twice. |
| Wall centerline | A different wall in the chosen plan | A straight axis may extend across a gap. A circular axis must cross the host within the drawn sweep. |
| Left wall face or Right wall face | A different wall in the chosen plan | The outside face follows the straight or circular axis at half the effective wall thickness, including compound layers. Left and Right follow the reference wall's Start-to-End direction. |

For example, on walls running in the same direction, use **Start jamb**
and **Opening start** to line up the near edges of an 850 mm door and a
1,200 mm window. If the reference wall runs the opposite way, choose
**Opening end** to use the same physical side. With the window's Start
jamb locked, widening the window by 100 mm moves only its End jamb.

**After locking** the selected opening shows a guide when the reference is
visible. Properties identifies the feature and reference. In plan or in a
linked straight-wall elevation, drag the free jamb to change width. The
pinned jamb stays fixed. A center lock resizes symmetrically. To release
the lock, choose **Edit opening → Unlock alignment → Apply opening**.
The last solved position stays in place.

A straight reference wall can end across a corridor from the opening.
Its extended axis or face must cross the host once. To align to an opening
on another straight wall, the two straight hosts must run parallel or in
opposite directions. A circular host projects a reference opening radially.

### Align across floors

To center an upstairs window over an entrance door, select the window in
its plan and choose **Architecture → Align opening**. Keep **Align Center**
and **To Opening center**. Open **From active plan** and choose the entrance
plan by name, level and elevation. Its wall outlines and symbols appear over
the current drawing. The darker teal lines identify the kind of reference
you can pick. Check **Lock alignment** and click a visible jamb of the door.
The window follows the door's center even if their widths differ.

- Choose **Active plan** in the same menu to resume picking on the current
  level. With a different plan selected, a click can only target that plan.
  An active-floor window at the same coordinates cannot take its place.
- Use the **To** menu to target a particular jamb, a wall axis or either
  wall face. The same choices work above and below the active level.
  **Grid axis** returns to the active plan because grids belong to the building.
- The menu appears when there is another floor plan in this building on a
  different level. Reflected ceiling plans, sections and linked documents
  are excluded. The source view's phase, view range, categories, hidden
  openings and crop apply. The current crop clips the result again. The
  plans share building XY, including when their origins, rotations and
  print scales differ.
- The underlay lasts for this operation. Escape cancels. Applying an
  unlocked alignment moves the opening once. A lock stores the element
  reference and chosen features. Closing, renaming or removing the source
  view leaves the lock intact. Properties shows the reference level.
- Move the entrance door in its own plan. After release the window and
  both wall cuts update in one undo step. A collision on either floor
  rejects the edit. Unlock before copying a following opening separately
  from its reference.

Automated egui cases in [opening_align_level_tests.rs](../crates/os-ui/src/plan_workspace/opening_align_level_tests.rs)
exercise both display profiles, overlapping picks, clipping, signed curved
faces, hidden and future openings, stale drawing results and split-view
regeneration. The document and storage tests cover cross-floor propagation,
collision rollback, cycle and foreign-building rejection, and reopening
a live wall reference. The [IFC check](ifc-roadmap.md) covers straight hosts.
For a permanent gray reference on the plan and its sheet, use
[Plan settings → Underlay base](native-plan-underlays.md). Only the teal
reference in **Align opening** acquires a cross-floor target.

### Try stacked bays

The [two-storey example](../crates/os-app/examples/stacked_bays.rs)
creates a project with an entrance, five framed paired windows, two
floor plans, a street elevation and an A3 sheet. Run it with a new
output filename.

```sh
cargo run -p os-app --example stacked_bays -- outputs/underlay-bays.osb
```

1. Open **Entry**. Move **D01** 350 mm to the right. **W12** in **Gallery**
   follows the door center. The other four windows stay put. The left and
   right pairs follow their Start and End jambs, respectively.
2. Check the gray entry door swing under **W12** in **Gallery**. The
   saved underlay follows **D01**. Check **Street elevation** and the
   two dimension strings on **A102**. Undo once to restore both storeys.
3. To try the picker, select **W12** in **Gallery**, then choose
   **Edit opening → Unlock alignment → Apply opening**. Start **Align
   opening** and choose **Entry** from **From active plan**. Keep the
   center defaults, check **Lock alignment** and click the teal door swing.

The generator reopens its file and checks the six elevation symbols, tags,
dimension witnesses, mesh changes and undo. It leaves the saved project at
the original position. The two-storey example demonstrates coordination of
openings. It is a study model without stairs, roof or interior layout.

### Align to a curved wall

Choose **Wall centerline**, **Left wall face** or **Right wall face** and
hover over the curved wall. The guide follows that curve within the plan
crop. The opening moves to the crossing with its own host axis. The point
you hover over identifies the reference wall. You can pick away from the
crossing where the two walls are easier to distinguish.

For a counterclockwise wall with a 2 m radius and a 400 mm thickness,
the Left face has a radius of 1.8 m and the Right face has a radius of
2.2 m. Clockwise travel swaps the two sides. With **Lock alignment**
enabled, changing the radius or thickness updates the opening. Mirroring
the reference wall swaps the stored face so the lock follows the reflected
physical surface. Undo restores the wall, face and opening together.

The chosen curve and the host must cross exactly once within their drawn
extents. Tangent, coincident, disjoint and double crossings fail. A second
intersection outside either sweep is harmless. Changing the crop cannot
remove an ambiguous model intersection. If the new aperture hits another
opening or no longer fits, the entire edit is rejected. Native files keep
the curve and the lock. IFC export currently requires straight walls.

A grid can drive openings on several levels in one building. **Copy to level**
retains this grid when copying at the same plan position. Release grid
locks before a displaced copy or group capture. For opening and wall
references, include the reference wall in the copy. The new opening follows
the copied reference. See [wall copies](native-wall-set-copy.md).

The automated evidence includes `opening_align_tests.rs`,
`elevation_resize_tests.rs`, `wall_level_copy_tests.rs` and the
`opening_alignment_` model, document, storage and IFC tests. They cover
the nine opening feature pairs, both signed arc directions, unequal widths,
reversed hosts, changing a compound wall's thickness, cross-level grid
propagation, invalid edits and independent IFC measurements on straight
walls. The curved reference tests cover signed major arcs, clipped guides
in a rotated view, native save and reopen, mirror and one-step history.

### Try the curved lobby

Run the [lobby example](../crates/os-app/examples/curved_lobby.rs) from the
workspace root with a new output filename.

```sh
cargo run -p os-app --example curved_lobby -- outputs/curved-lobby-plan.osb
```

1. Open the saved project and select **Lobby** in the Project Browser. The
   entrance door's Start jamb follows the Right face of the curved screen.
   The garden window on the opposite wall follows the center of that door.
2. Select a solid part of **Curved screen**. Set **Thickness** to **0.40 m**
   and choose **Apply changes**. The radius stays at 2.35 m. The outside
   face advances 100 mm, moving both the door and the garden window.
3. The first entry dimension changes from **5.350 m** to **5.450 m**.
   Check the updated dimensions and tags on sheet **A101**. One undo
   restores the original face, both openings and the dimension chain.

The example checks native save and reopen, the live tag and dimension
counts, both changed 3D meshes and undo. The screen is an independent wall.
The alignment controls opening position and creates no wall join.

## Lock opening alignment (schema 117)

Select the door or window that should move. In **Architecture → Align
opening**, keep both center options, check **Lock alignment** and click the opening that
should control it. Leave the checkbox off to align just once. The
reference can be a different kind or width. Clicking an already aligned
reference can add the lock without moving either opening. Applying the
same lock again adds no history.

For example, align a corridor window to a door across the hall. When
the door moves 300 mm along the hall, the window follows its center.
The two walls may run in opposite directions. Each offset is measured
from its own wall's Start. A window width change moves both jambs by
half the change. Its center stays aligned.

- A guide with a lock appears when the following opening is selected
  and both symbols and centers are visible in the plan. Properties shows
  its reference and the reference's properties show how many openings follow it.
  Hiding a reference leaves the relationship in force.
- Drag the reference to preview the affected symbols and wall cuts. A
  valid release updates the document and 3D in one undo step. Changes to
  host geometry, resolved widths, fixed clearances or equal gaps also solve
  connected centers in the same transaction.
- Drag either jamb of the following opening in a plan or supported wall
  elevation to resize about the aligned center. Its offset and temporary
  gap dimensions are read-only. To position it independently, choose
  **Edit opening**, check **Unlock alignment** and choose **Apply opening**.
  Its last solved position is retained.
- Each opening can have one positioning rule. Release a conflicting
  clearance or spacing rule before locking the center. A reference can
  drive several other openings. A chain can include an EQ member as a
  reference or an aligned opening as an outer EQ anchor. Circular links,
  missing references, invalid projections, collisions and inadequate wall
  clearance reject the whole edit. Release dependent locks before deleting
  a reference by itself.
- Use different native walls in the same building. Straight hosts must stay
  parallel or antiparallel. Circular hosts use the signed radial projection
  described below. To copy or group a following opening, include its
  reference wall. The new relationship uses the copied IDs.

The automated cases in `opening_align_tests.rs` and
`elevation_resize_tests.rs` exercise both display profiles. Model, document
and storage tests in `opening_clearances.rs` cover dependency order,
transaction failure, release, history and reopen. The [IFC contract](ifc-roadmap.md)
covers the straight-wall subset. Whole-wall locks and arbitrary face or edge
constraints remain open.

## Align opening centers across native walls

Select one visible native door or window on its host-level floor plan and
choose **Align opening** from Architecture. Keep the center defaults and
click a visible opening on a
different native wall. The reference is the other opening's analytic centerline
station (`offset + effective width / 2`), not its leaf, pane, or symbol
centroid. For two straight hosts, they must be parallel or antiparallel. The
reference center is projected onto the selected host's centerline; its new
first-jamb offset is the projected station minus half its effective width.
Straight projections are not clamped and must still pass opening fit checks.

Circular-arc hosts are also supported, including mixed straight/arc pairs. Arc
projection uses the radial bearing onto the selected supporting circle and the
stored signed sweep to calculate travel station. Angle wrapping and major arcs
are preserved. If the radial direction is undefined at the arc center, or the
bearing lies outside the selected finite sweep, the candidate is rejected; it
does not clamp to an endpoint or choose the opposite radial point. When either
host is curved, the operation is directional: it projects the reference center
onto the selected host, without requiring tangent parallelism or concentricity.
The default action aligns once. **Lock alignment** saves the relationship.

Hover previews the selected opening/aperture at the candidate station, with
both center marks and their perpendicular guide. Preview leaves model, history,
cached drawing, and 3D unchanged. A valid click revalidates host fit and overlap,
then updates the station and any dependent positions in one transaction. A no-op
does not add history. Invalid targets and candidates explain the rejection and
leave the action active; Escape, pointer loss, stale document/view/provider/
selection/drawing context, or outside release cancels without delayed selection
or pan. Typed and legacy openings, including unequal-width two-bay families,
retain their other instance and type data. Live dimensions follow the opening.

Automated egui evidence in
`crates/os-ui/src/plan_workspace/opening_align_tests.rs` covers doors/windows,
typed/legacy instances, both DPI profiles, reversed straight and signed major
arc travel, mixed straight/arc pairs, exact center projection, preview
immutability and regenerated plan/3D, field preservation, no-op, undo/redo,
invalid/nonparallel/same-host/out-of-sweep/hidden/cropped/phase/level/fit/overlap
cases, Escape/pointer loss/stale contexts, and pan/selection ownership.
Nonparallel straight-to-straight alignment, multi-selection, general
constraints and native-window visual qualification remain open.

A valid drag previews both the symbol and the host aperture using disposable
native plan geometry. It does not change the document, history, cached drawing
or 3D scene. A changed valid release inside the canvas submits exactly one
`UpdateOpening`; undo/redo restores/reapplies the move and regenerated geometry.
A click or a return to the original offset creates no history entry. End
clearance violations, overlaps and sub-millimetre/collapsing wall piers show an
error and cannot commit, including when the last hover was valid but release
is invalid. Escape, changed document session/revision, view/settings, selection,
provider activation or drawing identity, and release outside the canvas discard
the draft. Pointer ownership persists until release after cancellation, preventing
the same press from becoming a pan or selection. Active placement and wall
endpoint handles retain precedence; ordinary canvas drags still pan.

Focused headless egui evidence in `crates/os-ui/src/plan_workspace/opening_tests.rs`:
`opening_drag_preview_aperture_and_single_update_history`,
`opening_drag_rejects_clearance_overlap_and_collapsing_pier`,
`opening_drag_cancel_stale_outside_and_click_leave_no_residue`, and
`opening_drag_visibility_and_pointer_precedence`. These cover doors/windows,
typed/legacy instances, rotated forward/reversed hosts, preview paint geometry,
one-entry history, identity/property retention, invalid release and cancellation,
and 1280×800/100% plus 1000×650/150% profiles. Native manual visual inspection
and installed custom provider host support are not claimed.

Rectangular apertures retain the historical disjoint-cell path. Profiled cuts
partition wall elevation into convex linear regions; the same resolved family
drives plan footprints, section contours, wall meshes and layer quantities. A
thin leaf/pane has its own semantic entity for 3D and plan picking. This is not a
welded boolean B-rep: internal partition faces remain in the combined mesh.
`WallIfc` exchanges supported rectangular and shaped doors/windows through
IFC4 host voids and linked fillings. It preserves instance/type UUIDs and names,
typed versus Legacy definitions, host, offset, sill, dimensions and all four door
orientations. Typed paired doors round-trip the active jamb
and proportional leaf widths when all occurrences agree on the IFC type's local
panel layout. Ordinary typed Fixed, Casement, and Sliding window operations
round-trip. Paired casements preserve both sash operations and
the center mullion. Off-center pairs using the standard IFC partition require
the occurrence width to match its type. Sidelight families use a separate
classification and preserve width overrides. Authored door angles, sliding
fractions and casement angles round-trip
through the native pose field and checked IFC filling geometry.
IFC host geometry is the full uncut source prism; void relationships
subtract full-thickness vertical-profile openings. Shared types requiring
conflicting IFC operation values are rejected, never split or merged. Bounded
typed construction preserves component depth, frame width and depth, and
window pane alignment, including inherited and explicitly pinned values.
Supported opening types can round-trip before placement, with their materials
and parameter bindings intact. Family form factors beyond the bounded type
remain outside this exchange. Authored
simple polygon components and full-depth polygon cut profiles on straight
walls round-trip as editable type profiles. A shaped component can retain a
rectangular void. Fillings include closed IFC tessellation of their native components
at the authored pose. Supported panel, frame and sidelight material assignments round-trip
with the material ID, density and opaque RGB. Import checks the filling meshes and
their colors before regenerating native components. A supported host wall using the
same material retains that shared assignment. Supported authored accessory
profiles and material assignments round-trip, including attachment to a moving
panel, leaf or sash. Shared Length and Scalar parameters, formulas, and opening
type and accessory bindings round-trip through the bounded project property set.
Export requires acknowledgement
of omitted editable family data, native cut patterns and unsupported material
assignments. See the [IFC contract and orientation mapping](ifc-roadmap.md#bounded-hosted-opening-contract).

IFC evidence: `os-ifc/tests/exchange.rs` covers semantic round trips, type identity,
reversed/rotated/elevated hosts, regenerated holes, malformed relationships and
transforms, unsupported profiles/families and all-or-nothing model validation.
The independent `validate_hosted.py` gate passed IFC4 EXPRESS and Open CASCADE
geometry checks on 32 fixtures / 128 openings with IfcOpenShell 0.8.5. This does
not extend the existing wall-only viewer qualification to doors/windows.

Door symbols add a quarter-circle from the closed leaf direction to the open tip,
using 16 fixed line segments. Jamb features remain 0/1, the leaf is 2, and arc
features are 3–18, all carrying the opening ID. Symbols respect view range and
crop, including when only the swing extends into the crop; drawing and picking
use the same clipped segments. Clicking the leaf/arc selects the opening, while
active placement retains precedence. Hinge/swing alter neither host apertures nor
shared type dimensions. No animation, plugin protocol change, installed-plugin-host
support or general mirror-tool behavior is introduced.

Floor plans show door and window symbols above the cut as selectable overhead
outlines when the visible height band intersects the opening. The band also
clips authored profiles and accessory extrusions. Overhead lines stay out of
semantic snaps and jamb dimensions. See [plan overhead lines](native-plan-overhead-lines.md).

Automated evidence: `crates/os-document/src/tests/openings.rs` validates shared
type assignment, atomic edit, conversion and history; `crates/os-storage/src/tests/openings.rs`
covers schema 7→10, frozen 9→10, 22→23, 23→24, 24→25 and 25→26 migrations, atomic
rejection, opaque-data preservation and archive round trips. `crates/os-model/src/opening_family.rs`
validates both profile topologies and component containment. `crates/os-geometry/src/openings.rs`
checks component extrusion and plan spans; `crates/os-geometry/tests/host_cut_profiles.rs`
checks triangular/arched cuts, orientation/winding, plan cut/projection crop and hit
geometry, section contours, layer volume/mass, joined wall members and exact default
rectangle equivalence. `crates/os-ui/src/opening_type_tools.rs` and
`crates/os-ui/src/opening_profile_tests.rs` cover shared-instance preflight, invalid
rollback, preview-only drafts, plan/mesh agreement, history, stale rejection and
archive reopen.
`crates/os-ui/tests/openings.rs` covers missing volume, plan gaps, picking,
save/reopen, regeneration, all four orientations for typed/legacy doors in both
wall directions, matching 3D leaves, both-direction window pane placement in plan
and 3D, shared type history/save/reopen, and cropped-arc picking. Desktop egui
tests exercise pointer preview/place, repeat placement, cancellation, collision
rejection, exact create/edit/delete, orientation preview/apply/cancel/stale
rejection, type-level pane-position cancel/stale/apply, component and host-cut
profile tabs, vertex dragging, cut-from-component, preview-only drafts, invalid
rejection, undo/redo, and both supported DPI profiles. These are headless egui
tests, not manual native visual acceptance.

The **View** ribbon's **Door/window schedule** button opens a live
native schedule with separate Door and Window tables. Rows show instance name,
resolved type (or legacy instance dimensions), host level and wall, width, height,
sill in [project units](#door-and-window-schedule-units), and the complete stable instance ID. Rows sort by level name,
kind, instance name, then ID. Values resolve from the current model every frame;
type edits, undo/redo, and reopened projects require no stored schedule copies.
Click a read-only cell to locate its opening on the host level. The schedule
prefers the active floor plan when it shows the opening, then looks for another
floor plan in stable view-ID order. It centers the visible opening symbol
without changing the plan's zoom. Plan crop, range, phase and category or
instance visibility determine which views qualify. If no floor plan shows
the opening, the current view and camera stay in place and the status explains
why navigation could not proceed.

Each row has a separate **Edit name** action. Typing changes only a local draft;
**Apply** submits one `Command::UpdateOpening` transaction and **Cancel**, Escape,
or closing the schedule discards the draft. That name editor leaves type,
dimensions, host, and level read-only. A changed document session/revision cancels the editor, including
changes caused by undo/redo. Invalid names display validation errors while retaining
the draft and leaving model/history unchanged. A successful rename is one undo step.

To edit a Mark, click its cell in a saved opening schedule. An empty Mark cell
offers **Set mark…**. Schedules without a Mark column, including the live
schedule, offer **Edit mark** beside the opening. **Apply mark** commits one
instance edit, and an empty field clears the mark. **Cancel mark**, Escape,
closing the schedule, or switching schedules discards the draft. Live opening
tags and sheet tables resolve the committed Mark.
The desktop test covers saved and live editing, validation and correction,
clearing, no-op Apply, schedule switching, and one-step undo and redo at
1280×800/100% and 1000×650/150%.

Focused evidence in `crates/os-ui/src/opening_schedule.rs`:
`resolved_rows_follow_type_history_and_archive_without_cached_data` covers typed
and legacy values, host/level lookup, type changes, undo/redo, and archive reopen;
`deterministic_order_and_invalid_references_are_explicit` covers stable ID ties
and missing-host diagnostics; `row_click_selects_and_navigates_without_model_or_history_changes`
exercises actual egui row clicks with and without a plan at 1280×800/100% and
1000×650/150%, checking unchanged model/history and visible missing-plan guidance.
`view_ribbon_opens_schedule_window` preserves View-ribbon access. The focused tests
`instance_name_editor_remains_draft_only_undoable_and_stale_safe`,
`invalid_name_draft_retains_value_and_model_until_correction`, and
`name_editor_cancel_and_escape_discard_without_history` cover egui editing/Apply,
undo/redo, validation rollback and correction, cancellation, and stale rejection.
For saved Door and Window schedules, clicking Width or Height opens a transient
metre-value cell editor; Window schedules also allow Sill, while Door sill stays
zero and read-only. Numeric editing is available in the saved Door and Window
categories. Typed edits pin the
instance override even when it equals the type value; **Inherit type value / reset
override** clears it. Legacy openings update their own stored dimensions and have
no inheritance control. Invalid or non-finite input and host-fit/clearance failures
retain the draft and leave model/history unchanged; a no-op adds no history.
Escape, Cancel, closing, or a stale document/opening/schedule context discards the
draft. Only committed model values feed live schedule rows and the existing sheet
preview/PDF table. Focused evidence is in
`numeric_schedule_cell_pointer_edit_opens_editor_and_enter_commits`,
`typed_schedule_dimensions_pin_equal_inherit_and_follow_type_edits`,
`legacy_window_schedule_edits_fields_and_door_sill_is_suppressed`,
`invalid_numeric_edit_rolls_back_retains_draft_and_allows_correction`,
`numeric_edit_cancel_escape_and_stale_schedule_or_session_never_commit`, and the
schedule/PDF assertions in `saved_schedule_sheet_live_preview_pdf_history_overflow_and_stale_export`.
The same window now includes a saved-definition picker, **New Door schedule**,
**New Window schedule**, **Configure schedule**, and **Delete schedule**.
Creation opens a draft with a unique suggested name and all eight columns.
Configuration edits the name, Door/Window/All category, included columns, column
order (left arrows), and the sort field. Enable **Rows descending** to reverse
the saved row sort. Stable instance ID breaks ties. Blank marks and unset
demolition phases sort last in either direction. **Save definition** commits one
transaction; Cancel, Escape, close, or a stale document discards the draft.
Invalid definitions retain the draft with an error. Deletion is undoable.
Saved definitions are model-owned `core.schedule` entities in schema 16 and
survive save/reopen; rows and selection remain derived/transient. The picker also
retains the original **All openings (live)** tables. Configured schedules display
one table so sorting applies across both categories when All is selected.

Evidence: `os-model/tests/schedules.rs` validates identities, bounded unique names,
columns and retention accounting; `os-document/tests/schedules.rs` covers atomic
commands and one-step history; `os-storage/tests/schedules.rs` covers representative
15→16 migration, atomic rejection, opaque data preservation and multiple-definition
archive roundtrip. `os-ui/src/opening_schedule/definitions.rs` tests category/column/
sort derivation, live edits/history, draft guards and actual create/configure/picker/
navigation clicks at both supported profiles. These are headless egui tests, not
manual native visual acceptance.

### Persisted opening schedule filters (schema 42)

Configure a saved Door, Window or All schedule to add, edit, remove or reorder
up to 32 filters. Empty filters include all rows in the selected category;
otherwise every rule must match (AND). Text fields Name, Type, Level and Host
support Equals, NotEquals, Contains and StartsWith. Matching uses Rust lowercase
mapping on both strings; accents and canonical Unicode forms are not normalized.
Text must be trimmed, at most 256 UTF-8 bytes and contain no controls. Empty
values are accepted only for the Mark equality comparisons below.
Numeric Width, Height and Sill rules support Equals, NotEquals, Less, LessOrEqual,
Greater and GreaterOrEqual with finite f64 metre thresholds. Comparisons use
live full-precision values, without tolerance or formatted-cell rounding.

Schema 86 adds **Mark** to the saved text filters and sort choices. Mark uses
the same case-insensitive filter operators. Leave the value empty with
**Equals** to find unmarked openings, or with **Not equals** to find marked
openings. Sort by Mark lists marked openings in lexical order, then unmarked
openings. Stable instance IDs break ties. Live Mark edits update the schedule,
sheet tables, and CSV results through the same row resolver.
Native plugins require API 66 with schema 86. Schema 85 documents migrate
without changing their existing schedule definitions.

Category selection and filters run in `defined_rows` before the configured sort.
That shared path drives the schedule window and `paper_table`, which supplies
sheet preview and searchable vector-PDF tables. Instance/type names, host/level
names and effective dimensions are resolved again after source edits and history
changes. Rules stay in the existing definition draft until Save; validation,
Cancel, Escape, close, stale revision/session and one-step history retain their
existing behavior. Switching to RoomFinish clears opening filters through the
category reset. Filters cannot be saved on RoomFinish schedules.

Schema 41→42 requires the schedules map, inserts empty filters into each legacy
definition, rejects an already-present filters field, and advances all native
headers atomically. The dedicated frozen schema-41 fixture verifies preservation
of existing data, archive round trips, ambiguity rejection and atomic failure.

Evidence: `crates/os-model/tests/schedule_filters.rs` (validation, strict tagged
serde, operators and memory); `crates/os-storage/tests/schedule_filters.rs`
(frozen migration and persistence);
`crates/os-ui/src/opening_schedule/definitions/tests/filters.rs` (AND/category,
case, exact boundaries, live source edits, history, visible rows and draft controls);
`crates/os-ui/src/plan_workspace/sheet_tests/filters.rs` (included/excluded
searchable PDF text, visible sheet rows, live dimensions, history and reopen).
UI acceptance runs at 1280×800/100% and 1000×650/150% using headless egui.

OR/nested predicates, custom fields, further totals and automatic sheet creation
remain open. See [sheet schedules](native-sheet-preview.md#live-saved-schedules)
for multiple placements, split tables and reflow. Native-window visual and
physical-print qualification remain open.

## Circular-arc hosted openings (no schema change)

Opening offset and width remain centerline stations measured from the wall's
stored start. Fit, end clearance, overlap and snap logic use those analytic
stations. The wall cut is swept radially through each resolved layer; profile
cut regions, jamb reveals, plan footprints, sections, and net per-layer volume
and mass use the same aperture. Panes, frames, lites and mullions follow the
radial host. A door leaf remains a rigid Euclidean panel in the tangent frame at
its hinge; the plan leaf and swing arc use that same frame. Tight-radius openings
are rejected when inner-face clear widths or the rigid leaf would be infeasible.

Preview remains transient: the model, history and 3D scene do not change during
pointer motion. A valid release commits through the existing opening command and
regenerates the curved host. No model schema, archive format, or plugin protocol
changed. Circular wall joins, room topology, wall-face/angular dimensions,
rectangular `Solid` conversion, IFC wall/opening exchange, splines and arbitrary
plugin host paths remain unsupported. Straight-host geometry retains its prior
path.

Evidence: `curved_host_door_and_window_draw_width_preview_commit_plan_and_geometry_both_dpis`
in `crates/os-ui/src/plan_workspace/arc_opening_tests.rs`, curved-host and
rigid-leaf tests in `crates/os-geometry/tests/wall_arcs.rs`, host-fit and overlap
checks in `crates/os-model/tests/wall_arcs.rs`, and
`arc_openings_are_hosted_while_joins_and_invalid_properties_fail_without_mutation`
in `crates/os-ui/tests/wall_arcs.rs`. Automated UI coverage runs at
1280×800/100% and 1000×650/150%; manual native-window visual inspection remains
open.

Still limited: multiple rings/holes, arbitrary/multiple/nested components,
constrained sketches, formulas, material assignment, office libraries, general
mirror/flipping tools, tags, plugin-defined host paths, general IFC
family/component round-trip, or production readiness. For straight hosts,
generated rectangular frame rails still require a rectangular host cut. Pointer
placement is limited to visible native straight or circular-arc walls. Native
manual visual inspection has not been performed.

## Sill override acceptance — 2026-09-26

Verified on the combined uncommitted jamb/Rehost + sill-override worktree:

- Full workspace: `cargo test --workspace --all-features --locked --offline --quiet`
  passed, 559 tests passed, 0 failed, 3 ignored (including doc tests).
- `cargo clippy --workspace --all-features --all-targets --locked --offline -- -D warnings`
  passed. Formatting and `git diff --check` passed.
- Focused sill UI tests: 3 passed. Instance controls and schedule editing run at
  1280×800/100% and 1000×650/150%. They cover inherited/override/reset behavior,
  disabled invalid text, invalid apply, Cancel/Escape/stale rejection, history,
  host regeneration, effective plan/section/3D geometry and consistent volume.
- Storage: 75 passed, including frozen schema 28, explicit null insertion,
  ambiguity/missing-field rejection, earlier migration chains and save/reopen.
  The chain now iterates explicit steps to avoid overflowing the default thread
  stack; existing snapshot assertions still compare all prior fields exactly.
- IFC exchange: 18 passed, 1 ignored. V2 preserves differing instance sills and
  explicit `Some(default)`; the frozen v1 fixture imports as inherited. Missing,
  inconsistent and malformed v2 metadata fail. The ignored independent
  IfcOpenShell gate was not run.
- Plugin host: 69 passed, including bounded workers with the API-10 probe fixture.
- All pre-existing added jamb/Rehost source lines remain present. No commit was
  created. Native manual visual acceptance remains open.

Exact files changed for this increment, relative to the repository root.
Existing six-file work was retained; shared files received additive sill changes,
required constructor initialization or documentation updates.

```text
README.md
crates/os-document/src/tests/openings.rs
crates/os-geometry/src/openings.rs
crates/os-ifc/src/reader.rs
crates/os-ifc/src/writer.rs
crates/os-ifc/tests/exchange.rs
crates/os-model/src/lib.rs
crates/os-model/src/memory.rs
crates/os-model/src/openings.rs
crates/os-plugin-api/src/lib.rs
crates/os-plugin-host/src/lib.rs
crates/os-plugin-host/tests/wasm_transport.rs
crates/os-storage/src/lib.rs
crates/os-storage/src/tests/openings.rs
crates/os-storage/tests/fixtures/schema-28-window-sills.json
crates/os-storage/tests/rooms.rs
crates/os-storage/tests/wall_types.rs
crates/os-storage/tests/window_sills.rs
crates/os-ui/src/desktop_tests/opening_family_tests.rs
crates/os-ui/src/opening_family_editor.rs
crates/os-ui/src/opening_profile_tests.rs
crates/os-ui/src/opening_schedule.rs
crates/os-ui/src/opening_schedule/definitions/tests.rs
crates/os-ui/src/opening_sill_tests.rs
crates/os-ui/src/opening_tools.rs
crates/os-ui/src/opening_type_tools.rs
crates/os-ui/src/plan_settings.rs
crates/os-ui/src/plan_workspace.rs
crates/os-ui/src/plan_workspace/opening_tests.rs
crates/os-ui/src/plan_workspace/sheet_tests.rs
crates/os-ui/tests/openings.rs
crates/os-ui/tests/perpendicular_joins.rs
crates/os-ui/tests/sections.rs
crates/os-ui/tests/wall_joins.rs
crates/os-ui/tests/wall_types.rs
docs/2d-coverage.md
docs/file-format.md
docs/ifc-roadmap.md
docs/native-hosted-openings.md
docs/native-wall-types.md
docs/plugin-api.md
fixtures/wasm-probe/plugin.toml
fixtures/wasm-probe/probe.wat
fixtures/window-sill-v1.ifc
plugins/walls/plugin.toml
plugins/walls/src/lib.rs
```

## Dimension overrides and anchored resize acceptance — 2026-09-26

This increment builds on the preceding uncommitted sill and jamb/Rehost work.
It intentionally changes jamb positioning to anchored width resizing; center
move and Rehost remain separate. No commit was created.

- Required nullable width/height overrides resolve through the shared model
  resolver, validate effective family/host dimensions and preserve explicit
  Some(default) pins. Type edits, invalid changes, invalidation and undo/redo
  are exercised in model/document tests.
- Frozen schema-29 migration tests preserve every prior field, sill pin,
  identity and opaque payload, reject ambiguous/missing fields atomically,
  and save/reopen inherited/equal/different pins. Earlier schema-28 sill
  fixtures/tests remain intact and run through the current chain.
- Real headless egui forms at 1280×800/100% and 1000×650/150% cover independent
  inherit/override/reset, invalid enabled input, ignored disabled input,
  preview non-mutation, cancel/stale contexts, commit/history and host regeneration.
  Existing form assertions now scroll to offscreen controls/preview, retaining
  visible-control checks. Schedule rows and sorting use effective dimensions;
  selected-window schedule editing uses the existing instance route.
- Both jambs are tested across typed/legacy doors/windows and reversed hosts:
  opposite jamb fixed, off-center press correction, no-op release without pinning,
  snapping/self-exclusion, transient preview, one-step undo/redo, frame-fit,
  crossing/sub-mm/host/pier/overlap rejection, cancellation and pan/tool precedence.
- IFC v3 roundtrips shared defaults and inherited/equal/different pins, including
  all-pinned types, for doors and windows. Malformed/mixed/inconsistent metadata
  fails. Frozen v1 and v2 window imports, retained v2 sill tests and one-occurrence
  sill override acceptance remain covered. This is a bounded OpenStructure dialect.

Final gates (all locked/offline; final workspace run started after the frame-fit
and left-side overlap tests were added):

- `cargo test -p os-model -p os-document -p os-storage -p os-plugin-api -p os-plugin-host -p os-ifc -p os-ui --all-features --locked --offline --quiet`: exit 0.
- `cargo test --workspace --all-features --locked --offline --quiet`:
  **569 passed, 0 failed, 3 ignored**, including doc tests.
- UI: **161 unit tests passed, 2 ignored; 43 integration tests passed**.
  IFC exchange: **21 passed, 1 ignored**.
- `cargo clippy --workspace --all-targets --all-features --locked --offline -- -D warnings`: exit 0.
- `cargo fmt --all -- --check` and `git diff --check`: exit 0.
- Native manual visual qualification and independent hosted IFC viewer
  qualification remain open. No generic plugin gesture expansion or Revit
  parity is claimed. Generic API 2 and container 2 remain unchanged.

Exact files changed in this dimension increment (47; relative to repository
root). Constructor-only changes initialize the two required override fields.
The pre-existing frozen schema-28 and IFC-v1 files were not changed here.

```text
README.md
crates/os-document/src/tests/openings.rs
crates/os-geometry/src/openings.rs
crates/os-ifc/src/reader.rs
crates/os-ifc/src/writer.rs
crates/os-ifc/tests/exchange.rs
crates/os-model/src/lib.rs
crates/os-model/src/memory.rs
crates/os-model/src/openings.rs
crates/os-plugin-api/src/lib.rs
crates/os-plugin-host/src/lib.rs
crates/os-plugin-host/tests/wasm_transport.rs
crates/os-storage/src/lib.rs
crates/os-storage/src/tests/openings.rs
crates/os-storage/tests/fixtures/schema-29-opening-dimensions.json
crates/os-storage/tests/opening_dimensions.rs
crates/os-storage/tests/rooms.rs
crates/os-storage/tests/wall_types.rs
crates/os-storage/tests/window_sills.rs
crates/os-ui/src/desktop_tests/opening_family_tests.rs
crates/os-ui/src/opening_family_editor.rs
crates/os-ui/src/opening_profile_tests.rs
crates/os-ui/src/opening_schedule.rs
crates/os-ui/src/opening_schedule/definitions/tests.rs
crates/os-ui/src/opening_sill_tests.rs
crates/os-ui/src/opening_tools.rs
crates/os-ui/src/opening_type_tools.rs
crates/os-ui/src/plan_settings.rs
crates/os-ui/src/plan_workspace.rs
crates/os-ui/src/plan_workspace/opening_tests.rs
crates/os-ui/src/plan_workspace/sheet_tests.rs
crates/os-ui/tests/openings.rs
crates/os-ui/tests/perpendicular_joins.rs
crates/os-ui/tests/sections.rs
crates/os-ui/tests/wall_joins.rs
crates/os-ui/tests/wall_types.rs
docs/2d-coverage.md
docs/file-format.md
docs/ifc-roadmap.md
docs/native-hosted-openings.md
docs/native-wall-types.md
docs/plugin-api.md
fixtures/wasm-probe/plugin.toml
fixtures/wasm-probe/probe.wat
fixtures/window-sill-v2.ifc
plugins/walls/plugin.toml
plugins/walls/src/lib.rs
```

## Direct plan door controls

When one visible native door is selected in its host-level floor plan, two
labeled controls can appear. On straight hosts they sit above the jambs. On
circular arcs they center on the analytic center grip, with a deterministic
alternate row if the first position conflicts or does not fit. **Hinge** toggles
Start/End along the wall's stored station direction; **Swing** toggles Left/Right
relative to the local tangent's left normal at the effective hinge. For either
sweep sign, this is not screen-left/right or a global inside/outside choice.
Hovering explains the reference direction. Both controls have accessible action
labels and distinct hover/pressed states.

Hinge/Swing controls are hidden for windows, multiple/unselected or hidden/cropped
doors, active tools, and whenever their hit areas overlap each other or any
center/jamb grip acquisition area. Typed windows instead expose **Side** when
their effective pane is LeftFace or RightFace, and **Flip lite** when the type
has a side-lite. A Center pane has no Side action; legacy windows have neither
window action. These controls also work on circular arcs: both rows are centered
on the analytic center grip, with a deterministic alternate row when needed.
Pane side means the host's local left/right face (not screen direction), and lite
Start/End follows the stored wall station direction, including either sweep
sign. For arcs all three analytic anchors must be inside crop and canvas; each
button must fit with padding and avoid the other action and grip acquisition
areas. Placement does not change the hit radius or orientation behavior.

Each click clones the selected instance parameters, changes exactly one
orientation field, and submits the existing validated `Command::UpdateOpening`.
The opening identity, host, offset, definition, dimensions, overrides, type/family,
material assignments and the other orientation field are preserved. Plan symbol
and opening geometry regenerate through the existing evaluators; arc flips
preflight component geometry before committing. Undo and redo each restore the
complete change in one history step. No model schema or API change is involved. The press owns
the pointer until release: dragging, Escape, pointer loss, or changed document,
revision, selection, drawing, view/settings, provider, camera or canvas cancels
the flip without starting move, resize, selection or pan.

Headless egui tests in `crates/os-ui/src/plan_workspace/opening_tests.rs`
exercise both controls at 1280×800/1× and 1000×650/1.5×, at the fixture's
35 px/m zoom, for forward/reversed hosts and typed/legacy doors. They cover
independent toggles, preserved material assignments and dimension pins, plan/scene regeneration, one-step
undo/redo, tool and visibility suppression, hit-target separation from move and
jamb grips, hover/pressed feedback, tooltips, accessible labels, stale/cancelled
presses and clicks whose press/release arrive in one frame. Curved-host
acceptance in `crates/os-ui/src/plan_workspace/arc_opening_tests.rs` covers both
sweep signs on major, angle-wrapping arcs, typed/legacy doors, ordinary and high
zoom, analytic-center placement/crop, alternate-row fallback, hit separation,
preview immutability, tangent-relative leaf geometry, one-field history and
multi-selection/cancel ownership at both display profiles. Curved-window
acceptance covers unequal two-bay pane/lite geometry, both independent flips,
effective pane/lite pin preservation, preview immutability, regenerated plan/3D,
undo/redo, Center/legacy action suppression and alternate-row placement at both
DPI profiles. Curved phase/provider staleness and exhaustive window-action
visibility combinations remain untested. Native visual inspection and
physical-print qualification remain open.

## Array along wall

Select one visible native hosted door or window, then choose **Architecture →
Array along wall**. Count is 2–256, including the unchanged source. Spacing is
positive centre-to-centre distance in metres, measured along the straight or
circular host's analytic centerline. Start and End refer to the host's stored
endpoints, including when the wall is rotated or reversed. The panel
shows the clear gap (spacing minus effective opening width), proposed copies
appear in plan, and invalid batches report the first invalid copy index.
Nonfinite input and distance/offset overflow are rejected.

Choose **Fit to wall end** to set the clearance between the last copy's
nearest jamb and the chosen wall endpoint. OpenStructure keeps the source
fixed and divides the centerline distance to the last copy into equal spaces.
The preview shows the calculated spacing and clear gap. On arcs, the
calculation uses distance along the arc and the instance's effective width.
An array that crosses the source, overlaps another opening, or fails the
host's clearance checks cannot apply.

Each copy receives a new UUID, the same host, and source offset plus or minus
its index times spacing. Name, typed or legacy definition, type/family references,
dimension overrides, hinge and swing are preserved. By default each copy
can move independently.

Two optional controls keep the layout coordinated after placement.

- **Keep equal gaps** requires at least three openings including the source.
  Moving either outer opening or changing widths redistributes the interior
  copies to maintain equal clear distances between adjacent jambs. With
  different widths, center spacing can vary. The source retains its existing
  constraints. Use the opening spacing controls to release the series.
- **Lock last jamb clearance** is available in **Fit to wall end**, including
  for a single copy. It holds the requested distance from the selected end
  through host and width changes. Switching back to **Fixed spacing** before
  applying clears this choice.

For example, select a window, choose a count of four and fit toward **End**
with 0.5 m clearance. Enable both controls. Extending that end keeps the
last window 0.5 m from it and spreads the two interior windows evenly.
The constraints survive save and reopen.

### Change the number of linked openings

1. Select a visible door or window in an equal-gap series. An outer anchor
   also works. Choose **Architecture → Array along wall → Edit array count**.
   If an anchor belongs to two spans, choose the span by its wall stations.
2. Set the total to 2–256, including both anchors where present. **Start**
   and **End** refer to the host's stored direction. Existing openings retain
   their IDs and order. The preview recalculates clear distances along
   straight and circular walls.
3. Increasing the count adds copies of the selected opening on the chosen
   side, inside the outer anchors. **Copy tag in this plan** adds matching
   tags for new openings if the selected opening already has one.
4. Decreasing the count highlights removals in red. Review the marks, names,
   stations and number of related tags across all plans. Check **Confirm
   listed removals**. Changing the count or side clears confirmation.
5. Choose **Apply count**. Undo restores the previous openings, tags and
   constraints together. **Cancel array** or Escape discards the preview.

With two outer anchors, reducing to two keeps both anchors and ends their
spacing relationship. For a series measured to the wall ends, all members
participate in equal spacing, including when only two remain. All members
must be visible in the plan. A dimension referencing a proposed removal
blocks that edit. Group members require group editing. Independent copies
and a lone end lock do not define an equal-gap series.

**Copy tag in this plan** is off by default and offered only when the source has
an active-plan tag. New tags receive new IDs and opening targets, retain the
label preset, and move their relative tangent/normal position into each copy's
local host frame (equivalent to translation on straight hosts). Other views'
tags are not copied. Creation checks resolve
each new target, and whole-model validation enforces per-view uniqueness and
the 10,000-tag limit.

Preview changes neither model, history nor 3D. Apply rebuilds the batch from the
current document, checks host end/head clearances, family fit and at least 1 mm
separation from existing and proposed openings, and preflights native wall and
opening meshes. The existing native document command path submits all openings
and optional tags and locks in one transaction. Validation failure leaves the document,
history and scene unchanged; a successful commit regenerates plan and 3D and
can be undone or redone in one step.

The draft uses the existing Rehost context guard. Escape, pointer loss, selection,
view/settings, drawing, document session/revision or provider changes discard it.
It owns canvas input ahead of grips, selection and pan; a consumed press stays
consumed through release. No schema, storage format or plugin gesture protocol
changes are required.

Evidence: `cargo test -p os-ui --all-features opening_array -- --test-threads=1`
passed **6 tests** on straight hosts. The curved-host two-DPI placement/move/
array test below also validates analytic station spacing for doors and windows.
Tests live in
`crates/os-ui/src/plan_workspace/opening_array_tests.rs`, registered under the
existing opening interaction harness. Real headless egui frames exercise
1280×800 at 100% and 1000×650 at 150%. Coverage includes typed/legacy doors and
windows, rotated/reversed hosts, both directions, transient preview, preserved
instance data, translated tag targets/positions/presets, one-step undo/redo,
split plan/scene regeneration, save/reopen, numeric bounds/overflow, existing and
proposed opening collisions, host/family fit, tag limits, visibility, selection,
provider/revision guards, Escape and pointer-loss ownership.

Fit-to-end tests exercise the mode switch and exact input at both DPI
settings, toward Start on a reversed straight wall and toward End on a
clockwise major arc. They verify equal spacing, exact terminal clearance,
width overrides, unchanged preview state, and one-step undo. A wrong-direction
run or a collision at the final copy leaves the whole batch unapplied.

Validation for this increment:

- `cargo test -p os-ui --all-features -- --test-threads=1`: 289 unit tests and
  46 integration tests passed; 4 installed-Wall-guest tests ignored; no doctests.
- `cargo clippy -p os-ui --all-features --all-targets -- -D warnings`: passed.
- `cargo fmt --all -- --check`: passed.
- `git diff --check`: passed (existing line-ending warnings only).

The linked array checks cover both display profiles, wall extension, moving
the source, resizing the final copy, arc placement, lock combinations,
history, storage, regenerated panel geometry and collision rejection.

Arrays use one native straight or circular host and one selected source.
Multi-host arrays, count formulas and general entity arrays remain open. Preview remains clipped to the active
plan/canvas. Automated evidence is headless egui, not native-window visual or
physical-print acceptance. Independent installed-provider acceptance is not
newly exercised by these array tests.

## Reassign selected openings to a project type

To collect instances of an existing type, select a typed opening or an opening
type and choose **Properties → Select all instances**. **Active floor plan**
selects independent matching openings shown on the current host-level plan,
including those outside the current zoom. It respects the plan crop, phase,
category visibility and hidden instances. **Entire project** also includes
independent matching openings on other levels or hidden in views. Both scopes
match the type ID and leave grouped members under their group owner's control.
An empty result keeps the previous selection. Selection creates no document
change or undo entry.

After **Entire project**, choose **Properties → Change type across project…** to
reassign up to 256 selected openings in one transaction. Every affected host,
including hosts on other levels, must pass the same fit and geometry checks.
A floor-plan preview updates visible wall apertures and opening symbols
independently so hidden symbols stay hidden. When no floor plan is active, the
dialog still validates the whole selection and reports the pending change count.
Use **Edit instances across project…** for batch instance properties on the
same project selection.

Select 1–256 visible native doors or windows in their host-level floor plan,
then use **Architecture → Change opening type…**. Shift-drag selection can
collect a batch. Every member must be an opening of the same resolved kind;
hidden, cropped-out, other-level, mixed-kind and non-opening members are rejected
instead of skipped. The picker offers existing project types of that kind and
includes stable UUIDs so duplicate names remain distinguishable.

**Pick type from plan** hides the dialog while you choose a visible, typed
opening of the same kind outside the target selection. The source contributes
its project type. Its instance overrides, pose and metadata stay with the
source. The dialog returns with the picked type and recomputes the whole-batch
preview. Blank, wrong-kind and untyped picks leave the picker active. Escape
discards the draft.

Typed instances retain all overrides. Values that are inherited follow the
destination type, including its family and materials. Legacy instances become
typed instances with their effective width, height and window sill pinned as
overrides; the dialog explains this policy. UUID/header/metadata, host, first-jamb
offset, hinge/swing and attached tags remain unchanged. Straight and signed major
circular-arc hosts use the existing native geometry evaluators.

The dialog keeps a disposable candidate. Valid candidates replace selected
symbols and affected host apertures only in the plan paint stream. Model,
history, cached drawing and 3D are unchanged until Apply. The whole candidate
must pass model validation, opening fit and separation checks, every affected
host mesh and its opening panel meshes. An invalid member rejects the whole
batch and the dialog reports its opening or host ID. Canvas gestures are
suppressed while the dialog is active.

**Apply type** rebuilds and validates the candidate before submitting only
changed `UpdateOpening` commands in one document transaction. Identical
assignments create no history entry. Commit regenerates plan/3D; undo and redo
retain the opening selection. Cancel, Escape, or a changed document session,
revision, selection, view/settings, provider activation/signature or drawing
discard the draft. No schema, storage or plugin protocol changed.

Evidence: `crates/os-ui/src/plan_workspace/opening_type_assignment_tests.rs`
uses real headless egui frames at 1280×800/100% and 1000×650/150% for single and
batch selection, Door/Window, typed inheritance and pins, legacy conversion,
straight and both signed major-arc hosts, immutable painted previews, invalid
batch rejection, no-op, cancellation/staleness, selection-preserving undo/redo
and regenerated plan/3D. It also covers marquee input, duplicate-name UUID
selection, preserved tags/dimensions with live resolution, and save/reopen.
Source picking is exercised in the split view at both profiles with blank and
untyped picks, Escape, preview before Apply, unchanged source and selection,
and one-step undo for two target windows.
This does not qualify native-window appearance or physical printing. General
mixed-category bulk properties, formula-driven families and persistent
constraints remain open.

### Match a door or window type in plan

Open **Snaps → Match Opening Type** and pick a typed door or window as the
donor. Click the openings of the same kind you want to match. Click a staged
target again to remove it. The preview shows the new symbols and host cuts.
**Apply** commits the staged assignments together, and Escape cancels.

The target keeps its host, location, handing, instance overrides, and attached
tags. Inherited dimensions follow the donor type. Legacy targets keep their
current effective width, height, and window sill as overrides. A target whose
pose or fit conflicts with that type is rejected without clearing the other
staged targets.

## Temporary opening spacing dimensions

Select exactly one visible native door or window in its host-level plan. Two
temporary metre values measure from its start/end jamb along the wall's stored
Start → End direction to the nearest qualifying other opening jamb on that side,
or to the corresponding wall endpoint. On straight hosts this is the usual
axis distance; on circular arcs it is centerline travel along the stored sweep,
including major arcs rather than the shorter route around the circle. Rotated,
reversed and clockwise/counterclockwise hosts use the same station convention.
Arc dimensions are drawn as concentric curves with radial witnesses and an
`Arc` label; their display offset is cosmetic and the exact value always uses
the host centerline radius. References must be present in the current
phase/range drawing and inside the crop and canvas. A partially cropped neighbor
can supply its visible jamb when its centerline anchor remains visible. A side
is suppressed if its full measured graphic or label cannot fit visibly without
overlapping the other label, flip buttons or opening grips.

Click a value, enter an exact distance in metres, and press Enter. Escape cancels.
The draft starts with the full precision distance; the plan label displays three
decimal places. Numeric edits do not snap or round. Only the selected opening's
offset changes: UUID, host, name, typed/legacy definition, dimension and pane
overrides, hinge/swing, and type/family/material assignments are preserved.
The exact neighbor+jamb or endpoint is resolved again at commit using the current
effective width. Disposable model and geometry preflight precede the existing
`UpdateOpening` command. A successful change is one undo/redo step; a no-op has
no history entry. Invalid text, insufficient clearance and overlap remain in the
draft without changing the model, history, scene or cached plan drawing.

Placement, Rehost, arrays, wall handles, flip controls and center/jamb grips take
precedence. A spacing press remains consumed through release even when cancelled,
so it cannot become a pan or selection. Escape, pointer loss, selection,
document session/revision, view/settings, drawing identity, provider activation
or signature, camera/canvas, and reference changes cancel stale edits. The
installed-provider bounded command path is unchanged. Measuring and entering
a spacing value creates no persistent dimension. An explicit endpoint lock
or **Keep centered (EQ)** saves the constraint with the opening.

Automated evidence lives in
`crates/os-ui/src/plan_workspace/opening_spacing_tests.rs`. Headless egui frames
cover 1280×800 at 100% and 1000×650 at 150%, typed/legacy doors and windows,
both sides, neighboring jambs and wall endpoints, forward/reversed and rotated
straight hosts, major circular arcs in both sweep directions, exact centerline
travel versus chord distance, exact keyboard entry, no-op/history and preserved
fields, invalid drafts, changed references and stale contexts,
phase/range/visibility/crop/canvas, precedence, Escape and pointer loss. Unit
tests also cover radial jamb qualification, bounded arc tessellation and cropped
major-arc extrema. These tests do not qualify
native-window appearance, physical printing, or independent installed-provider
operation. This increment is limited to temporary spacing edits on straight and
circular-arc native hosts; other path types remain unsupported.
Door/window category visibility is implemented separately above; general
view/detail visibility across other model categories and full Revit workflows
remain open.

## Paired casement windows (schema 83→84)

Typed rectangular windows can use the `PairedCasement` operation. The type owns
the Start sash width fraction and center-mullion width; the instance stores
independent Start and End angles from 0–90 degrees. Both sashes hinge at their
outside jambs and open toward the wall's local positive normal. A fixed center
mullion remains in place. Plan symbols, generated solids, sash accessories and
pose handles use the same derived sash geometry.

On an eligible straight native host, select the window and choose **Adjust
opening pose** to select either sash and drag its free edge. The preview is
temporary; release commits one `UpdateOpening` transaction, and undo/redo acts
on both angles as one instance value. The opening UUID, host, type, dimensions,
overrides, materials and unselected sash angle are preserved. Properties also
allow exact numeric entry for both angles. Editing a shared type, applying a
different type in plan, or replacing a type from a package can reset
incompatible poses to Default with explicit consent. Compatible poses and
other overrides stay intact.

The family editor supports explicit `StartSash` and `EndSash` accessory
attachments. Schema 83→84 upgrades family v10 to v11 and preserves existing
single-casement poses. Opening-type packages advance from v10 to v11 with the
same family upgrade. Older schema/package payloads reject paired-casement
operations, pair-angle states, and sash-specific attachments rather than
silently changing their meaning. Full-model native plugins require API 64 and
schema 84; generic plugin API 2 is unchanged.

Evidence: `crates/os-model/src/openings.rs`,
`crates/os-model/src/opening_family.rs`,
`crates/os-geometry/src/openings.rs`,
`crates/os-ui/src/plan_workspace/opening_pose_tests.rs`,
`crates/os-storage/tests/paired_casements.rs`, and
`crates/os-ui/src/opening_type_tools.rs`. Bounded IFC4 exchanges the paired casement
layout, mullion and both authored sash angles. See the [IFC exchange contract](ifc-roadmap.md#bounded-hosted-opening-contract).
Curved hosts, custom profiles, collision handling, animation, and broader
Revit parity remain open.

Validation for temporary spacing:

- `cargo test -p os-ui --all-features --locked --offline opening_spacing -- --test-threads=1`:
  12 passed, including major-arc edits at both display profiles and unchanged
  straight-host coverage.
- `cargo test -p os-ui --all-features --locked --offline --lib -- --test-threads=1`:
  380 passed, 4 installed-Wall-guest tests ignored.
- `cargo clippy --workspace --all-features --all-targets --locked --offline -- -D warnings`: passed.
- `cargo fmt --all -- --check`: passed.
- `git diff --check`: passed (existing line-ending warnings only).
