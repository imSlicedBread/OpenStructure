# Native room placement and derived areas

The Architecture ribbon's **Room** tool places a numbered room by clicking
inside one enclosed face in an active floor plan. Rooms appear in the plan and
Project Browser; selecting one shows its number, name, derived area, and any
enclosure diagnostic. Number/name and finish-code edits, placement, deletion, undo, and redo are
native document transactions. Escape exits placement without changing the model.

Room identity is stable. The model stores the level, seed point, labels, and a
canonical directed cycle of boundary identities; it does not store a frozen
polygon or area. Boundaries and areas re-derive from same-level native straight
and circular wall centerlines and level-owned room separation lines. Every boundary ID is
globally unique, so the existing `(UUID, direction)` signature represents either
source without changing legacy wall-only room data. The persisted cycle is a
topology signature, so endpoint/length edits with the same enclosing boundaries
update the area, while a changed/deleted partition reports an unresolved room
instead of silently assigning the seed to a different face. Such boundary edits
remain allowed, and undo can restore the prior enclosure. Hosted doors and
windows remain part of their host wall boundary.

To recover an unresolved room, select it in the Project Browser or floor plan
and choose **Repair room boundary** in Properties. Click an unoccupied
enclosure on its floor plan. The tool checks the current physical phase and
the replacement enclosure before updating the seed and boundary signature in
one undo step. The original room ID, number, name, finishes, lifecycle and
tags carry over. Room-linked ceiling geometry and the plan drawing are
preflighted before publication. Escape or a stale context cancels the draft.

Circular boundaries use chords with at most 1 mm sagitta for enclosure and
fill. For rooms bounded by complete centerline paths, the area calculation
integrates the circular segments analytically. The plan, schedules and sheet
labels use that measurement. Faces whose boundaries use interior portions of
paths retain the chord-based area. A continuous arc in a face contributes one directed wall UUID to its
signature. To avoid assigning a seed on either side of a chord approximation,
placement rejects the band within the chord tolerance of the true arc.
Curved rooms require at least three distinct boundary elements under the
existing room format. Exact curve intersections remain open. Splitting a
circular room boundary updates the room's directed
wall references in the same transaction. It checks the old enclosure against
the replacement in the active phase, the room's creation phase and the
unphased model wherever the old enclosure resolves. The seed and room identity
stay in place. The split checks linked ceilings in the active phase before
applying. Retessellation can slightly change the fill polygon. The analytic
area of a full-path enclosure is stable through subdivision.

Room boundaries follow the physical construction phase. A plan's
target phase includes physically Existing, New and Temporary walls and
separators; Demolished, Future and PreviouslyDemolished boundaries do not
enclose current space. This physical topology is independent of the plan's
graphic Phase filter, so hiding linework cannot change room area. Rooms placed
from a plan are created in that plan's target phase, and duplicate space
detection ignores room elements no longer physically present there.

### Room measurement units

Choose **Units → Use for project** to save the format for room areas on
plan sheets and for Room Finish schedules on screen, on sheets and in
PDFs. Temporary plan previews affect the canvas and Properties. Separate
room tags show the room number and name by default. Enable **Show area**
in tag Properties to include the measurement.

| Project setting | Area | Perimeter in schedules |
| --- | --- | --- |
| Metres | m² | m |
| Millimetres | m² | mm |
| Decimal feet | ft² | ft |
| Feet and inches | ft² | ft-in, nearest 1/16 inch |

Decimal instance cells and calculated columns honor saved precision.
Grouped quantity summaries use two decimal places for area, metres and
decimal feet, with whole millimetres or fractional inches in the other
length modes. Totals use unrounded measurements. Two 12 m² rooms each
display as 129.17 ft² and together measure 258.33 ft². Filter thresholds
and CSV exports stay in square metres and metres. Check custom headings
and available column widths after changing units.

### Room perimeter

Properties shows the perimeter in the active plan units. In a saved
Room Finish schedule, add **Perimeter (m)** and choose **Perimeter** to
sort from the shortest to the longest resolved enclosure. Unresolved
rooms have an empty perimeter cell and sort after resolved rooms.
Schedule tables, sheet PDFs and instance CSV use the same measurement.

