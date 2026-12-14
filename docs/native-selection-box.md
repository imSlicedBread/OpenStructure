# Floor cutaways and selection boxes

## Compare a plan with the building

Open `outputs/courtyard-studios-restored.osb` and choose **Entry**. Select
**Hide/Isolate → Floor cutaway**, then **Fit plan**. The plan remains
editable. The model pane shows the building from the plan's view depth
up to the cut plane. The header gives the size of the box. In this
sample the box measures 9500 × 5100 × 1350 mm.

1. In **3D visibility**, choose **Look down**. Compare the street windows
   W01 and W02, entrance D01 and the swings into the two studios. The
   plan's positive X is right and positive Y is up. The panes scale
   independently.
2. Choose **Axonometric** to see the floor, cut walls and door leaves.
   Orbit by dragging away from the grips. Scroll to zoom. **Fit model**
   frames the box.
3. Change the floor plan's crop, basis or cut height in **Plan settings**.
   The box follows those values, including undo and redo. With no crop,
   it fits the horizontal extents of meshes that reach the height band,
   with 150 mm padding on each side. It follows the model crop, independent
   of annotation cropping or underlay graphics.
4. To adjust the volume independently, choose **Show box grips** and drag
   one, or use **Edit section box…**. A committed change detaches the box
   from plan settings. Select **Floor cutaway** again to reconnect it.

The cutaway uses solid geometry in the displayed phase. Plan graphics,
hidden symbols, dimensions and section markers stay in the drawing.
A door hidden only in the drawing can still appear in the other pane.
The cutaway can therefore help distinguish a missing symbol from a
missing physical opening. An enclosing box does not make a future
opening appear in an earlier phase.

## Inspect an opening with its surroundings

Select one or more model elements on a plan or in the model pane. Type **B**
then **X** over the idle pane or choose **Selection box** in **Hide/Isolate**
or **3D visibility**. A selection box keeps the parts of other visible
solids inside the volume. To see only the selected objects, use
[Inspect in 3D](native-3d-visibility.md).

The box has 300 mm of clearance on each side of the selection's mesh
bounds. For a single door or window its axes follow the host tangent at
the opening centre. An open leaf counts toward those bounds. **Box** in
the header labels the section dimensions. The opening's own dimensions
are available in Properties or in an isolated inspection.

In `outputs/courtyard-studios.osb`, two openings are hidden in Entry.
Choose **Hide/Isolate → Why hidden?**, choose **D03 · Door** or
**W02 · Window**, and click **Selection box**. The saved symbols stay
hidden. The door's box includes its floor and partition. Drag the upper
grip down to inspect the jambs below the lintel.

## Adjust the cut

| Control | Effect |
| --- | --- |
| **Box entire model** | Enclose this phase and its loaded links with 150 mm padding. |
| **Show box grips** | Toggle the wireframe and handles while keeping the cut. |
| **Edit section box…** | Set width, depth, height and project centre in mm, and rotation about vertical in degrees. |
| **Look down** | Frame the volume directly from above, aligned with its local axes. |
| **Axonometric** | Frame the same volume at an oblique angle. |
| **Remove section box** | Clear clipping while retaining any subsequent temporary hides or isolation. |
| **Reset 3D** or **HR** | Clear the active 3D pane's temporary settings and restore its normal camera. |

Press within ten logical pixels of a blue arrow. Drag outward to enlarge
the volume or inward to reduce it. The opposite face stays fixed. The
floating measurement is the proposed size. The header shows the committed
size. Release inside the canvas to keep the new size. Escape, leaving the
canvas on release, a collapse or a stale view cancels the drag. Orbit to
reach a face whose normal points toward the camera, or type an exact value.

Starting a new box replaces the previous temporary 3D filter. You can then
hide or isolate elements inside it. A new inspection also replaces the
box. Each named 3D view and each split pane remembers its own settings
for the current document session. Use
[Tabs → Saved workspaces…](native-project-browser.md#save-and-restore-a-workspace)
to keep the boxes and their cameras across restarts in a companion file.
The project, undo stack, sheets, IFC and PDF stay unchanged. Temporary
hide and isolate filters are excluded from the snapshot.

## Verification and limits

- `crates/os-render/tests/section_box.rs` checks all six faces, depth
  and owner IDs, a box entirely inside a solid, an aperture with geometry
  behind it, a tangent cell, open surfaces and a rotated box against an
  independent 200×200 pixel inclusion test. Cut fill uses oriented
  intersections from closed indexed meshes. Open meshes get a warning
  when clipped and receive no invented cap. The display has a 500,000
  triangle output limit and bounded intersection work. A clipping error
  clears the old image and reports the issue.
- `crates/os-ui/src/desktop_tests/visibility_tests/section_box.rs` drives
  menus, plan and model shortcuts, pointer drags and metric fields at
  1280×800 at 100% and 1000×650 at 150%. It checks selection, plan
  orientation, phase changes, view switching, reloading, crop, history
  and detachment. [Chain text](native-dimensions.md#dimension-chains-in-a-narrow-plan)
  uses shared display and pick bounds.
- Headless desktop examples in `outputs/` include
  `courtyard-studios-cutaway.png`, `courtyard-studios-top.png`,
  `courtyard-studios-door-box.png` and `courtyard-studios-window-box.png`.
- Boxes are orthographic and rotate around project Z only.
  The following cutaway starts from a native floor plan. It uses one
  global height band. Reflected ceilings and local variation by plan
  region remain open. The clipped display is opaque and does not generate
  a printable view or a new model solid. Native-window acceptance,
  production-scale performance and physical print checks remain open.

The reference workflow is [Autodesk's 3D selection box](https://help.autodesk.com/cloudhelp/2026/ENU/Revit-DocumentPresent/files/GUID-0BBD875D-0E36-4FA4-A997-D6E3573CA3FF.htm).
The workflow above documents the controls verified in OpenStructure.
