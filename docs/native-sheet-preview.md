# Native sheet preview and vector PDF

## Coordinated A3 sheet

Open a named Plan, Section or straight-wall Elevation and choose **New sheet from
view**. The persisted A3 landscape page is 420 × 297 mm; the next unused A-series
number starts at A101. Its first viewport links to the active source. Plans start
at the navigation camera center; Sections and Elevations use their source bounds.

Choose **New blank sheet** from the **Sheets** menu to start without a source
view. The new A3 sheet opens with its frame and title block. You can reserve its
number, add a drawing later, or place schedules directly. Title-only and
schedule-only pages support preview, vector PDF and frozen drawing issues.

Open **Sheet index** from the **Sheets** menu to search live sheet numbers and
names. The project list sorts numeric runs in sheet numbers, so A2 precedes A10.
Filtering to a drawing set keeps its defined sheet order. Select a result to
open it directly, including title-only and schedule-only sheets.
Enter a PDF path and choose **Export index PDF** to print the filtered list as
numbered A3 pages. The export repeats the column headings on each page and
preserves the index order. Existing files require explicit replacement.

**Add linked view** places an existing named Plan, Section or Elevation in the
layout draft. Up to 64 viewports are supported. Adding never changes existing
frames, source links, placement UUIDs, scales or titles. A new viewport starts at
(210,120) mm with a 100 × 65 mm frame; overlaps are reported until the user moves
or resizes frames. Duplicate placements of a source share its checked drawing.

Select a placement with the picker or on paper. Drag its frame to move it; drag
the bottom-right square to resize it. Viewport and schedule frames snap to
nearby placement edges, centers and printable margins within six logical pixels.
A move can align either edge or the center. A resize aligns the right and bottom
edges while holding the top-left corner. Guides show the active alignment during
the drag. Hold Alt to bypass snapping. Exact fields edit paper center, width and
height in mm, source center in metres, scale denominator and title override.
An empty title inherits the source name. Source centers use plan-plane coordinates
for Plans and station/absolute elevation for Sections and Elevations. At 1:100,
one source metre maps to exactly 10 paper mm; at 1:50 it maps to 20 mm.

For exact alignment, select a reference viewport or table and open **Align
placements**. Check the placements to move, then choose an edge or center.
Only the chosen axis moves. The editor keeps each frame's size and rejects the
whole alignment if any frame would overlap or cross the printable bounds.
**Apply layout** commits the aligned draft in one undo step.

With at least three placements, use **Distribute horizontally** or **Distribute
vertically** in the same dialog. The reference and checked frames participate.
The first and last frames along the chosen axis stay fixed, and the interior
frames move to equalize edge-to-edge gaps. Frame sizes and positions on the
other axis stay the same. An overlap or lack of space rejects the whole change.

**Apply layout** validates the entire draft and commits one UpdateSheet transaction.
Undo/redo restores the complete arrangement. Until Apply, the model, history and
3D scene are unchanged. **Reset layout draft** or Escape discards it. Document
session/revision, sheet selection or provider activation changes invalidate a
draft; source definition changes are document edits and also invalidate it.
Navigation occurs only through the selected placement's **Edit source plan**,
**Edit source section**, or **Edit source elevation** action, which discards any
unapplied draft. Return using the sheet picker.

New edits reject overlapping frames, invalid/missing sources, invalid scales,
and crossings of the 8 mm border or bottom 48 mm title-block reservation.
Historical single-viewport sheets retain their existing renderer/storage
contract; opening an old sheet does not rewrite its layout or schema.

Edit **Sheet number** and **Sheet name** to preview the title block before
applying the draft. The number must be unique after trimming spaces and ignoring
ASCII case, and both values must fit the printed title-block cells. **Apply
layout** saves the new metadata with any placement edits in one undo step.
Metadata-only changes preserve existing placement bounds, including older
full-page viewports. Live callout labels refresh after Apply. Previously issued
packages keep their recorded sheet metadata.

For a multi-sheet change, open **Renumber sheets** from an applied layout.
Enter the final numbers, then choose **Apply numbers**. A swap such as A101 ↔
A102 succeeds because uniqueness is checked across the final set. Invalid or
duplicate numbers block the whole batch, including conflicts with untouched
sheets. Cancel or Escape discards the draft. One undo restores all prior numbers.