The perimeter follows the closed centerline boundary, including room
separation lines and accepted linked boundaries. Curves use arc distance
between the boundary vertices projected onto the source arc. Plan crops
affect the drawing while the measurement uses the whole enclosure.
Phased schedules measure demolished rooms using their preceding phase.

### Room Bounding on walls

By default, wall centerlines can divide and enclose rooms. Select a wall
and clear **Room Bounding** in Properties to keep the wall in the model
while omitting it from room topology. For a mixed wall selection, use the
Room Bounding menu to set the whole selection in one undo step. Before
creating a native wall, set the checkbox in the creation properties.
Accepted project links use the setting saved on each source wall.

If a wall edit changes an existing enclosure, its room may require
boundary repair. Room tags, finish schedules, and room-backed ceilings
use the resolved enclosure. Native layout copies and splits carry the
source wall's Room Bounding setting.

### Room bounding from linked boundaries

A nested attachment can enclose a host room when **Room Bounding** is
enabled along the entire link chain. Set the attachment properties and
level mapping in each owning project. The host composes the placement,
level and physical phase at each link. A level excluded at any step omits
that branch. Repeated placements keep distinct boundaries through save
and reopen. A required unavailable archive leaves the enclosure unresolved,
with the link chain in its diagnostic.

Enable **Room Bounding** when reviewing an attachment under **Manage → Project
links**. In **Room level mapping**, choose a source level for each host level,
keep **Automatic by elevation**, or select **Exclude this host level**. Choose
**Apply link** to save the review in one undo step.

Automatic mapping uses the unique source level whose elevation matches the host
after the link’s Z offset. An explicit level uses that source level even when
the elevations differ. Walls and room separators follow the mapped physical
source phase. Their paths use the link’s horizontal placement. Wall graphics
use the actual link placement and view range. Linked separators appear as
dashed references on the mapped floor plan and its sheet and PDF viewports.
The view crop clips the reference strokes. Room topology uses the full paths.

A room may use host and linked walls and room separators together. Its signature distinguishes
instances of the same source project. The room’s seed, number, finishes, and
tags stay with the host. If a source or active mapping is unavailable, the room
topology reports it as unresolved. When boundaries stop enclosing a room, use
**Repair room boundary** to accept a new enclosure on the same room.

Room Finish schedules use the same topology for their chosen phase on screen,
on sheets, and in CSV. Room-linked ceilings can follow enclosures formed from
accepted linked walls or room separators. The linked boundaries remain
read-only and outside host picking and snapping.

Desktop acceptance covers the review controls at 1280×800 at 100% and
1000×650 at 150%. The room tests cover unequal elevations, exclusion with an
unavailable source, mapped demolition, undo, and reopening saved assignments.

The **Room Separator** tool draws straight, zero-thickness XY lines on a level.
Two clicks place a line; its endpoints and body can be edited in the plan.
These lines participate in enclosure on every plan of that level. Their visible
strokes, picking, and snapping follow the active crop. The room calculation
ignores view crop, display visibility, wall thickness, and
hosted openings. Crop clips the room graphics and prevents placement outside the
active crop; it does not alter area. This initial area convention uses boundary
centerlines, not finish-face offsets or net room area rules. Room annotations are
2D only; no room solid/volume is generated in 3D.

Room tags are separate native entities scoped to one plan view and a stable room
UUID. Each room can have one tag per plan view. The badge position is editable by
dragging the tag or applying X/Y in Properties; its displayed number and name
resolve from the current room.

Select a placed **Room Tag** and enable **Show area** in Properties. This
applies immediately to that tag and can be undone independently of its
position. The badge includes the area at the plan's target phase in the
saved project units. When the area badge is visible, the plan and sheet
omit the duplicate area at the room seed. Moving the badge outside the
visible crop leaves the measurement at the seed if the seed is in view.

The file stores the preference in the tag's existing properties. A boundary
edit recalculates the area for the plan, sheet and PDF. If the enclosure
cannot be resolved, the tag reads **Area unavailable**. Long labels may
clip in the fixed-width badge. Existing tags default to number and name.
Deleting a room or moving it to another level leaves an orphan-safe tag with a
diagnostic in the plan, Browser, and Properties. The badge remains selectable
and movable; deleting its owning view requires removing its tags in the same
transaction. A badge anchored inside the view crop is clipped to the crop, with
rendering and picking sharing the visible bounds; placement and Properties
positions whose anchor is outside that crop are rejected.

