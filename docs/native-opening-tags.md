# Native door and window tags

Model schema 31 adds persistent, view-owned tags for hosted native doors and
windows. Schema 41 adds four persisted label presets and schema 85 adds Mark.

## Project units

**Full**, **Type and dimensions** and **Dimensions only** show effective
width × height in the saved [project units](plan-wall-edit-gestures.md#save-project-units).
Temporary screen units leave these labels unchanged. Type and instance
edits, including [schedule edits](native-hosted-openings.md#door-and-window-schedule-units),
update the same tag in plans and printed sheets. Marks, names and phase
labels keep their original text.

## Behavior

- A tag associates one opening UUID with one floor-plan view UUID and a world-XY
  label position. At most one tag for an opening may exist in a given view.
- To place one, select a door or window hosted on the active plan's level and
  invoke **Opening Tag**, then click its label position. Existing tags can be
  selected and dragged; the Properties position field also moves a tag.
- The label is derived at render time from current opening data. The Properties
  selector offers `Full` (instance · type/Legacy · dimensions), `Instance name`,
  `Type and dimensions`, `Dimensions only`, and `Mark`. Edits to the instance
  name, type name, mark, or effective dimensions update the relevant label
  while preserving tag identity.
- A removed opening, missing host, invalid opening, or opening rehosted to a
  different level leaves the tag in place and displays an orphan diagnostic.
  Tags are not silently rebound to another opening. An orphan can still be
  selected, inspected, moved, or deleted; it has no leader.
- Leaders are derived from each model snapshot: the host wall centerline at
  the first-jamb offset plus half the resolved opening width, transformed into
  the owning plan plane. The saved world-XY label position remains the target.
  Opening moves, effective width/type edits and Rehost update the source without
  editing the tag. The leader itself remains derived and does not add persisted
  geometry.
- Committed tags and placement/drag previews draw one straight leader to the
  nearest side of the visible label box. A source inside or effectively touching
  the box produces no leader. Leaders are clipped to the crop and canvas; an
  anchor outside the crop hides both label and leader. Picking remains badge-only,
  and leaders add no snap targets or changes to opening center move/snapping.
- Placement and movement are crop-checked and preview before commit. Drafts are
  guarded by view context, document session/revision and provider signature;
  Escape and stale contexts do not apply a partial edit. A committed operation
  is one undoable document transaction.
- Tags appear in the plan drawing and sheet output. Sheets use a centered,
  bounded paper label box with an explicitly positioned baseline and inset text
  clip. The leader stops at that box, outside the text clip, and is emitted as a
  clipped vector path before vector text in PDF. Long labels remain bounded.
  A tag-only plan remains renderable when its opening geometry is gone.

## Opening tags on issued sheets

Ordinary plan tags use the PDF font's measured width to size the label
and stop the leader outside it. A small minimum box keeps short marks
readable. The maximum width still limits long labels. Strict export checks
linework and text against the viewport before bounding paint clips to the
sheet. A visible tag on an uncropped plan can print without a model crop.
A leader beyond the frame or text too wide for the label still blocks
issue. See [the lobby example](native-hosted-openings.md#try-the-curved-lobby).

## Phase labels

Select a door or window tag and choose **Created in**, **Demolished in**, or
**Phase status** in Properties. The creation and demolition presets display the
project phase name. An opening with no demolition phase shows **No demolition**.
The status uses the tag's owning plan target. A plan without a phase target
shows **No target phase**.

Phase renames and lifecycle edits update the live label on the canvas, linked
sheet, and vector PDF. Applying a preset keeps the tag UUID and placement and
creates one Undo step. Existing tags keep their saved preset on migration.

The focused checks passed 19 model, history, and storage tests and 37 UI
tests. Desktop coverage uses 1280×800/100% and 1000×650/150%, including the
last preset in the compact popup and matching canvas, sheet, and PDF labels.
The schema 92 all-feature workspace run passed 1,799 tests with 9 skipped.

## Marks and sequential numbering

Set **Mark** on a selected door or window in Properties and choose **Apply
mark**. An empty field clears the mark. To display the identifier, pick the
**Mark** label preset on a tag or add **Mark** to a saved opening schedule.
Click a saved schedule's Mark cell to edit it directly, or use **Edit mark** on
a row in the live schedule. Instance names and type names remain separate fields.
For doors and windows supported by the native IFC4 exchange, the Mark travels
on the filling's IFC Tag attribute. See [hosted IFC exchange](ifc-roadmap.md#bounded-hosted-opening-contract).

Enable **Number on placement** while placing or copying an opening to assign the
next `D-001` or `W-001` style mark for that kind. The sequence continues above the
highest matching numeric mark in the project across types and levels. You can
seed it by setting a matching mark manually. With **Tag on placement** enabled,
the same transaction creates a tag that displays the new Mark.

Desktop tests at 1280×800/100% and 1000×650/150% cover manual editing, live
schedule cells, repeat numbering, and undo and redo for the opening, mark, and
tag together. Storage tests cover the schema 84 upgrade and save/reopen with a
marked opening, a Mark tag, and a saved schedule.

### Renumber existing openings

Open **View → Opening tags → Renumber openings…** in a floor plan. Choose doors
or windows and preview the current and proposed marks for all visible openings
of that kind or for the selected openings. Set the prefix, starting number,
minimum number of digits, and either left-to-right or top-to-bottom order.
Use **Reverse** to number from the other end.

The sequence uses the saved plan orientation. It skips marks held by other
openings of the same kind across the project, including hidden openings and
openings on other levels. Existing marks within the batch can be reassigned.
Apply commits the preview in one undo step and refreshes live tags and
schedules. Cancel or Escape leaves the marks as they were.

After selecting openings through **Entire project** or a schedule quantity
row, choose **Properties → Renumber marks across project…**. Choose doors or
windows to preview that kind from the selection, including hidden openings
and openings on other levels. The sequence sorts levels from lowest to
highest elevation, with level IDs breaking elevation ties. Within each
level it uses project X/Y coordinates and opening IDs to break position ties.
**Reverse** reverses the full sequence. Same-kind marks outside the batch
remain reserved. The command also works from 3D.

Desktop tests at 100% and 150% scaling cover collision skipping, custom prefixes
on selected openings, stale and canceled previews, repeat without changes,
live tags and schedule cells, and undo and redo.

### Review duplicate marks

Expand **Review duplicate marks** in Schedules to find marks shared by multiple
doors or multiple windows. The review uses the same uppercase comparison as
renumbering and includes openings on every level, regardless of the current
schedule filters or view visibility. **Select instances** selects the independent
openings in the duplicate group so they can be inspected or renumbered together.
The review leaves the marks and undo history untouched until you edit them.

## Tag on placement


While placing or copying a door or window in a floor plan, enable **Tag on
placement** in the plan controls. Click to place or draw the opening width as
usual. Each successful placement creates a live tag and its opening in one
undo step. The option starts off for each tool session and stays on for repeats
until you turn it off or exit the tool.

The tool fits the label and leader within the saved annotation bounds and avoids
other opening tags. If the tag cannot fit, the placement stays uncommitted. Move
to a different position or turn the option off to place an untagged opening.

Desktop coverage at 1280×800/100% and 1000×650/150% checks repeat placement for
both categories, drawn width, copying, and one-step undo and redo. It also
checks that a tag that cannot fit leaves a first-time opening, type, geometry,
and history untouched.

## Tag all untagged openings

Open **View → Opening tags → Tag All Untagged…** in a floor plan. Choose
**All visible openings** or **Selected openings** and check the categories
to include. Choose a separate label preset for each opening category.
For example, use **Mark** for doors and **Dimensions only** for windows.
Both default to **Full**. Each proposed label uses its own target's data.

Check **Rooms** to include rooms in the same batch. The scope choices
then read **All visible elements** and **Selected elements**. Clear
**Include room area** for a number and name label with area at the room
seed. Room tags use the saved [project units](native-rooms.md#room-measurement-units).
To tag only rooms, clear **Doors** and **Windows**.

Review the proposed and skipped counts and the plan preview. Choose
**Apply opening tags** (**Apply tags** with rooms enabled) to commit all
categories in one undo step. Escape or Cancel discards the preview.

Room proposals require a resolved enclosure and a seed in the model crop.
They try the seed and nearby interior anchors, reserving the seed for the
separate area readout when needed. Existing and proposed room badges
reserve space before new opening labels are placed. The search can skip
crowded rooms. Review long labels and other annotations on the sheet.

The preview follows the saved view's range, phase, visibility, and model crop.
An opening already tagged in the view keeps its existing tag, including when
that label is outside the crop. Placement uses the view scale and annotation
bounds, and reports candidates it cannot place. New tags use the existing live
label and leader behavior and appear in the plan and sheet.

The desktop acceptance test exercises the batch at 1280×800/100% and
1000×650/150%. It covers selection scope, hidden and cropped symbols,
existing off-crop tags, cancellation, stale preview, repeat, one-step history,
and complete labels and leaders on a composed sheet. All 11 opening-tag
desktop tests and the annotation-crop renderer test passed.

## Automatic leader placement

**Tag All Untagged**, **Tag by Example** and **Tag on placement** try
positions on both sides of the host wall. At the saved view scale, they
check each straight leader from the opening center to the edge of its
printed label. A candidate is rejected if its leader crosses or touches
another leader, runs through another badge, or places a badge on an
existing leader. The batch reserves the opening centers before placing
room or opening labels. Room tag placement in the batch also respects
existing opening leaders.

The search keeps existing anchors fixed. When no candidate fits, batch
placement counts the item as skipped. **Tag on placement** keeps the
opening uncommitted so you can move it or turn off tagging. Manual tag
moves remain unrestricted by this search.

The layout uses the sheet label widths for opening tags and estimates
room label extents. Screen badges have pixel limits, so changing zoom
can change apparent overlaps. Check the printed view after changing
label text or view scale. The search does not move existing tags to fix
earlier conflicts, bend leaders or account for every drawing annotation.

## Tag by example

Select a visible opening tag in the floor plan and choose **Tag by Example…**
in Properties. Preview tags for visible openings of the same kind using the
example's saved label preset. Use the target checklist to choose which openings
to include. Each tag resolves its own opening's live data.

Enable **Update existing tags** to apply the preset to tags already in the
view. Their anchor positions and identities stay the same. Labels that would
overlap another tag or exceed the annotation bounds are skipped. Apply commits
all additions and updates in one undo step. Escape or **Cancel opening tags**
discards the preview.

Desktop acceptance at 1280×800/100% and 1000×650/150% covers target-kind and
visibility filtering, an empty target list, opt-in updates, a stale example,
live target labels, and one-step undo and redo.

## Storage and plugin compatibility

The required `opening_tags` model map was added in schema 31. Schema 41 adds the
required `label_preset` enum. The explicit 40→41 migration sets existing tags
to `Full`, rejects an ambiguous preexisting preset, advances native entity
headers and validates atomically. Tests cover frozen schema-40 migration,
ambiguity, malformed input, and non-default preset save/reopen. The tag
introduction used API 12 / schema 31. The Mark preset and saved opening marks
use native full-model API 65 / schema 85. Generic plugin API 2 and container 2
retain their formats. See
[file format](file-format.md) and [plugin API](plugin-api.md).

Schema 92 and native full-model API 72 add the phase label presets. Migration
preserves previously saved tag choices. The preset is persisted, and its phase
text is resolved from the current model and owning plan.

## Evidence and limitations

Focused coverage includes model resolution/uniqueness/serialization and all
four label presets for typed/legacy doors and windows; document
atomicity/history/invalidation/orphan behavior; explicit 30→31 and 40→41
storage migrations and preset save/reopen; and nine desktop-egui acceptance
tests. Desktop cases run
at 1280×800/100% and 1000×650/150% and cover placement, live labels, select and
drag, ordinary canvas panning, cancellation, invalid release, stale drafts,
crop, duplicate rejection, Browser/Properties access, orphan retention,
overlap with a wall endpoint, and one-step history. Leader checks include exact
painted placement/drag previews, badge-only picking, opening move, effective
width/type change, Rehost, rotated plan coordinates, an oblique host, crop, and
orphan badge retention with no painted leader. The typed-window test asserts
source positions `(1.45, 0)`, `(1.5, 0)` after widening, and `(2.5, 3)` after
Rehost while preserving the saved tag. Three render tests cover all four box
sides, corners, overlap/touch omission, crop/canvas clipping, orphan behavior,
sheet text clipping, and exact vector-PDF path coordinates before text.

Leader increment checks (2026-09-27; no full-workspace test claim):

- `cargo test -p os-ui --lib opening_tag --locked --offline --quiet`:
  9 passed, 0 failed, 0 ignored; all nine exercise both DPI profiles.
- `cargo test -p os-model -p os-document -p os-storage --test opening_tags
  --locked --offline --quiet`: 6 passed, 0 failed, 0 ignored (2 per crate).
- `cargo test -p os-render --locked --offline --quiet`: 64 passed,
  0 failed, 0 ignored, including the three leader geometry/sheet tests.
- `cargo test -p os-ui --lib plan_workspace::opening_tests --locked --offline
  --quiet`: 33 passed, 0 failed, 0 ignored, including existing center move,
  snapping, jamb resize and Rehost acceptance.
- `cargo clippy -p os-render -p os-ui --all-targets --all-features --locked
  --offline -- -D warnings`: passed.
- `cargo fmt --all -- --check` and `git diff --check`: passed.

Label-preset increment checks (2026-09-27):

- `cargo test -p os-model --test opening_tags --locked --offline`: 4 passed.
- `cargo test -p os-storage --test opening_tags --locked --offline`: 3 passed.
- `cargo test -p os-ui --lib opening_tag --locked --offline`: 9 passed at
  1280×800/100% and 1000×650/150%; selection, preview, identity, move,
  undo/redo and plan/sheet/vector-PDF labels are checked.
- `cargo test --workspace --all-features --locked --offline`: passed.
- `cargo clippy --workspace --all-targets --all-features --locked --offline
  -- -D warnings`: passed.
- `cargo fmt --all -- --check` and `git diff --check`: passed.

This increment supplies four fixed label presets and automatic straight
leaders. Arbitrary element/material tags, custom label templates, configurable leaders and tag
families/styles, annotation schedules,
native visual qualification and physical print acceptance remain open. Native
review still needs to confirm leader/text appearance at both DPIs, crop-edge
labels, and sheet/PDF font appearance and physical print output. Automated egui
shapes and PDF operator assertions do not replace that review. This increment
does not add generic plugin-authored pointer gestures or change IFC behavior.
