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
| [Tideline Rotunda](tideline-rotunda.osb) | The northwest opening leads to a limestone fan with two oak-capped tiers facing the water. A six-tread aisle splits the seats. **Forum banks and promenade** cuts the junction with the ring and both seating tiers. [Portfolio board](../output/portfolio/original-studies/tideline-rotunda.jpg) |
| [Northlight Works](northlight-works.osb) | Glazed fronts frame the entrance to the pattern archive beneath the north drawing loft. Its twelve flat drawers share a 4.56 m sorting top. **Pattern drawers under the loft** shows the work surface, the glazed front and the deck overhead. [Portfolio board](../output/portfolio/original-studies/northlight-works.jpg) |
| [Switchback Court](switchback-court.osb) | On gallery five, a bronze pergola shades the existing west lookout seat. Terracotta bars cross the eaves and two banks of angled fins frame the west view. **West lookout shade frame** cuts the posts above the balcony supports. [Portfolio board](../output/portfolio/original-studies/switchback-court.jpg) |

![The tide forum, pattern archive and west lookout pergola with their measured sections](structure-gallery.png)

### Residential studies

| Home | What to inspect |
| --- | --- |
| [Lime Court House](lime-court-house.osb) | A two-pane rooflight brings daylight to the kitchen island beside the pergola court. The kitchen section shows the clear roof opening, raised curb and bronze glazing bar. The garden section cuts the potting counter and terracotta tray. [Portfolio board](../output/portfolio/residential/lime-court-house.jpg) |
| [Lantern Stair House](lantern-stair-house.osb) | The roof-lit stair leads from the street porch to an upper landing library. A paired west casement lights a linen-topped oak seat. Open the bedroom-floor plan and the library section to see how the bookcase meets the seat. [Portfolio board](../output/portfolio/residential/lantern-stair-house.jpg) |
| [Reedbank House](reedbank-house.osb) | A built-in breakfast booth beside the veranda doors frees the route to the galley. Two stools stow under the bench. The cabin plan also shows the screened outdoor writing table at the veranda’s east end. [Portfolio board](../output/portfolio/residential/reedbank-house.jpg) |

![Three residential homes with details of the kitchen rooflight, landing library and breakfast booth](residential-gallery.png)

### Public Space Studies

The [nine-page portfolio](../output/pdf/public-space-studies.pdf) opens each
project with an AI-assisted atmosphere study. Whole-building axonometrics,
plans, detail views and measured sections show how each space fits together.

| Project | What to inspect |
| --- | --- |
| [Oculus Market](oculus-market.osb) | The four folds of each canopy drain to a square brass collector. **Collector and rain leader** follows the offset outlet past the mast and through the paving. The stall and shared table have their own saved sections. [Portfolio board](../output/portfolio/public-spaces/oculus-market.jpg) |
| [Atlas Reading Rooms](atlas-reading-rooms.osb) | **South window and ash blades** cuts through three outward-sloping timber blades and their bronze brackets. The north-facing lanterns light the flat files, and the west porch shelters the entry bench. [Portfolio board](../output/portfolio/public-spaces/atlas-reading-rooms.jpg) |
| [Contour Walk](contour-walk.osb) | Five glass facets enclose each east-facing balcony at the first and third turns. **East balcony at the third turn** cuts the limestone deck and a supporting pier. Other saved sections show the halfway seat and summit map ledge. [Portfolio board](../output/portfolio/public-spaces/contour-walk.jpg) |

![Atmosphere studies and model details of the market collector, reading-room sunshade and walk balcony](public-spaces-gallery.png)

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
`mews`, `kiln`, `strata`, `lime-court`, `lantern-stair` and `reedbank`.
The generator verifies the meshes, undo/redo, native save/reopen and floor-plan
and section output before publishing the file.

To refine an earlier residential home or original-trio study while keeping its
entity and view IDs, run `cargo run -p os-ui --example stress_structures -- --refine old-study.osb new-study.osb`.
