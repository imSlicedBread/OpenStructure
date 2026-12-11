# Native project phases and element lifecycles

Model schema 44 and native Model API 25 introduced the persisted phase/lifecycle
foundation. Each project starts with ordered `Existing` and `New Construction`
phases, referenced by stable UUID. Walls, hosted openings, floors, stairs,
roofs, ceilings, columns, rooms and room-separation lines can record a creation
phase and optional demolition phase. New document-command additions default to
the latest phase. Lifecycle changes are ordinary atomic document commands and
participate in undo/redo.

The model derives `Existing`, `New`, `Demolished`, `Temporary`, `Future` and
`PreviouslyDemolished` relative to a target phase. A first-phase element is
Existing; an element created in a later target phase is New. Same-phase creation
and demolition is Temporary. Native schema-43 files migrate atomically: every
existing phaseable element is assigned to Existing, preserving their visible
legacy behavior. The generated phase IDs are deterministic per project so
reopening an unsaved legacy file does not change identity. Strict validation
checks phase name/identity/order bounds, lifecycle references/order, and
explicit hosted-opening lifetimes against their wall. Generic plugin API 2 and `.osb`
container 2 are unchanged. Current full-model native plugins require API 92/schema 112.

Focused evidence:

- `crates/os-model/src/phases.rs` covers ordering, status derivation and invalid
  phase references.
- `crates/os-document/tests/phases.rs` covers latest-phase defaults, atomic
  invalid edits, lifecycle changes and undo/redo.
- `crates/os-storage/tests/phases.rs` covers schema-43-shaped migration,
  preservation and atomic rejection of ambiguous phase fields. Its fixture is
  assembled from a current model and downgraded, rather than stored as a frozen
  historical JSON artifact.
