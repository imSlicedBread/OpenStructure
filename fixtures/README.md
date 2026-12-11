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
| [Lime Court House](lime-court-house.osb) | Cedar shutters on bronze tracks screen the west bedrooms. One sash sits partly across its window while the other parks beside the glass. The court and kitchen sections show the pergola, potting bench and island rooflight. [Portfolio board](../output/portfolio/residential/lime-court-house.jpg) |
| [Lantern Stair House](lantern-stair-house.osb) | Beyond the landing library, paired doors open the rear bedroom to an oak balcony. Its deck shelters the dining-room doors below. The garden section shows the two levels, steel posts and balcony guard. [Portfolio board](../output/portfolio/residential/lantern-stair-house.jpg) |
| [Reedbank House](reedbank-house.osb) | A zinc canopy follows the boardwalk stair up to the raised veranda. The arrival section shows the pitch over the flight. The cabin plan locates the breakfast booth and the screened outdoor writing table. [Portfolio board](../output/portfolio/residential/reedbank-house.jpg) |

![Three residential homes with details of the cedar bedroom shutter, oak garden balcony and covered boardwalk stair](residential-gallery.png)

### Residential studies II

| Home | What to inspect |
| --- | --- |
| [Loomlight House](loomlight-house.osb) | Beyond the glazed delivery porch, the studio has a ceramic dye trough, a slatted draining surface and an ash cutting table. **Dye trough and cutting table** shows the 1.37 m working aisle between the wet and dry benches. [Portfolio board](../output/portfolio/residential/loomlight-house.jpg) |
| [Corbel Garden House](corbel-garden-house.osb) | A four-pane rooflight brings daylight into the bedroom passage behind the garden loggia. **Rooflight over the bedroom passage** follows the 5.20 m opening to a linen-covered window seat with shoe shelves. [Portfolio board](../output/portfolio/residential/corbel-garden-house.jpg) |
| [Copper Kite House](copper-kite-house.osb) | The stair to the writing landing now shelters a 3.40 m kitchen pantry. **Pantry beneath the gallery stair** shows how three larch cupboards and two open shelving bays fit below the rising flight. [Portfolio board](../output/portfolio/residential/copper-kite-house.jpg) |

![Loomlight House, Corbel Garden House and Copper Kite House with details of the dye studio, passage rooflight and stair pantry](residential-gallery-ii.png)

### Commercial properties

| Property | What to inspect |
| --- | --- |
| [Hearth Lane Bakehouse](hearth-lane-bakehouse.osb) | Bread goes out through a sliding hatch in the arched shopfront. In the bake room, a four-pane northlight sits above the kneading table. **Northlight and cooling trays** cuts through the roof opening and the three slatted trays beneath the worktop. [Portfolio board](../output/portfolio/commercial/hearth-lane-bakehouse.jpg) |
| [Spoke Yard Cycles](spoke-yard-cycles.osb) | The covered wash bay leads into a workshop with a dedicated wheel-building bench beside the parts store. **Wheel bench and repair aisle** shows the lacing jig, overhead rim rail and 1.34 m aisle to the nearest repair stand. [Portfolio board](../output/portfolio/commercial/spoke-yard-cycles.jpg) |
| [Fern Court Offices](fern-court-offices.osb) | The west meeting room opens onto a covered pin-up terrace. Separate doors from the east studio serve a materials room with flat files and a focus room with a window desk. **Materials room and focus desk** cuts through the high interior window that connects them. [Portfolio board](../output/portfolio/commercial/fern-court-offices.jpg) |

![The three commercial properties with close-ups of the cooling trays, wheel-building bench and subdivided east office wing](commercial-gallery.png)

### Warehouse studies

| Project | What to inspect |
| --- | --- |
| [Quayline Transfer Shed](quayline-transfer-shed.osb) | Beyond the railed dispatch walkway, the shipping canopy drops 372 mm across its 3.10 m projection. **Shipping canopy and downpipe** cuts through the gutter sump and the downpipe where it passes through the apron beside the last post. [Portfolio board](../output/portfolio/warehouses/quayline-transfer-shed.jpg) |
| [Pomona Cold Store](pomona-cold-store.osb) | A twin-bowl wash station and slatted drainboard face the dry grading bench beside the west window. **Wash bench and grading aisle** cuts through the second bowl, flush floor grate and 1.55 m working aisle. The receiving airlock has its own saved section. [Portfolio board](../output/portfolio/warehouses/pomona-cold-store.jpg) |
| [Rafter Row Timber Depot](rafter-row-timber-depot.osb) | At the public end of the sorting porch, ten angled boards display fir, ash and cedar. **Timber sample porch** measures the 2.40 m entry between the screens. A display window overlooks the relocated order counter. [Portfolio board](../output/portfolio/warehouses/rafter-row-timber-depot.jpg) |

![Warehouse views and close-ups of the shipping eaves, produce wash station and timber sample porch](warehouse-gallery.png)

### Architectural design development

