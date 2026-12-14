# Temporary plan visibility

Use **Hide/Isolate** to work on a few elements without changing the saved
drawing. Each floor plan and reflected ceiling plan keeps its own temporary
rules for the open document. A cyan border and a label identify the active
mode. Returning to the plan restores the mode. Reopening the project clears it.

## Find the two missing symbols in Courtyard studios

To keep the drawing unchanged, you can also [inspect D03 and W02 in
3D](native-3d-visibility.md) before restoring them.

Open `outputs/courtyard-studios.osb` and choose **Entry**. This exercise
starts with two saved symbol exclusions. The ground floor has a foyer,
two studios and three doors. A gallery spans the floor above.

1. Choose **Hide/Isolate → Reveal hidden openings**. Hover over the
   highlighted swing into Studio B, then pick it to review **D03**.
2. Choose **Review saved hides → Restore selected → Apply restore**.
   The other symbol, **W02**, remains hidden.
3. Choose **Hidden openings… → Restore all → Apply restore**. Check the
   right-hand street window, its tag and the dimension string. Undo twice
   to return to the starting view. **HR** clears temporary rules only.
4. Open **Gallery** to compare the gray underlay. On **A102**, the
   street elevation shows W02 even when its symbol is hidden in Entry.

The sample is a separate project. Its exterior wall centerlines meet at
the corners and the studio doors share the foyer partition. The original
stacked bays project is unchanged.

For the finished plan, open `outputs/courtyard-studios-restored.osb`.
The checked A3 sheet is `output/pdf/courtyard-studios-restored-A102.pdf`.
The headless desktop capture in `outputs/courtyard-studios-reveal.png`
shows D03 under the pointer in yellow and W02 in pink.

[Floor cutaway](native-selection-box.md) follows the plan's crop and
height band in 3D. To frame a door or window with its surroundings, pick
the opening in the review and choose **Selection box**.

## Try it with doors and windows