For multiple rooms use [Tag All Untagged](native-opening-tags.md#tag-all-untagged-openings)
and enable **Rooms**. This can create room, door and window tags in one
transaction. Existing tags keep their label choices and positions.

The Room Tag tool accepts a selected same-level room or a room-face click,
followed by a position click. An explicit tag replaces the automatic number/name
label in its view. Placement and dragging preview without changing the model or
history, then commit one undo/redo step. A tag press wins over canvas pan and an
overlapping selected wall endpoint; drags begun elsewhere still pan. Escape,
document revision/session changes, provider changes, view/crop changes and drawing
replacement cancel a held drag through release. Outside-canvas or outside-crop
release preserves the saved position. Browser selection focuses the owning view,
and cropped orphan tags remain reachable there.

The face solver is deterministic on a 1 µm coordinate lattice. It accepts at most
1,024 wall and separator paths, 4,096 segments after expanding arcs, and 16,384 split entries, with coordinates within ±1,000,000
m. It nodes segment intersections and T-junctions. Collinear overlaps, nested
loops/holes, ambiguous topology, and resource-limit cases produce diagnostics;
open dangling chains do not prevent closed faces from being used. Plugin-defined
elements do not provide room boundaries.

Schema 18 projects migrate to schema 19 with an empty required
`room_separation_lines` map and updated native headers. Existing room IDs, seeds,
and directed wall signatures are preserved. Changed separator or wall topology
can leave a room unresolved; it is not silently reassigned to a nearby face.
Schema 5 projects migrate to schema 6 with an empty room map and updated native
entity headers. Schema 12 projects migrate to schema 13 with an empty room-tag
map and updated native headers. Automated evidence covers geometry, face
identity, room command history/invalidation, frozen migrations, room-tag
orphaning and save/reopen, and egui placement/move/selection/cancel/undo at
1280×800/100% and 1000×650/150%. Native manual visual inspection has not been
performed. Curved boundary placement is exercised at both DPI settings with
a hosted door, window, and two separators. The room keeps three source IDs
through save/reopen and undoes in one step.

**Copy to level** and **Move to level** can carry a room's separation lines
when every boundary wall is selected and **Include enclosed rooms** is checked.
A copied divider is shared by all copied rooms that use it. Moving a divider
requires moving all the rooms that use it. See the [level transfer workflow](native-wall-set-copy.md).

Not implemented: curved/layered/plugin hosts, holes,
wall-finish area offsets, finish-material quantities, legends, or IFC room
exchange. See the [coverage ledger](2d-coverage.md) for the
remaining architectural workflow and release gates.

## Room Finish schedules

In a schedule definition, expand **Room filters**. Add up to 32 rules.
A row must match every rule. Text fields include room name, number, level,
floor, wall and ceiling finish, and enclosure status. Finish rules match
the displayed material and code together. Equality with a blank finish
finds rooms that have neither a material nor a code for that finish.

Area and perimeter rules compare the unrounded enclosure in m² and m.
Rooms with unresolved enclosures have no measurement and are skipped by
numeric rules. To report them, filter for **Enclosure status** not equal
to **Enclosed**. Created in and Demolished in compare saved phase IDs.
Measurement rules use the same schedule phase context as the row, including
the preceding phase for demolished rooms.

The schedule window, sheet PDF, instance CSV and resolved area subtotal
all use the filtered rows. Filters may use fields omitted from the table.

Room Properties includes optional Floor Finish, Wall Finish and Ceiling Finish
codes. An empty field means no code. Present codes must be trimmed, contain no
control characters, and use at most 128 UTF-8 bytes. These are text codes, not
physical materials. Each finish also has an independent project material selector
stored as a stable UUID. **Apply room properties** commits labels, codes and references together
in one `UpdateRoom` transaction. Escape discards the draft; a changed document
session or revision reloads current properties and cancels stale edits.

Floor/Wall/Ceiling Finish cells use the live catalog name and code as
`Oak · F-01` when both are present. Assigned materials without codes show the
name; unassigned finishes show their code. Renaming a material updates the
schedule and sheet/PDF table without rewriting room intent. Color edits preserve
cell text. The existing eight columns and default order are unchanged.

The active plan paints a subdued floor-material RGB fill inside resolved room
polygons, including concave boundaries. The fill is clipped to the view crop and
painted beneath walls, room outlines, text, tags and selection graphics. Losing
enclosure removes the polygon and fill while preserving codes and references.
This is a 2D display effect; it generates no room solids or floor construction.
Wall and ceiling references provide finish identity only. There are no material
quantities, finish-face/net areas, wall/ceiling takeoffs, legends or IFC associations.

Schema 34→35 atomically inserts the three required nullable material fields,
rejects pre-existing fields in schema 34, and preserves existing codes, IDs,
signatures, materials/colors, extensions and schedule definitions. All non-null
references must resolve; removing a referenced material rejects the entire
transaction. At the schema-36 milestone, native API 17 required schema 36.
Focused evidence is in
`os-model/tests/room_finishes.rs`, `os-document/tests/rooms.rs`,
`os-storage/tests/room_materials.rs` and its frozen schema-34 fixture,
`os-ui/src/opening_schedule/rooms/tests.rs`,
`os-ui/src/plan_workspace/room_materials.rs`, and
`os-ui/src/plan_workspace/sheet_tests.rs`. Headless UI and fill checks cover
1280×800/100% and 1000×650/150%; native-window and physical-print qualification
remain open.

In **Schedules**, choose **New Room Finish schedule**. Save a name, choose and
order up to eight columns from Level, Number, Name, Floor Finish, Wall Finish,
Ceiling Finish, Area, Perimeter and Enclosure Status. Sort by level/number,
number, name, area or perimeter and use **Rows descending** to reverse the
order. Ties use the room UUID, and unresolved measurements sort last in both
directions.
Number sorting is lexical. Door/Window/All definitions keep their opening-only
meaning. Switching between opening and room categories clears filters and resets columns and sort
to the new category's defaults.

Rows retain room UUIDs and clicking a cell selects the room and opens a plan on
its level. If none exists, selection remains available with guidance to create
a plan. New Room Finish schedules pin the latest phase and expose saved schedule
phase/filter controls; migrated schedules remain LegacyUnphased until explicitly
changed. Phase-aware rows filter rooms by lifecycle and derive areas from
physical same-level boundaries at the schedule target. ShowDemolished reports a
demolished room's area from the preceding phase; other visible statuses use
target-phase topology. No area or row cache is persisted. A broken or changed
enclosure preserves the room and finish codes, shows a diagnostic, and leaves
Area blank. It never publishes zero as an unresolved area. The schedule window,
sheet preview and vector PDF derive their tables from the same live room rows. See
[sheet preview](native-sheet-preview.md).

In **Configure schedule**, expand **Room grouping** to choose up to four ordered
keys from Level, Name, Floor finish, Wall finish, Ceiling finish and Enclosure
status. Each group key has its own descending toggle. The table shows subtotals
at each enclosing group level and
a grand total. Open **Group formatting** to add headers and blank rows between
sibling groups, or hide enclosing subtotals and the grand total. Counts include
every filtered room, and area and perimeter
sum the resolved measurements before applying the [display format](#room-measurement-units). Totals without
a resolved measurement are blank. Levels group by UUID, and finish groups use
the material UUID and code so identical material names can remain distinct.

The schedule window shows the grouped totals and retains the selectable room
instances. Grouped sheet placements and vector PDF use the summary by default.
Enable **Itemize every instance** to show the saved room columns in group order,
with headers, subtotals and spacing from **Group formatting**. Subtotals show
the count and totals for visible measurement columns. **Export CSV** writes
one row per room in the saved instance order, including group priority when
itemized. **Export grouped CSV** still exports the grouped summary.

Enable **Collapse matching instances** to display one data row per group
using the saved room columns. Without grouping keys, all filtered rooms share
a row. The optional **Count** column shows the number of rooms. Shared values
appear in the row, and mixed values use `<varies>`, blank, or custom text.
Measurements compare at full precision, and finish comparisons use material
identity and code. Resolved area and perimeter sums remain available in
configured subtotals. In **Column formatting**, set a field's mixed-value
override or choose **Total**, **Minimum**, **Maximum** or **Min–max** for Area
or Perimeter. Calculations use resolved measurements and render blank when
a group has none. Enabled group and grand totals use the same calculation.
**Export collapsed CSV** follows the displayed rows and calculated columns.
Use **Column formatting** for custom headings and left, center or right
alignment in instance or collapsed tables. Area and Perimeter can use zero to
six decimal places. Precision changes display values while measurements,
filters and grouping continue to use the underlying values.

**Conditional formatting** applies an RGB fill to a selected column when a
text, measurement or lifecycle condition matches. Rules compare resolved area
and perimeter before rounding. A room with an unresolved measurement falls
outside numeric conditions. In collapsed rows, a calculated result is compared
directly, and conditions on other fields require every member to qualify.
**Show conditional formatting on sheets** includes fills in the sheet preview
and vector PDF. CSV carries values and headings. Ungrouped schedules with Area visible still show the
resolved-area subtotal and the number of rooms without a resolved area.
[Split & Place](native-sheet-preview.md#split-a-schedule-across-sheets)
distributes live room rows and full-width footer lines across sheet frames.
The subtotal appears once in the ordered row stream. Custom aggregate fields
remain open.

Schema 32→33 atomically initializes all three required nullable fields to null,
preserving IDs, boundary signatures and legacy schedule definitions. Native
full-model plugins now require API 56/schema 75; generic API 2 and container 2 remain
unchanged. Frozen migration and save/reopen evidence is in
`crates/os-storage/tests/room_finishes.rs` and its schema-32 JSON fixture.

Focused evidence:

- `crates/os-model/tests/room_finishes.rs`: code validation and category-specific
  column/sort validation.
- `crates/os-document/tests/rooms.rs`: atomic finish updates, identity and history.
- `crates/os-ui/src/opening_schedule/rooms/tests.rs`: current topology, ordering,
  unresolved rows, room navigation, keyboard finish editing, one-step history,
  Escape and stale revision/session cancellation at both display profiles.
- `crates/os-ui/src/opening_schedule/rooms/tests.rs`:
  `phased_room_finish_rows_use_target_topology_and_demolished_rooms_previous_area`
  covers lifecycle filters, target/preceding-phase area and phase-aware room
  placement in one transaction.
- `crates/os-ui/src/plan/phase_tests.rs` covers physical boundary inclusion
  independently of the graphic filter and target-phase RCP resolution.
- `crates/os-ui/src/opening_schedule/definitions/tests.rs`: saved Room Finish
  creation and category switching at both display profiles.
- `crates/os-ui/src/plan_workspace/sheet_tests.rs`:
  `room_finish_sheet_live_area_preview_pdf_and_explicit_overflow_at_both_dpis`
  covers live area reconciliation, preview/PDF text, blank unresolved area,
  diagnostic output, save/reopen and atomic fit rejection at 1280×800/100% and
  1000×650/150%.

The schedule uses the existing centerline area convention. Finish-face or
regulatory area rules, finish quantities, design options, legends and
automatic creation of continuation sheets remain open.

### Room Finish validation checkpoint (2026-09-26)

- `cargo test -p os-ui --all-features --locked --offline room_finish --lib --quiet`:
  4 passed, covering definition controls, live rows, property input and sheet/PDF.
- `cargo test -p os-model --all-features --locked --offline --test room_finishes --quiet`:
  2 passed.
- `cargo test -p os-document --all-features --locked --offline --test rooms --quiet`:
  2 passed.
- `cargo test -p os-storage --all-features --locked --offline --test room_finishes --quiet`:
  2 passed.
- `cargo test -p os-plugin-api --all-features --locked --offline --quiet`:
  6 passed, including rejection of native API 13.
- `cargo test --workspace --all-features --locked --offline --quiet --no-fail-fast`:
  597 passed, 0 failed, 3 ignored; UI library: 175 passed, 2 ignored.
- `cargo clippy --workspace --all-targets --all-features --locked --offline -- -D warnings`:
  passed.

### Paths changed for this increment

Earlier dirty changes in these files were retained. Room test constructors and
older storage migration expectations acquire the new fields or null defaults.

```text
crates/os-model/src/lib.rs
crates/os-model/src/memory.rs
crates/os-model/src/rooms.rs
crates/os-model/src/schedules.rs
crates/os-model/tests/room_finishes.rs
crates/os-model/tests/room_tags.rs
crates/os-document/tests/rooms.rs
crates/os-document/tests/room_tags.rs
crates/os-document/tests/room_separation_lines.rs
crates/os-storage/src/lib.rs
crates/os-storage/src/tests/sheets.rs
crates/os-storage/tests/rooms.rs
crates/os-storage/tests/room_tags.rs
crates/os-storage/tests/room_separation_lines.rs
crates/os-storage/tests/schedules.rs
crates/os-storage/tests/room_finishes.rs
crates/os-storage/tests/fixtures/schema-32-room-finishes.json
crates/os-ui/src/lib.rs
crates/os-ui/src/palettes.rs
crates/os-ui/src/room_tools.rs
crates/os-ui/src/opening_schedule.rs
crates/os-ui/src/opening_schedule/definitions.rs
crates/os-ui/src/opening_schedule/definitions/tests.rs
crates/os-ui/src/opening_schedule/rooms.rs
crates/os-ui/src/opening_schedule/rooms/tests.rs
crates/os-ui/src/plan_workspace/sheet_tests.rs
crates/os-plugin-api/src/lib.rs
crates/os-plugin-host/src/lib.rs
crates/os-plugin-host/tests/wasm_transport.rs
plugins/walls/plugin.toml
plugins/walls/src/lib.rs
fixtures/wasm-probe/plugin.toml
fixtures/wasm-probe/probe.wat
README.md
docs/native-rooms.md
docs/native-sheet-preview.md
docs/file-format.md
docs/plugin-api.md
docs/2d-coverage.md
```

## Room-separation acceptance evidence

`crates/os-geometry/tests/rooms.rs` covers mixed wall/separator cycles, separator
closure and partition-driven `FaceChanged` behavior. `crates/os-model/tests/room_separation_lines.rs`
and `crates/os-document/tests/room_separation_lines.rs` cover model validation,
same-level boundary collection, atomic commands, invalidation and history.
`crates/os-render/tests/room_separation_lines.rs` covers crop-clipped geometry,
picking and semantic snapping. `crates/os-storage/tests/room_separation_lines.rs`
covers schema-18→19 migration, ambiguous-input rejection and archive save/reopen
without rewriting legacy room identity. Five headless egui tests at
1280×800/100% and 1000×650/150% cover two-click preview/commit, undo/redo,
endpoint/body edits, pan precedence, invalid collapse, Escape, stale revision and
view-change cancellation. Native-window inspection and print qualification remain
open. Full workspace validation remains a separate coordinator gate.

## Room-tag acceptance evidence

- `crates/os-model/tests/room_tags.rs`: per-view/room uniqueness, invalid syntax
  and coordinates, creation level checks, live room labels and retained orphans.
- `crates/os-document/tests/room_tags.rs`: add/update/remove atomicity, duplicate
  rejection, stable identity, invalidation, undo/redo, orphan retention and batched
  view removal after tags are removed.
- `crates/os-storage/tests/room_tags.rs`: frozen `fixtures/schema-12-room.json`
  migration preserves every existing UUID, parameter and non-version header field;
  schema-13 live and orphan tags survive archive save/reopen.
- `crates/os-render/tests/plan.rs`, `room_tag_bounds_crop_and_pick_share_stable_uuid`:
  bounded screen badges, crop/pick agreement and tag UUID hits.
- `crates/os-ui/src/desktop_tests/room_tag_tests.rs`: six real-frame egui tests at
  1280×800/100% and 1000×650/150%, covering placement, move, preview isolation,
  live room rename, history, invalid release, Escape/stale cancellation,
  tag selection/pan/endpoint precedence, and Browser/Properties position/delete
  and cropped orphan access.

Focused commands are `cargo test -p os-model -p os-document -p os-storage -p
os-render --all-features room_tag -- --nocapture` and `cargo test -p os-ui
--all-features room_tag -- --nocapture`. Native-window inspection, print/plot sizing,
leaders/styles, and general element/material/area tags are not accepted by these
headless tests. Full workspace validation remains a separate coordinator gate.
