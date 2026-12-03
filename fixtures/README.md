# Fixtures

`schema-0-model.json` is a fixed, independently authored old-schema model used to
test migration. Its UUIDs are fixed for repeatability. The file includes a level
at 2.5 metres using the old `z` field.

Generate a current native example with the executable's `--smoke` command.
`wall-exchange.ifc` is exported from the native smoke workflow: a 7 × 0.3 × 3.5 m
wall at elevation 3 m. `rotated-walls.ifc` contains two 5 × 0.3 × 3.5 m rotated
walls on levels at 0 and 4.2 m, generated with
`cargo run -p os-ifc --example rotated_fixture -- <new-output.ifc>`.
Both pass independent IfcOpenShell schema/EXPRESS and Open CASCADE geometry checks;
run `python tools/validate-ifc.py <fixture-path>`. These are exchange fixtures,
not complete native backups; see `docs/ifc-roadmap.md` for losses and restrictions.

`intersecting-walls.osb` contains east-west, north-south and diagonal walls with
different heights, all crossing at the origin. Generate a new copy with
`cargo run -p os-app --example intersecting_walls -- <new-output.osb>`.
It exercises depth-buffer visibility and selection, not boolean joins.

`wasm-probe/` contains an owned WAT source and v1 manifest for an opt-in runtime
compatibility test. It returns a fixed unit prism and is not a modeling plugin.
The `os-plugin-host` `wasm_probe` example assembles a fresh external installation;
only its subsequent loader reads the installed binary. No binary fixture needs
to be checked in. See `docs/wasm-runtime-spike.md` for ABI and limits.

## Architectural stress fixtures

Open any of these projects from the desktop File menu. Each includes a 3D view,
a floor plan for each level and a long section.

| Project | What to inspect |
| --- | --- |
| [Tideline Rotunda](tideline-rotunda.osb) | Follow the portico and pier to the writing ledge. **Tide staff and writing ledge** cuts the bronze gauge, its submerged footing and the oak work surface. The bottom of the copper band marks the water level 600 mm below the deck. [Portfolio board](../output/portfolio/original-studies/tideline-rotunda.jpg) |
| [Northlight Works](northlight-works.osb) | At the north end of the machine hall, paired larch doors open onto a covered dispatch apron beside the pedestrian entrance. **North dispatch threshold** cuts the zinc hood, folded gutter and hollow downpipe beside the outer post. The drawing loft overlooks the hall from the opposite corner of the same bay. [Portfolio board](../output/portfolio/original-studies/northlight-works.jpg) |
| [Switchback Court](switchback-court.osb) | On gallery two, an oak bench faces two glazed model cases and an open terracotta relief. The plinth steps back under the relief to give visitors toe room. **Gallery two display aisle** cuts the bench and courtyard model across the 1.95 m aisle. [Portfolio board](../output/portfolio/original-studies/switchback-court.jpg) |

![Model details and sections of the tide station, dispatch bay and exhibition aisle](structure-gallery.png)

| Project | What to inspect |
| --- | --- |
| [Oculus Market](oculus-market.osb) | Sixteen triangular glass panes sit on brass curbs above the original roof folds. Each tiled stall has two oak worktops, produce trays and a lower sales ledge. Open **Trading counter and glazed fold** to see the ledge beneath the canopy. [Portfolio board](../output/portfolio/public-spaces/oculus-market.jpg) |
| [Atlas Reading Rooms](atlas-reading-rooms.osb) | Six north-facing lanterns bring daylight through the roof and ceiling to the flat files. Three ash desks line the north windows. **North light and window desk** cuts through the Contours room, its light shaft and desk. [Portfolio board](../output/portfolio/public-spaces/atlas-reading-rooms.jpg) |
| [Contour Walk](contour-walk.osb) | A flush apron leads to four 14 m ramps lined with stepped glass panels in enamel channels. A side terrace opens off the halfway turn at +2.40 m. **Halfway seat and view** cuts through the limestone bench, its pedestal and a low-silled window. [Portfolio board](../output/portfolio/public-spaces/contour-walk.jpg) |

![Market stall, reading-room lantern and halfway terrace with measured sections](public-spaces-gallery.png)

Contour Walk also has an [IFC4 exchange copy](contour-walk.ifc). The native project
contains the saved floor plans and sections. In the IFC file, each ramp flight has
a 14 m horizontal run, a 1.2 m rise and a solid volume of 7.392 m³.

### Portfolio studies

The [five-page portfolio](../output/pdf/openstructure-selected-works.pdf) pairs
each saved model with an axonometric rendering, plan and long section. The
[detail sheet](../output/portfolio/design-details.jpg) isolates the studio
window, a ceramic sample counter and the lookout's three-stop lift study.
[Light and shelter](../output/portfolio/light-and-shelter.jpg) shows the courtyard canopy,
one north rooflight and the covered upper bridge alongside their saved sections.

| Project | What to inspect |
| --- | --- |
| [Compass Mews](compass-mews.osb) | Follow the two glazed canopy slopes into the copper valley in the court shelter cross section. The gutter discharges above a flush grate west of the shared table. The eight surrounding studios share one editable wall group. |
| [Kiln Yard](kiln-yard.osb) | Compare the survey and completed roof plans. Three zinc infills are removed to make room for six panes on the north pitch. The north rooflight section cuts through one of the new openings. |
| [Strata Lookout](strata-lookout.osb) | The lift and bridge section follows the route to all three galleries. The upper bridge cross section shows the high west screen, the lower east guard and the fall of the glazed canopy. |

![Compass Mews, Kiln Yard and Strata Lookout](../output/portfolio/selected-works.jpg)

To generate a fresh archive, choose an existing output directory and a new filename.
For example, run `cargo run -p os-ui --example stress_structures -- rotunda tideline.osb`.
The other generator choices are `northlight`, `court`, `contour`, `atlas`, `oculus`,
`mews`, `kiln` and `strata`.
The generator verifies the meshes, undo/redo, native save/reopen and floor-plan
and section output before publishing the file.

To apply the original-trio refinements to an earlier copy while keeping its entity
and view IDs, run `cargo run -p os-ui --example stress_structures -- --refine old-study.osb new-study.osb`.