- Bounded IFC4 preserves the ordered phase catalog and explicit lifecycles for
  supported walls, slabs, columns, doors, windows, straight flights and stair
  railings. Import restores phase IDs, names, creation and demolition references.
  Saved phase views and filters stay in the native
  project. See [IFC construction phases](ifc-roadmap.md#construction-phases).

## Desktop authoring

Manage → Manage phases opens an ordered, local phase draft. Add phase appends
at the end; selecting a phase exposes its name, adjacent Move up/Move down,
and Delete phase. Apply phases commits the draft as one document transaction
and one undo/redo step. An adjacent swap uses two `UpdatePhase` commands;
deleting an unused middle phase includes the required order renumbering in
the same batch. UUIDs remain stable. The first phase is pinned because
elements without an explicit lifecycle fall back to that phase. Referenced
phases cannot be deleted, and lifecycles are never silently remapped.

For a single selected phaseable element, expand Properties → Phasing to edit
Created in and optional Demolished in (`None` clears demolition). Same-phase
creation and demolition displays Temporary. Apply lifecycle submits exactly
one `SetElementLifecycle` command. Cancel lifecycle or Escape discards local
edits; selection, document revision, and session changes also discard them.
Invalid names, capacity, order, and element/host lifetimes leave the committed
model, revision, and history unchanged. Validation errors remain in the current
draft for correction.

For two or more selected doors or windows, expand **Properties → Opening phasing**.
Each field starts at **Keep** and shows its current phase, **No demolition**, or
**Mixed**. Choose a creation or demolition phase, or choose
**No demolition** to clear demolition. The count shows how many openings would
change. Apply becomes available when the whole change passes phase and host
validation. One Undo restores the batch, including implicit lifecycles.
Cancel, Escape, or a selection, revision, or session change discards pending edits.
The seven desktop phase tests passed, including explicit clearing, preservation
of implicit lifecycles, atomic rejection of an opening created before its host,
and undo/redo. The combined phase, opening schedule, and placement orientation
run passed all 75 selected tests.

Door and window placement and copy in a plan pinned to an earlier phase use
that plan's creation phase. The preview checks the host lifetime and the
prospective opening's visibility under the plan filter. See
[placement in native plans](native-hosted-openings.md#placement-in-earlier-phases).

Cancel phases or Escape discards the manager draft. A session/revision change
automatically closes it and reports that its edits were discarded. The modal
consumes keyboard input before document/plan shortcuts, including on the frame
Escape closes it. These controls do not change the schema or plugin protocol.

Authoring evidence run for this increment:

- `cargo test -p os-ui --lib desktop_tests::phase_tests -- --nocapture`:
  4 passed. Real egui input covers add/rename/adjacent moves/unused middle
  deletion, stable IDs, native save/reopen and single-step undo/redo; first and
  referenced phase deletion, invalid names/capacity/reorder; wall, hosted opening
  and room demolition assignment/clearing, Temporary and invalid lifetimes;
  stale selection/revision/session drafts, Cancel/Escape, and modal shortcut
  precedence with both undo and redo entries available. The phase-management
  persistence flow runs at 1280×800/1× and 1000×650/1.5×.
- `cargo test -p os-ui --lib -- --test-threads=1`: 287 passed, including the
  four phase tests and existing desktop interaction tests.
- `cargo test --workspace -- --test-threads=1`: passed, including doctests.
- `cargo clippy --workspace --all-features --all-targets -- -D warnings` and
  `cargo fmt --all -- --check`: passed.

### Demolish from a floor plan

Choose **Demolish** in a native floor plan or its split 2D/3D workspace.
The toolbar shows the phase captured from the plan. Click a visible native
wall, door, or window to set its demolition phase. Hover previews the
affected count or the validation error. Escape cancels the tool, and a drag
does not demolish or pan.

Demolishing a wall includes its hosted doors and windows in one Undo step.
Earlier demolition dates are preserved. If any hosted opening starts after
the chosen phase, the edit is rejected as a whole so the later work can be
resolved explicitly. Demolishing a single door or window changes its own
lifecycle. Grouped targets require an explicit group workflow.

The focused all-feature UI run passed 24 tests, including lifecycle planning,
same-station historical replacements, filters and view changes, and click, drag, Escape, stale release
and undo/redo through egui at 1280×800/100% and 1000×650/150%.


Select 2–64 visible native walls, doors, or windows and choose
**Demolish selected** to apply the same phase in one Undo step. A selected
wall includes every hosted opening, including any already selected.
A filtered, cropped, or stale selection leaves the whole batch unchanged.
The 21-test demolition run passed, including mixed selections, early
demolition dates, duplicate hosts, future-opening rejection and both
desktop scaling profiles.

## Per-plan phase display (schema 45)

Plan settings now includes Target phase and Phase filter in the existing local
draft. Apply makes one `UpdateView` transaction, with the existing revision/session
checks and undo/redo. Newly created floor/RCP views and migrated older plans pin
the latest project phase. The explicit `Latest phase` option follows future phase
changes. Deleting a phase referenced by a pinned plan is rejected atomically.

Version-3 settings strictly persist both `target_phase` and `phase_filter`.
The explicit 44→45 migration rejects partially upgraded data and preserves all
other plan settings, metadata and opaque plugin content. Existing schema-2 frozen
plan fixtures continue through the migration chain; the isolated schema-44 test
uses a deliberately downgraded migrated document, not a frozen schema-44 artifact.

Before native geometry is derived, visibility includes the chosen filter's
Existing/New/Demolished/Temporary statuses and excludes Future and
PreviouslyDemolished. This covers walls, doors/windows, floors, stairs, roofs,
ceilings, columns, rooms and room separators. In a displayed wall, apertures
follow the physical phase even when a phase filter hides their symbols.
At the demolition phase, a door or window leaves a dashed
symbol and the plan restores the host wall across the old aperture. Show
Demolished can draw that symbol on an existing host without drawing the wall.
The same rule feeds plan canvas and sheet drawing. The regression
`demolished_opening_keeps_dashed_symbol_without_cutting_existing_host` covers
doors and windows before, during, and after demolition and checks both Show All
and Show Demolished. The 11 focused plan and split-view regressions passed.
Joins to hidden walls are excluded from the view geometry. Room/opening tags and
dimensions with phase-hidden references are omitted. Grids, detail lines,
section markers and generic plugin graphics retain their existing view behavior.
Door and Window category switches are separate from this lifecycle filter:
category-hidden openings keep their host-wall cutouts but omit opening symbols
and dependent plan annotations. Future and previously demolished openings leave
the wall intact. Plan category visibility does not affect saved schedule rows.

Plans and native schedules can also show **Complete** (Existing and New),
**Existing + demolished**, or **New + demolished**. The New + demolished
plan filter shows new and demolished doors and windows on an existing host
while hiding the host's wall body. Opening schedules using that choice also
include those hosted rows. The target phase still supplies physical apertures
for visible walls.
Six focused tests passed, including desktop selection, apply, and undo at
1280×800/100% and 1000×650/150%, plus shared plan, schedule, and output checks.

The shared `PlanDrawing` resolves subdued gray Existing, dark blue New, dashed
muted red Demolished and dashed purple Temporary linework. Category weights are
retained where defined. Phase color/dashes override linked/local graphics;
selection remains a transient overlay. Canvas, sheet preview and vector PDF
consume these same appearances, including stair tread footprints and arrows,
columns, ceilings, room outlines and room separators. Stair items are flattened
into the common native footprint/line collections by `with_stairs`.

The existing `PlanContext` revision identity rejects stale geometry and provider
results. Provider authority is checked again when results are consumed. No
additional context fields, generic protocol changes or container changes were needed.

Focused evidence for this slice:

- `crates/os-ui/src/plan/phase_tests.rs`: all six statuses/five filters, all native
  categories, independent views, opening cutout/host/annotation parity, snapping,
  picking, stale snapshots, native/provider precedence, explicit phase-reference
  rejection, one-step history, save/reopen and stair sheet/PDF stroke identity.
- `crates/os-ui/src/desktop_tests/plan_phase_tests.rs`: real egui settings, drafts,
  stale edits, history, canvas/paper style parity, committed stair arrow/tread
  colors and unchanged split 3D, at 1280×800/100% and 1000×650/150%.
- `crates/os-ui/tests/provider_plans.rs`: phase edits reject prepared results;
  generic graphics remain unphased and unload invalidates composed drawings.
- `crates/os-storage/tests/plan_settings.rs`: migration defaults/preservation,
  missing/invalid/ambiguous phase fields, invalid references, file preservation
  on rejected open, and native save/reopen.

Physical room enclosure uses the plan's target phase, independent of its graphic
Phase filter. Only Existing, New and Temporary native wall paths and separators
participate; a visibility filter cannot change room boundaries or areas. Room
placement assigns the view's target phase in the same transaction as AddRoom.
Reflected-ceiling-plan room associations and ceiling authoring resolve against
that target, with a cache isolated by `(level, phase)`. In a split view with a
pinned plan phase, the 3D pane shows native construction physically present in
that phase. It scopes wall cutouts and resolves room-linked ceilings at that
phase. Walls with phase-specific apertures or joins are rebuilt from the
document even when their unphased 3D mesh is unavailable. The plan's graphic
phase filter does not change the 3D geometry. Saved
sections can also show a pinned phase or the latest phase. See
[native sections](native-sections.md).

In standalone 3D, open a named view and use **View phase** to show **All phases**,
follow **Latest phase**, or pin a named phase. Each saved Perspective view
retains its own phase choice. Changing it is one Undo step. The active view and
camera remain session settings. A split view follows the plan's pinned phase
and preserves the saved standalone choice for when you return.
Walls created through the installed Wall worker use the same native phase
geometry as walls created with the bundled tool. The 3D pane flags unavailable
native geometry and unresolved room-linked ceilings. Generic plugin meshes
retain their existing visibility.
The schema 89 geometry unit suite passed all 99 tests, including scoped join
stations, removal of contacts with absent phase members, and elevation
apertures and panels for historical replacements.
The schema 89 desktop snapshot passed the installed Wall guest parity test
for scoped wall apertures and opening panels.
The schema 90 staging executable passed the same installed-guest test.

In a pinned plan, wall Properties reports net volume and layer quantities for
that phase. Only physically present openings deduct material and only present
walls contribute to joins. The phase filter changes plan graphics without
changing these quantities. Standalone and unpinned views retain the model-wide
readouts.

In **Show New**, a new wall joined to a hidden existing wall keeps its joined
extent. The hidden member has no plan graphics, picking, or snaps, and the
visible wall retains its exposed end outline.

## Linked native projects (schema 93)

Save the host project, then open **Manage → Project links**. Enter the source
`.osb` path relative to the host file, such as `../structure.osb`, and choose
**Review attachment**. Check the source identity, suggested phase pairs, and
placement in host coordinates, then choose **Apply link**. Attaching, editing
the mapping or placement, and detaching each take one Undo step.

Standalone and split 3D resolve the linked project's physical geometry using
the mapped source phase. Several host phases can share a source phase when
the pairs follow chronological order. All phases uses the source aggregate
view. A missing phase mapping makes the link unavailable in that view.
Linked picks identify the source instance and element and leave the host
selection clear.

Opening or undoing a detach restores the checked source from its saved
locator and accepted SHA-256. Missing or changed sources stay visible in
the link list with a diagnostic. Select a saved link and use **Review reload**
and **Apply link** to accept a changed archive from the same source project.
After saving the host in a different folder, review the relative locator.

In **Manage → Project links**, use **Reference type** to choose **Overlay**
or **Attachment**. Both types appear directly in the owning project.
Attachment also propagates when another project links its owner. Overlay is
the default for new and migrated links.

Each nested locator resolves relative to the archive that owns it. A propagated
instance combines the position, rotation, elevation, and phase mapping at
each step. The link review lists the verified descendants and any branches
that failed to load. A source UUID or SHA-256 mismatch requires review in the
project that owns that link. Save the owning project after acceptance, then
review and apply the changed archives in their parent projects outward to
the top-level host.

Each direct link tree is limited to four levels including the direct link,
64 attempted instances, 256 MiB of archive bytes, and 512 MiB of estimated
retained model and scene data. Cycles are rejected. A drawing or 3D view
accepts up to 256 placements across its visible link trees. A failed child
leaves verified parents and siblings available in plan and 3D. An incomplete
visible tree blocks its sheet output and link-aware section solve. Hiding a
root in a floor plan or reflected ceiling plan hides its whole tree in
that drawing and on its sheets.

The desktop attachment test exercises path entry, review, Apply, one-step
undo, and source-byte preservation at 1280×800/100% and 1000×650/150%.
Separate tests verify digest-checked restoration, distinct pick IDs for each
instance, and mapped apertures in split 3D.

Floor plans display linked native walls, rectangular columns, slab perimeters
and openings, and hosted door and window symbols as subdued read-only strokes.
Each plan resolves its own mapped source phase. Wall apertures use physical
presence in that source phase. Column and slab outlines use the plan’s phase
filter and remain visible when wall graphics are hidden. Slab outlines follow
the authored rings, with overhead edges dashed on screen and paper. The saved
link translation and rotation align the geometry to the host plan, which
applies its view range, crop, and wall and opening category visibility.

Linked straight stairs and hosted stair railings share the native plan strokes
for treads, ascent arrows, rails, and posts. They remain visible with walls
hidden. Their range roles include the cut through a partial tread and dashed
overhead edges. The phase filter also hides a railing when it excludes the host
stair.
Linked straight ramps also preserve the native range bands, cropped outlines,
and uphill arrows in floor plans and paper output.

Linked single-plane roofs show opening edges and range boundaries without
tessellation diagonals. Linked casework uses the placed envelope from its
source cabinet type and instance rotation, with the crop clipping each edge
individually. Both share the floor plan’s phase filter and appear on sheets and
in vector PDFs. Linked curtain systems preserve their panel and mullion
outlines with the same range, crop, and phase handling.

Reflected ceiling plans also show subdued outlines of linked ceilings and
their openings when ceiling visibility is enabled. The host ceiling range,
crop, and phase filter apply. Room-backed ceilings resolve the source model’s
own enclosure at the mapped phase, including verified nested room-bounding
attachments. An unresolved enclosure omits its derived outline. Only
propagating attachments are available for this published geometry.

In **Plan settings → Project link visibility**, clear an attachment’s
checkbox and apply to hide that instance in the saved floor plan or reflected
ceiling plan. Each view stores its own choices. A hidden attachment still
supplies room boundaries when Room Bounding is enabled, and its status
remains visible under **Manage → Project links**.

Physically phased sections derive read-only cuts from each link’s mapped
source phase. **CutAndProjection** includes host and linked solids in one
hidden-line solve using the section’s saved side, crop, and depth. See
[project link cut references](native-sections.md#project-link-cut-references).

A sheet viewport uses its owning drawing’s reference graphics. The sheet canvas and
vector PDF share those strokes and viewport clipping. If a visible link’s source
or mapping is unavailable, the floor plan shows a diagnostic and the sheet
requires the source to be resolved before preview or export.

Acceptance covers rotated and translated links, elevation offsets, clipped
apertures, distinct phase mappings on two viewports of one sheet, and canvas
painting at 1280×800/100% and 1000×650/150%. The tests also check source-byte
preservation and exclusion from host picks and snaps. A column-only plan
checks rotated and translated outlines, elevation exclusion, live phase
remapping, phase filtering, and clipping without an added crop edge. The slab
regression checks clipped outer and opening edges and their shared paper
output, with no extra strokes from the crop or fill.

Linked plan strokes stay outside host editing, picking, and snapping. Enable
**Room Bounding** to use linked wall centerlines and room separators for host
room enclosures at the mapped phase. Linked separators appear as dashed plan
and paper references on the mapped level. Saved opening schedules can include
doors and windows from verified nested attachments at the composed schedule
phase. Nested room boundaries follow the mapped level and phase at each attachment. Linked phase graphic controls, additional linked
plan categories, and linked plugin geometry remain open. See
[linked room boundaries](native-rooms.md#room-bounding-from-linked-boundaries)
and [linked opening schedules](native-hosted-openings.md#linked-openings-in-saved-schedules).

## Phase-aware opening and Room Finish schedules (schema 48)

Door, Window and All saved opening schedules own their phase target and filter;
they do not inherit a plan or sheet view's crop, range, category visibility or
phase settings. New schedules pin the current latest phase with ShowAll. A saved
schedule can instead pin any phase by UUID or follow Latest dynamically, and can
select ShowAll, ShowExisting, ShowNew, ShowDemolished or ShowTemporary. A row is
eligible only when both its opening and host wall pass the selected filter at the
target phase. This prevents a schedule from reporting an opening whose host is
not present in that phase.

Schema 48 adds the required `ScheduleParams.phase`. The 47→48 migration marks all
existing saved schedules `LegacyUnphased`, preserving their previous report rows
and bytes rather than silently changing issued schedules. New Room Finish
definitions pin the latest phase and expose the same five lifecycle filters. A
phase-aware Room Finish row is eligible when its room status matches the filter;
its area resolves against physical boundaries at the schedule target. A
ShowDemolished room uses the immediately preceding phase for its last valid area.
Legacy Room Finish schedules remain unphased until explicitly changed. A pinned
phase is a model reference; deleting it is rejected atomically. Latest resolves
by phase ordering each time rows are derived, while pinned identity survives
reorder. UI, placed sheet tables and vector PDF share Room Finish rows; opening
schedules also share eligible rows with both CSV reports.

Saved Door, Window, and All opening schedules can include **Created in** and
**Demolished in** as read-only columns. These report each opening's effective
lifecycle. An opening with an implicit lifecycle reports the first project
phase as its creation phase. Openings with no demolition phase have a blank
demolition cell. The same values feed the schedule, its linked sheet table,
vector PDF, and instance CSV.

Sort by either lifecycle field to read openings in project phase order. Rows
with no demolition phase sort last when sorting by demolition. Add a lifecycle
filter to match a specific creation or demolition phase by its ID, or choose
**No demolition**. These filters apply after the schedule's existing opening
and host phase eligibility rules. A referenced phase must be removed from all
filters before it can be deleted. Existing schedule definitions keep their
columns, sort, and phase eligibility when opened.
Schema 87 stores these choices. Schema 86 projects migrate by updating native
headers. Full-model native plugins require API 67. Generic API 2 and the `.osb`
container format are unchanged.
Ten model and storage tests passed, covering opening-only choices, legacy
defaults, header migration, save/reopen, and atomic rejection of deleting a
phase referenced by a filter.

Evidence: `os-model/tests/schedule_phases.rs` covers all six derived statuses,
all five filters, pinned-vs-Latest identity and UUID resolution;
`os-storage/tests/schedule_phases.rs` covers frozen schema-47 migration,
save/reopen, strict rejection, pinned-phase deletion and atomic history;
`os-ui/src/opening_schedule/csv_export/tests/phases.rs` checks opening/host
status disagreements and row parity across UI-derived rows, sheets, PDF and both
CSV reports, including legacy bytes and empty output. UI draft controls and
save/cancel/stale/undo have focused egui tests. `os-model/tests/room_boundary_phases.rs`
and `os-geometry/tests/room_phase_enclosures.rs` cover physical topology and
phase-keyed ceiling resolution. `os-ui/src/plan/phase_tests.rs` checks target-
phase plan/RCP topology; `os-ui/src/opening_schedule/rooms/tests.rs` covers
phase-filtered rows and preceding-phase demolition area. Phase-scoped sections
and 3D resolve room-linked ceilings at the selected phase. Design options and
linked-model phase mapping remain open.
Migrations also remain bounded by the native 64 MiB serialized-model limit;
legacy files whose added lifecycle records exceed that limit are rejected
atomically rather than opened in a state that cannot be saved.

### Phase-aware room topology checkpoint (2026-10-23)

- `os-model` boundary/schedule phase integration tests: 5 passed.
- `os-geometry/tests/room_phase_enclosures.rs`: 3 passed after correcting the
  fixture's wall type identifier.
- The filtered `os-ui` phase suite: 23 passed; one existing opening-spacing
  canvas test still fails its phase-button assertion and also fails in
  isolation. This does not exercise room boundaries or ceiling resolution.
- The added Room Finish, plan-topology and RCP integration tests pass; targeted
  Clippy passes with warnings denied after allowing known unrelated baseline
  lint classes. Focused rustfmt checks pass for the edited room/schedule/ceiling
  modules and new test files. The large shared plan files have unrelated
  file-wide formatting drift, while their edited hunks show no rustfmt diff.