On an applied layout, **Duplicate sheet layout** creates and opens a new sheet
at the next unused A-series number. It keeps the sheet name, paper bounds,
viewport scales and detail numbers, with fresh identities for the sheet and each
placement. The copy links to the same drawing views and saved schedules, so
source edits still reach both sheets. Sheet sets and issued packages are
unchanged. Undo removes the copy in one step.

If an automatic callout currently resolves to a unique viewport on the original
sheet, choose an explicit destination for the callout before duplicating. This
keeps the existing reference stable when the second placement is added.

Choose **Duplicate with plan copies** to give the new sheet independent native
floor plans and their supported detailing. Repeated placements of a plan share
one new view. Printed viewport titles stay the same. Model elements and schedule
definitions remain shared. Section, elevation and other placements still link
to their source views. Copied plan callouts point to the new placement when their
original destination was copied on the same sheet. Other callouts keep their
original references. One undo removes the sheet, copied plans and detailing.

## Live saved schedules

Choose a saved door/window or Room Finish schedule and **Add saved schedule to
sheet**. Repeat to place up to 16 tables, as space permits. The first table uses
(18,178)–(402,238) mm when that frame fits the table and is free. Otherwise, and
for additional tables, the editor sizes the frame to the live content and looks
for a free position from the top of the page down and from left to right. When
there is no room, Add reports the problem and leaves the draft intact.

Select a table by number and saved schedule name in the placement picker or on
the paper. Drag its frame to move or resize it, or edit its left/top/right/bottom
bounds. **Remove placement** removes the selected frame from the draft. Apply
commits all placement changes together. Tables can appear with or without views.

To transfer a saved table or viewport, select it on an applied layout and choose
**Move placement to sheet**, then choose a destination sheet number. The frame
keeps its paper coordinates and its link to the saved schedule or source view.
If those coordinates overlap a destination placement or cross the reserved paper
area, move the frame before retrying. Both sheets update in one undo step.

Rows, columns, order and heading resolve from the current saved definition at
each page build. Opening edits refresh the plan, linked elevations/section and
table together after their checked drawings regenerate. Room Finish rows retain
the existing live area, catalog-name/finish-code and unresolved-enclosure behavior;
material renames reach both preview and PDF.

A Room Finish schedule with an Area column includes a footer for the resolved
area subtotal and, when applicable, the unresolved room count. Each footer line
uses a full-width row and adds 6 mm to the required height. Increase the
placement height manually or select the table and choose **Fit schedule to
content**. Fit uses the renderer's minimum width and height for the live
title, columns, rows and footer, keeping the top-left corner in place. A fit
that overlaps another placement or crosses the paper frame or title block is
rejected. Use **Apply layout** to save the fitted frame in one undo step.

Every row must fit its assigned frame. Excess height, wide headings or cells,
unsupported WinAnsi text and output budget overruns block publication.
Text uses fixed 2.5 mm typography and conservative 1.05-em character advances.
Reduce columns or shorten names in the schedule editor when necessary.

### Split a schedule across sheets

Choose a saved schedule and **Split & Place**, or select an applied whole
table and use **Split selected** to reuse its first placement UUID and anchor.
The active sheet starts first. Select sheets in the desired order, or use
**Add column on this sheet** for side-by-side segments. Select a sheet again
to remove its entries. The preview lists the sheet, row range and frame size
for each segment. Set the common left and top in paper millimetres.
Additional columns on a sheet have a 6 mm gap.

- **Split evenly** balances all displayed lines, giving extra lines to the
  first segments. Reserve space for future rows in each frame (default two).
- **Custom height** assigns whole 6 mm lines below 14 mm of repeated title
  and column headings. The last segment takes all remaining lines, including
  totals. Its initial frame grows if necessary.

**Place segments** checks every affected page before saving a single undo
step. Escape discards the proposal. Stale layouts, empty initial segments,
collisions and title-block overlap prevent placement. The sheet opens at
the first segment. Existing frame move, transfer, resize and fit tools work
independently on each segment. **Fit schedule to content** fits that slice
at its current anchor.

