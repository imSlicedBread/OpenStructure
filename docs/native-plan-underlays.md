# Saved plan underlays

Use an underlay to coordinate an upper window with a door below, check
where a ceiling stops or compare another storey with the active floor.
It belongs to one floor plan or reflected ceiling plan. A reference level
can be above or below the active level and needs no plan of its own.

## Coordinate two floors

1. Open **Gallery** in the [stacked bays example](native-hosted-openings.md#try-stacked-bays).
   Look for the gray swing of **D01** below the center window **W12**.
2. Open **Plan settings**. Choose **Underlay base** in the active
   building. **Underlay top** starts at the next higher level. Choose
   a higher limit to include a mezzanine, or **Unbounded** to include
   everything above the base. The highest base defaults to **Unbounded**.
3. Choose **Look down** for the floor-plan cut or **Look up** for the
   reflected ceiling cut. **Look up** includes ceilings when **Show
   ceilings in reflected views** is enabled.
4. Use **Apply plan settings**. **Cancel plan settings** or Escape discards
   the draft. Choose **No underlay** and apply to clear the reference.
   Each change can be undone and redone in one step.
5. To move the door, edit it in **Entry**. The gray reference on **Gallery**
   and its viewport on **A102** refresh with the model. The sample's
   opening lock separately controls the position of **W12**. Clearing the
   underlay leaves this lock intact.

For a precise pick on another floor, use [Align opening](native-hosted-openings.md#align-across-floors).
Its teal reference uses another saved floor plan and lasts for the command.
The gray reference cannot intercept ordinary picks, grips, pans or snaps.
Enabling it leaves the 3D model unchanged.

## Drawing rules and limits

[Temporary isolation](native-temporary-visibility.md) suppresses the
gray reference until reset. Hiding individual elements leaves the
reference intact. Neither action changes the underlay on a sheet.

- The level IDs fix the lower and upper boundaries. Moving a level changes
  its height. Inserting another level between the two keeps the chosen
  upper boundary. Missing levels, mixed buildings and inverted limits
  invalidate the transaction.
- The worker uses the active plan's origin, rotation, phase, category
  visibility and model crop. It clips the original strokes to the crop
  without adding an edge along the crop boundary. Instance hiding
  retains its existing restriction to the associated level.
- OpenStructure uses the native floor cut at 1.2 m or the reflected
  ceiling cut at 3 m above the base, clamped to the upper limit. The
  band uses physical extents, so elements spanning multiple storeys can
  appear. This is a horizontal projection with a fixed cut.
- Native walls, doors, windows, slabs, roofs, columns, casework, stairs,
  ramps, railings and curtain geometry use the native drawing paths.
  The reference keeps outlines and overhead dashes. It omits fills,
  annotations, grids, room data, external provider drawings and further
  underlays. The limit is 10,000 visible reference strokes per view.
- Plan, paper preview and vector output draw these lines after slab fills
  and before the active walls and opening symbols. The underlay has one
  muted color. User controls for weight and halftone, hidden-line removal
  between storeys, arbitrary snap acquisition and linked-model underlays
  remain open.

## Verification

- [Model tests](../crates/os-model/tests/plan_underlay.rs) cover stable
  upper levels, foreign buildings and invalid references.
- [Storage tests](../crates/os-storage/tests/plan_settings.rs) migrate
  a schema 118 two-storey project, exercise both directions and reject
  malformed records. See [file compatibility](file-format.md).
- [Desktop tests](../crates/os-ui/src/plan_workspace/plan_underlay_tests.rs)
  drive headless egui at 1280×800 with 100% scaling and 1000×650 with
  150% scaling. They check the modal, active picks and snaps, pan,
  history, visibility, phase, rotation, cropping, ceiling direction,
  changing geometry and sheet composition.
- [Renderer tests](../crates/os-render/src/sheet.rs) cover revision,
  session and view identity, nesting, clipping and provider isolation.
  The [A102 example](native-sheet-preview.md#two-floor-plans-and-an-elevation)
  exercises save, reopen, a 350 mm door move and undo. Its rendered A3
  vector sheet shows the reference swing and six active tags. Native
  window inspection and physical printing remain open.

The workflow reference is Autodesk's [Create an Underlay](https://help.autodesk.com/cloudhelp/2026/ENU/Revit-DocumentPresent/files/GUID-77184183-E245-4F3B-8486-617E9A9FB296.htm).