Three independent concept studies developed with Codex in OpenStructure. The [fifteen-page portfolio](../output/pdf/architecture-design-development.pdf)
gives each project an overview, a record of its first four revisions and measured details from rounds five through seven.
The [editable revision archive](../output/portfolio/design-development/model-revisions.zip)
contains the starting model and seven revision checkpoints for each project.

| Editable study | Résumé bullet | Portfolio boards |
| --- | --- | --- |
| [Spindle Hall Materials Exchange](spindle-hall-exchange.osb) | Developed a phased adaptive-reuse concept for a 200 m² mill, coordinating three reopened rooflights, a materials library and separate visitor and goods entrances. | [Project](../output/portfolio/design-development/spindle-hall-exchange.jpg) · [Rounds 1–4](../output/portfolio/design-development/spindle-hall-exchange-development.jpg) · [Shelf, sash and porch connections](../output/portfolio/design-development/spindle-hall-exchange-coordination.jpg) · [Goods threshold and yard sash](../output/portfolio/design-development/spindle-hall-exchange-alignment.jpg) · [Rooflight sills](../output/portfolio/design-development/spindle-hall-exchange-water.jpg) · [Stock rack](../output/portfolio/design-development/spindle-hall-stock-rack.jpg) |
| [Rill Court Classroom](rill-court-classroom.osb) | Modeled a courtyard classroom and traced roof runoff through a 7.55 m sloping valley, an exposed outlet and a stone inlet to a planted bed. | [Project](../output/portfolio/design-development/rill-court-classroom.jpg) · [Rounds 1–4](../output/portfolio/design-development/rill-court-classroom-development.jpg) · [Rain-chain suspension and inlet crossing](../output/portfolio/design-development/rill-court-classroom-coordination.jpg) · [Teaching hatch, return walk and valley drip](../output/portfolio/design-development/rill-court-classroom-alignment.jpg) · [Bed overflow and gauge](../output/portfolio/design-development/rill-court-classroom-water.jpg) |
| [Juniper Walk Apartments](juniper-walk-apartments.osb) | Designed four one-bedroom homes across two levels, coordinating shared stair access, stacked kitchen and bath services, and private garden terraces and loggias. | [Project](../output/portfolio/design-development/juniper-walk-apartments.jpg) · [Rounds 1–4](../output/portfolio/design-development/juniper-walk-apartments-development.jpg) · [Guard, screen and stair connections](../output/portfolio/design-development/juniper-walk-apartments-coordination.jpg) · [Sliding hardware and entry thresholds](../output/portfolio/design-development/juniper-walk-apartments-alignment.jpg) · [Twin roof valley and kitchen bowls](../output/portfolio/design-development/juniper-walk-apartments-water.jpg) |

To recreate these studies one revision at a time, use `--base <study-key> <new.osb>`,
then use `--refine-next <previous.osb> <new.osb>` seven times. Starting any of the three
study keys directly produces the final design. The seventh round adds the saved sections
**Rooflight sill to north pitch**, **Bed overflow beneath the court edge** and **Garden valley outlet and rainhead**.

### Architectural work samples

The [six-page application portfolio](../output/pdf/architectural-work-samples.pdf) gives each
study an overview board and a second page showing four successive design revisions.
The plans, sections and axonometrics come from the editable models. These independent,
Codex-assisted studies can be listed under Selected Projects on a résumé.

| Study | Résumé bullet | Drawing |
| --- | --- | --- |
| [Fold Street Printworks](fold-street-printworks.osb) | Developed a 216 m² print workshop and gallery, coordinating covered paper receiving, a sliding inspection hatch, a six-tier drying rack and a public display of print proofs. | [Portfolio board](../output/portfolio/application-studies/fold-street-printworks.jpg) |
| [Stillwater Listening Room](stillwater-listening-room.osb) | Coordinated audience and performer circulation in a four-row listening hall, integrating a flush listening bay beside a companion seat, a 2.70 m stage incline and a mixing position. | [Portfolio board](../output/portfolio/application-studies/stillwater-listening-room.jpg) |
| [Cairn Loop Trailhead](cairn-loop-trailhead.osb) | Modeled a 1:20 boardwalk on six pairs of piles and detailed its connection to a map room and covered field terrace with a three-plate relief atlas. | [Portfolio board](../output/portfolio/application-studies/cairn-loop-trailhead.jpg) |

The `fold-street`, `stillwater` and `cairn-loop` generator keys produce the finished
models. To advance an earlier copy by one design round, use
`stress_structures --refine-next <earlier.osb> <new-file.osb>`.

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
`mews`, `kiln`, `strata`, `lime-court`, `lantern-stair`, `reedbank`, `loomlight`,
`corbel-garden`, `copper-kite`, `hearth-lane`, `spoke-yard`, `fern-court`,
`quayline`, `pomona`, `rafter-row`, `fold-street`, `stillwater`, `cairn-loop`,
`spindle-hall`, `rill-court` and `juniper-walk`.
The generator verifies the meshes, undo/redo, native save/reopen and floor-plan
and section output before publishing the file.

To refine an earlier version of a warehouse, commercial property, residential study or original-trio study while keeping its
entity and view IDs, run `cargo run -p os-ui --example stress_structures -- --refine old-study.osb new-study.osb`.