Preview, ordered drawing sets, issue preflight and vector PDFs use the same
row ranges and numbered titles. The whole schedule determines column widths.
Group labels, subtotals, blank rows and Room Finish footer lines each occupy
one line. Cell backgrounds stay attached to their source rows. A sheet copy
repeats the same segment. Removing the last copy of an order redistributes
its rows across the remaining orders. A lone segment shows the entire table.

When rows change, the existing frames stay fixed. A segment can become empty
and retain its headings. If rows or text outgrow a frame, enlarge it or use
Fit before publishing that page. The editor does not create extra sheets,
keep groups together at page breaks or repeat group labels automatically.
CSV continues to cover the unsplit schedule.

Tests in `sheet_layout/tests.rs`, `sheet_layout/split.rs`,
`os-render/src/sheet/tables.rs` and `os-storage/tests/sheet_tables.rs`
cover desktop controls, row redistribution, totals, PDF marks and archive
migration. The door tests exercise cancellation, one-step undo/redo, additions
and removals at 1280×800/100% and 1000×650/150%. The oversized window test
checks that the two-page PDF contains all 60 window names once in schedule
order. The Room Finish test verifies atomic rejection when a subtotal would
cross the title block and live area changes after moving a partition.

The interaction follows Autodesk's
[split and place workflow](https://help.autodesk.com/cloudhelp/2022/ENU/Revit-DocumentPresent/files/GUID-6FD9B25B-C8F7-46EA-A7B9-0994E7B499EA.htm).

### Edit breaks on the sheet

Select a whole table or a segment on the sheet. The blue grips appear in
the editor only. They stay off the printed page.

- Click **Z** at the right edge to split the visible rows in half. Drag it
  vertically to choose a different break. The new segment goes beside the
  selected one when there is space. Split again to add another segment.
- Drag the **bottom dot** up to pass rows to the following segment, or down
  to bring rows back. The dot follows the last printed row. The square at
  the corner still resizes the paper frame. The last segment takes the
  remaining rows and has no dot.
- Drag the **four arrows** above a segment onto the preceding or following
  segment on the same sheet to merge them. The destination keeps its position
  and identity. Remove other copies of the dragged segment before merging.
- Choose **Balance rows** to distribute all lines evenly again.

A manual edit fixes the current capacities of earlier segments. The preview
updates the affected frames and their copies together. If a continuation
would overlap a drawing or the title block, the attempted change is rejected.
Escape during a drag restores the draft as it was before the press. Use
**Apply layout** to save the affected sheets in one undo step. A reset or
document change discards pending layout edits.

See Autodesk's [schedule break controls](https://help.autodesk.com/cloudhelp/2025/ENU/Revit-DocumentPresent/files/GUID-E122E017-CFC1-4FF5-9405-81956998101A.htm)
and [adjacent segment merging](https://help.autodesk.com/cloudhelp/2025/ENU/Revit-DocumentPresent/files/GUID-AAF57C5C-EB5B-4BE1-9A5E-59CB1B5CCFBB.htm).
Desktop coverage lives in `sheet_layout/grip_tests.rs`. Automatic addition of
continuation sheets and keeping groups together are still open.

## Checked graphics and export

The paper preview and PDF consume the same composed SheetPage vectors, with an
independent mapping, crop and clip for every viewport, source titles/scales and
one page frame/title block. Geometry comes from current checked PlanDrawing
snapshots. Sheets with three or more viewports reserve the bottom 7 mm of each
frame for its clipped title/scale caption; model graphics clip above that footer,
without changing the scale or model center. Captions that cannot fit the frame
width fail explicitly. One/two-view title placement remains unchanged. Multi-view
sheet names/numbers must also fit their reserved title-block cells.
Geometry includes provider-owned plan graphics. Sources deduplicate by view
and context, not placement count. The auxiliary cache uses one native derivation
lane and one sequential bounded provider lane, not one worker per viewport;
active model-view lanes remain separate. Obsolete workers drain before replacement
and cannot publish. Missing/incomplete provider output blocks export, including
for a Plan that is not the active model view; no native-only substitute is used.

**Export vector PDF** is enabled only for a checked, applied layout. Choose a
path and confirm export; existing destinations require explicit replacement.
Pending confirmation is invalidated if the sheet/document/provider context or
checked vectors change, or if a draft is edited. A synced same-directory temporary
file is atomically persisted. Export does not save the project or alter its dirty
state. Mark, point, text and PDF-byte budgets remain enforced.

In **Drawing sets and issues**, select a drawing set, enter a **Drawing set PDF
path**, then choose **Prepare drawing set PDF**. Confirm to write one vector
PDF in the set's defined page order. This uses each applied sheet's checked
preview and supports cover sheets and schedule-only pages. Preparing the PDF
does not create or issue a drawing record. A layout draft, document edit or
provider change invalidates pending confirmation. Existing files require
explicit replacement.

## Opening tags and linear dimensions

The [curved lobby](native-hosted-openings.md#try-the-curved-lobby) has a
1:40 floor plan on A101. Its two jamb chains, one overall dimension and
four opening tags resolve from the live model. For linear dimensions on
plans without an annotation crop, the sheet centers the horizontal text
along each measured span and offsets it clear of the dimension line.
Reversing the witness order leaves the paper position unchanged.

Strict output checks visible geometry against the available paper area
before restricting leader clips to the viewport. Text inside a label uses
the existing Helvetica advances. The viewport and title block retain their
conservative overflow checks. Tests in `crates/os-render/src/sheet.rs`
exercise uncropped plans, oversized source crops, overlong labels,
off-sheet leaders and horizontal, vertical and oblique dimension text.

## Two floor plans and an elevation

[Temporary hide and isolation](native-temporary-visibility.md#saving-a-change)
affect the interactive plan only. Preview and PDF use saved visibility.
Use **Apply hides to view** to save supported exclusions before issuing.

The [stacked bays example](native-hosted-openings.md#try-stacked-bays)
places two 1:75 floor plans and a 1:50 street elevation on A102.
The [saved underlay](native-plan-underlays.md) places the entry swing
in gray beneath the upper center window. Only the upper floor's tags
and dimension string appear on the Gallery plan. Floor and ceiling fills
print before the reference strokes, cut walls and symbols. This keeps
wall outlines, door swings and windows visible across a full slab.
`plan_slabs_never_mask_wall_cuts_or_opening_symbols_in_preview_and_issue`
checks the order in the sheet preview and strict PDF preparation.

Poppler rendering of the A3 example showed the six opening marks and
the two seven-span dimension strings. The vector coordinates gave 120 mm
for each 9 m plan width and 180 mm for the facade. The 1 m entrance
measured 13.333 mm in plan and 20 mm in elevation. With the reference
enabled, the Gallery viewport had 127 gray strokes. Entry and Street
elevation had none. Reopening the project and exporting with the final
build reproduced the A3 PDF byte for byte. Physical print verification
remains open.

## Automated evidence and limits

`sheet_layout::tests` exercises a plan, two differently scaled elevations,
section and opening schedule at 1280×800/100% and 1000×650/150% through real egui
frames: visible Add/Apply/source controls, frame move/resize, draft immutability,
exact layout values, no automatic rearrangement, one-step history, save/reopen,
live door-width refresh in every source and table, and identical prepared PDF
bytes. It also covers Escape, stale drafts, bad scales/sources, overlap/border/
table-fit rejection and draft export rejection. Exact numeric values are supplied
to the draft in the harness; independent keyboard-entry usability qualification
is still outstanding. The two-table test runs at both display scales and checks
that Add preserves existing frames, rejects a full layout, includes both
headings in preview and PDF, and applies the sheet in one undo step.
The alignment test covers viewport movement, schedule resizing, transient guides,
the Alt override and one-step Apply at both display scales.
The transfer test uses the sheet menu and verifies placement identity, exact
bounds, overlap rejection, and undo/redo across both sheets.

`sheet_sources::tests` covers duplicate-source caching, obsolete-worker drainage,
session/revision rejection and inactive-plan provider failure. Existing
`sheet_tests` retain single/combined sheet, live schedule/filter, room finish,
atomic writing and navigation regression coverage. Render tests verify exact
mixed-scale mappings, clipping, deterministic multi-view output and bounds.

This is not a full production sheet/print system:

- Fixed A3 landscape sheets. Viewport rotation, an independent crop editor,
  guide grids and custom title blocks remain open.
- Elevations still derive from one straight wall, not whole-building occlusion.
- Each segment must fit its frame. Automatic sheet creation and legends remain open.
- Standard Helvetica/WinAnsi searchable vector text; fonts are not embedded.
  No independent native-window, external PDF-viewer or physical plot-scale
  qualification is claimed.

Manual schedule breaks use schema 114 and native API 94. Whole tables retain their
placement UUIDs and omit segment metadata. Historical schema 13→14 sheets and
16→17 schedule placements remain documented in [file format](file-format.md).

```powershell
cargo test -p os-render --lib sheet::tests
cargo test -p os-ui --lib --all-features sheet_
```

## Frozen ordered drawing issues (schema 71 / native API 52)

Choose **Drawing sets and issues** on an open sheet. Create a named set, add
existing sheets, and use the up/down controls to persist its paper order. Sets
contain 1–100 unique sheet IDs (up to 100 sets). **Apply set name** commits the
name draft. Set edits use ordinary atomic commands and undo/redo.

Enter revision, description, an explicit `YYYY-MM-DD` date, and semicolon-separated
recipients, then **Create draft issue**. The draft copies the set's current order.
Sequence numbers advance within the set; after an issued record exists,
**Create superseding draft** links the correction to the latest issued record.
Existing issued metadata is not rewritten. Revision clouds and sheet-specific
revision numbering policies are outside this increment.

**Preflight all sheets** waits for checked graphics for every source in the set.
It validates one document session/revision and provider activation signature,
rejects missing/invalid viewports, duplicate numbers, unavailable or stale
provider/native graphics, layout overlaps, frame/title-block crossings, schedule
and text overflow, and additional viewport clipping. Geometry is inspected before
paper clipping discards it, including stroke extents and caption footer space.
An explicitly configured source crop remains intentional. This stronger preflight
also applies to historic single-viewport layouts; the ordinary live preview keeps
its existing clipping behavior. Dirty layout drafts must be applied or reset.

The review lists nonblocking font/limited-geometry warnings and available room
boundary diagnostics. Enter a decision for **each** warning, then **Accept review**.
The manifest records the warning text and decision. Review is bound to the frozen
PDF bytes, source-model SHA256, source session/revision, schema/API/application
versions, per-sheet source view settings revisions, provider software/API versions,
and provider activation identities. Editing the document or changing providers
invalidates pending publication. Reopening a project preserves Review metadata,
but pending PDF bytes are session-local: create a new draft and preflight again.

Choose a new `.osissue` path and **Issue frozen package**. The bounded standalone
ZIP contains ordered multipage vector `drawings.pdf`, canonical `manifest.json`,
and `integrity.sha256` with SHA256 of both entries. A same-directory temporary
file is fully written and synced before no-clobber publication. Existing bundles
are never overwritten. Document validation and history-memory reservation happen
before publication; write failure leaves model, revision, events and history
unchanged. After successful publication the Issued record is immutable, and
undo/redo is explicitly cleared at this durable issue boundary. Later model edits
remain undoable and cannot remove the issued record. Save the native project to
persist its issue register; bundle publication and native-project save are separate
operations. An interruption after publication can leave a complete standalone
bundle before the native register is saved, never a partially visible bundle.

**Read archived bundle** checks the archived PDF/manifest digests against the
selected issued record and displays its original ordered sheet list. It never
regenerates from live sources. Extract `drawings.pdf` with a ZIP viewer to open it
in a PDF viewer. The reader also accepts a moved standalone bundle through the
storage API, without the original model or providers. Missing/corrupt archives
fail explicitly. SHA256 detects altered bytes; it is not a digital signature or
filesystem write-protection guarantee against external programs.

Limits: A3 landscape and existing geometry only, 100 pages, 32 MiB bundle and
2 MiB manifest; the vector writer has a 64 MiB aggregate output budget. PDF text
remains Helvetica/WinAnsi without embedded fonts. CAD, printer drivers, custom
paper, revision clouds, linked-model packaging, signed approvals, and full Revit
parity are not claimed. Focused evidence lives in
`os-ui/src/plan_workspace/drawing_issues/tests.rs`,
`os-storage/tests/drawing_issues.rs`, and `os-render/src/sheet.rs`.
