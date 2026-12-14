# Inspect a door or window in 3D

Open `outputs/courtyard-studios.osb` and choose **Entry**. Two openings
are missing from this plan. You can inspect both while leaving the saved
drawing and sheet intact.

1. Choose **Hide/Isolate → Reveal hidden openings**. Pick the highlighted
   door swing into Studio B. In the review for **D03**, click **Inspect in 3D**.
2. The right pane frames the door. Its header shows the mark, kind and
   resolved width × height in millimetres. Click the door to select it.
   Use **Fit plan** if you want to see the entire floor in the narrower pane.
3. In **3D visibility**, choose **Show host walls** to see the door in the
   foyer partition. Choose **Face wall** or **Opposite face** for a square
   view from either side. Drag to orbit and scroll to zoom.
4. Choose **Show inserts only** to see the door again, then **Reset 3D**
   to return to the normal view and camera.
5. Open **Hide/Isolate → Why hidden?**, choose **W02 · Window**, then
   **Inspect in 3D**. The street window is still hidden in Entry. To
   restore a symbol on the drawing, use the separate
   [saved hide review](native-temporary-visibility.md#saving-a-change).

For a visible element, select it on the plan and choose **Hide/Isolate →
Inspect in 3D**. This opens split view if necessary and replaces the
temporary 3D filter. A review opens an inspection without changing the
selection. Pick a visible surface to select the model element.

## Working in the 3D pane

Click a surface to select it. Ctrl-click or Command-click adds or removes
an element. The same selection appears in the plan where those symbols are
visible. Open **3D visibility** under the model or type the keys in sequence
over the idle pane. Move the pointer to the plan for the plan controls.

| Keys | Action | Scope |
| --- | --- | --- |
| HH | Hide elements | Selected local objects |
| HC | Hide categories | All local members of the chosen categories |
| HI | Isolate elements | Selected objects, framed together |
| IC | Isolate categories | Visible members of the chosen categories |
| BX | [Selection box](native-selection-box.md) | Cut surrounding geometry to the selection bounds plus a margin |
| HR | Reset 3D visibility | Active 3D pane and its inspection camera |

A border and **3D isolate** or **3D hide** identify the temporary mode.
**Reset 3D** remains available even when every object is hidden. **Fit
model** frames the remaining geometry. An inspection has its own camera.
Each split view and each named 3D view remembers its own temporary state
until reset or project reload. These controls leave undo, saved view
settings, the sheet and the project file unchanged.

- A hide on a wall includes its openings. A hide on a stair includes its
  railing. Selecting a group targets members of that particular occurrence.
  Category rules follow changes to membership, including undo.
- Isolating one or more doors or windows by element enables the host toggle.
  It follows rehosting and undo. Other inserts stay out of the selection,
  while all existing wall cuts remain visible. For one insert the face
  commands use the host tangent at the centre of the opening.
- All selected objects must have geometry in the displayed phase. The
  host must also exist in that scene. An unavailable item leaves the
  previous inspection in place. A saved plan exclusion alone still
  permits inspection.
- Isolation omits the linked layer. A local hide leaves the layer visible.
  Linked occurrences remain read-only and cannot be filtered individually.
- **Show edges** darkens visible outlines, boundaries between objects
  and abrupt changes in depth. It is available in a temporary mode.
  Only pixel colours change. Picks still use the original depth and owner.

## Evidence and limits

The desktop tests in `crates/os-ui/src/desktop_tests/visibility_tests.rs`
exercise the menus, keyboard focus, raster picks, host context, phases,
links, navigation, history and reload. The two desktop profiles are
1280×800 at 100% and 1000×650 at 150%. Renderer tests in
`crates/os-render/tests/visibility.rs` cover filtered fit and projection,
selection of multiple objects, coplanar seams, depth and pick ownership.

The headless egui captures show D03 at 1000 × 2200 mm in
`outputs/courtyard-studios-3d.png` and W02 at 1600 × 1400 mm in
`outputs/courtyard-studios-window-3d.png`. The [partition drag check](native-wall-edits.md#foyer-partition-in-split-view)
also compares the 3D pixels before release and through undo and redo.

In a narrow plan, automatic room
captions try nearby space clear of visible room and opening tags, opening
leaders and earlier captions. The search checks the room boundary, crop
and canvas. If no candidate fits within the search budget, the caption
stays at its seed. Authored tags and paper layouts keep their positions.

Use [Selection box or Floor cutaway](native-selection-box.md) to cut
through surrounding walls and floors. Saved 3D exclusions remain open.
Surface shading is opaque. Edges are
a screen approximation and may vary with scale. The headless checks leave
native-window presentation and physical print quality unverified.
