# Architectural 2D coverage ledger

This is the required evidence ledger for BUILD_PROMPT and [the production specification](2d-production-spec.md). It is not a readiness claim. Requirement IDs below refine each specification capability into separately trackable items; no group is completed by one example. Reference workflow is the matching spec section (including its cited references); details and acceptance conditions there remain mandatory.

## Profile and current gate

On 2026-12-13 [automatic leader placement](native-opening-tags.md#automatic-leader-placement)
advanced A01.25 and P01.07. All 37 focused tests and **2,149 workspace
tests passed with 0 failed and 0 ignored**. The desktop build and workspace
Clippy with warnings denied passed.
`tag_all_avoids_an_existing_crossing_leader_at_both_dpis` checks alternate
placement, preserved tag identity and undo at both desktop scales.
`leader_layout_tests.rs` covers segment crossings, collinear overlap,
contact with badges, clear parallel segments, source reservations,
fixed-anchor updates, impossible placement, paper widths and crop clipping.
The bounded search uses the saved view scale and straight leaders.
It does not repair earlier conflicts or guarantee clearance at every zoom.

On 2026-12-13 [mixed-category Tag All Untagged](native-opening-tags.md#tag-all-untagged-openings)
advanced A01.25 and P01.07. All 28 focused tests and **2,144 workspace
tests passed with 0 failed and 0 ignored**. The desktop build and
workspace Clippy with warnings denied passed.
`tag_all_mixed_categories_apply_live_presets_and_undo_at_both_dpis`
checks door names, window dimensions and room areas in one transaction,
selection scope, cancel, repeat and undo/redo at both desktop scales.
`tag_all_rooms_respects_crop_open_boundaries_and_plain_labels` covers
model crop, broken boundaries and number/name placement away from the
area readout. Layout uses estimated badge sizes and a bounded search.
General annotation collision avoidance remains open.

On 2026-12-13 [room tag area display](native-rooms.md) advanced A01.25
and P01.07. All 12 focused UI checks and **2,142 workspace tests passed
with 0 failed and 0 ignored**. Workspace Clippy with warnings denied and
the desktop build passed.
`room_tag_show_area_is_live_undoable_and_persistent_at_both_dpis`
covers the Properties checkbox, duplicate label suppression, undo/redo,
saved units, archive reopen and a broken enclosure at both desktop scales.
`project_units_room_tag_area_recomputes_on_paper_after_boundary_edit`
checks paper labels and PDF text after moving a separator.
`room_tag_area_setting_preserves_unrelated_metadata_and_rejects_unknown_values`
checks metadata, history and invalidation. General area plans, area tags
and configurable badge styles remain open.

On 2026-12-13 [room measurement units](native-rooms.md#room-measurement-units)
advanced S01.02, S01.10, S01.12–13 and S01.26. All 130 focused tests and
**2,139 workspace tests passed with 0 failed and 0 ignored**. The desktop
build and workspace Clippy with warnings denied passed.
`project_units_room_instances_groups_and_metric_exports` checks four
display modes, totals before rounding, precision and metric CSV stability.
`collapsed_room_column_calculations_and_mixed_overrides_match_paper_and_csv`
checks converted ranges, PDF text and the metric collapsed export.
`project_units_room_sheet_tracks_history_independently_of_preview`
checks areas in paper marks and PDF text through a project change and undo.
Filters retain metric thresholds.

On 2026-12-13 [project units for opening reports](native-hosted-openings.md#door-and-window-schedule-units)
advanced A01.09, A01.25, A01.30, S01.01, S01.10, S01.12–13 and S01.18.
Tests edit a door width using fractional inches and verify the live
dimension tag, sheet schedule, searchable PDF text and one-step history.
Other cases cover window sill conversion, decimal precision, distinct
quantity keys with the same rounded label, itemized groups, collapsed
ranges and unchanged metric CSV bytes. All 121 focused checks passed.
The all-feature workspace suite passed **2,137 tests with 0 failed and
0 ignored**. The desktop build and Clippy with warnings denied passed.
That earlier change left room schedules and IFC units unchanged.

On 2026-12-13 [project units](plan-wall-edit-gestures.md#save-project-units)
extended E01.41–43 and A01.01–02. The host stores an explicit choice in
the existing project header property `org.openstructure.project.length-display.v1`.
Absent values default to metres. Unknown values survive and prevent
replacement. The document publishes one undoable change, with no schema
or plugin command changes. Plan, section and wall elevation snapshots
carry the format to linear and arc length paper labels.

Eight focused checks passed. Headless desktop tests at 1280×800 (100%) and
1000×650 (150%) verify separate preview and project formats, dirty state,
save and reopen, undo and redo, and PDF dimension text. Additional cases
cover arc output, cropped screen and paper labels, metadata and invalidation.
The all-feature workspace run passed **2,134 tests with 0 failed and
0 ignored**. The desktop build and Clippy with warnings denied passed.
This initial project setting preceded the opening tag and schedule integration.

On 2026-12-13 [plan display units](plan-wall-edit-gestures.md#choose-plan-units)
advanced E01.41–43, A01.01 and A01.02. The session selector offers metres,
millimetres, decimal feet and feet with fractional inches rounded to 1/16.
At 1280×800 (100%) and 1000×650 (150%), headless egui tests switch units,
pick straight and arc dimensions at the label edge, check document and
camera stability and verify door/window preview widths with metric input.
A render test checks seven fractional labels on a dense chain for overlap
and picking. The 48 focused UI checks and six chain/arc integration tests
passed. The all-feature workspace suite passed **2,129 tests with 0 failed
and 0 ignored**. The desktop build and Clippy with warnings denied passed.
The initial session selector preceded project persistence and paper formatting.

On 2026-12-13 [imperial length entry](plan-wall-edit-gestures.md#enter-feet-and-inches)
advanced E01.41 and E01.42. Plain numbers remain metres. Six focused
tests cover signed decimal and fractional inputs, malformed values,
Enter and Escape in a draggable field, comma-separated coordinates and
angular input isolation. Headless egui checks at 1280×800 (100%) and
1000×650 (150%) cover mixed-unit walls and door/window placement with
a fractional width, a decimal-foot clearance lock and one-step history.
The all-feature workspace run passed **2,124 tests with 0 failed and
0 ignored**. The desktop build and Clippy with warnings denied passed.
The model remains metric. Other editors still need coverage.

On 2026-12-13 [wall chains](plan-wall-edit-gestures.md#draw-a-wall-chain)
advanced E01.02. Headless egui tests at 1280×800 (100%) and 1000×650 (150%)
exercise pointer alignment with endpoint snapping on and off, open runs,
draft undo and a rotated six-wall room with 24 m² between wall axes.
They check the unchanged preview model and scene, one-step history, save
and reopen, and hosted doors and windows. Additional coverage rejects
crossings and invalid closures and verifies cancellation. All 46 focused
checks passed. The all-feature workspace run passed **2,119 tests with
0 failed and 0 ignored**. The desktop build and Clippy with warnings denied
passed. The chain tool currently supports up to 256 orthogonal walls.

On 2026-12-13 [wall rectangles](plan-wall-edit-gestures.md#draw-a-wall-rectangle)
advanced E01.07. Headless egui tests at 1280×800 (100%) and 1000×650 (150%)
exercise pointer and exact picks, rotated plans, preview isolation, one-step
undo and redo, save and reopen, room enclosure and typed door and window
hosting. Additional checks cover cancellation, conflicting corners and
installed provider exclusion. The 42 focused tests passed. The all-feature
workspace run passed **2,115 tests with 0 failed and 0 ignored**. The desktop
build and Clippy with warnings denied passed. Rectangle drawing remains
limited to native straight wall perimeters.

On 2026-12-13 [exact assembly points](native-wall-set-copy.md#exact-points-for-wall-assemblies)
advanced E01.14, E01.21 and E01.36. Plan and world coordinates now set
assembly base points, destinations and radial array pivots. Relative XY sets
the translation or linear repeat interval. The coordinate controls reuse
the native assembly preview and commit checks.

All 33 focused checks passed. The first full run exposed two failures
when the group toolbar resized the canvas. During duplication, active
controls now replace the group actions. The all-feature rerun passed
**2,112 tests with 0 failed and 0 ignored**. The desktop build, Clippy
with warnings denied, formatting and whitespace checks passed. Headless
checks at 1280×800 (100%) and 1000×650 (150%) cover moved and copied
doors with their hosts, repeat spacing, typed pivots, stable group identity
and history. Compact-profile checks also cover crop rejection, invalid
coordinates and switching modes. Physical display inspection remains open.

On 2026-12-12 [exact wall coordinates](plan-wall-edit-gestures.md#enter-exact-wall-coordinates)
advanced E01.36. Wall tools can accept signed X,Y pairs in the plan or
world basis and offsets from the previous point. Straight creation, moves,
both endpoint tools and native three-point arcs share the existing preview
and command routes.

Earlier on 2026-12-12 [position pins](native-position-pins.md) advanced E01.23.
Properties supports pinning and unpinning, and the plan selection filters
can skip pinned objects. Protected positions are checked after solving
hosted opening constraints. The existing project relationship store keeps
the IDs across views and archive round trips.

All 19 focused checks passed. The two-thread all-feature workspace run
passed **2,102 tests with 0 failed and 0 ignored**. The desktop build,
Clippy with warnings denied, formatting and whitespace checks passed.
Headless desktop checks at 1280×800 (100%) and 1000×650 (150%) covered
wall endpoint grips, door and window pins after reopening, linked array
rejection, unpinned copies and mixed selection undo. Document checks
covered straight and signed circular hosts, type and clearance changes,
deletion, malformed references and history. Other supported element
categories still need dedicated interaction checks.

Earlier on 2026-12-12 [editing opening counts](native-hosted-openings.md#change-the-number-of-linked-openings)
advanced E01.21 and M01.10. Equal-gap series can grow or shrink from
either side with a plan preview and one history entry. Two fixed anchors
or the ends of the wall determine the span. A reduction lists affected
openings and tag counts and requires confirmation. Referenced dimensions
block deletions. Independent copies have no stored membership.

All 26 focused checks passed. The two-thread all-feature workspace run
passed **2,096 tests with 0 failed and 0 ignored**. The desktop build,
Clippy with warnings denied, formatting and whitespace checks passed.
Headless tests at 1280×800 (100%) and 1000×650 (150%) cover reopening,
adding and removing instances, confirmation reset, retained identities,
tag counts, scene geometry, history and growth on a clockwise major arc.
Additional cases exercise dimensions, overfill, wall-end spacing and
reducing an anchored series to two.

Earlier on 2026-12-12 [Array along wall](native-hosted-openings.md#array-along-wall)
advanced E01.21 and M01.10. Door and window arrays can retain equal clear
gaps between the outer openings and lock the final jamb to the selected
wall end. Both options are independent and off by default. Copies, tags
and locks share one undo step.

All 23 focused checks passed. The two-thread all-feature workspace run
passed **2,093 tests with 0 failed and 0 ignored**, including independent
IFC4 validation. The desktop build, Clippy with warnings denied, formatting
and whitespace checks passed. The new headless cases cover both desktop
profiles, a clockwise major arc, wall extension, anchor and width edits,
scene regeneration, save and reopen, undo, redo and collision rejection.

Earlier on 2026-12-12 [nested Project Browser folders](native-project-browser.md#organize-views)
advanced V01.31. A saved workspace can organize views in up to five
folder levels. Scale and project phase are available as primary or
secondary groups. A second group can also use view type or level.
The desktop case places a plan under a parent, child and scale, opens
it from 3D, and removes the parent while retaining the child on both
headless profiles. Unit cases cover older flat layouts, invalid links,
cycles, depth, rename, promotion, phase pins, numeric scale order and undo.

All 19 focused checks passed. The two-thread workspace run passed
**2,091 tests with 0 failed and 0 ignored**. The desktop build,
Clippy with warnings denied, formatting and whitespace checks passed.
The organizer supports fixed drawing properties. Arbitrary parameter
rules remain open.

Earlier on 2026-12-12 [Project Browser organization](native-project-browser.md#organize-views)
advanced V01.31. Group drawings by view type, level, sheet or custom
folder. The desktop checks cover moving a plan into a folder, cancelling
folder removal, renaming the plan, reopening a saved layout and removing
the folder without losing the drawing. Both headless profiles passed at
1280×800 at 100% and 1000×650 at 150%. Other checks covered sheet and
source navigation, unplaced drawings, ordering and exclusive membership.

All 16 focused checks passed. The first workspace run had one local
opening library scan timeout. It passed in isolation. The complete
two-thread rerun passed **2,088 tests with 0 failed and 0 ignored**,
including all 951 os-ui tests, installed Wall gestures and independent
IFC4 validation. The desktop build, Clippy with warnings denied,
formatting and whitespace checks passed. Grouping by arbitrary project
parameters remains open.

Earlier on 2026-12-12 [saved section boxes](native-selection-box.md) advanced
V01.34. A fresh app instance restored a door inspection and linked floor
cutaway on separate tabs. The cutaway followed a changed cut height.
The door retained its fixed bounds and camera. Restoring the overview
cleared clipping. Headless egui checks ran at 1280×800 at 100% and
1000×650 at 150%. Older snapshots omit box data and preserve current
clipping. Hide and isolate rules remain local to the session.

All 19 focused tests passed. The workspace run with all features and
ignored tests enabled passed **2,085 tests, 0 failed, 0 ignored**,
including 948 in os-ui, the installed Wall provider and independent
IFC4 checks. The desktop build, workspace Clippy with warnings denied,
formatting and whitespace checks passed.

Earlier on 2026-12-12 [saved workspaces](native-project-browser.md#save-and-restore-a-workspace)
advanced V01.34. A fresh desktop instance restored the open tabs, active
plan, split mode, plan position and 3D camera at both supported display
sizes. Saving and removing the workspace preserved the project bytes
and navigation left history intact. Separate tests checked missing views,
invalid camera data, file conflicts and project identity. Section boxes,
temporary filters and concurrent writes remain outside this workflow.

The all-feature workspace run including ignored tests passed **2,084 tests
with 0 failed and 0 ignored**, including 947 in os-ui, the installed Wall
worker and independent IFC4 validation. The desktop build, workspace
Clippy with warnings denied, formatting and whitespace checks passed.
The desktop restart checks use headless egui.

Earlier on 2026-12-12 [Project Browser search and view tabs](native-project-browser.md)
advanced V01.30 through V01.32 and V01.36. Search for a door or window
mark to locate a visible symbol, open its tag or review why it is hidden.
A sheet number finds the sheet and its placed sources. Session tabs retain
per-plan cameras and require applying or resetting a sheet layout draft
before switching tabs. User-defined folders, saved navigation,
linked-file search and native-window validation remain open.

The Courtyard studios desktop check found A102 and its three placed views,
selected D03 and W02 in the restored project, then found the individually
hidden W02 in the original project and inspected it in a 3D selection box.
In the D03 split view, the door tag, Hinge and Swing controls and Studio B
room caption all remained legible. These checks used a headless egui
renderer. No schema, storage or plugin protocol change was needed.

The eight new navigation tests include native egui workflows at 1280×800
at 100% and 1000×650 at 150%. All 52 focused default-feature tests passed.
The all-feature workspace run including ignored tests passed **2,082 tests
with 0 failed and 0 ignored**, including 945 in os-ui, installed Wall
provider gestures and independent IFC4 validation. The desktop build,
workspace Clippy with warnings denied, formatting and whitespace checks passed.

Earlier on 2026-12-12 the [linked floor cutaway](native-selection-box.md)
advanced V01.33. The model pane follows the floor plan's rotation, crop,
view depth and cut height until a manual box edit. **Look down** keeps
the plan axes aligned. **BX** frames the selection with neighbouring
geometry. The [L2 work](#later-site-and-3d-work) remains separate from
production qualification. The six faces, rotation and exact dimensions
are temporary per view. Saved cameras and boxes remain open.

For A01.02, [chain measurements](native-dimensions.md#dimension-chains-in-a-narrow-plan)
can stagger across a dimension line while preserving label precision
and picks. In the restored Courtyard studios plan, the seven street
measurements cleared each other and the middle measurement cleared the
elevation arrow. Clicking a moved label opened the live chain references.
The headless desktop pass checked D03, W02, an upper-face drag, floor and
overhead cuts and the metric editor. Reopening the restored project and
exporting A102 reproduced the checked PDF byte for byte.

The desktop suite includes six new section box workflows exercised at
1280×800 at 100% and 1000×650 at 150%, and a grip projection test.
The renderer checks include six section box tests and two chain label
tests. The 247 focused default-feature UI tests passed. The all-feature
workspace run with ignored tests enabled passed **2,074 tests with
0 failed and 0 ignored**, including 937 desktop tests, the installed
Wall worker and independent IfcOpenShell validation. The all-feature
build, workspace Clippy with warnings denied, format and whitespace
checks passed. Native-window, large-project and physical printing gates
remain open. The model schema, file format and plugin API are unchanged.

Earlier on 2026-12-12 [3D inspection](native-3d-visibility.md) advanced V01.33,
V01.35, V02.23, V02.26 and ARCH.16. Select visible objects on the plan
or open a missing door or window from its review. The plan and model
share selection, including Ctrl-clicks on local surfaces. Each split model
pane and named 3D view has independent hide and isolate rules, an
inspection camera and a reset. The host toggle
follows rehosting and undo. Phase checks still govern available geometry.
Automatic room captions can move clear of nearby tags in a narrow pane.

The Courtyard studios check opened the saved D03 and W02 reviews. It
verified both dimensions and the two 3D previews. A [partition
drag](native-wall-edits.md#foyer-partition-in-split-view) kept the 3D image
unchanged until release. Undo and redo restored the respective models and
3D pixels exactly. Reopening the restored sample reproduced A102 byte for
byte. This is headless evidence. Native-window review, physical printing,
adjustable 3D clipping and saved 3D exclusions remain open.

Eight new desktop tests across the two display profiles (1280×800 at
100% and 1000×650 at 150%), a room caption test and three new renderer
tests passed. All 232 focused default-feature tests passed. The all-feature
workspace run with ignored cases enabled passed **2,059 tests with 0 failed
and 0 ignored**, including 930 desktop tests, the installed Wall worker
and independent IfcOpenShell validation. The all-feature build, all-target
Clippy with warnings denied, formatting and whitespace checks passed.
The model, storage schema and plugin protocol are unchanged in this work.

Earlier on 2026-12-12 [plan visibility](native-temporary-visibility.md) advanced
V02.23 through V02.27. Temporary element and category rules act on a
plan's display, picks and snaps. Supported hides can be saved together
in one undo step. **Why hidden?** lists missing doors and windows on the
associated floor and can show several reasons for each. **Reveal hidden
openings** highlights the symbols within the current crop, range and phase.
A pick opens that item's explanation without selecting model geometry.

The 13 focused visibility tests passed. Desktop coverage at 1280×800
with 100% scaling and 1000×650 with 150% scaling includes picking hidden
straight and curved host symbols, staged restore and undo. The 245
focused default-feature tests passed. The all-feature workspace run with
ignored tests enabled passed **2,047 tests with 0 failed and 0 ignored**,
including 921 desktop tests, the installed Wall worker and independent
IfcOpenShell validation. The all-feature build, all-target Clippy with
warnings denied, formatting and whitespace checks passed. The original
stacked bays A102 reproduced byte for byte. Temporary screen drawings
are rejected as sheet and underlay sources. Schema 119 and native API 99
are unchanged.

In the separate Courtyard studios exercise, the two saved exclusions in
Entry are D03 and W02. The first plan goes from 82 to 133 symbol and
line strokes after restore. The Gallery underlay retains 205 strokes and
the street elevation retains 129 lines. Both saved projects reproduced
their own A102 byte for byte on reopen. The headless checks leave native
window and physical print approval open. Reveal and explanation are
limited to native floor-plan doors and windows on the associated level.

Earlier on 2026-12-12 [saved plan underlays](native-plan-underlays.md) advanced
V01.16 and X01.01. Floor and reflected ceiling plans can show a physical
height band in either direction without a second view. A saved base and
upper level or an unbounded top drive the native drawing worker. Geometry
uses the plan's phase, category visibility, rotation and crop. Gray lines
leave picks, snaps and panning with the active view. Changing the settings
is one undoable edit and leaves the 3D model intact.

The desktop tests ran at 1280×800 with 100% scaling and 1000×650 with
150% scaling. The modal reserves its scroll area on the first layout pass,
so a quick click on **Underlay base** reaches that field. All 218 focused
default-feature desktop tests, 11 all-feature settings and underlay tests
and 27 focused sheet tests passed. The all-feature workspace run with
ignored tests enabled passed **2,034 tests with 0 failed and 0 ignored**,
including 908 desktop tests, the installed Wall worker and independent
IfcOpenShell validation. The workspace build, all-target Clippy with
warnings denied, formatting and whitespace checks passed.

In the reopened stacked bays example, a 350 mm move of D01 changed the
underlay and the center window above. Undo restored both floors.
The A3 vector PDF contains 127
gray reference strokes in Gallery, zero in Entry and zero in the elevation.
Poppler showed the swing below W12 with no extra tags. Schema 119 and
native Model API 99 carry the optional reference. Schema 118 migrates
with it off. Generic API 2 is unchanged. Broader projection fidelity,
native-window inspection and physical printing remain open.

Earlier on 2026-12-12 [alignment across floors](native-hosted-openings.md#align-across-floors)
advanced V01.16, M01.10, M01.19, E01.16, E01.49 and E01.51. Select an
existing floor plan above or below in the same building. Pick a visible
opening, wall axis or face for a one-time alignment or a live lock. The
temporary underlay uses the existing native drawing worker. The source
and active crops, source visibility, phase and host level constrain picks.
Tests cover different rotations and origins, hidden coincident references,
cancellation, stale worker results, rollback on a remote collision and
both host meshes in split view. Headless egui exercised 1280×800 at 100%
and 1000×650 at 150%. All 190 focused default-feature desktop tests and
26 sheet tests passed. The all-feature workspace run with ignored tests
enabled passed **2,027 tests with 0 failed and 0 ignored**, including
904 desktop tests, the installed Wall worker and independent IfcOpenShell
placement, storey and building checks. The workspace build, all-target
Clippy with warnings denied, formatting and whitespace checks passed.

The [stacked bays example](native-hosted-openings.md#try-stacked-bays)
advanced X01.01. A 350 mm entry door move after reopen moved the center
window upstairs by 350 mm and left both side pairs in place. One undo
restored both floors. A102 exposed slab fills covering wall cuts and
opening symbols. The preview and issue paths now draw slabs first.
Poppler inspection showed all six tags, the door swing, five framed paired
windows and two seven-span dimension strings. The 9 m building measures
120 mm in both plan viewports and 180 mm in elevation. That checkpoint
left saved underlays, whole-wall locks, curved IFC exchange, native-window
inspection and physical print verification open. It used schema 118 and
native Model API 98.

Earlier on 2026-12-12 [curved wall references](native-hosted-openings.md#align-to-a-curved-wall)
advanced M01.03, M01.10, E01.15, E01.16, E01.49 and E01.51. The selected
jamb or center can follow a circular axis or either face at one finite
crossing. A mirror swaps physical face locks. Headless egui covered 1280×800
at 100% and 1000×650 at 150%, including a rotated, cropped plan. All
41 focused default-feature desktop tests and 25 focused sheet tests passed.
The all-feature workspace run with ignored tests enabled passed
**2,018 tests with 0 failed and 0 ignored**, including 899 desktop tests.
It included the installed Wall worker and independent IfcOpenShell checks
for the supported straight-wall subset. The all-feature build, all-target
Clippy with warnings denied, formatting and whitespace checks passed.

The [editable lobby](native-hosted-openings.md#try-the-curved-lobby)
also advanced A01.02, A01.25, I01.24 and X01.01. Reopening the saved model
and widening the curved screen by 200 mm moved the door and garden window
100 mm. The entry dimension changed from 5.350 to 5.450 m. One undo restored
the model and meshes. The native issue renderer produced an A3 vector sheet
with four opening tags. Poppler inspection confirmed legible leaders, wall
cuts, curved glazing and the door swing. All nine measured PDF spans matched
1:40, including 25 mm for the 1 m door. Native-window and physical print
checks, curved IFC export and whole-wall locks remain open. Schema 118
and native Model API 98 are unchanged.

Earlier on 2026-12-12 [jamb and datum alignment](native-hosted-openings.md#align-jambs-centers-and-datums-schema-118)
advanced M01.10, E01.16, E01.32, E01.49 and E01.51. Schema 118 and native
Model API 98 let a door or window follow a chosen jamb, center, grid,
straight wall axis or outer face. All 29 focused default-feature desktop
tests passed. The all-feature workspace run with ignored tests enabled
passed **2,008 tests with 0 failed and 0 ignored**, including 895 desktop
tests. The suite exercised the installed Wall worker and independent
IfcOpenShell checks of straight-wall opening coordinates. Headless egui
covered 1280×800 at 100% and 1000×650 at 150%. New cases cover unequal
widths, a pinned jamb in plan and elevation, grid picking at a wall,
extended wall faces and references after copying to another level.
The all-feature build, strict all-target Clippy, formatting and whitespace
checks passed. Native-window inspection, direct opening alignment across
levels, curved reference walls and whole-wall locks remain open.

Earlier on 2026-12-12 [locked opening alignment](native-hosted-openings.md#lock-opening-alignment-schema-117)
advanced M01.10, E01.16, E01.49 and E01.51. Schema 117 and native Model API
97 preserve a door or window's center relationship to an opening on another
wall. The 13 focused default-feature desktop tests passed. The all-feature
workspace run with ignored tests enabled passed **1,996 tests with 0 failed
and 0 ignored**, including 890 desktop tests. The suite ran the installed
Wall worker cases and the independent IfcOpenShell check of aligned centers
on straight walls. Headless egui covered both 1280×800 at 100% and 1000×650
at 150%, including a collision on a different wall in split view. The
all-feature workspace build, all-target Clippy with warnings denied,
formatting and whitespace checks passed. Native-window inspection,
wall-to-wall locks, cross-level alignment and general face or edge
constraints remain open.

Earlier on 2026-12-12 [equal spacing across multiple openings](native-hosted-openings.md#equal-spacing-across-multiple-openings-schema-116)
advanced M01.10, E01.43, E01.49 and E01.50. Schema 116 and native Model API
96 retain ordered gaps on a straight or circular wall. The two supported
spans use wall ends or the facing jambs of two outer openings. The focused
desktop checks include mixed doors and windows, exact anchor dimensions,
plan and elevation grips, wall endpoint edits, release and stale selection.
All 16 focused checks passed with default and all features. The complete
all-feature workspace run including the installed Wall guest and independent
IFC4 geometry validator passed **1,984 tests with 0 failed and 0 ignored**.
That includes 884 desktop tests. The workspace build, all-target Clippy
with warnings denied, formatting and whitespace checks passed. Headless
egui tests cover both display profiles. Native-window visual inspection,
arbitrary dimension chains and cross-host equality remain open.

Earlier on 2026-12-12 [Keep centered](native-hosted-openings.md#keep-centered-on-the-wall-schema-115)
advanced M01.10, E01.43, E01.49 and E01.50. Schema 115 and native Model API
95 preserve equal gaps at the two ends of a single host. The ten focused
desktop checks passed with default and all features at 1280×800/100% and
1000×650/150%. The all-feature workspace run with ignored tests included
passed **1,971 tests with 0 failed and 0 ignored**, including 877 UI checks,
the installed independent Wall guest and the independent IFC4 validator.
The desktop build, strict all-target Clippy, formatting and whitespace checks
passed. The general equality solver and native-window visual review remain open.

Earlier on 2026-12-12 the [hosted opening placement checks](native-hosted-openings.md#centering-a-door-or-window-in-plan)
advanced M01.10, E01.26, E01.34 and E01.43. All six new egui cases passed with
default and all features at both display scales. The all-feature workspace
suite including the installed Wall guest and independent IFC4 gate passed
**1,963 tests with 0 failed and 0 ignored**. The workspace build, strict
all-target Clippy, formatting and whitespace checks passed. The center is
computed at placement time for SM and S2. That one-shot placement increment
required no schema, storage or plugin changes.

On 2026-12-12 the [circular wall and one-pick snap checks](plan-snap-controls.md)
passed on E01.27–31 and E01.34. The all-feature workspace run included the
eight installed Wall checks and independent IFC4 validation, with **1,957
passed, 0 failed, 0 ignored**. The all-feature workspace build, all-target
Clippy with warnings denied, formatting and whitespace checks passed. The new
pointer coverage uses egui frames at both DPI profiles. Native visual review,
other curve types and independent plugin snap contributions remain open.
No project schema, storage or plugin protocol change was required.

2026-10-23 linked Elevation **Move opening** increment: explicitly armed nominal
body movement, doors horizontal and windows XY, with grab offset, unchanged sizes
and pins except a changed typed-window sill, disposable full-elevation preview
and one guarded UpdateOpening. Resize grips retain precedence and ordinary drag
pans. Four new move test functions exercise both DPI profiles, both sides,
typed/legacy instances, nonzero-level reversed/rotated hosts, explicit pins,
history/save/reopen, immutable preview, real snapping/preferences/self-exclusion/
cropped references, overlap and clearance locks, framed host overflow, stale and
cancel paths. Executed on E: with explicit E: target, incremental=false,
offline/locked: `cargo test -p os-ui --lib elevation_ -- --test-threads=1`
passed **21/21** (default features); `cargo check -p os-ui --all-features`
passed. Scoped rustfmt check passed. The full os-ui suite was not run. The older
head/sill-only full-suite result remains **547 passed, 18 failed, 5 ignored**;
it predates jamb handles and this increment. No schema/storage/plugin changes.
Git status/diff remains unavailable due the existing checkout metadata error;
metadata was not modified. Native-window input and exhaustive family/accessory
component-fit cases remain unqualified. M01.10, V01.07 and E01.16 remain partial.
See [Move opening](native-elevations.md#move-opening).

2026-10-23 linked Elevation Start/End jamb increment: visible nominal vertical
grips extend the existing head/sill draft with horizontal, opposite-jamb-fixed
resizing. Start changes offset+width; End changes width only. Typed width pinning,
exact no-op preservation, snap preferences/self-exclusion, crop visibility,
ambiguous-hit suppression and geometry/clearance rejection reuse the guarded
preview/atomic commit path. M01.10, V01.07 and E01.16 remain partial. New tests in
`elevation_resize_tests.rs` cover both DPI profiles and both sides, typed/legacy
doors/windows, fixed-jamb preservation, preview isolation, history/reopen,
snaps, invalid/no-op/stale/cancel/pan and frame/lock rejection. Validation on
2026-10-23: all-feature `elevation_` filter 17/17; exact Elevation UI module
11/11; all-feature os-ui check passed; scoped rustfmt passed. An earlier serial
all-feature os-ui run on the head/sill-only baseline had 547 passed, 18 failed
and 5 ignored; its clean-checkout baseline is unknown, and it was not rerun
after jamb handles were added. Clippy with warnings denied stopped in
`os-model` at `manual_flatten` in `os-model/src/opening_family.rs:99`, before
linting `os-ui`. No schema, storage or plugin changes.
Native-window qualification and exhaustive family combinations remain open.
See [jamb handles](native-elevations.md#start-and-end-jamb-handles).

2026-10-23 linked wall Elevation opening head/sill handles: schema 80 / native
API 61 and storage/family/package versions remain unchanged. One selected native
opening on a straight host with a rectangular aperture supports head resize;
windows also support head-preserving sill resize. Disposable full elevation
preview, nominal vertical snapping (including midpoint-only), one-step release,
exact no-op representation preservation and stale-context cancellation extend
M01.10 and V01.07; both remain partial. E01.16 gains temporary nominal elevation
alignment, without persistent alignment constraints. Evidence is in
`crates/os-ui/src/plan_workspace/elevation_resize_tests.rs` and the existing
elevation acceptance tests. Scope and remaining gaps:
[direct head and sill handles](native-elevations.md#direct-head-and-sill-handles).

Validation on 2026-10-23: `os-ui --lib` filter `elevation_` passed 13/13;
the exact `plan_workspace::elevations::tests` filter passed 7/7, including the
four new resize tests. Both used `build.incremental=false`, the existing E:
target directory, `--locked --offline` and `--test-threads=1`. A scoped
`rustfmt --check --edition 2024 --config skip_children=true` passed for
`elevations.rs`, `elevation_resize.rs`, `elevation_tests.rs` and
`elevation_resize_tests.rs`; no workspace formatter was run.
`cargo check -p os-ui --all-features --lib --locked --offline` also passed
with incremental compilation disabled and the existing E: target directory.
All-feature Clippy with `-D warnings` stopped in unchanged
`crates/os-model/src/opening_family.rs:99` (`clippy::manual_flatten`), before
qualifying os-ui. Git `diff --check` could not run because the moved checkout
reports "must be run in a work tree"; no Git metadata was repaired.
These focused runs do not qualify every frame/lite/accessory combination,
installed-provider worker regressions, native-window input or physical printing.

2026-10-24 paired-door plan pose handles: one selected visible rectangular pair
on a straight native host supports direct adjustment of either leaf. Selection
is explicit before acquisition, including closed pairs, and captured during the
drag. Only the chosen angle changes; Default/shared state converts to independent
angles only on an actual edit. Disposable previews, guarded cancellation/release,
accessory identity and committed regeneration reuse the existing pose workflow.
No schema/API/package/provider changes. See [paired pose acceptance and focused
validation](native-hosted-openings.md#direct-plan-pose-handles-schema-80--api-61-unchanged).
M01.10 remains partial; this is not a Revit-parity completion claim.

2026-10-11 direct plan pose handles: schema 80 / native API 61 remain unchanged.
Single rectangular doors and Casement/Sliding windows on straight hosts support
one guarded transient handle, production-geometry preview, Shift quantization
and one-step release/history. M01.10 remains partial. Evidence and exclusions:
[direct plan pose handles](native-hosted-openings.md#direct-plan-pose-handles-schema-80--api-61-unchanged).

2026-10-11 persistent per-view native opening hides: schema 80 / native API 61;
family/package remain 10. Floor plans, including enlarged targets, can hide
same-category selections and stage selected/all restores in an isolated modal.
Shared drawing exclusions preserve host apertures and other views. V02.24 and
V02.25 remain partial; scope and evidence: [hidden openings](native-hidden-openings.md).

2026-10-11 independent Plan annotation crops: schema 79 / native API 60;
family/package remain 10. Floor plans and enlarged-plan targets support staged
settings and eight canvas handles; shared paper annotation vectors drive native
paint, picking, sheet preview and PDF. V01.19 is partial. Focused evidence and
remaining limits: [annotation crops](native-annotation-crops.md).

2026-10-11 standalone Drafting views: schema 78 / native API 59; family/package
remain 10. Annotation-only snapshots support owned lines/notes, crop/scale,
sheet placement and ordered frozen vector-PDF issues. V01.13, A02.01 and A01.28
remain partial. Evidence: [standalone drafting views](native-drafting-views.md).

2026-10-11 typed opening parameter foundation: schema 77 / API 58 / family and
package 10. Length/Scalar formulas drive supported type dimensions and authored
extrusion properties with atomic all-instance preview and transitive package
remapping. M02/M03 remain partial against the full production specification.
Evidence and limits: [typed parameter formulas](native-parameter-formulas.md).

2026-10-11 bounded detail drafting: schema 75→76 / native API 56→57.
Straight detail lines support configured Sections in station/elevation space.
View-owned ASCII notes support multiline wrapping, alignment, paper-unit size,
one straight leader and shared canvas/sheet/vector-PDF placement. Rich text,
Unicode shaping and structured lists remain open. Standalone Drafting views
arrived in the later schema-78 increment above.
Evidence: [native detail drafting](native-detail-drafting.md).

2026-10-11 native section-detail callouts: schema 74→75 / native API 55→56.
Separate section markers use station/elevation rectangles, one-transaction
creation, copied section plane settings, independent crop/scale, reference-only
targets, and the shared live sheet/detail reference resolver. This bounded
increment leaves V01.11 and V01.12 partial. Evidence and limitations:
[native section callouts](native-section-callouts.md).


2026-10-11 native rectangular plan callouts: schema 73→74 / native API 54→55.
One rectangle gesture atomically creates a stable marker and linked enlarged
plan with copied view settings and an independent crop; reference-only markers
can target another compatible same-level floor plan. Selected markers support
numeric bounds, movement, target navigation and crop editing when the target
already has a crop. Per-sheet detail numbers resolve live to `detail / sheet`;
unplaced and ambiguous references remain explicit, and drawing-issue preflight
requires both the callout reference and destination sheet. Model/document/storage
callout tests (5), real-egui UI tests (3, including both display profiles for
create/preview/undo/redo), and compile-all-targets checks passed. Rectangular
floor-plan callouts only; sections, elevations, dependent views, custom marker
families, and external references remain unsupported. Full workspace all-feature
tests, warnings-denied Clippy and formatting passed. Focused evidence:
[native plan callouts](native-callouts.md).

2026-10-11 paired-leaf accessories: family 9 / schema 73 / native API 54 /
package 9 add explicit ActiveLeaf and InactiveLeaf solids to straight-host
rectangular paired doors. Independent leaf pose/handedness, exact clear frames,
all-instance preflight and explicit reassignment preserve the established
draft/history/material/owner contracts. M01.30 and M02.01 remain partial.
Evidence and focused commands: [paired-leaf validation](paired-leaf-validation.md).
Full workspace all-feature tests, warnings-denied Clippy and formatting passed.

2026-10-11 moving-sash accessories: family 8 / schema 72 / native API 53 /
package 8 extend authored solids to rectangular Casement and Sliding Start sashes
on straight hosts. Opening-fixed and legacy PrimaryPanel semantics remain explicit;
side-lite/frame/pane insets and instance poses/pins feed the shared geometry.
At that increment paired-door attachments were excluded; family 9 adds them above.
End-sash, curved-host and nonrectangular attachments remain excluded;
IFC fails closed. No general family-authoring or Revit-parity claim is made.
Focused evidence: model/document/geometry/storage `tests/moving_sash_accessories.rs`
and UI `moving_sash_accessory_tests.rs`. Validation results are recorded in
[native hosted openings](native-hosted-openings.md#moving-sash-accessories-schema-72--family-8).
Final full-workspace qualification remains with the coordinator.

2026-10-11 frozen ordered drawing issues: schema 70→71 / native API 51→52
adds persistent ordered sheet sets and immutable issue history, with explicit
supersession and a documented pre-issue undo/redo boundary. One strict
document/provider/revision preflight composes every ordered sheet into a
multi-page vector PDF; the standalone `.osissue` ZIP records source/version
metadata and SHA256 hashes and is published atomically without replacing an
existing destination. Model, storage, render and real-egui tests cover
validation, ordering, migration, integrity, stale/preflight failures and the
issue workflow at 1280×800/100% and 1000×650/150%. The complete workspace
all-feature/all-target serial suite, warning-denied Clippy and formatting check
passed. Installed-provider-only tests remain ignored unless the independent
Wall guest is installed. This is not Revit parity: cloud collaboration,
approval/signature authority, live links, CAD/DWG exchange, native-window
qualification and physical-print acceptance remain open. See
native-sheet-preview.md and the drawing_issues test files.

2026-10-10 associative Section dimensions: schema 69 / native API 50 adds
horizontal/vertical two-reference dimensions on native straight walls and their
rectangular door/window apertures. Dedicated semantic UUID references resolve
live section station/elevation extents, with crop/depth-aware visible acquisition,
explicit orphan diagnostics and repair. Canvas, sheet and vector PDF share one
annotation layout. Focused model/document/storage tests (5) and real-egui plus
context/acquisition tests (4, both DPI profiles) passed. See native-dimensions.md
and the section_dimensions test files. Final focused validation passed: model
2/2, document 1/1, storage 2/2, renderer 1/1 (exact shared witness/PDF coordinates)
and UI 4/4. Warning-denied all-feature/all-target Clippy passed for os-model,
os-document, os-storage, os-render, os-ui, os-plugin-api, os-plugin-host and
os-walls; formatting and diff whitespace checks passed. The serial full
workspace all-feature/all-target test run passed after updating the stale
schema-68 room-material assertion. A subsequent renderer review tightened
dimension validation to check witness projection along the displayed axis and
added a malformed-anchor rejection case; all os-render all-feature/all-target
tests, workspace warning-denied Clippy, formatting and whitespace checks passed
on that final renderer change. The default sandbox blocks Wasm fixture access;
the successful workspace run used the local fixture permissions required by
those tests. Manual native-window and physical-print qualification remains open.

2026-10-10 native Section material cut hatches: schema 69→70 / native API
50→51 / opening package 6→7 adds project-owned parallel material cut patterns
with model spacing and shared world-origin phase. Native Section fills clip
the checked hatch vectors through holes, crop and compositing; canvas, sheet and
vector PDF consume the same geometry. Opening package imports carry/remap only
referenced patterns. Focused evidence passed: model 1, storage migration/package
17, renderer 4, and real-egui editor/package UI 2. Storage tests required the
permitted Windows atomic-file path after sandbox OS-error-5 failures. The
complete workspace all-feature/all-target tests, warning-denied Clippy and
formatting now pass; native visual and physical-print qualification remain open.
See native-material-patterns.md.

2026-10-10 native sections: schema 68 / native API 49 persists section viewer
side, CutOnly/CutAndProjection mode, finite depth, independent station/elevation
crop and scale. Section placement now uses a review/Apply draft; existing views
have a settings editor. Supported native category projection, cut precedence,
schema-67 migration fixtures and both-DPI UI tests passed. The section-v2
coordinator validation completed full workspace tests, warning-denied Clippy and
format checks. Production visual/physical-plot qualification remains open.

2026-10-08 additive opening solids: family 7 / schema 67 / native API 48 and
package 6 add bounded authored profile extrusions, not just symbols or presets.
E1 now includes a user-authored door handle / fixed-window grille workflow with
graphical profile editing, draft-only preview, all-instance preflight, one-step
history and populated save/reopen/package migration. Native plan, section,
wall elevation, world facade and sheet/PDF consumers preserve owner/material
provenance; IFC explicitly rejects additions. Tests: model/document/storage
`tests/opening_extrusions.rs`, geometry `openings_section_tests.rs`, UI
`opening_extrusion_tests.rs` and the package-import material-collision test.
M02 remains partial: no constrained sketches, nested forms, voids/revolves/sweeps/
lofts, general moving-sash/paired/curved-host attachments or IFC family round trip.
Native-window/physical-print and complete keyboard-entry qualification remain open.
Full workspace validation remains the coordinator's separate gate.

2026-10-08 world-oriented facades: schema 66/native API 47 adds distinct persisted
Facade views, plan baseline markers, disposable settings drafts and one-step
Apply/history. Building-scoped multi-storey straight walls and hosted openings,
floors and single-plane roofs share one bounded crop/depth-aware hidden-line
solve. UUID/material attribution, stale worker rejection and linked multi-view
sheet/PDF output are retained. Focused facade evidence passed: model (1), document
(1), storage (2), geometry (4) and all-feature UI (2), including real egui at
1280×800/100% and 1000×650/150%. Tests are the respective `tests/facades.rs`,
`os-geometry/src/facade/tests.rs` and `os-ui/src/plan_workspace/facades/tests.rs`.
Unsupported building categories/curved walls and generic extensions fail closed;
geometry/work budgets can reject complex scenes. This is not full building-category
coverage or Revit parity. Manual native-window/print qualification remains open;
full workspace validation is a separate coordinator gate. See native-elevations.md.

2026-10-08 linked-elevation dimensions: schema 65/native API 46 adds explicit
horizontal/vertical station/project-elevation references to nominal straight-wall
and hosted-opening extents. Two-pick/offset preview, exact offset editing,
reference repair (including sequential orphan repair), deletion, one-step history,
live typed-size resolution, save/reopen and shared viewport/sheet/PDF graphics
are implemented. Plan XY references, generic API 2 and container 2 are unchanged.
Focused evidence passed: model elevation-dimension test (1), document elevation
suite (4), storage elevation suite (6), and all-feature UI elevation filter (10),
including real egui at 1280×800/100% and 1000×650/150%, preview model/history/3D
immutability, pick radius/crop/wrong-axis/hidden-geometry rejection, ordinary pan
versus active-draft precedence, opening-orphan repair, and exact paper/PDF strokes.
Tests: `os-model/tests/elevation_dimensions.rs`, document/storage `tests/elevations.rs`,
`os-ui/src/plan_workspace/elevation_dimensions.rs` and `elevation_tests.rs`.
This is not Revit parity: no driving constraints, chains/angular elevation
dimensions, arbitrary profile-contour references, complete building-category coverage or
native-window/physical-print qualification. Missing/curved hosts retain annotations
but still fail with the existing whole-view diagnostic. Full workspace validation
is a separate coordinator gate, not implied by these focused results. The existing
UI dimension filter also passed (29 tests before the final identity-guard test).
Warning-denied all-target/all-feature Clippy for the changed crates, formatting
check and `git diff --check` passed. Drawing identity/provider/view/revision stale
guards are covered explicitly by the final elevation filter.

2026-10-01 paired hinged doors: native straight-wall door types support a
single or paired layout with an active-leaf width stored proportionally to the
clear primary bay. Both leaves have independent static 0–90° poses. Plan and 3D
share resolved leaf geometry; windows, curved hosts, sculpted components, and
partial cuts remain outside the paired layout. Bounded IFC4 import/export now
preserves paired doors with a consistent shared type layout, including their
active jamb, proportional leaf widths and individual angles. Schema 58/API 39 and package v5;
container 2, generic API 2, and IFC dialect version are unchanged. This is a
bounded family increment, not Revit parity.

Evidence: model restrictions in `os-model/src/opening_family.rs`;
shared leaf geometry in `os-geometry/src/openings.rs`;
schema/package migration and reopen in `os-storage/tests/paired_doors.rs`;
real-egui leaf authoring in `opening_family_tests.rs`; explicit-reset and
one-step-history flows in `opening_type_assignment_tests.rs` and
`opening_type_package_tests.rs`; IFC round trips and incompatible-layout
rejections in `os-ifc/tests/exchange.rs`, with independent panel checks in
`os-ifc/tests/validate_hosted.py`.

Validation passed: the full workspace test/doctest run and full `os-storage`
suite passed. The `os-ui` library suite reported 432 passed and 4 ignored; all
5 paired-specific UI tests passed, including plan/mesh coordinates, type edit,
assignment, package replacement, and both DPI profiles. Warning-denied
workspace Clippy, formatting, and `git diff --check` passed. Remaining paired-
specific coverage: copy/rehost, compound or joined-host cases, and downstream
tag/dimension/schedule/section/PDF consumers. Native visual/print QA is not
claimed.

Earlier 2026-10-01 per-instance opening-pose increment: selected eligible doors
expose a
0–90° leaf angle; rectangular Sliding windows expose a normalized sash fraction;
rectangular Casement windows expose a 0–90° opening angle. Default preserves
prior geometry (90° doors, closed windows). Straight-host eligibility gates the
feature; Fixed windows, curved hosts and unsupported component profiles retain
their previous geometry with feedback. Plan symbols and 3D use the same pose;
candidate preview does not mutate the live model, and Apply preflights and
commits one undoable transaction. UUID, host cut and wall quantities are
unchanged. Schema 57/API 38; container 2, package formats and generic API 2 are
unchanged.

Evidence: model validation and pose defaults in `os-model/src/openings.rs`,
strict schema migration/save-reopen in `os-storage/tests/opening_states.rs`,
state transforms and fallback coverage in `os-geometry/src/openings.rs`,
candidate preview/apply/history in `os-ui/src/opening_tools.rs`, and real egui
Cancel/Apply/Undo/Redo at 1280×800/100% and 1000×650/150% in
`os-ui/src/desktop_tests/opening_family_tests.rs`.
`opening_copy_preserves_instance_and_type_on_another_wall` covers copying
non-default door and Sliding poses.

This advances M01.18/M01.24/M02.01 while keeping readiness partial. Animated
motion, hardware, curved/profiled sash poses, broader opening families,
manufacturing semantics, IFC pose exchange and native visual/print QA remain
open. See [per-instance opening poses](native-hosted-openings.md#per-instance-opening-poses-schema-57).

Validation for this increment: the full workspace test and doctest run passed;
`os-ui` reported 427 passing library tests and 4 ignored. Warning-denied
workspace Clippy, `cargo fmt --all -- --check`, and `git diff --check` passed.

2026-10-01 static closed window sashes: the existing WindowOperation now drives
eligible straight-host rectangular 3D components. Fixed retains its prior mesh;
Sliding has two overlapping glazed sashes on separated depth tracks; Casement
has one closed perimeter-rail sash with inset glazing. The existing pane-depth
envelope and alignment are retained. Only the primary bay changes in side-lite
types. Materials, effective dimensions, instance pins, outer frame, wall cuts,
host quantities and plan symbols retain their existing semantics. Arc hosts and
nonrectangular authored profiles keep prior geometry with explicit plan-only
feedback in the editor. No persistence/protocol changes.

Evidence: `crates/os-geometry/src/openings.rs` closed_sash tests cover operation
distinction, positive solid volume, bounds/materials, rotations/reversals, all
pane positions, tiny legal dimensions, unchanged side lites and fallbacks.
`crates/os-ui/src/opening_profile_tests.rs` covers disposable preview,
all-instance Apply/regeneration, cancel/stale, one-step history, host quantities,
reopen and a model-valid geometry failure rejected before commit.
`crates/os-ui/src/desktop_tests/opening_family_tests.rs` drives the operation
selector with real egui frames at 1280×800/100% and 1000×650/150%, including
Casement cancel and Sliding apply/undo/redo with unchanged host geometry.
`crates/os-ui/tests/openings.rs` preserves existing plan-mark expectations.
This advances M01.18/M01.24/M01.30/M02.01 while leaving their partial status.
Dedicated package-transfer geometry checks, export/section consumer
qualification and native visual/print QA are not claimed.
Hardware, curved/profiled sash poses, manufacturing semantics,
sash quantities, general families and M03 formulas/reporting remain open. See
[static sashes](native-hosted-openings.md#static-closed-window-sashes-2026-10-01).

Focused validation for this sash increment passed:

- `cargo test -p os-geometry --all-features --locked --offline --quiet`: 73 tests.
- `cargo test -p os-ui --all-features --locked --offline --lib opening_ --quiet`:
  200 tests, including existing opening desktop coverage.
- `cargo test -p os-ui --all-features --locked --offline --test openings --quiet`:
  6 tests.
- `cargo test --workspace --all-features --locked --offline --quiet` passed;
  `os-ui` had 425 passing tests and 4 ignored. The later-added operation-
  selector desktop test passed separately at both stated DPI profiles.
- Warning-denied workspace Clippy passed.
- `cargo fmt --all -- --check` and `git -c core.safecrlf=false diff --check` passed.

Native shared opening Length parameters at that milestone: schema 56 / native API 37 / package
v4. This focused M03 increment provides project-owned named metre values bound
to multiple native door/window type widths, heights and window sills. Resolution
is instance pin → project parameter → type literal. The parameter manager stages
create/edit/rename/duplicate/delete, lists uses, previews effective changes and
commits once; type editing binds/unbinds and freezes effective values. Candidates
settle clearance locks and reject invalid placements atomically. Parameter-only
changes invalidate types, instances, hosts, drawings, tags, schedules and sheets.

Evidence: `os-document/tests/opening_lengths.rs` (all three dimensions, equal
pins/reset, locks, preview/history, invalid rollback, lifecycle, unplaced types),
`os-storage/tests/opening_lengths.rs` (save/reopen, frozen legacy chain, strict
fields and exact dependencies), `os-storage/tests/opening_type_package.rs`
(v1–v4 migration and strictness), and desktop `opening_length_tests.rs`,
`opening_type_package_tests.rs`, `opening_tag_tests.rs` (both DPI profiles,
preview/apply/cancel/stale/undo, copied package identities, scene/tag/sheet output).
Tests stage some draft fields directly while exercising real egui action buttons;
they do not establish native visual or print QA. Import always copies parameter
dependencies; explicit dependency reuse UI is deferred. Formulas, reporting
parameters, other categories and arbitrary instance bindings remain open. This
does not close the full M03 parameter-system requirement.

Final validation for this increment (2026-10-01):

- `cargo test --workspace --all-features --locked --offline --quiet` passed.
- `cargo test -p os-ui --all-features --locked --offline --quiet` passed separately;
  the UI library had 423 passing tests and 4 ignored, with integration tests passing.
- `cargo clippy --workspace --all-targets --all-features --locked --offline -- -D warnings`
  passed; `cargo fmt --all -- --check` and `git diff --check` passed.
- Initial layout regressions were fixed by keeping the Properties layout and
  profile editor geometry stable: parameter management is in Manage, bindings
  are on the type editor's `Lengths…` panel. All previously failing tests pass.
- The floor-pan test passed eight isolated repeats but raced async drawing
  completion during a full run. It now uses its existing 10-second-bounded
  readiness condition after the concurrent edit; the pan assertion is unchanged.
- Dedicated shared-parameter schedule/CSV assertions and native visual/print QA
  remain unverified; existing schedule/CSV suites passed in the workspace run.

Native opening host-end clearance locks: schema 55 / native API 36. M01.10,
M01.18 and M01.30 gain one persistent Start/End centerline distance per native
door/window on straight or circular-arc hosts. Document candidates settle
dependent offsets before validation/history; conflicting moves, overlap and
fit errors reject atomically. Properties and explicit endpoint spacing controls
edit/unlock the constraint. Neighbor-jamb spacing is never implicitly locked;
rehosting requires unlock. A straight or circular split retains locks on the segment
containing the original locked endpoint. Focused evidence is in model/document/storage
`tests/opening_clearances.rs` and UI `opening_spacing_tests.rs` (test prefix
`clearance_lock`). Basic plan/3D/schedule propagation is covered; wall accent
previews do not display dependent opening motion, and native visual/print QA
remains open. No M02/M03 shared-parameter or general solver claim is added.
See [host-end clearance locks](native-hosted-openings.md#persistent-host-end-clearance-locks-schema-55).

2026-09-28 native circular wall paths (M01.03): schema 54 / native API 35.
Three-click start/bulge/end authoring, analytic stations/projection/snaps,
bounded annular 3D geometry, plan/section/sheet/PDF projection, Properties,
undo/redo, and schema-53 migration/save-reopen have model, geometry, storage,
and egui evidence in the files listed by M01.03. Display tessellation is derived
and capped at 4096 segments. Curved-wall joins, rooms, openings, endpoint
transforms, outer-face dimensions, installed generic API-2 authoring, and IFC
export remain unsupported and fail closed or stay outside room boundary inputs.

2026-09-28 associative outer wall faces (A01.01/A01.10/A01.14): schema 53 / native
API 34 adds wall UUID + Left/Right side + metric station anchors for Aligned,
Chain and Baseline. Current effective compound thickness drives model and plan
snapshot resolution. Endpoint/jamb picks keep priority; faces require visible
clipped wall bodies and respect foreground geometry, opening voids and phases.
Properties repair, immutable previews and one-step history are covered at both
desktop DPI profiles in `crates/os-ui/src/plan_workspace/face_tests.rs` (included
by `endpoint_tests.rs`). Model evidence: `crates/os-model/tests/dimension_faces.rs`;
frozen schema-52 migration and save/reopen: `crates/os-storage/tests/dimension_faces.rs`.
The focused endpoint suite passes 64 tests with 3 installed-guest cases ignored.
Angular remains endpoint-only. Curved walls, material-layer faces, split-child
face remapping, native-window visual QA and dedicated face sheet/PDF output
comparisons remain open. Generic API 2 and container 2 are unchanged.

2026-09-28 draw opening width: Door/Window placement has an opt-in **Draw opening
width** control. A press/drag/release on one visible native straight wall previews
the measured opening symbol and aperture, then creates one instance using the
existing atomic creation path. Typed widths are instance overrides. Preview
leaves the model/history/cached plan/scene unchanged; commit regenerates plan and
3D apertures. Invalid or stale gestures retain press ownership and create nothing.
Evidence: the three `draw_opening_width_*` tests in
`crates/os-ui/src/plan_workspace/opening_tests.rs`, at both desktop DPI profiles,
cover both kinds, horizontal/rotated and reversed axes, both drag directions,
painted preview apertures, atomic default types, typed overrides, undo/redo,
split-view regeneration, invalid release, visibility/crop, snapping, stale
contexts, and pan precedence. Existing click placement and jamb resize tests
remain the regression gate. Native-window visual/print qualification and
multi-wall/curved/plugin-hosted opening gestures remain open. No schema, storage,
protocol, or 3D operation changes. See
[native hosted openings](native-hosted-openings.md#draw-opening-width-in-plan).

Validation: `cargo test -p os-ui --all-features --lib plan_workspace::opening_tests`
passed 55 tests (0 failures). `rustfmt --edition 2024 --config skip_children=true
--check` passed for the three touched Rust files; scoped `git diff --check`
passed for those files and the two documentation files. No workspace-wide gate
or native-window visual acceptance is claimed for this increment.

2026-09-28 window operation symbols: schema 52/native API 33 adds persisted
type-level Fixed/Sliding/Casement metadata. The plan retains the prior Fixed
symbol and draws distinct Sliding/Casement marks; migration and `.osot` v1/v2
default old types to Fixed. Model/package/migration and rotated-host plan tests
originally asserted unchanged 3D meshes. The 2026-10-01 increment above adds static
closed 3D assemblies for eligible windows; actual open-state behavior and
native-window visual/print qualification remain open. See
[native hosted openings](native-hosted-openings.md#window-operation-plan-symbols-schema-52).

2026-09-27 instance window panes: schema 46/native API 27 adds explicit inheritance
or pinned Center/LeftFace/RightFace in Properties/Exact Edit, a selected off-center
window Side control, and atomic native wall mirror companion edits. Shared types
and unrelated windows remain unchanged. Evidence: `window_pane_tests.rs`,
`opening_sill_tests.rs`, `endpoint_tests.rs` and storage `window_panes.rs`.
Real egui tests cover both desktop DPI profiles; native-window visual QA is separate.

2026-09-27 per-plan phase display: schema 45/native API 26 persists target phase
and filter in strict version-3 plan settings. Native geometry, cutouts, snaps,
picks and referenced annotations respect the phase filter; shared line appearances
reach canvas, sheets and vector PDF. Real egui coverage runs at both desktop DPI
profiles. Generic API 2/container 2 remain unchanged. Room topology, schedules,
3D phase display and linked phase mapping remain deferred; see
[native phase evidence](native-phases.md#per-plan-phase-display-schema-45).

Opening renovation edits: Properties can change creation and demolition phases
across a mixed door/window selection, with an affected count, host lifetime
preflight and one-step undo. See [native phases](native-phases.md).

2026-09-27 native phase/lifecycle foundation: schema 44/API 25 adds stable
ordered Existing/New Construction phases, persisted creation/demolition
lifecycle for native architectural elements, derived phase statuses, atomic
commands/history, deterministic strict schema-43 migration and explicit IFC loss reporting.
Model, document and migration tests pass. Phase management and per-plan display
are implemented in subsequent slices. Phase-dependent room topology, schedules,
linked phase mapping and design options remain unimplemented; see [native phases](native-phases.md).

2026-09-27 associative opening-jamb dimensions: schema 43/native API 24 adds
live `OpeningJamb` references alongside wall endpoints. Typed/legacy width,
override, host reversal/rehost, live plan labels, real-egui door/window creation,
history, strict schema-42 migration and `.osb` roundtrip have focused evidence.
Face/material references, native-window/print acceptance and broader dimension
styles remain open. See [native dimensions](native-dimensions.md).

2026-09-27 persisted opening schedule filters: schema 42/native API 23 adds
bounded typed AND rules to saved Door/Window/All definitions. Live unrounded
text/dimension values drive the schedule window, sheet preview and searchable
vector PDF. Frozen schema-41 migration, strict validation/serde, draft controls,
source edits/history and persistence have focused coverage. RoomFinish filters,
groups, totals and styles remain unsupported; S01 stays partial. See
[native hosted openings](native-hosted-openings.md#persisted-opening-schedule-filters-schema-42).

2026-09-27 opening-tag label preset increment: schema 41/native API 22 adds
four closed live-data label choices without arbitrary templates. Schema 40 tags
migrate atomically to `Full`; Properties editing, move preservation, undo/redo,
plan/sheet/vector-PDF output and a two-DPI desktop path are covered. Automated
focused evidence is recorded in [native opening tags](native-opening-tags.md).
Native visual and physical-print qualification remain open.

2026-09-27 live room-bound ceiling association: schema 40/native API 21 adds an
optional source-room identity while retaining the saved boundary for recovery.
Room topology updates propagate to reflected plans, sections and 3D; unresolved
associations are omitted safely, edited openings validate against the live
boundary, and detach freezes the current outline when resolvable. The full
workspace suite, warning-denied Clippy and formatting checks pass. See
[native ceilings](native-ceilings.md).

2026-09-26 room material assignment increment: schema 35/native API 16 adds
independent floor/wall/ceiling material UUIDs alongside finish codes. Focused
checks cover atomic validation/removal/history, frozen schema-34 migration and
save/reopen, local property drafts/cancel/stale guards, live composite schedule
and sheet/PDF text, and subdued floor RGB fills with crop/selection/unresolved
checks at 1280×800/100% and 1000×650/150%. See [native rooms](native-rooms.md).
This increment adds no quantities, finish-face/net areas, wall/ceiling takeoffs,
legends, IFC associations, room solids or floor construction. Native-window and
physical-print qualification remain open. Full workspace checks are left to the
coordinator; earlier test totals below describe historical checkpoints.

2026-09-26 shared material color increment: schema 34/native API 15 adds editable
RGB for shared project materials. S01.02 and M01.10 record automated migration,
native render/family preview, geometry/quantity stability and history coverage;
see [shared material colors](native-material-colors.md). Earlier test counts below
describe their named historical checkpoints. No native-window or production
visual qualification is claimed for this increment.

2026-09-26 Room Finish acceptance: model schema 33/native API 14 adds validated
optional room finish codes and saved RoomFinish schedules with live topology
area, blank unresolved area/status, room selection, and the existing sheet/PDF
table route. P01.06, P01.07, S01.02 and S02.14 record the bounded scope below.
Focused Room Finish UI tests pass at 1280×800/100% and 1000×650/150%; model,
document and frozen migration/save-reopen tests are recorded in
[native rooms](native-rooms.md). Workspace all-feature tests: 597 passed,
0 failed, 3 ignored. Warnings-denied workspace Clippy passes. No native-window
or physical-print qualification is claimed.

2026-09-26 native door/window material acceptance: schema 32/API 13 adds
separate project-material assignment for panel/pane and frame geometry, with
explicit schema and family-format migration. Schema 31/API 12 introduced the
associative opening tags documented in [native-opening-tags.md](native-opening-tags.md);
material-assignment scope and current validation evidence are in
[native-opening-materials.md](native-opening-materials.md).
The full all-features workspace test suite and warnings-denied workspace Clippy
pass at this checkpoint; the material page has desktop input coverage at 100%
and 150% display scaling.
Native visual qualification, physical print acceptance and independent hosted
IFC viewer acceptance remain open; this does not change the broader production
limitations below.

D is now in progress after the [bounded B/C baseline audit](bc-baseline-audit.md).
The [callable plan-graphics foundation](callable-plan-graphics.md) adds optional
service-1 DTOs, a scoped validated host call and bounded Wasm worker dispatch.
This is not complete D provider acceptance or a production coverage claim.
The [provider-line render foundation](provider-line-rendering.md) now supplies
host clipping, semantic snap endpoints and matching line picking. Controller
composition now maps checked service results while retaining provider validity;
full independent pointer acceptance remains open.
The [independent Rust column outline](independent-column-plan.md) now passes a
prebuilt-host installation probe through the Wasm plan worker and controller.
Full independent pointer acceptance remains open;
outline-only service output is not qualified architectural cut graphics.
The [bounded provider scheduler](plan-provider-scheduler.md) now coordinates
explicit routes, cancellation, stale batches and per-target failure diagnostics
through the shared Wasm pool. [Native column plan integration](native-column-plan.md)
now wires this into background drawing, Fit plan, picking and shared selection.
Native form edits, undo/redo and save/reopen are verified for the installed column;
independent pointer authoring and the full D failure workflow remain open.
The [installed Wall gesture controller](installed-wall-gesture-adapter.md) now
freezes exact snapped creation drafts into scoped Wasm commands, verified against
the existing guest with cancellation and inactive-view rejection. Native pending
intent wiring now has [installed headless UI evidence](installed-wall-pointer-ui.md).
The explicitly rerun installed guest test now verifies draft-only preview state,
split-view shared selection and all four worker edit modes, undo, and save/reopen
UUID preservation. It now also verifies exact 4 m + 3 m perpendicular walls,
semantic endpoint snap, host-fallback Cut/Projected picking, and elevated-level
visibility; native-window inspection, guest-supplied graphics qualification and
the broader stale/invalid/wrong-scope/late-reply D failure matrix remain open.
The [installed edit adapter](installed-wall-edits.md) now passes move, both endpoint
resizes and offset-copy with scoped worker commands and real-guest headless UI
tests. Native visual acceptance and broader D workflow gaps remain required.
Provider composition now has a transferable checked snapshot for off-thread
derivation, verified against edits/reload during work and the installed guest.
The [plan geometry foundation](plan-geometry-foundation.md) adds actual checked
horizontal cuts/projections, cropped semantic polygons, 2D coordinate/navigation
math and revision-bound native-wall controller derivation. [Named plan settings](persisted-plan-settings.md)
were introduced in model schema 4 and migrated through current model schema 76
with transactional commands and frozen migration
tests. The [native plan workspace](native-plan-workspace.md) adds actual plan
creation/selection, equal split, background derivation, navigation and shared
wall selection with native edit/undo/save/reopen evidence. [Plan-settings forms](plan-settings-form.md)
now edit the persisted settings with atomic Apply/Cancel and stale-draft rejection.
[Semantic snapping](semantic-plan-snapping.md) now supplies checked native-wall
endpoint/midpoint/nearest queries alongside background drawings. The initial
[two-point wall tool](plan-wall-gestures.md) adds snap feedback and exact drafts
through the bundled provider. The [native pointer checkpoint](native-pointer-walls.md)
verifies two snapped exact walls, cancellation, split display and save/reopen.
[Architectural grid persistence](architectural-grids.md) adds building-scoped
straight datums, validated commands/history and explicit migration 3→4.
[Grid plan integration](grid-plan-integration.md) adds clipped lines, shared grid
selection and grid-axis snapping with headless pointer-workflow tests. [Grid forms](grid-authoring-forms.md)
now support numeric create/edit, preview, cancellation and undo, including a
connected headless New grid → snapped wall test. [Native grid inspection](native-grid-authoring.md)
now verifies create/edit/undo/redo, invalid/cancel, snapped wall and save/reopen.
[Wall move/resize click tools](plan-wall-edit-gestures.md) now preserve identity,
support exact drafts and pass controller and real egui input tests. [Native edit
inspection](native-wall-edits.md) verifies split updates and save/reopen, while
exposing an untitled quick-Save path defect, now [corrected with destination
prompting](untitled-save-destination.md) and regression tests. Selected visible
native-wall endpoint handles now have [headless desktop evidence](plan-wall-edit-gestures.md#endpoint-handle-slice--2026-09-20-automated-evidence)
at 1280×800/1.0 and 1000×650/1.5, including rendering/hits, preview/commit/history,
cancellation/pan precedence and an explicitly run installed Wall worker test.
Native manual handle inspection, broader gesture acceptance and broader
installed-provider acceptance remain required; D is incomplete.

[Native hosted openings](native-hosted-openings.md) add straight-wall doors and
windows with checked host-local dimensions, one-step commands, schema 4→5
migration, actual segmented wall apertures shared by 3D and plan, fixture picking,
and exact-input create/edit/delete forms. Schema 10 adds per-door Start/End hinge
and Left/Right swing, matching 90° leaves and pickable 16-segment quarter-circle
arcs. Start/Left preserves existing geometry during schema-9 migration and remains
the new-door default. Headless tests cover both wall directions, all combinations,
crop/picking, preview/apply/cancel/stale drafts and undo/redo. Selected visible
doors also have separate Hinge and Swing plan buttons; typed windows have
type-eligible Side and Flip lite actions on straight and circular-arc hosts.
One-shot opening-center alignment projects between parallel straight hosts and
directionally onto finite circular-arc hosts; E01.16 records its disposable
preview, validation, cancellation and history.
Batch window sill and head alignment takes an elevation from project zero and
uses each host wall's level. Head alignment uses the staged window height.
An infeasible sill blocks the batch before it reaches history.
M01.22 records direct flip acceptance, including grip/tool precedence,
cancellation, field preservation and plan/3D history at both DPI profiles.
These add no schema/protocol or native visual/physical-print qualification.
Family libraries, curved/plugin hosts,
and native visual inspection remain open; this does not close D.

[Synthetic snap-stage timings](plan-snap-stage-timings.md) now separate query
cost from source/scene setup and compare dense intersection overrides/overload.
Prepared immutable segment directions reduce repeated intersection-query work,
with large-coordinate/order/revision regression coverage and before/after timings.
These local microbenchmarks do not qualify event-to-paint latency, regeneration,
installed providers or production performance budgets.

[Exact-input precedence correction](exact-input-snap-precedence.md) verifies that
dense intersection acquisition cannot block a fully specified offset, while
partial pointer-dependent drafts retain their resource checks.

[Native offset/save inspection](native-offset-save.md) verifies exact parallel
copy preview/commit in split view, snap-menu visibility, corrected untitled Save
prompting and save/reopen with independently inspected wall coordinates/IDs.

[Finite-line intersection snapping](plan-intersection-snapping.md) now retains
both semantic references and is used by bundled wall gestures, with bounded
local acquisition and desktop input coverage. Curves and plugin contributions
remain outside this implemented subset.
[Plan snap controls](plan-snap-controls.md) expose session-only enable switches
for the implemented kinds without model/history edits; priority customization
and independent-provider aggregation remain open.

[Desktop plugin form view provenance](plugin-form-view-provenance.md) now binds
existing command workers to active plan/settings identity and revokes drafts on
view changes. The host also [validates the persisted settings revision](worker-persisted-view-validation.md)
at dispatch, polling and checked geometry consumption instead of accepting a
caller-only revision echo. Independent pointer/preview/graphics/snapping contracts remain
unimplemented; command-worker guards alone do not satisfy D.

The transaction foundation now has [bounded snapshot retention](history-retention.md):
128 entries / 256 MiB estimated owned data by default, whole-entry eviction,
atomic oversized-entry rejection, and desktop notice/dirty-state regression tests.
The measured synthetic cost motivated retention, not a delta rewrite. Actual
peak-process memory and production history/performance budgets remain unqualified.

Native independent Wall follow-up now verifies registered create/edit, two-parameter
undo/redo, save/open and shared viewport/browser selection on Windows. See
[Wall workflow evidence and explicit omissions](native-wall-workflow.md). This
adds concrete B/C evidence without declaring the joint gate complete.

Latest C follow-up: a separate candidate migration service now passes the installed
33-column probe, including cancellation after partial progress, rejection in the
final batch, stale-document rejection and a single live undo/redo transaction.
Four-element worker batches retain existing fuel/message limits. Editor/forms now
use staging for single-type owners, with native Apply/Undo/Redo/Save evidence.
Multi-type desktop review is implemented with a two-type controller test and
single-type native evidence. Independent mixed-type execution now passes distinct
transforms, final second-type failure isolation, geometry, history and storage;
native mixed-type review/Apply/Undo/Redo/Save/Open now has Windows evidence;
large-project performance and broader B/C completion remain pending;
this does not close B/C. See [migration follow-up](plugin-migration-service.md).
The installed migration probe also verifies same-version provider replacement,
reopened-document identity, overall deadline expiry and Editor view-revision
changes after partial progress, with no live/history mutation on rejection.
The all-type review checkpoint passed 151 tests; snapshot retention passed 160;
the plan-geometry checkpoint passed 172. The persisted-settings follow-up passes
the full workspace suite. Older counts are historical checkpoints, not broader
acceptance claims. Installed Wall/column Editor and mixed-migration probes also
pass with bounded history. See [retention evidence](history-retention.md).

Owner response on 2026-09-11: not sure of jurisdiction, project types/size, concurrent editors, OS, CAD/PDF versions or plot sizes. All remain open qualification decisions. Planning only: metric/imperial architecture, new construction and renovation, offline local use, eventual multi-user office use. Observed platform: Windows x64; Linux CI configured, not observed; macOS unverified. No production deployment profile is approved.

The [source-backed B/C audit](bc-baseline-audit.md) verifies the bounded development gate and advances implementation to D. This is not production plugin qualification. D and E1–E4 remain incomplete: no complete linked floor-plan workflow, issued reference project, physical plot or production qualification has passed. Base HEAD is d0f8c04 (feat: add section dimensions and material hatches); the drawing-issue increment is uncommitted. Origin is configured for imSlicedBread/OpenStructure; configured CI is not a hosted result. Older per-slice test counts are historical evidence only.

Allowed statuses: not started, partial, automated-tested, workflow-validated, owner-approved exclusion. No exclusions have been approved. A dash means missing evidence, never assumed success. Rows can be refined further without dropping parent requirements.

## Capability rows

Each row inherits its dependency from the milestone column: D requires B/C, E1 requires D, E2 requires E1, E3 requires E2 plus translator/team ADRs. All require the architecture commitments below. `Not implemented` means no supported public workflow or acceptance evidence; it is not a finding about every internal helper.

| ID | Requirement / reference workflow | Milestone | Status | Current behavior and limits | Source/test/review evidence |
| --- | --- | --- | --- | --- | --- |
| V01.01 | Named floor plans | D/E1 | partial | Desktop create/picker/browser, settings forms and persistence verified; complete plan authoring remains | native-plan-workspace.md; plan-settings-form.md; os-storage/tests/plan_settings.rs |
| V01.02 | Roof plans | D/E1 | partial | Native single-plane sloped-roof geometry, openings, plan-range/crop projection and section/sheet/vector-PDF integration; no dedicated roof-plan view, multi-slope/hip/valley system, roof-specific tags or visual/physical-print qualification | native-roofs.md; crates/os-geometry/src/roofs.rs; crates/os-ui/src/plan.rs; crates/os-render/tests/plan.rs; crates/os-ui/src/plan_workspace/roof_tests.rs |
| V01.03 | Reflected ceiling projection | D/E1 | partial | Saved upward-looking reflected plan type, persisted range/visibility, crop-aware native ceiling projection including live room-bound sources resolved at target phase, plus sheet/vector-PDF rendering; preview/apply, source-boundary and phase-change behavior have focused checks. Section/global-3D remain unphased; grids, lights/MEP coordination, native-window/print qualification and full visual acceptance remain | native-ceilings.md; crates/os-ui/src/plan.rs; crates/os-ui/src/plan/phase_tests.rs; crates/os-ui/src/plan_workspace/ceiling_tests.rs; crates/os-geometry/tests/room_phase_enclosures.rs; crates/os-render/src/sheet.rs; crates/os-storage/src/tests/ceilings.rs |
| V01.04 | Site plans | D/E1 | not started | Not implemented | — |
| V01.05 | Area plans | D/E1 | not started | Not implemented | — |
| V01.06 | Architectural coordination plans | D/E1 | not started | Not implemented | — |
| V01.07 | Interior elevations | D/E1 | partial | Linked single-wall Elevation supports opening editing and associative nominal-extent dimensions. Schema 89 saves a physical phase, a Latest choice, or All phases. Named phases show their physical cutouts and fillings and suppress dimensions with absent witnesses. Distinct Facade adds world-oriented shared multi-wall/opening/floor/roof occlusion and linked multi-view sheets. Room automation, unsupported categories, tags/chains/angular dimensions and manual print qualification remain | native-elevations.md; crates/os-model/tests/elevations.rs; crates/os-storage/tests/elevations.rs; crates/os-ui/src/opening_elevation_tests.rs; crates/os-geometry/src/elevation_tests.rs |
| V01.08 | Exterior elevations | D/E1 | partial | Persistent world-oriented Facade baseline/side/crop/depth, phase intent, and linked plan marker. Building-scoped multi-storey geometry includes native wall/opening/floor/single-plane-roof occlusion, material/UUID attribution, undo/save and sheet/PDF. A saved phase scopes cutouts, panels, and occlusion. Wall reversal preserves facade orientation. Curved/unsupported categories fail closed when present; general building-category coverage and arbitrary contour dimensions remain | native-elevations.md; crates/os-model/tests/facades.rs; crates/os-document/tests/facades.rs; crates/os-storage/tests/facades.rs; crates/os-geometry/src/facade/tests.rs; crates/os-ui/src/plan_workspace/facades/tests.rs |
| V01.09 | Building sections | D/E1 | partial | Versioned section settings with schema-67→68 migration, snap-aware two-click placement review/Apply, and existing-section settings editor; side, finite far depth, independent station/elevation crop and scale persist in one undoable view update. CutOnly remains the migration default; CutAndProjection derives bounded shared hidden-line projection from supported native walls/layers and hosted door/window components, floors, ceilings, roofs, stairs/ramps, columns, casework, curtains and railings. Opaque cut fills preserve holes and mask background strokes; source identity/material and crop-aware geometry feed canvas, linked sheet and vector PDF. Unknown plugin geometry and exhausted budgets fail closed. Full native visual/physical-print qualification, hatch/transparency/graphics standards, general section annotations beyond native two-point horizontal/vertical semantic dimensions, complete category controls, generic plugin adapters and Revit parity remain open | native-dimensions.md; crates/os-ui/src/plan_workspace/section_dimension_tests.rs; native-sections.md; native-hosted-openings.md; crates/os-ui/src/plan_workspace/section_tests.rs; crates/os-ui/src/plan_workspace/section_editor.rs; crates/os-ui/src/plan/section_fills.rs; crates/os-ui/src/plan/opening_sections.rs; crates/os-ui/src/plan/opening_section_fill_tests.rs; crates/os-ui/tests/sections.rs; crates/os-ui/tests/section_projection.rs; crates/os-geometry/src/section_projection.rs; crates/os-geometry/src/openings_section_tests.rs; crates/os-render/tests/section_fills.rs; crates/os-storage/tests/section_v2.rs |
| V01.10 | Wall sections | D/E1 | not started | Not implemented | — |
| V01.11 | Enlarged plans | D/E1 | partial | Native rectangular floor-plan callouts; independent crop/scale and live references, with view-owned detail lines and plain text notes | [Callouts](native-callouts.md); [Detail drafting](native-detail-drafting.md) |
| V01.12 | Detail views | D/E1 | partial | Native rectangular section details with independent station/elevation crop and view-owned detail lines/plain text notes; no general detail/dependent-view workflow | [Section callouts](native-section-callouts.md); [Detail drafting](native-detail-drafting.md) |
| V01.13 | Independent drafting views | D/E1 | partial | Annotation-only Drafting kind; no level/model projection; own crop/scale, create/select/settings/delete guards, lines/notes, sheet/PDF and ordered issues. Model/document/storage/output and real-egui evidence at both DPI profiles. No reusable details, fills/masks, duplication or native/print QA. | [Drafting views](native-drafting-views.md) |
| V01.14 | Cut/top/bottom/depth ranges | D/E1 | partial | Persisted range with numeric draft UI, checked native prism policy and level conversion; other categories remain | plan-settings-form.md; os-geometry/tests/plan.rs; os-ui/tests/plan.rs |
| V01.15 | Local plan regions | D/E1 | not started | Not implemented | — |
| V01.16 | Upward/downward underlays | D/E1 | partial | Saved base and upper datums, unbounded top, look down and look up, phase, category visibility and rotated crop. Gray lines appear on plans and sheets without taking picks or snaps. Align opening separately uses a temporary selectable floor. Configurable halftones, linked-model projection, hidden-line checks and native-window evidence remain open. | [Saved plan underlays](native-plan-underlays.md), [Align across floors](native-hosted-openings.md#align-across-floors), plan_underlay_tests.rs, opening_align_level_tests.rs |
| V01.17 | Far clipping | D/E1 | partial | Section v2 stores viewer-side finite far depth with CutOnly/CutAndProjection and bounded native projection; Facade stores ordered finite near/far depth; both occluders and original candidate edges respect the volume without synthetic cut edges. Disposable settings preview and one Apply; no general perspective/other-view clipping claim | native-sections.md; crates/os-ui/tests/section_projection.rs; native-elevations.md; crates/os-model/tests/facades.rs; crates/os-geometry/src/facade/tests.rs; crates/os-ui/src/plan_workspace/facades/tests.rs |
| V01.18 | Model crop boundaries | D/E1 | partial | Numeric and graphical rectangular crop editing; eight edge/corner handles, boundary-only preview, single view update, clipping/picking regeneration, undo/redo and save/reopen tested. Non-rectangular crops and native-window/print qualification remain | plan-settings-form.md; os-ui/src/plan_workspace/crop_tests.rs; os-geometry/tests/plan.rs; os-render/tests/plan.rs |
| V01.19 | Annotation crop boundaries | D/E1 | partial | Optional floor-plan boundary containing model crop; staged controls and eight handles, atomic validation/history, rotated/enlarged targets, source eligibility, annotation clipping and shared native/sheet/PDF vectors. Both DPI profiles tested; no native visual/physical-print acceptance or other view-kind expansion. | native-annotation-crops.md; crates/os-model/tests/annotation_crop.rs; crates/os-storage/tests/annotation_crop.rs; crates/os-render/tests/annotation_crop.rs; crates/os-ui/src/plan_workspace/crop_tests.rs |
| V01.20 | Rotated crops | D/E1 | partial | Graphical crop handles operate in rotated view-plane coordinates; all eight handles and hit-radius behavior tested at 1280×800/1.0 and 1000×650/1.5. General orientations and native-window/print qualification remain | plan-settings-form.md; os-ui/src/plan_workspace/crop_tests.rs; os-geometry/tests/plan.rs; os-ui/tests/plan.rs |
| V01.21 | Scope boxes | D/E1 | not started | Not implemented | — |
| V01.22 | Project/true north | D/E1 | not started | Not implemented | — |
| V01.23 | Explicit view orientation | D/E1 | partial | Section v2 persists baseline/viewer side with settings review/Apply; Horizontal XY origin/yaw settings plus persistent Facade world origin/unit axis/viewer side authored by plan baseline; host movement/reversal does not rotate the view. Arbitrary tilted view orientations remain | native-sections.md; crates/os-ui/src/plan_workspace/section_tests.rs; plan-settings-form.md; native-elevations.md; os-ui/src/plan_settings.rs; crates/os-geometry/src/facade/tests.rs; crates/os-ui/src/plan_workspace/facades/tests.rs |
| V01.24 | Independent duplication | D/E1 | partial | Authored FloorPlan settings/header/graphics-binding copy, including enlarged targets; unique names, stale guards, one-step history, independent edits, save/reopen, guarded deletion and both egui DPI profiles. Other view kinds and native-window/print qualification remain. | [Plan duplication](native-plan-duplication.md) |
| V01.25 | Duplication with detailing | D/E1 | partial | Ownership-based copy of all five dimension layouts, opening/room tags, lines, notes and outgoing plan callouts, including hidden/off-crop annotations. Fresh IDs/header relationship remapping, reference-only callout conversion, atomic orphan/limit/extension rejection, canvas/sheet/PDF evidence. Extension payload cloning and other view kinds remain unsupported. | [Plan duplication](native-plan-duplication.md) |
| V01.26 | Dependent view overrides | D/E1 | not started | Not implemented | — |
| V01.27 | Matchlines | D/E1 | not started | Not implemented | — |
| V01.28 | Callouts and reference-only callouts | D/E1 | partial | Rectangular native plan and section markers, reference-only targets, live sheet/detail labels; no elevation/external/dependent-view callouts | [Plan](native-callouts.md), [Section](native-section-callouts.md) |
| V01.29 | Placed-detail references | D/E1 | not started | Not implemented | — |
| V01.30 | Search/filter project browser | D/E1 | partial | Ctrl+F, multiword search, category filters, opening marks and types, sheet placements, keyboard selection and live revision updates. Linked contents and complete parameter indexing remain open | [Project Browser](native-project-browser.md), os-ui desktop_tests::navigation_tests |
| V01.31 | View naming and organization | D/E1 | partial | Generated names and transactional rename. Level, type, sheet, phase, scale and nested folder groups, secondary grouping, reverse name order and unplaced drawings in saved workspaces. Arbitrary parameter rules remain open | plan-settings-form.md, [Project Browser](native-project-browser.md) |
| V01.32 | View tabs | D/E1 | automated-tested | Session tabs for native views and sheets, overflow, keyboard cycling, closing and reopening, camera retention, draft protection and project reset. Schedules keep a separate window | [View tabs](native-project-browser.md#working-with-several-views), os-ui desktop_tests::navigation_tests |
| V01.33 | Split linked 2D/3D | D/E1 | partial | Linked edits and undo, independent right-pane filters, opening inspection and host context. Adjustable selection boxes and a floor cutaway linked to crop, depth and cut height. Saved workspaces restore the visible camera | [Floor cutaway](native-selection-box.md), [Inspect in 3D](native-3d-visibility.md), [partition drag](native-wall-edits.md#foyer-partition-in-split-view), os-ui desktop_tests::named_plan_split_selects_the_same_wall_and_preserves_navigation_history |
| V01.34 | Saved navigation | D/E1 | partial | Named tab sets, active view, per-drawing cameras, split mode and visible 3D camera persist in a checked project companion file. Each open view can retain its fixed box or linked floor cutaway. Hide and isolate rules remain session-only | [Saved workspaces](native-project-browser.md#save-and-restore-a-workspace), os-ui saved_workspace tests |
| V01.35 | Shared cross-view selection | D/E1 | partial | Native plan and browser selections, Ctrl-click multi-selection of local 3D surfaces, picks on plan-hidden inserts. Plan-only rooms, links and extension providers remain limited | [3D picks](native-3d-visibility.md#working-in-the-3d-pane), native-plan-workspace.md, native-rooms.md, os-ui desktop_tests::visibility_tests |
| V01.36 | Navigation from markers/annotations/schedules/sheets | D/E1 | partial | Linked Plan/Section sources, sheet placement search, mark and tag destinations, room and opening schedule navigation, hidden insert review. Broader reference navigation remains | [From a mark to a drawing](native-project-browser.md#from-a-mark-to-a-drawing), native-sheet-preview.md, os-ui/src/plan_workspace/sheet_tests/combined.rs |
| V02.01 | Category/subcategory styles | E1 | partial | Bounded native category cut/projected strokes and source/material attribution exist; a complete editable category/subcategory standard remains open | crates/os-render/src/plan.rs; native-sections.md |
| V02.02 | Per-element overrides | E1 | partial | Schema 82/API 62 persists view-specific complete cut/projected strokes for native FloorPlan walls, door/window symbols, and slab boundaries. Element strokes override phase and category/template graphics; hidden/cropped assignments persist and only eligible rendered roles are emitted through the shared plan/sheet/PDF drawing. General parameter-level partial overrides, annotations, sections/RCP, and other categories remain | native-plan-element-overrides.md; crates/os-model/src/plan_element_graphics.rs; crates/os-document/tests/views.rs; crates/os-ui/src/plan.rs; crates/os-ui/src/plan_settings/element_overrides.rs |
| V02.03 | Rule-based overrides | E1 | partial | Ordered live AND predicates for native FloorPlan walls, doors, windows and slabs; resolved names/dimensions/phase, per-role priority, separate revision-bound settings editor, atomic history, strict schema-83/API-63 migration, independent duplication/callouts and shared canvas/sheet/PDF strokes. Other categories/views, OR/nesting, arbitrary parameters, material predicates, fills/visibility effects and reusable rule libraries remain | native-plan-graphics-rules.md; crates/os-model/tests/plan_graphics_rules.rs; crates/os-storage/tests/plan_graphics_rules.rs; crates/os-document/tests/plan_graphics_rules.rs; crates/os-ui/src/plan_settings/rule_tests.rs; crates/os-ui/src/desktop_tests/plan_rule_graphics_tests.rs |
| V02.04 | Material cut/surface patterns | E1 | partial | Project-owned parallel model-scale material cut hatches render on native vertical Section cut fills; surface hatches, multiple/crossing families, paper-scale patterns and full standards remain open | native-material-patterns.md; crates/os-model/tests/material_patterns.rs; crates/os-render/tests/section_hatches.rs; crates/os-ui/src/material_graphics.rs |
| V02.05 | Scale-aware line weights | E1 | partial | Shared bounded paper-space weights feed canvas and sheet/PDF; full annotation sizing and physical-print qualification remain open | crates/os-render/src/plan.rs; crates/os-render/src/sheet.rs; crates/os-render/tests/section_fills.rs |
| V02.06 | Line styles and dash patterns | E1 | partial | Bounded paper-space weights and dashed/solid strokes exist; general editable line-style libraries remain open | crates/os-render/src/plan.rs; crates/os-render/src/sheet.rs |
| V02.07 | Hidden/overhead lines | E1 | partial | Native range-aware overhead fragments and above-cut door/window symbols render as dashed outlines in canvas and sheet/PDF, with outline picking and no overhead fills or semantic snaps. Occlusion-based hidden-line removal remains open | docs/native-plan-overhead-lines.md; crates/os-geometry/src/plan.rs; crates/os-geometry/src/walls/profiles.rs; crates/os-render/src/plan.rs; crates/os-render/src/sheet.rs; crates/os-render/tests/plan_graphics.rs; crates/os-ui/tests/openings.rs |
| V02.08 | Join graphics | E1 | partial | Explicit native Butt/Corner/Tee plan contacts suppress shared outline intervals only when role, resolved surface color and stroke match; deterministic owner strokes remain at discontinuities. Phase/crop aware; canvas, sheet/PDF share outline vectors. Revit-style per-join/view cleanup controls, layer priority/wrapping and profile-specific joins remain open | native-plan-join-graphics.md; crates/os-render/src/plan/wall_joins.rs; crates/os-render/tests/plan_join_graphics.rs; crates/os-ui/tests/plan_join_graphics.rs |
| V02.09 | Halftone | E1 | not started | Not implemented | — |
| V02.10 | Transparency | E1 | not started | Not implemented | — |
| V02.11 | Color/monochrome output | E1 | not started | Not implemented | — |
| V02.12 | Coarse/medium/fine representation | E1 | not started | Not implemented | — |
| V02.13 | Model-scale hatch patterns | E1 | partial | Section material cut hatches use bounded model-metre spacing, stable projected world origin and shared canvas/sheet/PDF vectors; other views/categories and pattern families remain open | native-material-patterns.md; crates/os-render/tests/section_hatches.rs |
| V02.14 | Paper-scale hatch patterns | E1 | not started | Not implemented | — |
| V02.15 | Pattern origin/rotation/spacing | E1 | partial | One parallel family has section-plane angle, model spacing and projected world XYZ phase; independent view rotations, multiple families, paper-scale and surface-pattern rules remain open | native-material-patterns.md; crates/os-render/tests/section_hatches.rs |
| V02.16 | Compound-layer cuts | E1 | partial | Native compound wall-layer and supported hosted-opening cuts preserve material boundaries and clip hatches per visible material region; full category coverage and hatch standards remain open | crates/os-ui/src/plan.rs; crates/os-ui/src/plan/section_fills.rs; crates/os-render/tests/section_hatches.rs; native-sections.md |
| V02.17 | Masking and draw order | E1 | partial | Section cut fills mask projected background strokes while preserving holes; hatch intervals follow section material compositing and crop, with canvas/sheet/PDF sharing the same vectors. General annotation masks and draw-order editing remain open | crates/os-geometry/src/section_projection.rs; crates/os-render/tests/section_fills.rs; crates/os-render/tests/section_hatches.rs |
| V02.18 | Linked view templates | E1 | partial | Persisted floor-plan graphics templates for walls, doors, windows, and slabs; create/edit/link/unlink, atomic Apply, deletion guard, linked-view invalidation, schema-27→28 migration, and resolved cut/projected color/weight/dash strokes in native plan canvas, sheet preview, and vector PDF. Apply-once, batch assignment, transfer standards, element/filter overrides, section graphics, and native/physical-print qualification remain | native-plan-graphics-templates.md; crates/os-model/src/plan_graphics.rs; crates/os-ui/src/plan_settings/graphics.rs; crates/os-storage/tests/plan_graphics.rs; crates/os-render/tests/plan_graphics.rs; crates/os-ui/src/plan_workspace/graphics_tests.rs; crates/os-ui/src/plan_settings.rs |
| V02.19 | Apply-once templates | E1 | not started | Not implemented | — |
| V02.20 | Batch template assignment | E1 | not started | Not implemented | — |
| V02.21 | Transfer of standards | E1 | not started | Not implemented | — |
| V02.22 | Override precedence | E1 | partial | Linked template styles take precedence over retained local view styles, that resolved result reaches native plan and sheet/PDF strokes, and unlink restores local styles. Per-element, filter/rule, and broader view override precedence remain unimplemented | native-plan-graphics-templates.md; crates/os-model/src/plan_graphics.rs; crates/os-ui/src/plan_settings.rs; crates/os-render/tests/plan_graphics.rs |
| V02.23 | Temporary hide/isolate | E1 | partial | Independent rules and shortcuts in floor and ceiling plans, split model panes and named 3D views. Vertical drawing controls remain open | [Plan controls](native-temporary-visibility.md#controls), [3D controls](native-3d-visibility.md#working-in-the-3d-pane) |
| V02.24 | Persistent hide | E1 | partial | Saved floor-plan door and window exclusions, lifecycle and duplication. Apply supported temporary hides in one edit | [Saved hides](native-hidden-openings.md), [Apply](native-temporary-visibility.md#saving-a-change) |
| V02.25 | Reveal-hidden diagnostics | E1 | partial | Floor-plan opening symbols with hover, pick, explanation and staged restore. Other categories remain open | [Reveal](native-temporary-visibility.md#reveal-hidden-openings-on-the-plan) |
| V02.26 | Invisibility explanation | E1 | partial | Missing floor-level doors and windows by mark, name or ID. Temporary rules, individual hides, category, phase, range and crop. Inspect an available insert and its host in 3D | [Why hidden?](native-temporary-visibility.md#finding-a-missing-opening), [3D review](native-3d-visibility.md) |
| V02.27 | Issue-safe temporary states | E1 | partial | Saved plan graphics on paper. Reject temporary drawings as sheet and underlay sources. Preview and issue byte checks | [Evidence](native-temporary-visibility.md#evidence-and-limits) |
| M01.01 | Straight rectangular walls | E1 | automated-tested | Numeric straight-wall authoring, rectangular prism only; no plan graphics | os-model WallParams; plugins/walls; os-ui/tests/vertical_slice.rs; baseline tests |
| M01.02 | Layered walls | E1 | partial | Straight native walls support reusable ordered compound types, stable layer IDs, per-wall assignment/flip, layer-aware geometry, openings, plan/section identity, quantities, history, and schema-21→22 migration. Circular paths derive bounded annular layer geometry with analytic quantities and per-layer hosted openings; Match Wall Type stages the same project assignment on straight and circular walls in plan, preserving target flips and hosted openings. Both DPI profiles cover the candidate outlines, radius rejection and one-step undo. Select all instances matches the exact wall type in the active visible plan or entire project. Properties assigns a project type to a selected wall batch, including compatible joined sets, with one-step undo. Batch Layer order can flip each typed wall or set a common orientation without changing types, with two-DPI mesh and history evidence. Curved joins and production visual qualification remain open | native-wall-types.md; crates/os-ui/tests/wall_types.rs; crates/os-ui/src/desktop_tests/wall_type_tests.rs; crates/os-storage/tests/wall_types.rs; crates/os-geometry/tests/wall_arcs.rs; crates/os-ui/src/plan_workspace/split_tests.rs; crates/os-ui/src/plan_workspace/opening_instance_selection_tests.rs |
| M01.03 | Curved walls | E1 | partial | Analytic circular-arc paths with three-click authoring, exact station/tangent/projection, bounded annular mesh/plan footprints, analytic per-layer quantities, and radial hosted door/window apertures/components; schema-53→54 migration, save/reopen, plan snapping/picking, section/sheet/PDF and two-DPI egui preview/commit/cancel/history/arc-opening placement are tested. Native pivot rotation and reflection preserve circular geometry, hosted opening stations and arc-length dimensions. A circular axis or face can also drive a door or window on another straight or circular wall through a unique finite crossing. Bounded chord-based room enclosures retain logical curve IDs. Curved joins, exact curved room geometry and wall-face/angular dimensions, installed generic API-2 authoring, IFC/rectangular-Solid export and visual/production qualification remain unsupported | native-wall-types.md; native-hosted-openings.md; crates/os-model/tests/wall_arcs.rs; crates/os-geometry/tests/wall_arcs.rs; crates/os-storage/tests/wall_arcs.rs; crates/os-ui/src/plan_workspace/arc_tests.rs; crates/os-ui/src/plan_workspace/arc_opening_tests.rs; crates/os-ui/tests/wall_arcs.rs |
| M01.04 | Wall joins | E1 | partial | Explicit Butt/Corner/Tee joins for straight walls with equal level/base/height/thickness; compound layers remain separate material cells at the contact, with no layer-priority/wrapping termination solver. Schema-20→21 migration, graph validation, shared mesh/plan/section derivation, openings/quantities, persistence, history and provider/API compatibility evidence. Native diamond-grip drag freezes the reachable graph and solves endpoint displacements atomically with deterministic minimum motion. Two-DPI headless egui evidence covers isolated regressions, Butt chains with resized-start opening compensation and hosted Tee stations, Corner/Tee propagation, a four-Corner loop, a Tee path reconnecting to its host, reversed directions/owners, exact contacts, preview/identity/history, invalid loop rejection, cancellation, visibility and pan precedence. Snap acquisition excludes all graph walls and filters legal axis candidates before ranking; checked identity and inconsistent-equation tests pass. Properties selects the full stored join graph from one or more walls, including phase-hidden members, without changing history. Dense interactive solving is capped at 64 walls per connected component; performance at the cap and native visual qualification remain unqualified. Missing-provider guard is covered; installed-provider no-job test remains opt-in and unrun without its guest fixture. Installed-provider junction edits, arbitrary-angle/layer termination/curved junctions and joined IFC remain open | native-wall-joins.md; native-wall-types.md; crates/os-ui/src/plan_workspace/junction_tests.rs; crates/os-ui/src/plan_workspace/opening_instance_selection_tests.rs; crates/os-ui/tests/wall_joins.rs; crates/os-ui/tests/perpendicular_joins.rs; crates/os-ui/tests/wall_types.rs; crates/os-ui/src/desktop_tests/wall_join_tests.rs; crates/os-storage/tests/wall_joins.rs; crates/os-plugin-host/tests/wasm_transport.rs; plugins/walls/src/lib.rs |
| M01.05 | Curtain systems | E1 | partial | Persisted straight level-owned assembly/grid/panel/mullion topology with stable component UUIDs, atomic identity/customization validation, schema-58→59 migration and populated save/reopen. Separate material-aware rectangular panel/mullion solids generate the selected assembly's 3D scene on open/edit/type/material/level changes and history. Native building sections cut components independently and preserve material boundaries. Native two-click snapped plan placement uses preview-only draft state, preflights geometry, creates missing default types and the assembly in one transaction, selects the assembly, and derives crop/range-aware component outlines with native plan picking. Selected-assembly properties, vertical/horizontal numeric grid editing, panel/mullion type creation and per-component/default assignment, and explicit reset for customized removed bays are staged and preflighted before one undoable commit. Two-DPI egui tests cover staged non-mutation, grid identity, invalid/stale cancellation, save/reopen, undo/redo, plan selection, and split-scene regeneration. Direct grid/component grips, box selection, quantities UI, sheet/PDF qualification, operable panels, wall cuts, joins/curves, and IFC remain unsupported | native-curtain-systems.md; crates/os-model/tests/curtain_systems.rs; crates/os-geometry/tests/curtain_systems.rs; crates/os-document/tests/curtain_systems.rs; crates/os-storage/tests/curtain_systems.rs; crates/os-ui/src/plan/curtain_section_tests.rs; crates/os-ui/src/plan_workspace/curtain_tests.rs; crates/os-ui/tests/curtain_systems.rs |
| M01.06 | Floors/slabs | E1 | partial | Native horizontal concave slabs with metre thickness/offset, preview-only boundary and inner-opening loop sketch/vertex edits, and a staged name/level/material/thickness/top-offset editor with crop-aware availability, cached draft validation, isolated scene preflight on Apply, one-step UpdateFloor, identity/boundary/hole preservation, save/reopen and both-DPI undo/redo/cancel/stale/invalid/popup-dismiss coverage. Net area, hole-aware plan fill/pick, closed regenerated 3D mesh, sections, sheet/vector-PDF output and schema-35→36 migration are covered. Bounded IFC4 preserves horizontal slab geometry, material and lifecycle; slopes, assemblies, joins, parametric constraints and floor-specific visibility controls remain | native-floor-slabs.md; crates/os-ui/src/plan_workspace/floor_properties_tests.rs; crates/os-ui/src/plan_workspace/floor_tests.rs; crates/os-document/src/tests/floors.rs; crates/os-storage/src/tests/floors.rs; crates/os-render/tests/plan.rs; crates/os-geometry/src/floor_holes.rs; crates/os-ifc/tests/exchange.rs; crates/os-ifc/tests/validate_hosted.py |
| M01.07 | Roofs | E1 | partial | Native editable single-plane roofs with sketched outer/opening loops, snap-aware preview, numeric slope/dimension properties, atomic edit/history, closed sloped mesh, plan/section/sheet/PDF derivation, schema-37→38 migration and fail-closed IFC; no hips/valleys/multiple planes, layers/joins/hosted skylights, roof schedules/quantities, dedicated roof-plan view, or production visual/print qualification | native-roofs.md; crates/os-model/src/roofs.rs; crates/os-geometry/src/roofs.rs; crates/os-document/src/lib.rs; crates/os-ui/src/plan_workspace/roofs.rs; crates/os-ui/src/plan_workspace/roof_tests.rs; crates/os-storage/src/tests/roofs.rs; crates/os-ifc/tests/exchange.rs |
| M01.08 | Ceilings | E1 | partial | Level-relative horizontal ceiling shells with openings/material, transient snap-aware plan sketch and numeric edit, one-step history, scene/section/RCP/sheet derivation, schema-38→39 ceiling addition and schema-39→40 room-source migrations. Room-created ceilings resolve target-phase topology in RCP plans; section/global-3D remain unphased. Unresolved sources are omitted without blocking room/wall edits; active-plan detachment freezes the phase-resolved outline when possible, otherwise the retained outline. Edited openings validate against the plan target. Preview/apply acceptance covers 1280×800/100% and 1000×650/150%. Slopes/assemblies, grids/fixtures, quantities/schedules, IFC and production visual/print qualification remain open | native-ceilings.md; crates/os-model/src/ceilings.rs; crates/os-geometry/src/ceilings.rs; crates/os-geometry/tests/room_phase_enclosures.rs; crates/os-document/src/tests/ceilings.rs; crates/os-ui/src/plan/phase_tests.rs; crates/os-ui/src/plan_workspace/ceiling_tests.rs; crates/os-storage/src/tests/ceilings.rs; crates/os-ifc/tests/exchange.rs |
| M01.09 | Hosted openings | E1 | automated-tested | Checked openings on straight and circular-arc native walls, including typed compound layers and straight wall members with butt/corner/tee trims; arc apertures remove radial material per layer with analytic quantities and bounded plan/section geometry. Bounded IFC4 supports full-depth rectangular and simple polygon cuts on supported straight hosts. Editable component and cut profiles and supported door/window poses round-trip. Extension-element hosts, IFC curves and multi-ring profiles, and joined IFC remain outside this exchange | native-hosted-openings.md; ifc-roadmap.md; crates/os-ifc/tests/exchange.rs; crates/os-ifc/tests/validate_hosted.py; native-wall-joins.md; native-wall-types.md; crates/os-ui/tests/openings.rs; crates/os-ui/tests/wall_arcs.rs; crates/os-ui/tests/wall_joins.rs; crates/os-ui/tests/wall_types.rs; crates/os-geometry/tests/wall_arcs.rs |
| M01.10 | Doors/windows | E1 | partial | A jamb or center can follow another opening, a building grid, or the centerline or either outer face of a straight or circular wall. A shared grid or another level's wall or opening can drive openings on several levels in one building. Equal spacing links 2–256 same-wall doors and windows with optional opening anchors. Keep centered optionally maintains equal end gaps through wall and width edits, including symmetric jamb grips. Place or copy by wall midpoint or between two host references with preview clearances on straight and circular walls. See native-hosted-openings.md and placement_snap_tests.rs. The batch instance editor can close compatible door leaves or operable window sashes, or restore default poses, with plan preview and one undo step. Direct plan pose handles cover eligible Single/Paired doors and operable windows. Paired doors expose an Active leaf / Inactive leaf selector with captured identity, clear production leaf geometry, isolated previews, guarded release, independent angle preservation, exact no-op representation, Shift and one-step history; see [scope](native-hosted-openings.md#direct-plan-pose-handles-schema-80--api-61-unchanged).  Typed hosted doors/windows with editable profiles/frames, hinge/swing and pane alignment; repeatable placement, center move, anchored jamb resize, Rehost, one-time or locked jamb and center alignment on straight and circular-arc hosts, overrides, schedules and regeneration. Pending placement/copy adds preview-only hinge/swing/pane/lite flips and opt-in exact width in metres. Exact jamb clearance from either host end combines with exact width for click placement and copy, including circular walls. Lock clearance can retain that distance through later edits, committed with the placement in one undo step. Drawn-width mode keeps pointer placement; reset preserves the base type/copy width representation, including nullable pins. Click, drawn-width, repeat and signed-arc commits preserve source/type and one-step history. Native circular-arc hosts use radial panels/frames/lites, rigid tangent-frame door leaves, analytic dimensions and bounded two-DPI placement-preview/commit coverage without schema changes. Schema 30→31 adds associative tags; schema 40→41 adds four persisted live-data label presets (`Full`, instance, type+dimensions, dimensions only), defaults old tags to `Full`, and rejects ambiguity atomically. Tag identity/orphans, derived leaders, crop/clipping, plan/sheet/vector-PDF, label preset UI and one-step history/move preservation are covered. Schema 31→32 adds panel/pane and frame materials; schema 34/API 15 adds shared editable RGB with migration and rendering evidence. Single-type `.osot` v8 exchange (with strict legacy upgrades) and a searchable non-recursive local package folder support reuse. Schema 49→50 adds optional fixed side-lite/two-bay doors and windows with leaf-bay hinge/swing, lite material, production preview, plan divider, atomic shared-type regeneration, frozen migration and package compatibility tests. Office/cloud libraries, arbitrary templates/nested families, general IFC family interoperability, textures/transparency/PBR, and native visual/physical-print qualification remain open. Temporary editable Start/End spacing uses visible neighbor jambs or host endpoints and changes only instance offset in one undo step; exact/no-op/invalid/stale/precedence behavior has headless egui coverage at both display profiles. Schema 47→48 adds phase-aware saved opening schedules with legacy-unphased migration; schedules require both opening and host to pass their target filter. Schema 48→49 adds per-view Door/Window symbol visibility while retaining hosted wall cutouts. The Change opening type dialog can sample a visible typed door or window on the plan and preview its project type on the original target selection before Apply. Existing same-kind project types can be assigned to 1–256 selected visible openings with disposable aperture/symbol previews, whole-batch geometry validation and one atomic undo step; typed overrides survive and legacy dimensions are pinned. Duplicate type names are distinguished by stable UUID. Family v8 additive solids preserve host apertures and schedule dimensions, preflight every affected instance and regenerate through plan/3D/section/elevation/facade and linked sheet/PDF; supported attachments are opening-fixed, the primary panel of single rectangular doors / Fixed windows, or explicit MovingSash on rectangular Casement / Sliding Start sashes, on straight hosts. The End sash remains stationary; ActiveLeaf/InactiveLeaf attachments support paired doors on straight hosts; curved-host attachments remain excluded. General constrained/nested family authoring remains partial. | crates/os-ui/src/plan_workspace/opening_pose_tests.rs; crates/os-ui/src/plan_workspace/opening_batch_edit_tests.rs; crates/os-ui/src/moving_sash_accessory_tests.rs; crates/os-geometry/tests/moving_sash_accessories.rs; crates/os-storage/tests/moving_sash_accessories.rs; crates/os-ui/src/opening_extrusion_tests.rs; crates/os-document/tests/opening_extrusions.rs; crates/os-ui/src/plan_workspace/placement_orientation_tests.rs; crates/os-ui/src/plan_workspace/placement_width_tests.rs; crates/os-ui/src/plan_workspace/opening_type_assignment_tests.rs; crates/os-ui/src/plan_workspace/opening_spacing_tests.rs; native-material-colors.md; native-opening-materials.md; native-opening-tags.md; native-opening-type-packages.md; crates/os-ui/src/desktop_tests/opening_tag_tests.rs; crates/os-ui/src/desktop_tests/opening_type_library_tests.rs; crates/os-render/src/plan/opening_tags.rs; crates/os-render/src/sheet.rs; crates/os-ui/src/opening_profile_tests.rs; crates/os-ui/src/desktop_tests/opening_family_tests.rs; crates/os-geometry/src/openings.rs; crates/os-document/src/tests/openings.rs; crates/os-storage/src/tests/opening_materials.rs; native-hosted-openings.md; native-phases.md; ifc-roadmap.md; crates/os-ui/tests/openings.rs; crates/os-ui/src/plan_workspace/opening_tests.rs; crates/os-ui/src/plan_workspace/opening_align_tests.rs; crates/os-storage/src/tests/openings.rs; crates/os-storage/tests/two_bay_families.rs; crates/os-storage/tests/opening_type_package.rs; crates/os-ifc/tests/exchange.rs; crates/os-ifc/tests/validate_hosted.py |
| M01.11 | Stairs | E1 | partial | Native straight flights between same-building levels with preview-only repeatable two-click placement, snapping, Properties edit/delete and one-step undo/redo; generated bounded closed 3D mesh, plan tread/arrow graphics, section contours, sheet/vector-PDF projection, save/reopen and bounded straight-flight IFC4 exchange, including levels, solid, material and lifecycle. Landings/turns, slab joins/openings, quantities, code checks and native visual/print qualification remain unsupported | native-stairs.md; crates/os-model/src/stairs.rs; crates/os-geometry/src/stairs.rs; crates/os-document/src/tests/stairs.rs; crates/os-render/src/plan/stairs.rs; crates/os-ui/src/plan_workspace/stair_tests.rs; crates/os-storage/src/tests/stairs.rs; crates/os-ifc/tests/exchange.rs |
| M01.12 | Ramps | E1 | partial | Native same-building straight-run slabs with level-derived rise, two-click snapped plan placement, preview-only uphill-arrow/footprint, staged properties, closed 3D mesh, crop/range-aware plan projection, picking, boundary snapping, section contours, sheet/vector-PDF output, save/reopen, one-step history and bounded straight-flight IFC4 exchange. Landings/turns, rails/curbs, assemblies, quantities/schedules, and code checks remain unsupported | native-ramps.md; crates/os-model/src/ramps.rs; crates/os-geometry/src/ramps.rs; crates/os-document/src/tests/ramps.rs; crates/os-render/src/plan/ramps.rs; crates/os-ui/src/plan_workspace/ramps.rs; crates/os-ui/src/plan_workspace/ramp_tests.rs; crates/os-storage/src/tests/ramps.rs; crates/os-ifc/tests/exchange.rs |
| M01.13 | Railings | E1 | partial | Straight stair-hosted left/right railings with one shared rectangular top-rail/post type, bounded post count and generated-coordinate validation, stable host/type identities, staged type/instance edits, atomic stair deletion, checked independent member meshes, crop/range/phase-aware plan marks and picking, material-aware section contours, sheet/PDF output, save/reopen, undo/redo and bounded IFC4 round-trip with typed guardrails, editable stair attachment, member geometry, material and phase support. Exact cuts through a member triangulation edge remain ambiguous. Free-standing/slab-hosted rails, landings/turns, extensions, infill, custom profiles, schedules, code checks and production visual/print qualification remain unsupported | native-stairs.md; crates/os-model/src/railings.rs; crates/os-geometry/src/railings.rs; crates/os-document/src/tests/railings.rs; crates/os-ui/src/plan.rs; crates/os-ui/src/plan/railing_drawing_tests.rs; crates/os-ui/src/plan_workspace/railings.rs; crates/os-ui/src/plan_workspace/railing_tests.rs; crates/os-storage/src/tests/stairs.rs; crates/os-ifc/tests/exchange.rs; crates/os-ifc/tests/validate_hosted.py |
| M01.14 | Architectural columns | E1 | partial | First-class vertical rectangular columns with stable native identity, level/base offset, dimensions and optional material; snapped plan placement and two-point move previews; cut/projected plan footprint and pick; generated 3D prism; numeric Properties edit/delete; one-step move/undo/redo; rotated large-coordinate, crop, stale/cancel, split 2D/3D and save/reopen coverage. Bounded IFC4 preserves column prisms, materials and lifecycle assignments. Circular/slanted columns, reusable types, copy/array, collision solving, wall/slab joins, section graphics, schedules and visual/production qualification remain | native-columns.md; crates/os-model/src/columns.rs; crates/os-geometry/src/columns.rs; crates/os-document/src/tests/columns.rs; crates/os-render/tests/columns.rs; crates/os-storage/src/tests/columns.rs; crates/os-ui/src/plan_workspace/column_tests.rs; crates/os-ifc/tests/exchange.rs |
| M01.15 | Furniture/casework/fixtures | E1 | partial | Native typed rectangular casework supports snapped plan placement, transient preview, selected shared-type/instance editing, plan selection, 3D regeneration, one-transaction placement, undo/redo, save/reopen, and schema-61→62 migration. The type is a simple solid envelope only; furniture/fixtures, cabinet doors/drawers/interiors, detailed families, section graphics, quantities, generic move/copy/mirror, and IFC remain unsupported | native-casework.md; crates/os-model/src/casework.rs; crates/os-geometry/src/casework.rs; crates/os-document/src/tests/casework.rs; crates/os-render/tests/casework.rs; crates/os-storage/src/tests/casework.rs; crates/os-ui/src/plan_workspace/casework_tests.rs; crates/os-ifc/tests/exchange.rs |
| M01.16 | Site coordinates | E1 | not started | Not implemented | — |
| M01.17 | Terrain/survey references | E1 | not started | Not implemented | — |
| M01.18 | Type/instance parameters | E1 | partial | Opening types share kind/dimensions, normalized component profile, extrusion depth, frame dimensions, optional Start/End side-lite width fraction and physical mullion width, plus nullable panel/pane, frame and optional lite materials; instances retain name/host/offset/hinge/swing and can independently inherit/pin/reset sill, width and height. Shared type changes preflight all instances, preserve instance pins, regenerate in one undoable transaction and retain stable material IDs; bounded Length/Scalar formulas drive type dimensions and authored extrusion properties; general nested families remain. Temporary plan spacing edits preserve all type/instance fields except offset, re-resolve effective width/reference at commit, and add no persisted constraint. Exact placement width remains transient until commit, pins only the placed typed instance, and Copy/reset preserve the source's original nullable width representation. Existing-type reassignment supports 1–256 same-kind instances in one floor plan; inherited values follow the destination while pins, host, offset, identity and metadata survive. Legacy width/height/window sill become overrides. Candidate/commit preflight covers the full batch, with no-op and stale-context protection. The instance-only editor supports 1–256 same-kind openings: common/Mixed effective values and value sources; Keep/Set and typed-only Inherit for width/height/window sill; independent absolute door hinge/swing. Multi-selection summaries open it from Properties; a single opening uses the Architecture command. Mixed types and typed/legacy groups preserve unchosen fields and definitions. One invalid member rejects all; preview is disposable, apply is changed-only and undoable. | crates/os-ui/src/plan_workspace/opening_batch_edit_tests.rs; crates/os-ui/src/plan_workspace/placement_width_tests.rs; crates/os-ui/src/plan_workspace/opening_type_assignment_tests.rs; crates/os-ui/src/plan_workspace/opening_spacing_tests.rs; native-opening-materials.md; native-hosted-openings.md; crates/os-document/src/tests/openings.rs; crates/os-ui/src/opening_type_tools.rs; crates/os-ui/src/opening_profile_tests.rs; crates/os-ui/src/opening_sill_tests.rs; crates/os-storage/tests/opening_materials.rs; crates/os-storage/tests/window_sills.rs |
| M01.19 | Level relationships | E1 | partial | An opening can follow a reference on another level through a change to either host. One undo restores both floors. Native walls and hosted openings can be aligned-copied between existing same-building floor-plan levels with remapped identities and preserved types/lifecycle/clearance locks. Active-plan opening tags and dimensions with all witnesses selected are copied and rebound to the new opening and wall IDs. An optional enclosed-room copy preserves room properties and remaps accepted wall boundaries and active-plan room tags. Linked ceilings can be copied with live room associations, opening loops and level-relative underside heights. Multi-destination Copy to level applies independent assemblies in one checked transaction. Move to level relocates complete native sets at identical XY and keeps wall, opening and join identities. Active-plan opening tags follow their openings to the destination and keep their identity, label preset and world XY. A source-plan dimension follows when every witness moves and keeps its identity, witness references and placement. With Include enclosed rooms enabled, complete rooms, supporting room-separation lines, active-plan room tags and linked ceilings move without changing identities. Both floor plans and the scene are preflighted, with overlap, room and source-view dependency checks. Two-DPI tests cover mesh elevations and undo. Other cross-level relationships and complete multi-storey drawings/schedules remain open | native-wall-set-copy.md; crates/os-ui/src/plan_workspace/wall_level_copy.rs; crates/os-ui/src/plan_workspace/wall_level_copy_tests.rs; plugins/walls wall_solid; vertical_slice.rs |
| M01.20 | Host relationships | E1 | partial | Openings retain a native wall host and reject host deletion/shortening that invalidates them; no general host graph | native-hosted-openings.md; crates/os-ui/tests/openings.rs |
| M01.21 | Placement | E1 | partial | Straight and circular-arc walls; repeatable click-to-place and opt-in snapped two-jamb drag placement for native doors/windows, with transient measured-width symbol/aperture preview and instance width override. An exclusive Exact width mode accepts finite metre values, centers on the snapped host station, preserves type defaults and copy pins until reset/commit, and previews the same analytic centerline width on arcs. Curved placement uses centerline stations and bounded radial symbols; no plugin hosts or full architectural drawings. Selected native openings also support exact temporary clear-spacing edits on straight and circular-arc hosts to visible neighboring jambs or wall endpoints; arc values measure centerline travel and use a curved dimension graphic. Crop/phase/range/canvas filtering and guarded pointer ownership remain authoritative. | crates/os-ui/src/plan_workspace/placement_width_tests.rs; crates/os-ui/src/plan_workspace/opening_spacing_tests.rs; native-hosted-openings.md; crates/os-ui/src/plan_workspace.rs; crates/os-ui/src/plan_workspace/opening_tests.rs; crates/os-ui/src/plan_workspace/arc_opening_tests.rs |
| M01.22 | Flip/mirror | E1 | partial | Selected visible native straight or circular-arc doors have independent direct plan controls for Start/End hinge and Left/Right swing relative to stored host direction/local tangent. Typed windows expose Side for off-center panes and Flip lite for side-lites, using local host face and stored station semantics. One-field validated updates preserve other instance/type fields and regenerate plan/3D. Curved controls anchor to the analytic center grip and respect crop/canvas, grip hit areas and single-selection ownership. Headless egui acceptance covers both DPI profiles, sweep signs, typed/legacy instances, Center/legacy suppression, cancel/undo/redo, curved leaf and unequal pane/lite geometry; manual native visual QA remains open. The batch instance editor can pin or inherit host-relative pane position for typed windows and fixed sidelight side for two-bay doors or windows, using a disposable preview and atomic Apply. General flip/mirror workflows remain partial | native-hosted-openings.md; straight opening flip tests in crates/os-ui/src/plan_workspace/opening_tests.rs and window_pane_tests.rs; curved acceptance in crates/os-ui/src/plan_workspace/arc_opening_tests.rs; crates/os-ui/src/plan_workspace/opening_batch_edit_tests.rs |
| M01.23 | Material layers | E1 | partial | Wall layers retain stable material references and density; per-layer quantities and identity flow through plan/section/mesh. Shared editable RGB colors plan/sheet cut fills and 3D surfaces; optional project patterns hatch material-attributed native Section cuts. Textures, transparency, PBR, surface hatch standards, and a full material library remain | native-wall-types.md; native-material-colors.md; native-material-patterns.md; crates/os-ui/tests/wall_types.rs |
| M01.24 | Geometry and symbolic representations | E1 | partial | Straight-wall cuts support rectangular or authored simple polygon elevation profiles; circular-arc openings sweep the authored elevation regions radially through each wall layer for 3D meshes, plan cuts, sections, and analytic layer quantities. Profile cuts reject rectangle-only Solid exports. Splines, multiple rings/holes and a full detail-level system remain open | native-hosted-openings.md; crates/os-geometry/src/walls/profiles.rs; crates/os-geometry/tests/host_cut_profiles.rs; crates/os-geometry/tests/wall_arcs.rs; crates/os-ui/src/plan.rs |
| M01.25 | View/detail visibility | E1 | partial | Independent per-plan Show doors/Show windows controls; category-hidden symbols, tags, referenced dimensions and direct opening interactions are omitted while openings continue to cut visible host walls. Phase filtering remains distinct and can hide the opening cut. Full visibility/detail controls for other native categories and linked models remain unimplemented; manual native-window/print qualification remains open | native-hosted-openings.md; crates/os-model/src/plans.rs; crates/os-ui/src/plan_settings.rs; crates/os-ui/src/plan.rs; crates/os-ui/src/plan/opening_visibility_tests.rs; crates/os-ui/src/plan_workspace/opening_visibility_tests.rs; crates/os-storage/tests/opening_visibility.rs |
| M01.26 | Consistent quantities | E1 | partial | Straight walls report net and per-layer volume. Circular wall layer volume and mass use analytic geometry checked against the mesh. Wall Properties in a pinned plan scopes volume and layer quantities to physically present apertures and join members. Full architectural quantity schedules and broader element takeoff remain open | native-wall-types.md; native-phases.md; crates/os-ui/tests/wall_types.rs; crates/os-geometry/tests/wall_arcs.rs; vertical_slice.rs |
| M01.27 | Model group membership | E1 | not started | Not implemented | — |
| M01.28 | Reusable assemblies | E1 | not started | Not implemented | — |
| M01.29 | Architectural part/layer identity | E1 | partial | Compound wall layers have stable identities carried by geometry, plan and section while wall UUID remains selection owner; no independently editable/hosted part entities or part schedules | native-wall-types.md; crates/os-ui/tests/wall_types.rs |
| M01.30 | Host/type/level regeneration across drawings and information | E1 | partial | Host and shared-type edits regenerate affected 3D/plan/section geometry; opening schedules and associative tags resolve live dimensions/names and preserve orphan diagnostics; layer quantities follow wall-type edits. Generalized schedule/tag fields, filters and styles remain Batch opening type reassignment preflights affected hosts/panels, regenerates committed plan/3D in one transaction and preserves selection through undo/redo; live tag/jamb resolution and save/reopen have focused acceptance evidence. Family v9 additive solids preserve host apertures and schedule dimensions, preflight every affected instance and regenerate through plan/3D/section/elevation/facade and linked sheet/PDF; Supported attachments are OpeningFixed, single-door/Fixed-window PrimaryPanel, Casement/Sliding MovingSash, and paired-door ActiveLeaf/InactiveLeaf on straight rectangular hosts. Independent leaf poses, hidden/pinned bounds, explicit reassignment and immutable previews are tested. General constrained/nested family authoring remains partial. | crates/os-ui/src/moving_sash_accessory_tests.rs; crates/os-document/tests/paired_leaf_accessories.rs; crates/os-document/tests/opening_extrusions.rs; crates/os-ui/src/plan_workspace/opening_type_assignment_tests.rs; native-hosted-openings.md; native-opening-tags.md; native-opening-materials.md; native-wall-types.md; crates/os-document/src/tests/openings.rs; crates/os-ui/src/opening_schedule.rs; crates/os-ui/src/desktop_tests/opening_tag_tests.rs; crates/os-ui/tests/wall_types.rs |
| M02.01 | Parametric opening family authoring | E1 | partial | Family v10 retains paired-door/fixed-lite composition and adds up to 16 authored closed profile extrusions with stable type-local IDs, explicit OpeningFixed/PrimaryPanel/MovingSash/ActiveLeaf/InactiveLeaf attachment, metric position/depth/normal offset and material. Length/Scalar formulas now bind extrusion X/Y/depth/normal offset and existing type dimensions; graphical/numeric draft editing and all-instance preflight commit one type transaction; rectangular single/paired doors and Fixed/Casement/Sliding windows on straight hosts. Package v10 migrates legacy definitions, copies solid identities and resolves exact material dependencies. Plan/3D/section/elevation/facade/sheet/PDF share derived geometry and provenance; Bounded IFC4 round-trips supported straight-host accessories, their material and attachment identities, and project formula bindings. Constrained sketches, arbitrary/nested forms, stationary End-sash attachments, curved attachments, voids/revolves/sweeps/lofts, general formulas, textures/transparency/PBR and general family interoperability remain | native-parameter-formulas.md; native-hosted-openings.md; native-opening-type-packages.md; crates/os-model/tests/paired_leaf_accessories.rs; crates/os-geometry/tests/paired_leaf_accessories.rs; crates/os-storage/tests/paired_leaf_accessories.rs; crates/os-document/tests/opening_extrusions.rs; crates/os-storage/tests/opening_extrusions.rs; crates/os-geometry/src/openings_section_tests.rs; crates/os-ui/src/opening_extrusion_tests.rs; crates/os-ui/src/opening_type_package_ui.rs |
| M03.01 | Stable typed definitions, names, units and defaults | E1 | partial | Project Length/Scalar definitions retain UUID identity across rename, literals/formulas and package transfer. Other dimensions, applicability metadata and general instance bindings remain | native-parameter-formulas.md; crates/os-model/tests/parameter_formulas.rs |
| M03.02 | Driving/reporting parameters, formulas and dependencies | E1 | partial | Bounded unit-aware arithmetic, UUID references, direct dependency inspection, cycle/dimension/nonfinite/range and resource-budget rejection. Supported opening type dimensions/extrusions are drivers; reporting parameters and general constraints remain | native-parameter-formulas.md; crates/os-model/tests/parameter_formulas.rs; crates/os-document/tests/opening_lengths.rs |
| M03.03 | Central materials and library versions | E1 | partial | Existing material UUIDs, density/RGB, opening component assignments, patterns and exact material package dependencies remain shared by geometry/drawings. Classification, general library version policy and wider quantities remain | native-opening-materials.md; native-material-patterns.md; native-opening-type-packages.md |
| M03.04 | Library transfer, affected-use preview and atomic updates | E1 | partial | Local opening library search/import/duplicate and typed parameter editing with visible all-instance preview, preserved pins, one transaction, undo/redo and save/reopen. Exact transitive driver snapshots remap UUID references collision-safely. General cross-category libraries and selective update policies remain | native-parameter-formulas.md; crates/os-ui/src/desktop_tests/opening_length_tests.rs; crates/os-ui/src/desktop_tests/opening_type_package_tests.rs; crates/os-storage/tests/parameter_formulas.rs |
| E01.01 | Lines | D/E2 | not started | Not implemented | — |
| E01.02 | Polylines | D/E2 | partial | [Wall chains](plan-wall-edit-gestures.md#draw-a-wall-chain) support open and closed orthogonal runs | `wall_chain_tests` covers native walls. General drafting polylines and angled joins remain open. |
| E01.03 | Arcs | D/E2 | not started | Not implemented | — |
| E01.04 | Circles | D/E2 | not started | Not implemented | — |
| E01.05 | Ellipses | D/E2 | not started | Not implemented | — |
| E01.06 | Splines | D/E2 | not started | Not implemented | — |
| E01.07 | Rectangles | D/E2 | partial | [Joined wall perimeter](plan-wall-edit-gestures.md#draw-a-wall-rectangle) from opposite corners in plan | `wall_rectangle_tests` covers bundled straight walls only |
| E01.08 | Polygons | D/E2 | not started | Not implemented | — |
| E01.09 | Reference lines/planes | D/E2 | not started | Not implemented | — |
| E01.10 | Closed sketch/region validation | D/E2 | not started | Not implemented | — |
| E01.11 | Select/window/crossing selection | D/E2 | partial | Shift-drag supports left-to-right containment and right-to-left crossing for visible native walls/openings, columns, floors/ceilings and valid rooms; selected groups highlight in plan and same-kind opening groups have a Properties summary with common/Mixed effective dimensions and inherited/pinned/legacy states. Generic provider graphics, annotation marquee selection and general group edits remain open. Same-kind native opening groups now support existing project type reassignment (1–256 visible instances in one floor plan) with draft preview and atomic apply. Properties instance edits support width/height/window sill Keep/Set/typed-only Inherit and absolute door handing across mixed assigned types or typed/legacy groups, with atomic validation, draft preview and one-step undo/redo. Donor-first Match Opening Type stages same-kind visible openings with phase-aware aperture and symbol previews, retained target pins and one-step Apply. Native wall batches assign types, change layer orientation, set or adjust exact heights, and align wall tops to a project elevation. Whole-batch tests cover complete joins, opening fit, cross-level geometry, and one-step undo. Other entity group edits remain open. | crates/os-ui/src/plan_workspace/opening_batch_edit_tests.rs; crates/os-ui/src/plan_workspace/opening_type_assignment_tests.rs; crates/os-ui/src/plan_workspace/split_tests.rs; crates/os-ui/src/plan_workspace/opening_instance_selection_tests.rs; native-plan-workspace.md; os-ui/src/plan_workspace/selection.rs; os-ui/src/plan_workspace/selection_tests.rs |
| E01.12 | Overlap cycling | D/E2 | partial | Click the plan to focus it, hover an overlap, Tab/Shift+Tab previews candidates in deterministic existing-pick order, click revalidates/commits; Escape/movement/stale context cancel without model/history mutation. Native doors/windows cycle separately from host walls; all current pick layers and UI fallbacks are enumerated. Candidate graphics are highlighted in-canvas. Native-window visual QA and broader category/tie-policy validation remain | native-plan-workspace.md; os-render/src/plan/overlap.rs; os-render/src/plan.rs (dimension_hits); os-ui/src/plan_workspace/overlap_selection.rs; os-ui/src/plan_workspace/selection_tests.rs |
| E01.13 | Selection category filters | D/E2 | partial | Opening Properties selects independent instances of the exact type across the active floor plan or entire project. Up to 256 explicitly project-selected openings can change type or batch instance properties in one transaction, with hidden and other-level hosts included in preflight and the plan preview limited to visible geometry. Session-only category toggles for walls, doors, windows, floors, ceilings, columns, roofs, stairs, rooms, grids, annotations and Other, exposed under Snaps → Selection filters. Filters affect ordinary click-through, overlap cycling and the existing crop-clipped native marquee set; previews/drafts cancel on change without pruning selection. Defaults reset on document-session change and persist across plan views. Does not hide geometry or affect snapping/editing/3D. Marquee still omits annotations and generic provider graphics; native-window visual QA remains | native-plan-workspace.md; crates/os-ui/src/plan_workspace/selection_filters.rs; crates/os-ui/src/plan_workspace/selection_tests.rs; native-hosted-openings.md; crates/os-ui/src/plan_workspace/opening_instance_selection_tests.rs |
| E01.14 | Move/copy | D/E2 | partial | Bundled wall move preserves UUID and level; 2–64 visible same-level native straight or circular walls move together by snapped or exact metric vector in one atomic undo step. A single circular wall also moves with hosted openings and keeps its arc-length anchors. Batch door/window edits can shift each instance by a signed distance along its own host, with plan preview and one-step undo. Selected straight and circular wall assemblies can also be copied with hosted openings, complete internal joins, and active-plan opening tags using stable remapped IDs; rooms, room tags, and dimensions are intentionally not duplicated. One selected visible native rectangular column also supports snapped two-point translation, preserving UUID and parameters in one undo step. Preview/cancel/stale/snap/undo/redo/save-reopen and split redraw are covered at two DPI profiles. Partial joins, copy collisions, mixed levels, installed Wall-provider copy, and column copy/array/rotation remain unsupported. Other entities remain | native-wall-edits.md; native-wall-set-copy.md; native-hosted-openings.md; native-columns.md; crates/os-ui/src/plan_workspace/wall_set_move_tests.rs; crates/os-ui/src/plan_workspace/wall_set_copy_tests.rs; crates/os-ui/src/plan_workspace/column_tests.rs; crates/os-ui/src/plan_workspace/opening_batch_edit_tests.rs; crates/os-ui/src/plan_workspace/opening_tests.rs (`opening_center_snap_*`, `opening_drag_*`, `opening_copy_preserves_instance_and_type_on_another_wall`); crates/os-ui/src/plan_workspace/arc_opening_tests.rs; plan-wall-edit-gestures.md; os-ui/tests/plan_gesture.rs |
| E01.15 | Rotate/mirror | D/E2 | partial | Native single-wall and 2–64-wall straight/curved assembly workflows: explicit pivot/exact rotation, two-point mirror, complete corner loops, cross-view tags, rederived room signatures/seeds, semantic dimensions including arc length, reflected hosted handedness, disposable drawing, isolated preflight and one-step history/reopen/split scene. Mirroring a reference swaps Left and Right for its face locks in the same transaction, including when a following opening is on an unselected wall. 2026-10-23 focused all-feature assembly run including installed E: guest: 8 passed, 0 failed, 0 ignored. Follow-up broad all-feature `wall_` library filter: 70 passed, 0 failed, 3 ignored. An earlier grid/wall test miss was corrected by keeping its endpoint inside the 1000×650 canvas. Scoped rustfmt and all-feature compile check pass; full workspace and native visual qualification were not run. Partial joins/room loops and incompatible installed batches reject; no schema/protocol changes | plan-wall-edit-gestures.md; native-wall-edits.md; crates/os-ui/src/plan_workspace/transforms.rs; crates/os-ui/src/plan_workspace/transforms/assembly.rs; crates/os-ui/src/plan_workspace/wall_assembly_transform_tests.rs |
| E01.16 | Align | D/E2 | partial | Native walls support one-time centerline alignment on parallel or reversed walls. For doors and windows, choose either jamb or the center and align it once or lock it to an opening feature, a building grid, a straight or circular wall axis or either outer face. The reference can come from another floor plan in the building. Tests cover unequal widths, reversed hosts, signed circular arcs, previews at both display scales, undo, stale contexts, phase and crop visibility, cancellation and pointer ownership. Wall-to-wall locks, general edge constraints, broader installed wall Align acceptance and native visual checks remain open | plan-wall-edit-gestures.md, native-wall-edits.md, native-hosted-openings.md, crates/os-ui/src/plan_workspace/transforms.rs, endpoint_tests.rs and opening_align_tests.rs |
| E01.17 | Offset | D/E2 | partial | Signed pointer or exact centerline offsets create independent straight and concentric circular wall copies. Circular copies retain analytic arc and type parameters with preview, resolved-radius and mesh checks, split 2D/3D regeneration and one-step undo. General entities, repeated offsets and native curved visual acceptance remain | plan-wall-offset.md; crates/os-ui/tests/plan_gesture.rs; crates/os-ui/src/plan_workspace/arc_tests.rs |
| E01.18 | Trim/extend | D/E2 | partial | A selected unjoined straight wall endpoint can trim or extend to a visible finite same-level boundary. Trim/Extend to Corner keeps the picked sides of two visible native straight walls and creates a native join at compatible right-angle corners. Existing joins can stay at untouched ends. Trim/Extend Multiple freezes one finite straight or circular-arc boundary and stages up to 64 straight or circular-arc source walls with independently picked keep sides, one Apply and one undo step. The boundary pick resolves multiple analytic crossings by station distance. Curved sources retain the original circle and fixed endpoint, and hosted opening offsets are compensated by arc length. Trim/Extend and Join creates explicit Tee joins for compatible perpendicular straight sources at exact interior host stations, with a native contact preview and combined undo. The previews preserve the model and scene until commit. An invalid opening or join rejects the edit, unlocked openings retain world positions, and clearance locks follow their wall ends. Two-DPI desktop regressions cover the menu, hover preview, Escape, stale drawing, and split-view history. Installed Wall End edits use the bounded worker. Batch trims protect existing room boundaries, seeds, tags and linked ceilings across relevant phases. Other entity types, arbitrary-angle junction geometry, and native visual QA remain open | native-wall-edits.md; plan-wall-edit-gestures.md; native-wall-joins.md; crates/os-ui/src/plan_workspace/endpoint_tests.rs (`trim_extend_*`); crates/os-ui/src/plan_workspace/split_tests.rs (`corner_*`, `trim_multiple_*`) |
| E01.19 | Split | D/E2 | partial | One selected visible native straight or circular wall with pointer or numeric centerline station, isolated preview and atomic split. Preserves metadata/types, rehosts openings, remaps dimension endpoints and straight and curved room signatures with explicit geometry checks. Both DPI profiles, tags, cancellation/staleness, undo/redo, save/reopen and split 2D/3D tested. Circular splits retain the original circle and signed direction, hosted jamb locations, and compatible clearance locks. Joined straight walls keep Butt, Corner, and Tee contacts and gain a connecting Butt join. Whole-arc dimensions and installed providers rejected; multi-wall/general entity splits and native visual acceptance remain open | plan-wall-edit-gestures.md; native-wall-edits.md; crates/os-ui/src/plan_workspace/transforms/split.rs; crates/os-ui/src/plan_workspace/split_tests.rs |
| E01.20 | Fillet | D/E2 | partial | Native floor-plan tool uses an exact metric centerline radius and two keep-side wall picks to trim or extend straight walls and insert a tangent circular wall in one transaction. Matching resolved profile dimensions and lifecycle are required. Authored rooms bounded by the edited walls keep their identities, seeds, tags, and linked ceilings when their directed cycles survive across phases. Shared room boundaries can use the arc in opposite directions. Invalid room seeds, ceiling openings, and hosted door/window fits block the batch. Stored straight-to-arc joins, installed providers, and non-wall curves remain open | native-wall-edits.md; crates/os-ui/src/plan_workspace/transforms/fillet_rooms.rs; crates/os-ui/src/plan_workspace/split_tests.rs |
| E01.21 | Arrays | D/E2 | partial | Door/window arrays: count 2–256 including source, fixed center spacing or equal distribution to an exact last-jamb clearance on a straight or circular-arc host, optional local-frame tags, transient preview and atomic creation with optional equal gaps and terminal jamb locks. Native wall-assembly arrays: 1–64 selected same-level straight or circular walls with complete joins; 2–32 total instances (source included), linear snapped/exact XY spacing or radial snapped pivot with finite nonzero signed angular step and total sweep below 360°. Each repeat transforms the original, with stable fresh wall/opening/join/tag identities and remapped locks, immutable all-repeat preview and one-step preflighted commit. Added-wall and aggregate-dependent caps are 64 and 4096. Five linear tests and six radial tests (one installed-guest opt-in) cover both DPI profiles, typed doors/windows, tags/locks, source preservation, undo/redo, save/reopen, split regeneration, curved radial repeats with hosted windows, rotated plans/large coordinates, exact non-cardinal tees, overlaps/late-copy collision, room preservation, budgets, cancellation, snapping, pan and provider refusal/revocation. Equal-gap opening counts are editable after placement. Wall arrays remain static. Other entity kinds, installed-provider batches and native-window visual QA remain | native-hosted-openings.md; native-wall-set-copy.md; crates/os-ui/src/plan_workspace/opening_array.rs; crates/os-ui/src/plan_workspace/opening_array_tests.rs; crates/os-ui/src/plan_workspace/wall_assembly_array.rs; crates/os-ui/src/plan_workspace/wall_assembly_array_tests.rs; crates/os-ui/src/plan_workspace/wall_assembly_radial_array_tests.rs |
| E01.22 | Group/ungroup | D/E2 | partial | Plan UI creates named groups from 1–64 visible same-level straight walls, promotes member wall/door/window/tag picks to the owner, and offers Duplicate group, Make unique and Ungroup. Duplicates have transient snapped previews with stable member UUIDs, no live scene/history mutation, geometry/opening/collision/room preflight, one-step commit/undo and stale-context cancellation; ungroup leaves wall roots selected. Doors/windows and complete joins, active-plan opening tags, wall-type assignments and clearance locks remain dependencies. Model groups retain shared definitions and schema-80 migration. Still narrower than Revit: only wall-rooted same-level assemblies, no individual grouped-member edit or shared-definition editor, group dialogs, rotation handles, room/dimension/other-view annotations, or broader element categories | native-model-groups.md; crates/os-ui/src/plan_workspace/groups_tests.rs; crates/os-model/src/groups.rs; crates/os-document/tests/model_groups.rs; crates/os-storage/tests/group_migration.rs |
| E01.23 | Pin/unpin | D/E2 | partial | Saved position pins, single and mixed selection, plan pick filter, placement and deletion checks after constraint solving. External links, room-driven ceilings, dimensions and general plugin elements remain open | [Position pins](native-position-pins.md) |
| E01.24 | Copy/paste aligned with identity remapping | D/E2 | partial | Plan-toolbar Copy to level… copies 1–64 selected visible native straight and circular walls to existing FloorPlans on distinct levels in the same building at identical world XY. Modal destination preview and dependency summary; walls, typed/legacy hosted openings, internal joins, wall types, lifecycle and clearance locks are preserved/remapped. Active-plan opening tags and dimensions with all witnesses in the assembly receive new IDs and remapped references in the destination. Include enclosed rooms copies fully selected wall-bounded rooms and active-plan room tags when the destination enclosure resolves in the room's phases. A second option copies linked ceilings with included rooms, validating the live shell in each applicable phase. Supporting room-separation lines are copied once per source ID, including shared boundaries. Other-view annotations and partial dependencies stay in the source. Candidate, native 3D and destination drawing preflight precede one transaction; destination opens with copied walls selected. Two-DPI egui acceptance covers joined typed dependencies, major arc and locked-window copies, exact source preservation, destination picking/split scene, multi-destination cross-copy overlap refusal, cancel/stale/invalid target/collision, undo/redo and save/reopen. Installed Wall providers are rejected (opt-in guest regression). The in-project Copy assembly and Paste aligned workflow supports repeated pastes on other levels, source-change rejection, and fresh remaps per paste. Same-level Paste at point translates the assembly and re-owns pasted opening tags in the active plan, including cropped rotated alternate plans. Source-plan dimensions with fully copied witnesses also follow a positioned paste, with translated placement and destination ownership. Canvas Copy/Paste shortcuts preserve text-field and active-tool input ownership, with both-DPI egui acceptance. OS clipboard exchange, arbitrary entities and native-window visual qualification remain open | native-wall-set-copy.md; crates/os-ui/src/plan_workspace/wall_level_copy.rs; crates/os-ui/src/plan_workspace/wall_level_copy_tests.rs; crates/os-document/tests/opening_clearances.rs |
| E01.25 | Endpoint snapping | D/E2 | partial | Semantic wall endpoints and two-point feedback; selected native-wall grips reuse snapping and source exclusion. Automated checks cover visibility, cancellation, host fit, and panning at 1280×800/100% and 1000×650/150%. The independent installed Wall endpoint worker passed. Native manual visual acceptance remains | plan-wall-gestures.md; plan-wall-edit-gestures.md; os-render/tests/snapping.rs; os-ui/src/plan_workspace/endpoint_tests.rs |
| E01.26 | Midpoint snapping | D/E2 | partial | Wall geometry midpoints plus SM for a hosted door or window and S2 between two picks on the same wall. Signed circular hosts use travel along the axis. General two-point construction across categories and independent providers remain | plan-snap-controls.md, native-hosted-openings.md, os-render/tests/snapping.rs, crates/os-ui/src/plan_workspace/placement_snap_tests.rs |
| E01.27 | Intersection snapping | D/E2 | partial | Finite line–line, line–arc and arc–arc pairs retain canonical identities, both crop checks and exclusions. The local bound is 256 combined features. Native inspection and independent providers remain | plan-intersection-snapping.md, os-render/tests/snapping.rs, desktop intersection input test, plan-snap-controls.md, crates/os-render/tests/snapping/arcs.rs, crates/os-ui/src/plan_workspace/arc_snap_tests.rs |
| E01.28 | Perpendicular snapping | D/E2 | partial | Finite lines and both radial feet on signed circular sweeps use the gesture anchor, session toggle and SP override. Inferred anchors and independent providers remain | plan-perpendicular-snapping.md, os-render/tests/snapping.rs, desktop perpendicular input test, plan-snap-controls.md, crates/os-render/tests/snapping/arcs.rs, crates/os-ui/src/plan_workspace/arc_snap_tests.rs |
| E01.29 | Tangent snapping | D/E2 | partial | ST or the Tangents switch acquires either in-sweep contact from an external anchor, including straight-wall grip edits. Additional curves and independent providers remain | plan-snap-controls.md, crates/os-render/tests/snapping/arcs.rs, crates/os-ui/src/plan_workspace/arc_snap_tests.rs |
| E01.30 | Nearest snapping | D/E2 | partial | Finite lines and signed circular wall axes support clipped nearest points. Crop edges never become endpoints. Other curves and independent providers remain | plan-wall-gestures.md, os-render/tests/snapping.rs, plan-snap-controls.md, crates/os-render/tests/snapping/arcs.rs, crates/os-ui/src/plan_workspace/arc_snap_tests.rs |
| E01.31 | Center snapping | D/E2 | partial | SC or the Centers switch targets the center of a visible circular wall axis. Quadrants follow the active view basis. Other curves and independent providers remain | plan-snap-controls.md, crates/os-render/tests/snapping/arcs.rs, crates/os-ui/src/plan_workspace/arc_snap_tests.rs |
| E01.32 | Grid snapping | D/E2 | partial | Finite building grids supply endpoint, midpoint and nearest axis snaps in bundled wall gestures. Cropping preserves the original endpoints. In Align opening, choosing Grid axis gives a visible grid priority at a wall crossing. Only one crossing on the host is allowed. General intersection snaps, overrides and external routing remain open | os-render/tests/grids.rs, os-ui/tests/grid_plans.rs, desktop grid pointer test, opening_align_tests.rs, grid-plan-integration.md and native-grid-authoring.md |
| E01.33 | Axis snapping | D/E2 | partial | Optional semantic line-axis extensions beyond finite endpoints, crop/exclusion/query checks and pointer workflow; inferred/world-axis guides and independent providers remain | plan-axis-extension-snapping.md; os-render/tests/snapping.rs; desktop axis extension test |
| E01.34 | Snap priorities/overrides | D/E2 | partial | Session switches and fixed priority plus one-pick menus and keyboard overrides during wall gestures and door/window placement or copy. Cycling, custom priorities and general provider aggregation remain | plan-snap-controls.md, semantic-plan-snapping.md, os-render/tests/snapping.rs, desktop snap controls tests, crates/os-render/tests/snapping/arcs.rs, crates/os-ui/src/plan_workspace/arc_snap_tests.rs |
| E01.35 | Screen acquisition and geometric tolerances | D/E2 | not started | Not implemented | — |
| E01.36 | Exact coordinates | D/E2 | partial | Plan, world and relative XY for straight wall creation, move, either endpoint and three-point native arcs. Mixed snap and keyboard picks with preview. Wall assembly translations, linear spacing and radial pivots accept exact coordinates. Other tools and alternate units remain open | [Wall coordinates](plan-wall-edit-gestures.md#enter-exact-wall-coordinates), endpoint_tests.rs |
| E01.37 | Exact length | D/E2 | partial | Bundled wall creation/endpoint resize length and move distance drafts plus native door/window exact placement width in metres; broader tools remain | plan-wall-edit-gestures.md; crates/os-ui/src/plan_workspace/placement_width_tests.rs; os-ui/tests/plan_gesture.rs |
| E01.38 | Exact angle | D/E2 | partial | Bundled wall gesture degree input in active plan basis; broader tools remain | plan-wall-edit-gestures.md; os-ui/tests/plan_gesture.rs |
| E01.39 | Exact offset | D/E2 | partial | Signed metre input for parallel native wall copies, independent of plan rotation; broader reference/unit workflows remain | plan-wall-offset.md; os-ui/tests/plan_gesture.rs |
| E01.40 | Metric input | D/E2 | partial | Numeric wall properties and split station, native door/window placement width, and exact host-end jamb clearance for placement, copy and Rehost on straight or circular walls; broader plan input remains | native-wall-edits.md; native-hosted-openings.md; crates/os-ui/src/plan_workspace/placement_width_tests.rs; crates/os-ui/src/plan_workspace/opening_tests.rs |
| E01.41 | Decimal imperial input | D/E2 | partial | Signed decimal feet and inches in [wall lengths and XY](plan-wall-edit-gestures.md#enter-feet-and-inches) and [door/window dimensions](native-hosted-openings.md#enter-opening-dimensions) | `length_input`, `wall_coordinates_imperial`, `imperial_opening_width`. [Plan readouts](plan-wall-edit-gestures.md#choose-plan-units) follow [project units](plan-wall-edit-gestures.md#save-project-units) with temporary screen overrides. |
| E01.42 | Fractional imperial input | D/E2 | partial | Proper fractions and compound feet and inches in [wall lengths and XY](plan-wall-edit-gestures.md#enter-feet-and-inches) and [door/window dimensions](native-hosted-openings.md#enter-opening-dimensions) | `length_input`, `wall_coordinates_imperial`, `imperial_opening_width`. [Plan readouts](plan-wall-edit-gestures.md#choose-plan-units) follow [project units](plan-wall-edit-gestures.md#save-project-units) with temporary screen overrides. |
| E01.43 | Temporary dimensions | D/E2 | partial | [Plan units](plan-wall-edit-gestures.md#choose-plan-units) control temporary wall lengths, rectangle spans, offsets and opening clearances. Read-only preview dimensions during door and window placement and copy share selected-instance spacing geometry. See placement_snap_tests.rs. Editable temporary Start/End spacing dimensions exist for one selected native door/window on straight and circular-arc hosts. An EQ value at a free outer opening can set the clear distance for every gap in its span. Measurements on driven openings are read-only. Independent numeric edits and single-opening host-end locks remain available. General temporary dimensions, arbitrary neighbor constraints and native-window/physical-print qualification remain open | native-hosted-openings.md; crates/os-ui/src/opening_tools/spacing.rs; crates/os-ui/src/plan_workspace/opening_spacing_tests.rs; crates/os-document/tests/opening_clearances.rs |
| E01.44 | Live previews | D/E2 | partial | Transient wall axis/exact-input and hosted door/window symbol/aperture previews include pending hinge/swing/pane/lite orientation and exact width; exact-vs-drawn width, parse errors, immutable preview and fit/overlap feedback are covered. Live solid/3D and general tools remain | plan-wall-edit-gestures.md; native-hosted-openings.md; crates/os-ui/src/plan_workspace/placement_orientation_tests.rs; crates/os-ui/src/plan_workspace/placement_width_tests.rs; crates/os-ui/src/plan_workspace/opening_tests.rs |
| E01.45 | Repeat tools | D/E2 | partial | Door/window placement and copy remain active for repeated one-click commits until Escape; Space flips swing on a valid door placement or copy preview. Preview orientation and exact-width choices persist across repeat placements and each instance commits independently. General repeat tools remain | native-hosted-openings.md; crates/os-ui/src/plan_workspace/placement_orientation_tests.rs; crates/os-ui/src/plan_workspace/placement_width_tests.rs; crates/os-ui/src/plan_workspace/opening_tests.rs |
| E01.46 | Cancel without residue | D/E2 | partial | Escape/cancel wall gestures, opening placement, and grid/settings forms preserve model; broader tools remain | plan-wall-edit-gestures.md; native-hosted-openings.md; crates/os-ui/src/plan_workspace/opening_tests.rs |
| E01.47 | Keyboard focus preservation | D/E2 | partial | Numeric wall Properties/commands only; no plan input gestures | os-ui palettes.rs and desktop_tests |
| E01.48 | One gesture one undo | D/E2 | partial | Wall create/move/click resize, native endpoint drags with typed/legacy hosted door/window preview and all-opening fit/clearance preflight, and each opening placement click commit once. Both DPI profiles cover transient preview, unchanged instance offsets/identity, atomic history, split 2D/3D regeneration and undo/redo; invalid hidden-opening fit and clearance conflicts reject without mutation. Existing installed Wall tests retain bounded worker routing. Broader tools and native manual inspection remain | plan-wall-edit-gestures.md; native-wall-edits.md; native-hosted-openings.md; os-ui/tests/plan_gesture.rs; crates/os-ui/src/plan_workspace/endpoint_tests.rs; crates/os-ui/src/plan_workspace/opening_tests.rs |
| E01.49 | Geometric/dimensional constraints | D/E2 | partial | Each native opening can use a fixed clearance, equal end gaps, an ordered EQ series or a locked center or jamb. Locked positions can follow openings, grids and straight or circular wall references. Cycles across alignment and spacing rules are rejected. References can span levels of one building. Candidate settlement propagates host-length and effective-width changes atomically and validates fit and overlap before one history entry. Direct conflicting moves, hidden openings, unlock/rehost/split policy, schema migration and basic plan/3D/schedule propagation have focused tests. General geometric constraints, nested equality chains, a general solver and native visual/print QA remain open | docs/native-hosted-openings.md; crates/os-model/src/opening_clearances.rs; crates/os-model/tests/opening_clearances.rs; crates/os-document/tests/opening_clearances.rs; crates/os-storage/tests/opening_clearances.rs; crates/os-ui/src/plan_workspace/opening_spacing_tests.rs |
| E01.50 | Equality constraints | D/E2 | partial | Keep centered on one straight or circular wall via placement, properties or endpoint spacing. Effective width and wall edits solve equal outer gaps. Plan and elevation jamb grips resize symmetrically. Split, direct move and rehost require unlocking. The multi-opening workflow supports mixed kinds and widths, wall and anchor spans, exact driving gaps, preview and atomic release. Cross-host, nested and arbitrary dimension chains remain open | [Equal spacing](native-hosted-openings.md#equal-spacing-across-multiple-openings-schema-116), opening_batch_edit_tests.rs, [Keep centered](native-hosted-openings.md#keep-centered-on-the-wall-schema-115), opening_clearances.rs in model/document/storage tests, os-ifc/tests/exchange.rs and os-ui placement_snap_tests.rs, opening_spacing_tests.rs, endpoint_tests.rs and elevation_resize_tests.rs |
| E01.51 | Locked alignment | D/E2 | partial | Architecture → Align opening → Lock alignment links a center or jamb to an opening, grid, wall centerline or outer face. Plan and elevation grips honor the pinned feature. A grid can drive several levels. Wall copies remap references within the set. Clockwise and counterclockwise wall faces use the resolved thickness. A mirror swaps the physical face lock. Cycles, tangencies, ambiguous crossings, collisions and missing references fail atomically. Unlock preserves the solved position. Opening and wall references across floors use building XY and reject inter-floor cycles and conflicts. Whole-wall locks and native visual inspection remain open | [Reference floors](native-hosted-openings.md#align-across-floors), opening_align_level_tests.rs, [Opening locks](native-hosted-openings.md#align-to-a-curved-wall), os-model/src/wall_path/crossings.rs, os-model/src/opening_clearances/alignment.rs and solve.rs, opening_clearances.rs tests, opening_align_tests.rs, elevation_resize_tests.rs, wall_level_copy_tests.rs and os-ifc/tests/exchange.rs |
| E01.52 | Transactional conflict explanations | D/E2 | partial | Clearance-lock conflicts identify the affected opening and require editing/unlocking the lock; invalid fit or overlap rejects the entire host/type/batch transaction without model/history changes. Broader solver conflict graphs and resolution UI remain open | docs/native-hosted-openings.md; crates/os-model/src/opening_clearances.rs; crates/os-document/tests/opening_clearances.rs |
| A01.01 | Aligned/linear dimensions | E2 | partial | Elevation dimensions already support horizontal/vertical nominal wall/opening extents; schema-69 Section dimensions add dedicated references, visible crop/depth acquisition, shared sheet/PDF output and transient three-click placement/repair at both DPI profiles. Native three-click dimensions from wall endpoints or live native opening jambs; typed/legacy effective width, visible/cropped jamb acquisition, live metric value and editable offset. Schema-53 outer wall-face references now track metric station and effective thickness; print-faithful sizing remains | native-dimensions.md; crates/os-ui/src/plan_workspace/section_dimension_tests.rs; crates/os-render/tests/section_dimensions.rs; os-model/tests/dimension_faces.rs; os-ui/src/plan_workspace/face_tests.rs; os-model/tests/dimension_openings.rs; os-render/tests/plan.rs; os-ui/src/plan_workspace/endpoint_tests.rs |
| A01.02 | Chained/baseline dimensions | E2 | partial | Native straight-wall endpoints and opening jambs can drive chains and cumulative baselines with one-step history. The A101 example checks a live dimension before and after a curved wall drives a door. Sheet labels clear the measured spans in either witness order. In a narrow plan, chain text can use both sides of the dimension line with shared label picks. Broader references and user-controlled paper formatting remain | [Screen chain layout](native-dimensions.md#dimension-chains-in-a-narrow-plan), crates/os-render/tests/chain_labels.rs, native-dimensions.md; os-model/src/dimensions.rs; os-ui/src/plan_workspace/endpoint_tests.rs; os-storage/tests/dimensions.rs |
| A01.03 | Angular dimensions | E2 | partial | Native straight-wall axes, four non-reflex sectors, live degree reporting and orphan recovery; cropped arc/label picking. Headless authoring at both DPI profiles, single transaction and undo/redo; frozen schema-11 migration and Angular roundtrip. No native-window or print qualification | native-dimensions.md; dimensions model/storage tests; plan renderer tests; endpoint_tests.rs |
| A01.04 | Radial/diameter dimensions | E2 | not started | Not implemented | — |
| A01.05 | Arc-length dimensions | E2 | partial | Native circular-wall full-axis analytic length; paired Start/End references, signed radial offset, immutable two-click preview, paired repair, one-step history, orphan recovery, bounded major/minor CW/CCW display, shared viewport/sheet/PDF graphics. Schema 63/API 44. Focused model/document/storage/render and real-egui 100%/150% suites added; broader curves, partial stations, paper-style qualification and native visual/print acceptance remain open | docs/native-dimensions.md; crates/os-model/tests/dimension_arc_length.rs; crates/os-document/tests/dimensions.rs; crates/os-storage/tests/arc_dimensions.rs; crates/os-render/tests/arc_length_dimensions.rs; crates/os-ui/src/plan_workspace/arc_dimension_tests.rs |
| A01.06 | Spot elevation/coordinate/slope | E2 | not started | Not implemented | — |
| A01.07 | Witness editing | E2 | not started | Not implemented | — |
| A01.08 | Prefixes/suffixes/tolerances | E2 | not started | Not implemented | — |
| A01.09 | Unit/rounding styles | E2 | partial | [Project length formats](plan-wall-edit-gestures.md#save-project-units) and opening schedules support metres, millimetres, decimal feet and fractional inches | Project and schedule tests cover paper labels and precision. Per-dimension styles remain open. |
| A01.10 | Semantic feature/material references | E2 | partial | Elevation references resolve host-local station/project height; dedicated Section references resolve analytic station/project-height extents in the owning view, preserve UUID intent and report explicit orphans without nearest-edge reattachment. Native opening jambs and schema-53 outer wall faces are semantic references resolved from live host geometry and effective dimensions. Curved-wall, material-layer and linked-object references remain open | native-dimensions.md; crates/os-model/tests/section_dimensions.rs; crates/os-storage/tests/section_dimensions.rs; os-model/tests/dimension_faces.rs; os-ui/src/plan_workspace/face_tests.rs; os-model/tests/dimension_openings.rs; os-storage/tests/dimension_anchors.rs |
| A01.11 | Linked-object references | E2 | not started | Not implemented | — |
| A01.12 | Reference remapping | E2 | not started | Not implemented | — |
| A01.13 | Visible orphan warnings | E2 | partial | Missing/releveled/coincident wall or opening references persist and show an on-plan marker, Properties reason and Browser identity; deliberate reference repair remains | native-dimensions.md; os-ui/src/plan_workspace/endpoint_tests.rs |
| A01.14 | Deliberate reference repair | E2 | automated-tested | Properties selects an anchor; same-level visible wall endpoint/body replacement commits one UpdateDimension, preserving UUID and all other data. Multiple missing/wrong-level references repair sequentially with independent undo/redo. Aligned/Chain/Baseline/Angular, invalid/cancel/stale and rotated-plan checks at both DPI profiles. Opening jamb and outer wall-face anchors are available through the same visible-anchor picker; native-window/installed-provider qualification remains open | native-dimensions.md#deliberate-reference-replacement-2026-09-27; crates/os-ui/src/plan_workspace/endpoint_tests.rs: dimension_repair_*; focused all-feature endpoint suite |
| A01.15 | Reporting versus driving dimensions | E2 | partial | Values derive from live wall endpoints or opening jambs and never drive geometry; no constraints or value overrides | native-dimensions.md; os-document/tests/dimensions.rs; os-ui/src/plan_workspace/endpoint_tests.rs |
| A01.16 | Identifiable value overrides | E2 | not started | Not implemented | — |
| A01.17 | Rich text | E2 | not started | Not implemented | — |
| A01.18 | Wrapping/lists | E2 | partial | Explicit paper width and hard wrapping for plain notes; structured lists remain open | [Detail drafting](native-detail-drafting.md) |
| A01.19 | Symbols | E2 | not started | Not implemented | — |
| A01.20 | Leaders/arrowheads | E2 | partial | One optional straight leader with an open arrowhead per plain note; custom styles/multileaders remain open | [Detail drafting](native-detail-drafting.md) |
| A01.21 | Text alignment | E2 | partial | Left/Center/Right alignment in a paper-width text box | [Detail drafting](native-detail-drafting.md) |
| A01.22 | Find/replace | E2 | not started | Not implemented | — |
| A01.23 | Language-qualified Unicode shaping | E2 | not started | Not implemented | — |
| A01.24 | Explicit font substitution | E2 | not started | Not implemented | — |
| A01.25 | Element/material/room/area tags | E2 | partial | Native view-owned room badges and door/window opening tags use stable target/view UUIDs, live label resolution and orphan diagnostics. Room tags optionally report the current area on plan, sheet and PDF. Opening tags have live-data label presets, schema 40→41 default migration, plan/sheet/vector-PDF output, derived straight leaders and orphan badges without leaders. Desktop tests cover preset selection and history at both profiles. Ordinary sheet badges use measured Helvetica widths. The A101 example covers tags on a curved wall and two linked openings. Tag All Untagged adds previewed atomic bulk placement for eligible doors, windows and rooms in the active plan, with view or selection scope, category switches, existing-tag exclusion and straight leader collision checks at the saved scale. Tag on placement creates the live tag and newly placed or copied native opening in one transaction, with repeat and crop-aware placement. Room tags retain room number/name and area at room seed. Generic arbitrary-element/material/area tags, leaders for non-opening tags, configurable leader/tag styles, annotation schedules and visual/physical print qualification remain | native-rooms.md; native-opening-tags.md; os-model/tests/room_tags.rs; os-document/tests/room_tags.rs; os-storage/tests/room_tags.rs; os-ui/src/desktop_tests/room_tag_tests.rs; crates/os-ui/src/desktop_tests/opening_tag_tests.rs |
| A01.26 | Multi-element leaders | E2 | not started | Not implemented | — |
| A01.27 | Keynote catalogs/legends | E2 | not started | Not implemented | — |
| A01.28 | General notes | E2 | partial | Stable view-owned ASCII notes on configured Plans/Sections and standalone Drafting views; multiline edit/move/delete and shared sheet/PDF placement | [Detail drafting](native-detail-drafting.md); [Drafting views](native-drafting-views.md) |
| A01.29 | Annotation schedules | E2 | not started | Not implemented | — |
| A01.30 | Type/instance label binding | E2 | partial | Opening tags resolve instance name, type name and effective width×height live from door/window data; persisted presets include full, instance-only, type and dimensions, dimensions-only, Mark, creation phase, demolition phase and plan-relative phase status. Edits update labels without replacing the tag. Tag by Example previews applying a saved preset to compatible visible openings and can update existing tags while retaining their anchors and IDs. Native instance Marks support manual editing, live tags and schedules, and optional sequential assignment on door/window placement or copy. Existing native openings support previewed batch renumbering in saved plan order or by level and project coordinates for explicit project selections, with project-wide same-kind collision avoidance and atomic history. Schedules can review and select project-wide duplicate Mark groups by kind, including hidden and filtered-out members. Instance Marks round-trip through the IFC4 Tag attribute on supported hosted door/window occurrences. Arbitrary parameter selection/templates and other element categories remain | native-opening-tags.md; crates/os-model/tests/opening_tags.rs; crates/os-ui/src/desktop_tests/opening_tag_tests.rs; crates/os-ui/src/plan_workspace/opening_instance_selection_tests.rs; crates/os-ui/src/opening_schedule/mark_review/tests.rs |
| A02.01 | Independent detail lines | E2 | partial | View-owned straight lines: Plan/Drafting XY or Section station/project elevation; stable UUIDs and validated owner/endpoints/identity, transactional create/edit/remove and history, crop/pick/snap, and 0.25 mm vector sheet/PDF strokes. Schema-75→76 preserves legacy Plan semantics; schema 78 adds standalone Drafting views. Focused model/document/storage/render and real-egui tests at both DPI profiles cover these paths, including camera/canvas cancellation. No native visual or physical print QA; curves and line styles remain open. PDF searchability applies to sheet text, not unlabeled line paths. | native-drafting-views.md; native-detail-drafting.md; native-detail-lines.md; crates/os-model/tests/drafting.rs; crates/os-document/tests/drafting.rs; crates/os-storage/tests/drafting.rs; crates/os-render/tests/drafting.rs; crates/os-ui/src/plan_workspace/standalone_drafting_tests.rs; crates/os-ui/src/plan_workspace/section_drafting_tests.rs; crates/os-ui/src/plan_workspace/detail_line_tests.rs |
| A02.02 | Filled/masking regions | E2 | not started | Not implemented | — |
| A02.03 | Insulation and break lines | E2 | not started | Not implemented | — |
| A02.04 | Detail components | E2 | not started | Not implemented | — |
| A02.05 | Repeating details | E2 | not started | Not implemented | — |
| A02.06 | Detail groups | E2 | not started | Not implemented | — |
| A02.07 | Foreground/background ordering | E2 | not started | Not implemented | — |
| A02.08 | Parametric detail component editor | E2 | not started | Not implemented | — |
| A02.09 | Annotation symbol editor | E2 | not started | Not implemented | — |
| A02.10 | Tag editor | E2 | not started | Not implemented | — |
| A02.11 | Title-block editor | E2 | not started | Not implemented | — |
| A02.12 | Model-element 2D symbol editor | E2 | not started | Not implemented | — |
| A02.13 | Content reference planes | E2 | not started | Not implemented | — |
| A02.14 | Content constraints | E2 | not started | Not implemented | — |
| A02.15 | Type catalogs | E2 | not started | Not implemented | — |
| A02.16 | Safe expressions/formulas | E2 | partial | Bounded typed Length/Scalar arithmetic and UUID references drive supported opening type dimensions and extrusion properties; dimensional checks, cycle/depth/node/work budgets, atomic preview/history and package remapping. General annotation expressions, reporting parameters and other categories remain | native-parameter-formulas.md; crates/os-model/tests/parameter_formulas.rs; crates/os-storage/tests/parameter_formulas.rs |
| A02.17 | Nested components | E2 | partial | The native opening family supports one bounded fixed side-lite/mullion composition (two bays) for rectangular door/window components. Arbitrary, reusable, recursively nested or user-authored multiple components remain unsupported | native-hosted-openings.md; crates/os-geometry/src/openings.rs; crates/os-ui/src/opening_profile_tests.rs |
| A02.18 | Visibility parameters | E2 | not started | Not implemented | — |
| A02.19 | Scale/detail previews | E2 | not started | Not implemented | — |
| A02.20 | Searchable local/office libraries | E2 | partial | Manage exposes a session-local browser for one user-entered, non-recursive folder of `.osot` packages. A bounded background scan sorts valid packages deterministically, reports corrupt files without hiding valid entries, and searches type name/kind, file path and material names; selection re-reads the package and enters the existing conflict-aware preview. Persistent favorites/paths, recursion, office/cloud catalogs and shared indexing remain | native-opening-type-packages.md; crates/os-storage/src/opening_type_library.rs; crates/os-storage/tests/opening_type_library.rs; crates/os-ui/src/opening_type_package_ui.rs; crates/os-ui/src/desktop_tests/opening_type_library_tests.rs |
| A02.21 | Versioned content packages | E2 | partial | Strict version-2 `.osot` JSON packages export/import one native door/window type plus only its referenced panel/frame/lite material snapshots; bounded v1 imports upgrade as single-panel families. Input/output is capped at 1 MiB, duplicate/unknown fields are rejected, and writes replace atomically. Searchable catalogs and future package migrations remain | native-opening-type-packages.md; crates/os-storage/src/opening_type_package.rs; crates/os-storage/tests/opening_type_package.rs |
| A02.22 | Loading/updating/conflicts | E2 | partial | Import previews as a new type by default or an explicit update to the selected same-kind type. Identical materials are reused; differing same-name materials and type names receive visible unique names rather than overwriting project data. Update preserves target UUID and is blocked if any affected host/opening fails preflight. Multi-target conflict UI and selective field merge remain | native-opening-type-packages.md; crates/os-ui/src/opening_type_package_ui.rs; crates/os-ui/src/desktop_tests/opening_type_package_tests.rs |
| A02.23 | Cross-project content transfer | E2 | partial | Explicit file export/import transfers one type between projects, remapping exact material dependencies and resolving destination collisions. Shared/office catalogs, bulk transfer and remote synchronization remain | native-opening-type-packages.md; crates/os-storage/tests/opening_type_package.rs; crates/os-ui/src/desktop_tests/opening_type_package_tests.rs |
| A02.24 | Licensed original starter content | E2 | not started | Not implemented | — |
| A02.25 | Affected-instance update previews | E2 | partial | Preview reports affected instance and pinned-dimension counts and validates every affected host/component before enabling commit; no graphical side-by-side preview yet | native-opening-type-packages.md; crates/os-ui/src/desktop_tests/opening_type_package_tests.rs |
| A02.26 | Preserve project edits on update | E2 | partial | Explicit update keeps the destination type UUID and every instance parameter/pinned dimension; imported definition fields intentionally replace destination type fields. Selective merge of local type edits remains | native-opening-type-packages.md; crates/os-ui/src/desktop_tests/opening_type_package_tests.rs |
| A02.27 | Content rollback | E2 | partial | One document transaction covers new materials and type add/update, so undo/redo is atomic; cancellation, stale contexts and invalid preflight do not mutate the model. Failed regeneration rolls back the transaction. Savepoint recovery across process failure and catalog revisions remain | native-opening-type-packages.md; crates/os-ui/src/desktop_tests/opening_type_package_tests.rs; crates/os-storage/tests/opening_type_package.rs |
| A02.28 | No host-code expression execution | E2 | not started | Not implemented | — |
| P01.01 | Room/area boundaries | E1 | partial | Straight and circular wall centerlines and level-owned separators form faces with persistent logical IDs. Three or more boundaries, phase-aware chord geometry and both-DPI placement/save/undo tested; exact curve topology, two-boundary rooms and holes remain | native-rooms.md; os-geometry/tests/rooms.rs; os-storage/tests/room_separation_lines.rs |
| P01.02 | Separation lines | E1 | partial | Level-owned straight lines with snapped plan authoring, preview/commit, endpoint/body edits, crop-clipped graphics and selection; schema-18→19 migration and save/reopen covered. Native-window and print acceptance remain | native-rooms.md; os-storage/tests/room_separation_lines.rs; os-ui room separator pointer tests |
| P01.03 | Room/area identifiers | E1 | partial | Native room UUID, level, seed, unique-per-level number and editable name; type catalogs and general area entities remain | native-rooms.md; os-model/src/rooms.rs; os-ui desktop room test |
| P01.04 | Placement/enclosure diagnostics | E1 | partial | Click-to-place in a unique enclosed face; broken topology reports without blocking wall edits; Repair room boundary reassigns an unresolved room to an unoccupied face in its plan phase while preserving ID, properties and tags in one undo step | native-rooms.md; os-geometry/tests/rooms.rs; os-ui desktop room test |
| P01.05 | Area computation rules | E1 | partial | Centerline area in m², independent of crop. Complete curved boundary paths use analytic area in plans, schedules and sheet labels. Faces using partial paths retain chord area; exact curve intersections and finish-face/net area remain | native-rooms.md; os-geometry/tests/rooms.rs; os-ui desktop room test |
| P01.06 | Finish parameters | E1 | partial | Independent floor/wall/ceiling material UUIDs and finish codes; local Properties drafts commit in one UpdateRoom transaction. Room floor material can seed an editable, independent slab boundary snapshot from the resolved plan room. Reference validation, atomic removal rejection, history and frozen 34→35 migration/save-reopen. Resolved active-plan floor RGB fills respect crop and selection; unresolved rooms retain intent with no fill. Finish quantities and finish-face/net areas remain | native-rooms.md; native-floor-slabs.md; crates/os-model/tests/room_finishes.rs; crates/os-document/tests/rooms.rs; crates/os-storage/tests/room_materials.rs; crates/os-ui/src/plan_workspace/room_materials.rs; crates/os-ui/src/plan_workspace/floor_tests.rs |
| P01.07 | Room/area tags | E1 | partial | Native view-owned room tags have stable UUID references, live number/name, optional derived area in project units, placement/move, orphan diagnostics and history. General area tags, styles and print qualification remain | native-rooms.md; crates/os-ui/src/desktop_tests/room_tag_tests.rs; crates/os-model/tests/room_tags.rs; crates/os-storage/tests/room_tags.rs |
| P01.08 | Color fills/legends | E1 | partial | Active native plan paints subdued floor-material RGB inside resolved room polygons, clipped to crop beneath walls, room outlines/text/tags and selection. Live color edits refresh the fill; unresolved rooms retain codes/refs with no stale polygon/fill. Headless checks at 1280×800/100% and 1000×650/150%, including concave rings. Legends, rule-based color schemes, wall/ceiling fills and physical-print qualification remain | native-rooms.md; crates/os-ui/src/plan_workspace/room_materials.rs (room_material_plan_fill_crop_selection_live_color_and_unresolved_at_both_dpis; room_material_concave_and_large_rings_have_exact_fill_area) |
| P01.09 | Opening and linked-boundary treatment | E1 | partial | Hosted doors/windows remain boundaries through native host centerlines; linked/plugin boundary providers remain unavailable | native-rooms.md; os-ui/tests/openings.rs; os-ui desktop room test |
| P01.10 | Phase-dependent enclosures | E1 | partial | Native plan/RCP boundaries use physically present walls and room separators, including supported circular wall paths. Graphic filters leave enclosure topology and area intact. Room authoring uses the view phase. Room Finish rows resolve target-phase area and use the preceding phase for demolished rooms. Phase-scoped linked ceilings use the matching enclosure. Linked-model boundaries remain open | native-phases.md; native-rooms.md; crates/os-model/tests/room_boundary_phases.rs; crates/os-geometry/tests/room_phase_enclosures.rs; crates/os-ui/src/opening_schedule/rooms/tests.rs |
| P01.11 | Existing/new/demolished/temporary states | E1 | partial | Properties supports individual lifecycles and mixed door/window batches in one undoable edit. Demolish in native plans and split applies a wall and hosted openings in one transaction, or changes the door or window at the clicked symbol. Demolish selected handles 2–64 visible native walls, doors, and windows and applies each hosted dependency once. It preserves earlier demolition and rejects invalid selections or future hosted openings atomically. Drafts discard stale selection or document state; whole-batch validation rejects lifetimes outside the host wall's. Placement and copy assign the plan's phase and respect the host lifetime. Openings with disjoint physical lifetimes can share a station. Coexisting openings still require 1 mm separation. Atomic replacement, undo/redo and phase-scoped IFC round-trips are covered. Sections and IFC require a physical phase to represent overlapping historical alternatives. Plan graphics and opening schedules are phase-filtered | native-phases.md; native-hosted-openings.md; crates/os-model/tests/temporal_openings.rs; crates/os-document/tests/phases.rs; crates/os-ifc/src/writer/phase_tests.rs; crates/os-ui/src/desktop_tests/phase_tests.rs |
| P01.12 | Ordered phases | E1 | partial | Manage modal adds/renames/moves/deletes phases in one Apply batch with stable UUIDs, pinned first phase, reference protection and atomic renumbering; 4 focused real-egui phase tests and 62 desktop tests pass, including save/reopen, undo/redo, invalid edits, stale sessions and shortcut precedence; phase view context remains | native-phases.md; crates/os-storage/tests/phases.rs; crates/os-document/tests/phases.rs; crates/os-ui/src/desktop_tests/phase_tests.rs |
| P01.13 | Phase view filters/graphics | E1 | partial | The plan phase determines physical apertures. The graphic filter controls symbols and their snap, pick and annotation candidates. Complete, Existing + demolished, and New + demolished presets are available for renovation display. Demolished doors/windows retain dashed symbols and cease cutting the host. New-work filters preserve joins to existing walls. Split 3D follows the plan pin. Standalone named 3D views save All phases, Latest, or a pin with undo. Sections, linked elevations, and facades save the same choices for shared canvas, sheet, and PDF output. Phase-specific sections show dashed cut outlines for doors and windows demolished in the target phase when the host remains physical. Historical projection and other section demolition categories remain open | native-phases.md; native-elevations.md; native-sections.md; `plan/opening_section_tests.rs`; `plan/phase_tests.rs`, `desktop_tests/plan_phase_tests.rs`, `viewport/phase_scene/tests.rs`, `desktop_tests/split_phase_tests.rs`, `plan/opening_section_fill_tests.rs`; [evidence](native-phases.md#per-plan-phase-display-schema-45) |
| P01.14 | Phase schedules/tags | E1 | partial | Saved opening schedules expose effective creation and demolition phases as read-only columns on screen, sheets, vector PDF and instance CSV. Lifecycle sorts use project phase order, and saved filters match phase identity or no demolition. Existing target-phase eligibility still applies to the opening and its host. Native door and window tags show live creation phase, demolition phase or status for their owning plan on canvas, sheets and vector PDF. Custom lifecycle tag templates remain open | native-phases.md; native-opening-tags.md; crates/os-model/src/schedules.rs; crates/os-ui/src/opening_schedule.rs; crates/os-ui/src/desktop_tests/opening_tag_tests.rs |
| P01.15 | Linked-phase mapping | E1 | partial | Saved read-only native .osb attachments store source UUID, relative locator, accepted archive SHA-256, placement and ordered phase UUID pairs. Standalone and split 3D derive linked construction at the mapped phase with separate source picks. Reopen and undo restore matching sources, and changed archives require an explicit reload review. Floor plans, sheet viewports and vector PDF share read-only native wall, door, window, rectangular column and slab boundary strokes at each owning plan’s mapped phase, placement, range and crop. Linked columns and slabs use the plan phase filter and remain visible with walls hidden. Slab perimeters and opening loops clip edge by edge and stay outside host picking and snapping. Reflected ceiling plans and paper show read-only linked manual and source-room-backed ceiling perimeters and openings, with ceiling visibility, mapped phases, range and crop. Source-room resolution requires native boundaries within the source project. Linked straight stairs and hosted railings share native tread cuts, ascent arrows, rails and posts across the floor plan, sheet and PDF. The phase filter includes each railing only when its host stair is eligible. Linked straight ramps retain native range bands and ascent arrows in host floor plans, sheets and PDFs. Linked single-plane roofs retain openings and range boundaries with tessellation seams removed. Linked casework preserves source type envelopes and instance rotations with edge clipping. Both are read-only floor-plan and paper graphics. Linked curtain systems preserve clipped component outlines for panels and mullions, including when walls are hidden. Saved plans and RCPs can hide individual attachment instances for their canvas and sheet/PDF graphics. Hidden instances still participate in room bounding. Pinned and Latest sections share linked physical cuts with sheets and vector PDF. CutAndProjection solves depth and cut masks jointly across the host and accepted attachments, including mutually occluding source placements. Phased linked cuts carry per-instance source material colors and world-anchored hatches in both section display modes. Schema 98 adds Attachment and Overlay. Verified nested attachments compose poses and phase maps in floor plans, RCPs, standalone and split 3D, and physically phased sections. Per-view root hiding covers its descendants. Owner-relative archive verification, rejected cycles and changed child digests, repeated placements, and incomplete-tree paper guards have regression coverage. Schema 100 adds qualified nested room boundaries with per-edge level and phase mappings, dashed nested separators, distinct repeated placements and unresolved-source diagnostics. Ceilings authored inside a linked source resolve room enclosures from its verified propagating attachments in RCP, both phased section modes, their sheet/PDF output, and aggregate and mapped 3D. The linked-room regression checks a physical opening and distinct source picks. Paper composition requires resolved visible links. Schema 101 adds per-wall Room Bounding for existing and new native wall instances. Non-bounding walls retain their geometry and are omitted from host and linked enclosure topology. Opt-in linked walls and room separators enclose host rooms at mapped physical phases using elevation alignment, explicit level pairs or host-level exclusion. Linked separators appear as clipped dashed plan and paper references. Instance-qualified signatures are shared by plan placement, repair and Room Finish output. Saved opening schedules include read-only linked doors/windows from verified nested attachments at the composed phase. Repeated placements count separately. An unavailable source branch blocks the linked table and quantities across the schedule window, paper, and CSV readers. Room-backed ceilings follow qualified linked boundaries in RCP, sections and 3D with opening fit and source availability checks. Broader linked category/graphic controls remain open | native-rooms.md; native-phases.md; crates/os-ui/src/plan_workspace/linked_room_tests.rs; crates/os-model/tests/project_link_mapping.rs; crates/os-storage/tests/project_link_sources.rs; crates/os-ui/src/project_link_plan.rs; crates/os-ui/src/plan_workspace/linked_plan_tests.rs; crates/os-render/src/sheet.rs |
| P01.16 | Isolated option sets | E1 | not started | Not implemented | — |
| P01.17 | Option views/schedules | E1 | not started | Not implemented | — |
| P01.18 | Option membership | E1 | not started | Not implemented | — |
| P01.19 | Accept/merge alternatives | E1 | not started | Not implemented | — |
| P01.20 | Reject cross-option references | E1 | not started | Not implemented | — |
| P01.21 | Configurable reporting conventions | E1 | not started | Not implemented | — |
| S01.01 | Door/window schedules | E2 | partial | Saved model-owned Door/Window/All definitions, named picker, ordered configurable columns and ascending sort; live derived rows, transactional instance-name and eligible dimension edits, live placed sheet tables, filtered read-only quantity summary and separate instance/quantity CSV reports. Phase target/filter is schedule-owned; existing definitions migrate legacy-unphased and new schedules pin Latest. Custom fields and automatic sheet creation remain | `os-model/tests/schedule_phases.rs`; `os-storage/tests/schedule_phases.rs`; `os-ui/src/opening_schedule/csv_export/tests/phases.rs`; `docs/native-phases.md`; `docs/native-hosted-openings.md`; `docs/native-sheet-preview.md` |
| S01.02 | Room/finish/material schedules | E2 | partial | Project units apply to area and perimeter cells, summaries, calculations and sheet output. CSV stays metric. Saved RoomFinish definitions retain eight columns/default order, room sorts, live centerline area and opt-in perimeter column and sort, blank unresolved measurements/status, selection/navigation, resolved-area subtotal in the schedule window and sheet/PDF footer, plus instance CSV output. Schema 106/API 86 expands Room Finish to four grouping keys with shared nested count, area and perimeter totals on screen, paper/PDF and grouped CSV. Phase-aware definitions filter room lifecycle and derive boundary areas at the schedule target; demolished rows use preceding-phase topology. Legacy saved definitions remain unphased. Schema 35/API 16 adds independent material refs; each finish cell composes the live catalog name with its code. Material quantities, custom fields and automatic sheet creation remain | native-material-colors.md; native-rooms.md; native-phases.md; crates/os-ui/src/opening_schedule/rooms/tests.rs; crates/os-ui/src/opening_schedule/definitions/tests.rs; crates/os-ui/src/plan_workspace/sheet_tests.rs |
| S01.03 | Key schedules | E2 | not started | Not implemented | — |
| S01.04 | Annotation note blocks | E2 | not started | Not implemented | — |
| S01.05 | Sheet/view indexes | E2 | not started | Not implemented | — |
| S01.06 | Revision schedules | E2 | not started | Not implemented | — |
| S01.07 | Reusable legends | E2 | not started | Not implemented | — |
| S01.08 | Reusable model illustrations | E2 | not started | Not implemented | — |
| S01.09 | Typed shared/project fields | E2 | not started | Not implemented | — |
| S01.10 | Unit-aware calculated fields | E2 | partial | [Door and window schedule units](native-hosted-openings.md#door-and-window-schedule-units) format width, height and sill calculations after aggregation | Range and total tests cover built-in operations. General user formulas remain open. |
| S01.11 | Filters | E2 | partial | Saved Door/Window/All category selection followed by up to 32 typed AND rules: Name/Mark/Type/Level/Host text and full-precision Width/Height/Sill metre comparisons. Mark equality supports blank values to find marked or unmarked openings. Rust lowercase matching without accent/Unicode normalization. Draft add/edit/remove/reorder, validation/history, persistence and live schedule-window/sheet/PDF propagation. Schema 103 adds RoomFinish text filters for room identity, finishes and enclosure status, full-precision area/perimeter comparisons, and created/demolished phase predicates. Filtered rows and area subtotals are shared across desktop, paper and CSV. OR and nested predicates remain open | `crates/os-model/tests/schedule_filters.rs`; `crates/os-storage/tests/schedule_filters.rs`; `crates/os-ui/src/opening_schedule/definitions/tests/filters.rs`; `crates/os-ui/src/plan/phase_tests.rs`; `crates/os-ui/src/plan_workspace/sheet_tests/filters.rs` |
| S01.12 | Sort/group | E2 | partial | Saved Door/Window/All support up to four distinct ordered keys (Level, Kind, Type identity, Width, Height, Sill), exact effective numbers and deterministic ordering with saved instance sort/UUID ties inside groups. Mark sort uses lexical order with blanks last and stable UUID ties. Shared summary in UI, sheet/vector-PDF and quantity CSV. Room Finish supports four ordered keys drawn from level, name, finish fields and enclosure status. Empty keys preserve instance tables. Schema 105/API 85 saves independent row and per-key directions while retaining missing values last and stable ties. Schema 107/API 87 adds per-key headers, sibling spacing and subtotal visibility plus grand-total visibility. Schema 108/API 88 adds itemized group order with full-width headers and totals on sheets/PDF and flat instance export in the same order. Schema 109/API 89 adds a collapsed presentation with saved instance columns, Count, and schedule-wide mixed-value text on desktop, sheets/PDF and collapsed CSV. Schema 110/API 90 adds per-field mixed-value overrides and measurement calculations to collapsed views and their exports. Schema 111/API 91 adds custom headings, horizontal alignment and decimal precision for selected instance columns. Additional sort fields, heading rotation and conditional formatting remain open | `selected_keys_exact_values_identity_legacy_and_stable_order`; `two_group_keys_can_sort_in_opposite_directions_without_reversing_ties`; `schedule_sort_directions_report_room_instances_and_groups_independently`; `schedule_sort_directions_roundtrip_and_reject_old_schema_fields`; `four_schedule_group_keys_roundtrip_and_schema_105_directions_upgrade`; `itemized_room_groups_keep_instance_columns_and_order_in_paper_pdf_and_csv`; `itemized_openings_paper_and_csv_preserve_hosted_instances_and_group_direction`; `collapsed_room_columns_preserve_shared_values_count_and_safe_csv`; `collapsed_openings_distinguish_exact_dimensions_and_same_name_identities`; `custom_headings_and_precision_apply_to_itemized_and_collapsed_exports`; `aligned_cells_use_helvetica_advances_but_spanning_rows_stay_left` |
| S01.13 | Totals | E2 | partial | Read-only group counts, subtotals at each enclosing level and grand count after saved category/filters, including zero for empty grouped results. Same-name UUIDs and Legacy kinds remain distinct for Type grouping. Room Finish totals count matched rooms and sum resolved area and perimeter. Collapsed schedules support total, minimum, maximum and min–max on opening dimensions and resolved room area/perimeter using full-precision inputs. Formula-defined fields remain open | `filtered_committed_rows_and_paper_pdf_share_counts_and_report_overflow`; `configurable_summary_ui_paper_csv_parity_and_instance_bytes_unchanged`; `room_finish_grouped_csv_matches_sheet_and_preserves_instance_csv`; `room_finish_grouping_controls_save_and_undo_at_both_display_scales`; `four_room_group_keys_share_nested_subtotals_between_sheet_pdf_and_csv`; `four_room_group_keys_reorder_and_save_at_both_display_scales`; `formatted_room_groups_keep_headers_spacing_and_hidden_totals_on_paper_and_csv`; `room_group_formatting_follows_keys_and_undo_at_both_display_scales`; `collapsed_room_column_calculations_and_mixed_overrides_match_paper_and_csv` |
| S01.14 | Conditional formatting | E2 | partial | Schema 112/API 92 saves first-match RGB cell rules for text, exact measurements and lifecycle conditions. Instance, itemized and collapsed tables show fills on desktop and optionally on sheets/PDF. Collapsed calculated fields compare their precise values or range endpoints. Other grouped predicates require every member to match. CSV retains data values. Formula conditions and conditional formatting of quantity-summary tables remain open | `conditional_opening_cells_use_full_precision_and_first_matching_rule`; `conditional_room_cells_follow_collapsed_calculations_and_ignore_missing_measurements`; `conditional_rules_save_color_and_undo_at_both_display_scales`; `cell_fills_render_below_contrasting_text_and_reject_spanning_targets` |
| S01.15 | Key-driven defaults | E2 | not started | Not implemented | — |
| S01.16 | Linked-model rows | E2 | not started | Not implemented | — |
| S01.17 | Phase/option/view/sheet filters | E2 | partial | Saved opening and Room Finish schedules choose pinned or dynamic-Latest target plus five lifecycle filters; opening+host or room lifecycle controls row eligibility. Room areas resolve from physical target-phase boundaries, with preceding-phase topology for demolished-room rows; legacy definitions remain unphased. Shared UI, sheet/PDF and saved instance CSV rows; opening quantity CSV uses the same opening phase filter. Plan phase settings stay view-owned. Linked opening schedules compose target and lifecycle predicate phases through nested attachments. Schema 99 adds per-schedule visibility for direct and nested placements. Excluded branches are omitted from the schedule table, quantities and exports even if their source is unavailable. Design options and per-link view overrides remain open | `crates/os-ui/src/opening_schedule/csv_export/tests.rs`; `os-model/tests/schedule_phases.rs`; `os-model/tests/room_boundary_phases.rs`; `os-geometry/tests/room_phase_enclosures.rs`; `os-storage/tests/schedule_phases.rs`; `os-ui/src/opening_schedule/csv_export/tests/phases.rs`; `os-ui/src/opening_schedule/rooms/tests.rs`; `docs/native-phases.md` |
| S01.18 | Transactional editable cells | E2 | partial | Existing instance-name action plus saved Door/Window schedule Width/Height and Window Sill cell edits submit one validated `UpdateOpening`; typed values pin/reset inheritance, legacy values update in place, drafts cancel on stale context and committed values flow to live sheet/PDF rows. Saved Mark cells and live opening rows edit or clear instance Marks with the same guarded draft, one undo step, and live tag/sheet updates. RoomFinish cells and Door sill remain read-only | `opening_schedule.rs` (`numeric_schedule_cell_pointer_edit_opens_editor_and_enter_commits`, `typed_schedule_dimensions_pin_equal_inherit_and_follow_type_edits`, `legacy_window_schedule_edits_fields_and_door_sill_is_suppressed`, `invalid_numeric_edit_rolls_back_retains_draft_and_allows_correction`, `numeric_edit_cancel_escape_and_stale_schedule_or_session_never_commit`); `plan_workspace/sheet_tests.rs` (`saved_schedule_sheet_live_preview_pdf_history_overflow_and_stale_export`) |
| S01.19 | Read-only computed cells | E2 | partial | Room area/enclosure status, type dimensions, host level/wall and stable ID are derived from the current model and cannot be edited in the schedule | crates/os-ui/src/opening_schedule/rooms/tests.rs; `os-ui::opening_schedule::tests::resolved_rows_follow_type_history_and_archive_without_cached_data` |
| S01.20 | Source selection/highlighting | E2 | partial | Native opening schedule cells center the clipped opening symbol at the existing zoom in an eligible host-level floor plan. The active plan takes priority when its crop, range, phase and visibility show the opening. Default quantity rows and grouped opening schedule totals select the exact filtered independent instances across levels without changing the view. Room schedules retain source-level navigation. Opening navigation reports when no eligible plan shows the source | crates/os-ui/src/plan_workspace/opening_schedule_navigation_tests.rs; crates/os-ui/src/opening_schedule/rooms/tests.rs; crates/os-ui/src/opening_schedule/grouping/tests.rs; `row_click_selects_and_navigates_without_model_or_history_changes` at 1280×800/100% and 1000×650/150% |
| S01.21 | Schedule undo/validation | E2 | partial | Schedule definition create/configure/delete, instance-name edits and eligible opening dimension edits use validated document transactions; invalid drafts retain values without partial changes, no-op edits add no history, and Escape/Cancel/stale session/revision discard drafts | `os-document/tests/schedules.rs`; `os-ui::opening_schedule::definitions::tests`; `os-ui::opening_schedule::tests` |
| S01.22 | Column/header/border styling | E2 | not started | Not implemented | — |
| S01.23 | Repeated headings | E2 | partial | Each live segment repeats the numbered title and field headings with shared column widths, alignment and source-based colors. Repeating nested group labels remains open. | native-sheet-preview.md, os-render/src/sheet/tables.rs |
| S01.24 | Split tables | E2 | partial | Schema 114/API 94 adds direct Z breaks, bottom row grips, neighbouring segment merges and rebalancing to Split & Place. Cross-sheet changes share one undo step and repeated copies retain their order. Merging a source with copies remains open. | native-sheet-preview.md, os-ui/src/plan_workspace/sheet_layout/grip_tests.rs, os-storage/tests/sheet_tables.rs |
| S01.25 | Pagination after row changes | E2 | partial | Recompute live row ranges after additions, removals and filtering. Independent row limits include group bands and footer lines and preserve the last segment's remainder. Check frame fit after edits. Automatic additional sheets and group-aware breaks remain open. | os-ui/src/plan_workspace/sheet_layout/tests.rs, os-render/src/sheet/tables.rs |
| S01.26 | CSV encoding/units/loss reports | E2 | partial | Flat instance CSV bytes/order unchanged by grouping. Quantity CSV shares exact readable group/subtotal/grand labels and counts with UI/paper; empty grouped output has grand zero, empty ungrouped output is header-only. UTF-8, CRLF, quoting, formula mitigation, 16 MiB cap and preview/cancel/stale/no-clobber/explicit replacement remain. Saved RoomFinish instance CSV shares phase-aware sheet rows and blank unresolved area cells. CSV import, lossless interchange and live-All export remain open | `os-ui::opening_schedule::csv_export::tests`; `docs/native-hosted-openings.md` |
| S02.01 | Custom title blocks | E3 | not started | Not implemented | — |
| S02.02 | Custom sheet sizes | E3 | not started | Not implemented | — |
| S02.03 | Project/sheet metadata | E3 | partial | Draft editing of sheet number/name with checked live title block and one-step Apply; project metadata and custom title blocks remain | native-sheet-preview.md; os-model/src/sheets.rs; os-ui/src/plan_workspace/sheet_layout/tests.rs |
| S02.04 | Unique drawing numbers | E3 | automated-tested | Trimmed ASCII case-insensitive uniqueness is model-validated and checked in the draft; create and duplicate assign the next free A-series number; configurable numbering policy remains | native-sheet-preview.md; os-model/src/sheets.rs; os-ui/src/plan_workspace/sheet_layout/tests.rs |
| S02.05 | Placeholder sheets | E3 | partial | Native blank sheets reserve a number and support later drawing placement, schedule-only layouts and PDF/issue output; a distinct nonprinting placeholder registry remains | native-sheet-preview.md; os-ui/src/plan_workspace/sheet_layout/tests.rs; os-ui/src/plan_workspace/drawing_issues/tests.rs |
| S02.06 | Sheet browser organization | E3 | partial | Sorted sheet picker and searchable index with drawing-set filtering and direct navigation; folder grouping remains | native-sheet-preview.md; os-ui/src/plan_workspace/sheet_index.rs; os-ui/src/plan_workspace/sheet_layout/tests.rs |
| S02.07 | Sheet indexes | E3 | partial | Live number/name index with project-number and drawing-set order and paginated, filter-matched vector PDF; saved index placements remain | native-sheet-preview.md; os-ui/src/plan_workspace/sheet_index.rs |
| S02.08 | Batch sheet edits | E3 | partial | Batch number editing with preview validation, cancel, and one undo step; other metadata and layout batch operations remain | native-sheet-preview.md; os-ui/src/plan_workspace/sheet_layout/tests.rs |
| S02.09 | Place/align/rotate scaled viewports | E3 | partial | Draft placements with pointer resize and snapping, exact size/scale, multi-placement edge/center alignment and equal-gap distribution with whole-batch preflight and one-transaction Apply; rotation and guide grids remain | docs/native-sheet-preview.md; os-ui/src/plan_workspace/sheet_layout/tests.rs; os-ui/src/plan_workspace/sheet_sources.rs; os-render/src/sheet.rs |
| S02.10 | Viewport cropping | E3 | partial | Source Plan/Section/Elevation bounds and independent viewport frames clip the shared preview/PDF vectors; source-center and frame editing available, independent crop editor remains | docs/native-sheet-preview.md; os-ui/src/plan_workspace/sheet_layout/tests.rs; os-ui/src/plan_workspace/sheet_sources.rs; os-render/src/sheet.rs |
| S02.11 | Viewport titles | E3 | partial | Editable per-viewport title override or inherited source name with scale; full annotation styles remain | docs/native-sheet-preview.md; os-ui/src/plan_workspace/sheet_layout/tests.rs; os-ui/src/plan_workspace/sheet_sources.rs; os-render/src/sheet.rs |
| S02.12 | Guide grids | E3 | not started | Not implemented | — |
| S02.13 | Mixed scales | E3 | partial | Plan, two differently scaled linked elevations and section share one checked page; exact 1:50/1:100 mappings and deterministic vectors tested; external viewer/physical plot qualification remains | docs/native-sheet-preview.md; os-ui/src/plan_workspace/sheet_layout/tests.rs; os-ui/src/plan_workspace/sheet_sources.rs; os-render/src/sheet.rs |
| S02.14 | Sheet schedules/legends | E3 | partial | Up to 16 saved opening or Room Finish tables alongside multiple views, with content-sized placement, live rows, anchored fit, shared preview/PDF, one-transaction Apply and identity-preserving moves between sheets; live segments share rows across sheets. Legends and automatic page creation remain | docs/native-sheet-preview.md; os-ui/src/plan_workspace/sheet_layout/tests.rs; os-ui/src/plan_workspace/sheet_sources.rs; os-render/src/sheet.rs |
| S02.15 | Sheet duplication/view-copy rules | E3 | partial | Applied layouts can be duplicated with linked views or independent native floor plans and supported detailing, with one copy per distinct plan, preserved captions, remapped internal callouts, linked schedules and one undo step; independent non-plan view copies remain | docs/native-sheet-preview.md; crates/os-ui/src/plan_workspace/sheet_layout/tests.rs; crates/os-document/tests/plan_duplication.rs |
| S02.16 | Automatic cross-references | E3 | partial | Native rectangular plan markers link to enlarged or existing same-level floor plans; labels resolve live to detail/sheet numbers and feed the shared plan/sheet/PDF graphics path. Sections, elevations, external and custom-family references remain unsupported | native-callouts.md; crates/os-model/tests/callouts.rs; crates/os-ui/src/plan_workspace/callouts_tests.rs; crates/os-render/src/plan/callouts.rs; crates/os-render/src/sheet.rs |
| S02.17 | Placed/unplaced status | E3 | partial | Stable target viewport destinations resolve unique placements; Unplaced/Ambiguous are explicit, destination selection disambiguates, and issue preflight blocks unresolved or omitted destination sheets. Full revision-aware cross-reference workflows remain | native-callouts.md; crates/os-model/tests/callouts.rs; crates/os-ui/src/plan_workspace/drawing_issues.rs |
| S02.18 | Sheet/source navigation | E3 | partial | Flat sheet picker and explicit selected Plan/Section/Elevation source navigation; additions do not navigate or rearrange; bounded deduplicated source cache with stale/provider-failure rejection; cross-references remain | docs/native-sheet-preview.md; os-ui/src/plan_workspace/sheet_layout/tests.rs; os-ui/src/plan_workspace/sheet_sources.rs; os-render/src/sheet.rs |
| S02.19 | Atomic renumbering | E3 | automated-tested | Final-set uniqueness permits sheet number swaps and sequence changes with one undo/redo step; title block checks, draft isolation and collision rejection | native-sheet-preview.md; os-ui/src/plan_workspace/sheet_layout/tests.rs |
| S02.20 | Ordered sheet sets | E3 | partial | Persistent named sets with 1–100 unique sheets and explicit reorder controls; bounded A3 scope | native-sheet-preview.md; os-ui/src/plan_workspace/drawing_issues/tests.rs; os-storage/tests/drawing_issues.rs; os-render/src/sheet.rs |
| S02.21 | Package grouping | E3 | partial | Named set grouping and standalone per-issue bundles; enterprise package taxonomies remain | native-sheet-preview.md; os-ui/src/plan_workspace/drawing_issues/tests.rs; os-storage/tests/drawing_issues.rs; os-render/src/sheet.rs |
| S02.22 | Issue/revision metadata | E3 | partial | Persisted sequence/revision/description/date/recipients and issue state; sheet-specific revision policies remain | native-sheet-preview.md; os-ui/src/plan_workspace/drawing_issues/tests.rs; os-storage/tests/drawing_issues.rs; os-render/src/sheet.rs |
| S02.23 | Superseded/withdrawn sheet history | E3 | partial | A superseding issue links to an immutable prior package and preserves its original sheet list; per-sheet withdrawn/superseded status remains | native-sheet-preview.md; os-ui/src/plan_workspace/drawing_issues/tests.rs; os-storage/tests/drawing_issues.rs |
| I01.01 | Revision sequences | E3 | partial | Monotonic issue sequence per drawing set plus explicit revision label; project/sheet numbering policies remain | native-sheet-preview.md; os-model/tests/drawing_issues_contract.rs; os-ui/src/plan_workspace/drawing_issues/tests.rs |
| I01.02 | Project/sheet numbering policy | E3 | not started | Not implemented | — |
| I01.03 | View/sheet revision clouds | E3 | not started | Not implemented | — |
| I01.04 | Revision tags | E3 | not started | Not implemented | — |
| I01.05 | Revision descriptions/dates/recipients | E3 | partial | Validated issue-level description, ISO date and recipient list frozen in the manifest; project/sheet-specific policies remain | native-sheet-preview.md; os-model/tests/drawing_issues_contract.rs; os-storage/tests/drawing_issues.rs |
| I01.06 | Revision schedules | E3 | not started | Not implemented | — |
| I01.07 | Revision inclusion/exclusion | E3 | not started | Not implemented | — |
| I01.08 | Review/approve/issue transitions | E3 | partial | Draft→Review→Issued with explicit warning decisions and stale-review rejection; role-based approval/signatures remain | native-sheet-preview.md; os-ui/src/plan_workspace/drawing_issues/tests.rs; os-storage/tests/drawing_issues.rs; os-render/src/sheet.rs |
| I01.09 | Immutable issued revisions | E3 | partial | Issued record immutable through commands and subsequent history; issuance clears prior undo/redo explicitly | native-sheet-preview.md; os-ui/src/plan_workspace/drawing_issues/tests.rs; os-storage/tests/drawing_issues.rs; os-render/src/sheet.rs |
| I01.10 | Explicit superseding issues | E3 | partial | New issue can supersede an existing issued record without rewriting it; cloud/transmittal workflows remain | native-sheet-preview.md; os-ui/src/plan_workspace/drawing_issues/tests.rs; os-storage/tests/drawing_issues.rs; os-render/src/sheet.rs |
| I01.11 | Frozen model/view/template/link/plugin publish snapshot | E3 | partial | Frozen existing A3 geometry at one checked document/provider revision; source/view/provider versions and source digest captured; linked models remain | native-sheet-preview.md; os-ui/src/plan_workspace/drawing_issues/tests.rs; os-storage/tests/drawing_issues.rs; os-render/src/sheet.rs |
| I01.12 | Issue drawing/revision manifest | E3 | partial | Portable versioned manifest with ordered sheets, provenance, revision metadata and warning decisions | native-sheet-preview.md; os-ui/src/plan_workspace/drawing_issues/tests.rs; os-storage/tests/drawing_issues.rs; os-render/src/sheet.rs |
| I01.13 | File hashes and publish settings | E3 | partial | SHA256 of PDF and canonical manifest, A3 vector output; signing/custom publish settings remain | native-sheet-preview.md; os-ui/src/plan_workspace/drawing_issues/tests.rs; os-storage/tests/drawing_issues.rs; os-render/src/sheet.rs |
| I01.14 | Recorded warnings/acknowledgments | E3 | partial | Explicit recorded decisions for font/supported-scope warnings and room boundary diagnostics; broader preflight catalog remains | native-sheet-preview.md; os-ui/src/plan_workspace/drawing_issues/tests.rs; os-storage/tests/drawing_issues.rs; os-render/src/sheet.rs |
| I01.15 | Immutable issued artifact archive | E3 | partial | Standalone immutable-by-application no-clobber bundle; native register save separate, external filesystem changes detectable by hashes | native-sheet-preview.md; os-ui/src/plan_workspace/drawing_issues/tests.rs; os-storage/tests/drawing_issues.rs; os-render/src/sheet.rs |
| I01.16 | Historic issue reproduction | E3 | partial | Archived bytes reopened/verified without live regeneration; in-app raster PDF viewer and archive relocation picker remain | native-sheet-preview.md; os-ui/src/plan_workspace/drawing_issues/tests.rs; os-storage/tests/drawing_issues.rs; os-render/src/sheet.rs |
| I01.17 | Broken-reference preflight | E3 | partial | Model and sheet validation block missing source views/schedules before issue; general linked references remain unsupported | native-sheet-preview.md; os-ui/src/plan_workspace/drawing_issues/tests.rs |
| I01.18 | Stale-result preflight | E3 | partial | Pending pages bind to document session/revision and provider activation IDs; linked sources and broader caches remain | native-sheet-preview.md; os-ui/src/plan_workspace/drawing_issues/tests.rs |
| I01.19 | Missing font/link/plugin preflight | E3 | partial | Unsupported WinAnsi text and unavailable provider geometry fail closed; embedded/font substitution and linked-source diagnostics remain | native-sheet-preview.md; os-ui/src/plan_workspace/drawing_issues/tests.rs; os-storage/tests/drawing_issues.rs |
| I01.20 | Duplicate sheet number preflight | E3 | partial | Global sheet-number validation blocks an invalid model before publishing an issue package | native-sheet-preview.md; os-model/tests/drawing_issues_contract.rs; os-ui/src/plan_workspace/drawing_issues/tests.rs |
| I01.21 | Unplaced required view preflight | E3 | not started | Not implemented | — |
| I01.22 | Temporary-state preflight | E3 | not started | Not implemented | — |
| I01.23 | Dimension-override preflight | E3 | not started | Not implemented | — |
| I01.24 | Clipping/overflow preflight | E3 | partial | Strict issue drawing checks viewport, title-block, stroke and text extents before clipping. Opening leaders on uncropped plans and oversized source crops have bounded paper clips. Off-viewport leaders and label overflow still block issue. Non-A3 output and broader external qualification remain | native-sheet-preview.md; os-render/src/sheet.rs; os-ui/src/plan_workspace/drawing_issues/tests.rs |
| I01.25 | Blocking scale/geometry/reference faults | E3 | partial | Sheet/view validation and bounded drawing/PDF generation reject invalid scale, geometry or references atomically; full production preflight remains | native-sheet-preview.md; os-render/src/sheet.rs; os-ui/src/plan_workspace/drawing_issues/tests.rs |
| X01.01 | Vector-first PDF | E3 | partial | Shared drawing and vector PDF support a single A3 landscape page. The 1:40 curved lobby sheet was rendered and inspected with Poppler, including four tags and nine distances. The stacked bays sheet keeps wall cuts and opening symbols above slab fills on both floor plans. Gallery also prints a saved gray door swing from Entry, without copying its annotation. The exported 9 m width measures 120 mm at 1:75 and 180 mm in the 1:50 elevation. Physical-scale verification and broader viewer checks remain | native-sheet-preview.md; os-render/src/sheet.rs; os-ui/src/plan_workspace/sheet_tests.rs |
| X01.02 | Explicit raster fallback | E3 | not started | Not implemented | — |
| X01.03 | Searchable lawful embedded text | E3 | partial | Helvetica/WinAnsi text is searchable and unsupported characters fail closed; fonts are not embedded and licensing review remains | native-sheet-preview.md; os-render/src/sheet.rs |
| X01.04 | Font substitution | E3 | not started | Not implemented | — |
| X01.05 | PDF weights/fills/transparency | E3 | partial | Basic vector weights and fills are emitted; transparency and office style mapping remain | native-sheet-preview.md; os-render/src/sheet.rs |
| X01.06 | PDF hyperlinks/bookmarks | E3 | not started | Not implemented | — |
| X01.07 | Page boxes/orientation/mixed sizes | E3 | partial | One A3 landscape MediaBox is tested; alternate page boxes and mixed orientations/sizes remain | native-sheet-preview.md; os-render/src/sheet.rs; os-ui/src/plan_workspace/sheet_tests.rs |
| X01.08 | Single/combined exports | E3 | partial | Bounded ordered multipage vector PDF (1–100 A3 pages) as a live drawing-set export or an issued package with a frozen manifest | native-sheet-preview.md; os-ui/src/plan_workspace/drawing_issues/tests.rs; os-storage/tests/drawing_issues.rs; os-render/src/sheet.rs |
| X01.09 | Saved ordered export sets | E3 | partial | Ordered-set issue bundle publication with atomic no-clobber destination; broader export batch policies remain | native-sheet-preview.md; os-ui/src/plan_workspace/drawing_issues/tests.rs; os-storage/tests/drawing_issues.rs; os-render/src/sheet.rs |
| X01.10 | Parameter-based output naming | E3 | not started | Not implemented | — |
| X01.11 | Background export progress/cancel | E3 | not started | Not implemented | — |
| X01.12 | Atomic complete-package publishing | E3 | partial | Same-directory synced no-clobber complete ZIP publication after transition reservation; failed/interrupted publication leaves document unchanged; native-project save remains separate | native-sheet-preview.md; os-ui/src/plan_workspace/drawing_issues/tests.rs; os-storage/tests/drawing_issues.rs; os-render/src/sheet.rs |
| X01.13 | Native platform printing | E3 | not started | Not implemented | — |
| X01.14 | Print size/margins/orientation | E3 | not started | Not implemented | — |
| X01.15 | Print color/monochrome | E3 | not started | Not implemented | — |
| X01.16 | Print scale and preview | E3 | not started | Not implemented | — |
| X01.17 | Fit-to-page warning | E3 | not started | Not implemented | — |
| X01.18 | PDF/image underlays | E3 | not started | Not implemented | — |
| X01.19 | Underlay page/calibration/rotation/crop/reload | E3 | not started | Not implemented | — |
| X01.20 | Vector underlay snapping | E3 | not started | Not implemented | — |
| X01.21 | Raster limitation diagnostics | E3 | not started | Not implemented | — |
| X01.22 | Declared DWG versions/entities | E3 | not started | Not implemented | — |
| X01.23 | Declared DXF versions/entities | E3 | not started | Not implemented | — |
| X01.24 | CAD layers/colors/line types/hatches | E3 | not started | Not implemented | — |
| X01.25 | CAD blocks/text/font mapping | E3 | not started | Not implemented | — |
| X01.26 | CAD units/coordinates/paper/model space | E3 | not started | Not implemented | — |
| X01.27 | CAD external-reference packaging | E3 | not started | Not implemented | — |
| X01.28 | Independent CAD validation | E3 | not started | Not implemented | — |
| X01.29 | Native/IFC/CAD live links | E3 | not started | Not implemented | — |
| X01.30 | Relative link paths/shared coordinates | E3 | not started | Not implemented | — |
| X01.31 | Pin/reload/unload/replace links | E3 | not started | Not implemented | — |
| X01.32 | Nested-link/cycle policy | E3 | not started | Not implemented | — |
| X01.33 | Link visibility/missing diagnostics | E3 | not started | Not implemented | — |
| X01.34 | Portable linked packages | E3 | not started | Not implemented | — |
| X01.35 | Stable references across reload | E3 | not started | Not implemented | — |
| X01.36 | Snapshot versus live-link versions | E3 | not started | Not implemented | — |
| X01.37 | Translator licensing/redistribution approval | E3 | not started | Not implemented | — |
| X01.38 | Two independent PDF viewers | E3 | not started | Not implemented | — |
| X01.39 | Physical plot scale measurement | E3 | not started | Not implemented | — |
| X01.40 | Permissioned third-party roundtrip fixtures | E3 | not started | Not implemented | — |
| T01.01 | Single-writer ownership locks | E3 | not started | Not implemented | — |
| T01.02 | Lock expiry policy | E3 | not started | Not implemented | — |
| T01.03 | Read-only open | E3 | not started | Not implemented | — |
| T01.04 | External-change detection | E3 | not started | Not implemented | — |
| T01.05 | Deliberate writer handoff | E3 | not started | Not implemented | — |
| T01.06 | Recoverable backups | E3 | not started | Not implemented | — |
| T01.07 | Self-hosted worksharing ADR | E3 | not started | Not implemented | — |
| T01.08 | Editor identity | E3 | not started | Not implemented | — |
| T01.09 | Ownership/borrowing | E3 | not started | Not implemented | — |
| T01.10 | Atomic synchronization | E3 | not started | Not implemented | — |
| T01.11 | Conflict resolution | E3 | not started | Not implemented | — |
| T01.12 | Team permission checks | E3 | not started | Not implemented | — |
| T01.13 | Audit history | E3 | not started | Not implemented | — |
| T01.14 | Recoverable local work | E3 | not started | Not implemented | — |
| T01.15 | Concurrent model/annotation/view/sheet/content edits | E3 | not started | Not implemented | — |
| T01.16 | Host/dependent conflicts | E3 | not started | Not implemented | — |
| T01.17 | Undo after another user sync | E3 | not started | Not implemented | — |
| T01.18 | Interrupted-connection recovery | E3 | not started | Not implemented | — |
| T01.19 | Stale ownership recovery | E3 | not started | Not implemented | — |
| T01.20 | Crash/restart/central restore | E3 | not started | Not implemented | — |
| T01.21 | Version mismatch handling | E3 | not started | Not implemented | — |
| T01.22 | Federation distinct from shared editing | E3 | not started | Not implemented | — |
| T01.23 | Read-only review | E3 | not started | Not implemented | — |
| T01.24 | Portable project/issue archives | E3 | not started | Not implemented | — |
| T01.25 | Offline installer | E3 | not started | Not implemented | — |
| T01.26 | Qualified OS/hardware matrix | E3 | not started | Not implemented | — |
| T01.27 | Controlled upgrades | E3 | not started | Not implemented | — |
| T01.28 | Project-preserving uninstall | E3 | not started | Not implemented | — |
| T01.29 | Admin content/plugin versions | E3 | not started | Not implemented | — |
| T01.30 | Keyboard shortcuts | E3 | partial | Existing desktop keyboard/DPI checks; not full platform qualification | os-ui desktop_tests; docs/ui-design-guide.md |
| T01.31 | High-DPI/multi-monitor qualification | E3 | partial | Existing desktop keyboard/DPI checks; not full platform qualification | os-ui desktop_tests; docs/ui-design-guide.md |
| T01.32 | Accessible focus/contrast | E3 | partial | Existing desktop keyboard/DPI checks; not full platform qualification | os-ui desktop_tests; docs/ui-design-guide.md |

## Cross-cutting architecture and acceptance obligations

| ID | Requirement | Status | Evidence / dependency |
| --- | --- | --- | --- |
| ARCH.01 | Persistent object distinctions and stable schemas/dependencies | partial | Model schema 4 adds building-scoped straight grid entities with validated references, commands/history and frozen migration tests; typed plan settings remain version 1. See architectural-grids.md; native grid tools and drafting/content/library distinctions remain |
| ARCH.02 | Model/view/paper coordinate transforms and tolerance policy | partial | Horizontal world/view/screen transforms and pan/zoom tested; paper transforms and production precision qualification remain |
| ARCH.03 | Shared deterministic semantic 2D representation | partial | Bounded UUID-bearing polygon/line IR, room faces/labels and matching room picking; screen/output adapters, curves and style system remain |
| ARCH.04 | Cut/projected/symbolic graphics and override precedence | partial | Native prism cut/projected/depth roles and deterministic ordering; symbolic/category/template behavior remains |
| ARCH.05 | Revision/style/font/content/plugin/link-aware cache keys | partial | Native plan consumption checks session/model/view/settings and derives room faces from revision-bound same-level walls; style/font/content/plugin/link participation remains |
| ARCH.06 | Targeted regeneration and bounded background work | partial | Opt-in Editor uses bounded v2 workers and invalidates plugin meshes conservatively across revisions; transitive dependencies are tested, but targeted plugin caching, visible desktop controls and plan regeneration remain |
| ARCH.07 | Discard stale document/view replies | partial | V1/v2 Wasm worker session/model/view and generation checks tested in wasm_transport.rs and generic_commands.rs; desktop/plan pipeline not yet integrated |
| ARCH.08 | Frozen validated issue snapshots | partial | Schema71/API52 ordered A3 issues freeze checked PDF/manifest bytes, source/view/provider versions, warnings and SHA256; atomic standalone publication and durable issue history boundary. Full links/CAD/printing/approval authority remain. See native-sheet-preview.md; os-ui/src/plan_workspace/drawing_issues/tests.rs; os-storage/tests/drawing_issues.rs |
| ARCH.09 | Transactional annotation/sheet/content/schedule edits | partial | Saved schedule definitions, opening instance-name/dimension edits and schedule-table placement/removal use validated undoable document commands; annotation/content transactions and full runtime acceptance remain | `os-document/tests/schedules.rs`; `os-storage/tests/sheet_tables.rs`; `os-ui/src/plan_workspace/sheet_tests.rs` |
| ARCH.10 | Unknown plugin payload preservation and migration | partial | Model/storage extension tests, frozen envelope fixture, read-only UI, atomic core migration proposals; plugin-owned executable migration dispatch and full B/C installation acceptance remain |
| ARCH.11 | Callable content/tag/snap/graphics/schedule/export/preflight providers | not started | Existing model/transaction foundations do not establish this full requirement |
| ARCH.12 | Independent Rust SDK and Wall/column installation workflow | partial | Separately locked Rust Wasm Wall and column copied to installation directories; probes verify descriptors, checked worker geometry, native Wall/extension create/edit/delete/history and absent-plugin reopen. See native-wall-plugin.md. General SDK packaging and complete installed desktop authoring acceptance remain |
| ARCH.13 | Plugin deadline/cancellation/disable lifecycle | partial | Worker cancellation/result deadlines and unload/reload tested; compiler/desktop manager integration and full runtime acceptance missing |
| ARCH.14 | 2D plugin pointer/work-plane/preview/cancel/commit contracts | partial | plugin-plan-contract-design.md specifies context/gesture/snap/graphics validation and D acceptance; no callable 2D provider or wire DTO yet |
| ARCH.15 | Two-wall snapped exact-input split-view acceptance | partial | Bundled and independently installed Wall routes verify exact 4 m/3 m perpendicular walls, endpoint snap, split selection/edit, undo/cancel, save/reopen; installed-route host-fallback Cut/Projected picking and shifted-level visibility also pass. Guest-supplied graphics, native-window inspection and broader D failure matrix remain (native-pointer-walls.md; installed-wall-pointer-ui.md) |
| ARCH.16 | Cross-view shared identity/selection and single-action undo | partial | Shared room UUID in plan and browser, one undo per room edit. [3D opening picks](native-3d-visibility.md) and [committed host resize](native-wall-edits.md#foyer-partition-in-split-view) preserve opening IDs. 3D room graphics and broader cross-view categories remain |
| ARCH.17 | Persist plan cut ranges and verify late inactive-view replies | not started | Existing model/transaction foundations do not establish this full requirement |

## Later site and 3D work

These capabilities are tracked separately from the E1–E4 production gates.

| ID | Capability | Evidence | Remaining scope |
| --- | --- | --- | --- |
| L1 | Advanced site modeling | Open | Editable terrain, survey and contour import, grading and cut/fill checks |
| L2 | 3D design and presentation | Partial. [Temporary selection boxes and linked floor cutaways](native-selection-box.md) support local selection, six grips, exact edits and aligned top views. | Persisted boxes and cameras, arbitrary tilt, walkthroughs, conceptual massing, material previews and sun/shadow studies |

## Production release gates

| Gate | Status | Missing required evidence |
| --- | --- | --- |
| G1 | not started | New multi-storey and renovation reference projects; create/check/issue/revise/archive native workflows; no architect sign-off required |
| G2 | partial | Existing prism/IFC/depth tests only; architectural geometry, annotations, independent outputs, physical plots and approved tolerances missing |
| G3 | partial | Atomic save/corruption tests exist; checkpoint/restore UI, crash/disk/network/sync/publish failure matrix and clean-machine archive tests missing |
| G4 | not started | Approved hardware/project budgets, p95 measurements, memory bounds, five eight-hour scripted sessions per profile |
| G5 | not started | Agreed topology/concurrency, conflict/restore and declared CAD/PDF/plot/second-workstation checks |
| G6 | partial | Unsafe lint, bounded Wasm spike, dependency audit; expanded fuzzing, dependency redistribution review, installer integrity, SDK/support/maintenance owner and full documentation remain |

Historical hosted-opening evidence increment: schema 50→51 adds nullable per-instance
Start/End side-lite inheritance/pinning. `lite_handedness_tests.rs` covers Door
and Window plan flips, draft-only properties, commit/undo/redo, and rendering at
both tested display profiles. The plan opening/endpoint tests cover copy,
rehost, and mirror preservation. Storage migration and model validation
evidence is listed in `native-hosted-openings.md`.

Wall endpoint editing passed the nine bundled headless egui cases at both
display profiles. The installed endpoint case passed with a freshly built
independent Wall guest. See [native wall edits](native-wall-edits.md#compact-wall-gesture-controls).

Architecture and Modify | Walls now preserve the same plan canvas bounds.
The two display profiles verify this directly, and the desktop suite again
passes the hosted opening placement, resize, rehost, and spacing cases.
The all-feature desktop library run recorded 603 passed, 9 failed, and
7 ignored. The section callout failure passed on an isolated rerun.

A follow-up kept exact wall inputs reachable during toolbar wrapping,
excluded projected sills and overhead headers from cut wall-face picks,
and framed crop handles when they were too close to the canvas edge.
All 15 focused desktop tests and the installed Wall endpoint test passed.
The subsequent full workspace run recorded four desktop library failures
and one layered-wall integration failure.

Later acceptance distinguishes cut and overhead geometry for layered walls,
copied walls, and ramps. The plan and section callout draw tools now wait for
the current parent drawing, and the target-crop shortcut uses the ordinary
crop handles. Plan duplication covers orphaned linear and arc-length
dimensions independently of UUID ordering.
The all-feature workspace run passed 1,520 tests with no failures and eight
ignored. Strict workspace Clippy, formatting, and whitespace checks passed.

Paired-casement increment (M01.10 / M01.30 / M02.01, schema 83→84): typed
rectangular windows on straight native hosts have two independently posed
outward sashes, a fixed center mullion, Start/End plan-pose selection, exact
numeric angle editing, and family accessories attached to either sash. Pair
angles persist in one instance state and commit through the existing opening
transaction/history path. Schema and package migrations advance old family
definitions while rejecting new pair semantics in older payload versions.
Type edits, plan type assignment, and package replacement can reset
incompatible poses with explicit consent. Bounded IFC4 preserves paired casement
layout, mullion properties, and both authored angles. Off-center pairs require the
effective width to match the type width.
Focused evidence is in `crates/os-ui/src/plan_workspace/opening_pose_tests.rs`,
`crates/os-geometry/src/openings.rs`,
`crates/os-storage/tests/paired_casements.rs`, and the model/family tests. This
is partial E1 coverage: curved hosts, custom profiles, collision handling,
animation and general family authoring/interoperability remain.

Bounded IFC4 exports the supported door and window components as
closed filling tessellations. Import checks those meshes against regenerated
native solids and accepts earlier files with bodyless fillings. The independent
IfcOpenShell gate checks authored pose metadata and filling bounds and volumes
in addition to wall cutouts. Supported typed fillings preserve panel and frame
material IDs, names, density and opaque RGB through IFC4 type constituents and
surface styles. Supported homogeneous straight walls preserve direct material
assignments and opaque RGB on the wall prism, including shared host and filling
material identity. Typed openings also preserve construction depth, frame width
and depth, and window pane defaults and instance pins. Sidelight geometry,
editable dimensions, side pins and a dedicated Lite material round-trip with
the supported primary panel operations. Supported accessory profiles, material
assignments and moving attachments round-trip through checked filling solids.
Project Length and Scalar parameters, exact formulas and opening type/accessory
bindings round-trip with evaluated IFC properties and retained instance pins.
Unplaced door and window types retain their editable type data and bindings
without placeholder wall openings or fillings.
Straight architectural grids retain their building, names, IDs and directed
extents using IFC grid families or labeled standard annotation geometry.
Horizontal floor slabs preserve their outline and void loops, level offset,
thickness and material through IFC4 swept solids.
Construction phase identities, order, and wall/slab/door/window creation and
demolition assignments round-trip. Native phase views and filters remain
outside this exchange.
Supported straight-wall openings also retain exact Start/End clearance locks,
with placement checks and native settlement after reimport.
Unjoined straight
compound walls preserve ordered layer sets, material references, flips and
full-depth hosted cuts. General editable family semantics, cut patterns,
per-layer IFC solids and interactive viewer
qualification remain outside this exchange evidence.

## Work sequence and next evidence

1. Complete B/C without enabling data-losing external elements: preservation, versioned generic SDK including 2D contexts, worker lifecycle, extension envelopes and independently built examples.
2. Complete D's actual plan/split-view workflow and independent 2D plugin acceptance before E1–E4.
3. Implement and verify every E1–E4 capability and G1–G6 gate; resolve owner profile/license/translator/support choices before qualification or publication.

[Opaque file decision](decisions/0007-opaque-container-files.md) addresses container bytes; [semantic envelope decision](decisions/0009-semantic-extension-envelopes.md) now adds bounded plugin payload preservation. Keep source-backed evidence current as each workflow lands. Initial classifications above are conservative and do not replace requirement-by-requirement completion audits.