1. Open **Entry** in the [stacked bays example](native-hosted-openings.md#try-stacked-bays).
   Select the door **D01** by its swing. Choose **Hide/Isolate → Isolate
   elements** or type **HI** with the plan active.
2. The door stays editable. In split view, the 3D model still shows the
   building. Moving the door is a normal model edit, with its own undo step.
   **HR** restores the plan display and keeps the edit.
3. Open **Gallery**. Select **W12** and type **IC** to see the windows
   in this plan without the gray reference floor. Type **HR** to return.
4. Select a window and type **HH**. Open **Hide/Isolate → Why hidden?**
   and search for its mark. Choose **Reset temporary view** to bring back
   the saved display. Any other reasons for hiding it still apply.

## Controls

| Keys | Menu command | Effect in the active plan |
| --- | --- | --- |
| HH | Hide elements | Add the selected IDs to the temporary exclusions. |
| HC | Hide categories | Hide the selected categories, including future members. |
| HI | Isolate elements | Limit the display to the selected IDs. |
| IC | Isolate categories | Limit the display to the selected categories. |
| HR | Reset temporary view | Clear temporary exclusions and isolation in this plan. |

The sequences follow [Autodesk's Revit keyboard shortcuts](https://www.autodesk.com/shortcuts/revit).
Use two unmodified keys within two seconds on an idle canvas. Text fields,
popups, gestures and changes of selection or drawing cancel a pending sequence.
Select visible elements in the current drawing. A project-wide selection
must first be narrowed to the view. Mixed known categories work together.
Miscellaneous elements support individual actions only. The limit for
temporary individual exclusions is 10,000 per plan.

A new isolation replaces the previous isolation. Explicit hides accumulate.
Category membership is recalculated after model edits and undo. Hiding a
wall also hides its inserts. Isolating a door or window on its own leaves
the symbol and its handles available. A hidden insert still cuts its wall.
Opening and room tags and referenced linear dimensions follow their sources.
Include their references when isolating them. Hidden geometry drops out of
screen picking and snapping. Isolation suppresses passive underlays and
linked plan references.

## Saving a change

**Apply hides to view** is available when the entire rule set has a saved
equivalent. It supports hidden wall, door, window and ceiling categories
and [individual doors and windows](native-hidden-openings.md) hosted on
the associated floor of a native floor plan. Saved individual exclusions
are limited to 4,096 per plan and 10,000 per project. Applying uses a single
undoable transaction and exits temporary mode. Isolation and unsupported
combinations cannot be applied in part. Reset leaves saved hides intact.

Temporary commands create no document history or saved data. As in
[Autodesk's temporary visibility workflow](https://help.autodesk.com/cloudhelp/2014/ENU/Revit-LT/files/GUID-A5E51D5E-8E18-4834-8A2F-8B4E3E6379A1.htm),
sheets use the saved view. The sheet preview and issuance paths reject
temporarily filtered drawings, even when the active plan also happens to
be the first viewport. The same guard protects underlay sources.

## Reveal hidden openings on the plan

Choose **Hide/Isolate → Reveal hidden openings** or **Reveal on plan**
in the review. The plan dims, a pink border appears and hidden symbols
are drawn in pink. Pan or zoom to a symbol. Hover to highlight it in
yellow and click to inspect that opening in the list. Use **Review
list** for openings without a highlighted symbol. **Exit reveal** and
Escape return to normal editing. Navigation keeps your chosen framing.

Like [Autodesk's reveal workflow](https://help.autodesk.com/cloudhelp/2022/ENU/Revit-DocumentPresent/files/GUID-B61C4920-0F8D-4243-9AD5-C75EC5BF0C53.htm),
this is a temporary display. The overlay uses the plan's own door and
window symbols, including the swing and the curvature of the host.
It shows missing openings on the associated floor that project into the
current crop, range and phase. A hidden category, individual hide or
temporary rule can therefore be inspected without changing the view
settings. Picking a symbol here does not select it for editing. The
overlay adds no snap targets, undo steps or paper geometry.

The list covers the whole associated floor. **Reveal on plan** uses all
missing openings regardless of the search text. Projection runs in
batches of 32 openings. If the overlay exceeds 10,000 strokes, use the
list. The app will never show a partial set as a complete result.

## Finding a missing opening

**Why hidden?** lists doors and windows hosted on the active floor that
have no visible symbol strokes in the current drawing. Search by mark,
name or ID. Select a result to check temporary exclusions, saved individual
hides, category switches, opening and host phase status, view range and
the model crop. The crop check compares the projected symbol with and
without clipping, so a partially visible swing still counts as visible.
If the opening falls outside the height range, check that first.

Several explanations can apply at once. **Review saved hides** opens the
existing restore dialog with the item selected. **Edit plan settings**
opens the settings draft. Reading the explanation or closing either draft
without applying leaves the project unchanged. A document or drawing
change invalidates the review.

## Evidence and limits

- The desktop tests in `plan_workspace/temporary_tests.rs` exercise both
  1280×800 at 100% and 1000×650 at 150%, including shortcut focus,
  category and element selections, inspection, reset and restoration.
  They also check worker invalidation, dependent graphics, snapping,
  rotated crops, project reload and byte comparisons of sheet output.
- `plan_workspace/opening_tests.rs` exercises moving an isolated opening
  in split view. `plan_workspace/providers.rs` checks that a composed
  provider drawing cannot reappear after reset.
- The temporary controls work in horizontal plans. The explanation panel
  covers native floor-plan doors and windows on the associated level.
  It does not diagnose every filter, other storeys, links or imported CAD.
  The [3D pane](native-3d-visibility.md) has its own temporary controls.
  Reveal for other categories, arbitrary permanent exclusions and temporary
  modes on vertical drawings remain open. The automated checks run
  headlessly and do not qualify native-window appearance or physical prints.
