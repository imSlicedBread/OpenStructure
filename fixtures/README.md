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

[**Buildings in detail**](../output/pdf/openstructure-portfolio.pdf) collects all 27 concept studies.
The [editable collection](../output/portfolio/openstructure-models.zip) includes the 27 native files and the Contour Walk IFC.
The first page links to nine groups of three projects. Each sheet pairs a building view with
an enlarged assembly, a location plan, a building section and a measured detail section.
The circle on the plan marks the detail. Open the section by its printed name in the
editable model. These are independent design studies developed with Codex in OpenStructure.

[![Index of all nine project series](../output/portfolio/openstructure-portfolio.jpg)](../output/pdf/openstructure-portfolio.pdf)

### Light Studies

The [ten-page portfolio](../output/pdf/light-studies.pdf) pairs three architectural
visualizations with exploded views, ground plans, sections and material details.
The [one-page résumé attachment](../output/pdf/light-studies-summary.pdf) puts the
three projects side by side. The [project archive](../output/portfolio/light-studies.zip)
includes both PDFs, native projects, GLB scenes and full-size concept images.

[![Saltstep Baths, Pinefold Retreat and Folio Library](../output/portfolio/light-studies.jpg)](../output/pdf/light-studies.pdf)

| Native project and generator key | View to open | Meshes | Triangles | Plans + sections |
| --- | --- | ---: | ---: | ---: |
| [Saltstep Baths](saltstep-baths.osb) · `saltstep` | **Long section** follows seven submerged steps under three circular openings. **Waterline and coping** cuts the edge of the pool. | 244 | 7,296 | 2 + 3 |
| [Pinefold Retreat](pinefold-retreat.osb) · `pinefold` | **Long section** crosses the entrance link between two gables. **Deck and great room** follows the lake view back to the kitchen. | 445 | 8,560 | 1 + 3 |
| [Folio Library](folio-library.osb) · `folio` | **Gallery plan** traces the two bridges around the reading room. **Ridge light and oak rib** cuts the glazing at the top of one of nine timber frames. | 1,483 | 24,392 | 2 + 3 |

The plans and sections use the saved geometry. The exploded diagrams separate the
roof pieces for clarity. The AI-assisted views use perspectives rendered from the
models as references. The settings, light, textures and some furniture are illustrative.
Each GLB carries three cameras and named mesh objects. Use the native file to edit
building elements and views. These concept studies do not include structural or code review.

### Rhythm & Span

This separate series includes a [one-page résumé attachment](../output/pdf/rhythm-and-span-summary.pdf),
[three project sheets](../output/pdf/openstructure-rhythm-and-span.pdf) and
[three editable models](../output/portfolio/rhythm-and-span-models.zip).
Open an extracted `.osb` from the desktop File menu. The sheets use shaded views of the
reopened meshes. In section, dark shapes show the cut and pale shapes show the model beyond it.

[![Sundial Forum, Tideway Crossing and Helix Winter Garden](../output/portfolio/rhythm-and-span.jpg)](../output/pdf/rhythm-and-span-summary.pdf)

| Model and generator key | What to inspect | Meshes | Triangles | Plans + sections |
| --- | --- | ---: | ---: | ---: |
| [Sundial Forum](sundial-forum.osb) · `sundial` | **Banks and skylights** crosses two of the 24 triangular apertures. **Fold and pier** follows the adjoining valley rib to its support. | 237 | 15,664 | 1 + 3 |
| [Tideway Crossing](tideway-crossing.osb) · `tideway` | **Long section** follows the south arch for 42 m. **Deck and hanger** cuts the tie, clevis and handrail. | 486 | 5,832 | 1 + 3 |
| [Helix Winter Garden](helix-winter-garden.osb) · `helix` | Compare **Garden 07 plan** with **Garden 08 plan**. The terraces turn 7.5° per floor around the fixed stair. **Paired stair flights** cuts both directions of ascent. | 2,630 | 98,032 | 16 + 3 |

These are architectural concepts developed with Codex. The studies use roof planes for
pitched arch segments and abstract foliage, columns for hangers and a shared casework
type for oak fins. Category totals include those uses. No structural analysis was performed.
The [Rust generator](../crates/os-ui/examples/stress_structures/spans.rs) also narrows
the shared fin type in a reopened copy, checks that exactly 720 meshes change and
undoes the edit before returning. The saved model keeps its original dimensions.

### Civic structures

| Project | What to inspect |
| --- | --- |
| [Tideline Rotunda](tideline-rotunda.osb) | The northwest opening leads to a limestone fan with two oak-capped tiers facing the water. A six-tread aisle splits the seats. **Forum banks and promenade** cuts the junction with the ring and both seating tiers. [Portfolio board](../output/portfolio/original-studies/tideline-rotunda.jpg) |
| [Northlight Works](northlight-works.osb) | Glazed fronts frame the entrance to the pattern archive beneath the north drawing loft. Its twelve flat drawers share a 4.56 m sorting top. **Pattern drawers under the loft** shows the work surface, the glazed front and the deck overhead. [Portfolio board](../output/portfolio/original-studies/northlight-works.jpg) |
| [Switchback Court](switchback-court.osb) | On gallery five, a bronze pergola shades the existing west lookout seat. Terracotta bars cross the eaves and two banks of angled fins frame the west view. **West lookout shade frame** cuts the posts above the balcony supports. [Portfolio board](../output/portfolio/original-studies/switchback-court.jpg) |

![The curved chart shelf, drawer runners and gallery bearings](structure-gallery.png)

### Residential studies

| Home | What to inspect |
| --- | --- |
| [Lime Court House](lime-court-house.osb) | Cedar shutters on bronze tracks screen the west bedrooms. One sash sits partly across its window while the other parks beside the glass. The court and kitchen sections show the pergola, potting bench and island rooflight. [Portfolio board](../output/portfolio/residential/lime-court-house.jpg) |
| [Lantern Stair House](lantern-stair-house.osb) | Beyond the landing library, paired doors open the rear bedroom to an oak balcony. Its deck shelters the dining-room doors below. The garden section shows the two levels, steel posts and balcony guard. [Portfolio board](../output/portfolio/residential/lantern-stair-house.jpg) |
| [Reedbank House](reedbank-house.osb) | A zinc canopy follows the boardwalk stair up to the raised veranda. The arrival section shows the pitch over the flight. The cabin plan locates the breakfast booth and the screened outdoor writing table. [Portfolio board](../output/portfolio/residential/reedbank-house.jpg) |

![The courtyard pergola, landing library and canopy post shoes](residential-gallery.png)

### Residential studies II

| Home | What to inspect |
| --- | --- |
| [Loomlight House](loomlight-house.osb) | Beyond the glazed delivery porch, the studio has a ceramic dye trough, a slatted draining surface and an ash cutting table. **Dye trough and cutting table** shows the 1.37 m working aisle between the wet and dry benches. [Portfolio board](../output/portfolio/residential/loomlight-house.jpg) |
| [Corbel Garden House](corbel-garden-house.osb) | A four-pane rooflight brings daylight into the bedroom passage behind the garden loggia. **Rooflight over the bedroom passage** follows the 5.20 m opening to a linen-covered window seat with shoe shelves. [Portfolio board](../output/portfolio/residential/corbel-garden-house.jpg) |
| [Courtyard House · garden revision](courtyard-house.osb) | The same seven rooms now face a planted court with a shaded reading seat and reflecting pool. Open **Reading bench and water court**, **Lantern above the family room** and **Desk below the bedroom shade**. [Project sheets](../output/pdf/courtyard-house.pdf) · [Exterior](../output/portfolio/residential/courtyard-house.jpg) · [Cutaway](../output/portfolio/residential/courtyard-house-cutaway.jpg) |
| [Copper Kite House](copper-kite-house.osb) | The stair to the writing landing now shelters a 3.40 m kitchen pantry. **Pantry beneath the gallery stair** shows how three larch cupboards and two open shelving bays fit below the rising flight. [Portfolio board](../output/portfolio/residential/copper-kite-house.jpg) |

![Yarn storage, trellis sockets and the stair pantry](residential-gallery-ii.png)

### Commercial properties

| Property | What to inspect |
| --- | --- |
| [Hearth Lane Bakehouse](hearth-lane-bakehouse.osb) | Bread goes out through a sliding hatch in the arched shopfront. In the bake room, a four-pane northlight sits above the kneading table. **Northlight and cooling trays** cuts through the roof opening and the three slatted trays beneath the worktop. [Portfolio board](../output/portfolio/commercial/hearth-lane-bakehouse.jpg) |
| [Spoke Yard Cycles](spoke-yard-cycles.osb) | The covered wash bay leads into a workshop with a dedicated wheel-building bench beside the parts store. **Wheel bench and repair aisle** shows the lacing jig, overhead rim rail and 1.34 m aisle to the nearest repair stand. [Portfolio board](../output/portfolio/commercial/spoke-yard-cycles.jpg) |
| [Fern Court Offices](fern-court-offices.osb) | The west meeting room opens onto a covered pin-up terrace. Separate doors from the east studio serve a materials room with flat files and a focus room with a window desk. **Materials room and focus desk** cuts through the high interior window that connects them. [Portfolio board](../output/portfolio/commercial/fern-court-offices.jpg) |

![Cooling trays, wheel-building bench and outdoor pinboard](commercial-gallery.png)

### Warehouse studies

| Project | What to inspect |
| --- | --- |
| [Quayline Transfer Shed](quayline-transfer-shed.osb) | Beyond the railed dispatch walkway, the shipping canopy drops 372 mm across its 3.10 m projection. **Shipping canopy and downpipe** cuts through the gutter sump and the downpipe where it passes through the apron beside the last post. [Portfolio board](../output/portfolio/warehouses/quayline-transfer-shed.jpg) |
| [Pomona Cold Store](pomona-cold-store.osb) | A twin-bowl wash station and slatted drainboard face the dry grading bench beside the west window. **Wash bench and grading aisle** cuts through the second bowl, flush floor grate and 1.55 m working aisle. The receiving airlock has its own saved section. [Portfolio board](../output/portfolio/warehouses/pomona-cold-store.jpg) |
| [Rafter Row Timber Depot](rafter-row-timber-depot.osb) | At the public end of the sorting porch, ten angled boards display fir, ash and cedar. **Timber sample porch** measures the 2.40 m entry between the screens. A display window overlooks the relocated order counter. [Portfolio board](../output/portfolio/warehouses/rafter-row-timber-depot.jpg) |

![Dispatch barrier, wash station and timber picking rack](warehouse-gallery.png)

### Architectural design development

Three independent concept studies developed with Codex in OpenStructure. The [18-page portfolio](../output/pdf/architecture-design-development.pdf)
gives each project an overview, a record of its first four revisions and measured details from rounds five through eight.
The [editable revision archive](../output/portfolio/design-development/model-revisions.zip)
contains the starting model and eight revision checkpoints for each project.

| Editable study | Résumé bullet | Portfolio boards |
| --- | --- | --- |
| [Spindle Hall Materials Exchange](spindle-hall-exchange.osb) | Developed a phased adaptive-reuse concept for a 200 m² mill, coordinating three reopened rooflights, a materials library and separate visitor and goods entrances. | [Project](../output/portfolio/design-development/spindle-hall-exchange.jpg) · [Rounds 1–4](../output/portfolio/design-development/spindle-hall-exchange-development.jpg) · [Shelf, sash and porch connections](../output/portfolio/design-development/spindle-hall-exchange-coordination.jpg) · [Goods threshold and yard sash](../output/portfolio/design-development/spindle-hall-exchange-alignment.jpg) · [Rooflight sills](../output/portfolio/design-development/spindle-hall-exchange-water.jpg) · [Stock rack](../output/portfolio/design-development/spindle-hall-stock-rack.jpg) |
| [Rill Court Classroom](rill-court-classroom.osb) | Modeled a courtyard classroom and traced roof runoff through a 7.55 m sloping valley, an exposed outlet and a stone inlet to a planted bed. | [Project](../output/portfolio/design-development/rill-court-classroom.jpg) · [Rounds 1–4](../output/portfolio/design-development/rill-court-classroom-development.jpg) · [Rain-chain suspension and inlet crossing](../output/portfolio/design-development/rill-court-classroom-coordination.jpg) · [Teaching hatch, return walk and valley drip](../output/portfolio/design-development/rill-court-classroom-alignment.jpg) · [Bed overflow and gauge](../output/portfolio/design-development/rill-court-classroom-water.jpg) |
| [Juniper Walk Apartments](juniper-walk-apartments.osb) | Designed four one-bedroom homes across two levels, coordinating shared stair access, stacked kitchen and bath services, and private garden terraces and loggias. | [Project](../output/portfolio/design-development/juniper-walk-apartments.jpg) · [Rounds 1–4](../output/portfolio/design-development/juniper-walk-apartments-development.jpg) · [Guard, screen and stair connections](../output/portfolio/design-development/juniper-walk-apartments-coordination.jpg) · [Sliding hardware and entry thresholds](../output/portfolio/design-development/juniper-walk-apartments-alignment.jpg) · [Twin roof valley and kitchen bowls](../output/portfolio/design-development/juniper-walk-apartments-water.jpg) |

To recreate these studies one revision at a time, use `--base <study-key> <new.osb>`,
then use `--refine-next <previous.osb> <new.osb>` eight times. Starting any of the three
study keys directly produces the final design. The seventh round adds the saved sections
**Rooflight sill to north pitch**, **Bed overflow beneath the court edge** and **Garden valley outlet and rainhead**.
The eighth round fits a sorting shelf into the Spindle Hall review table, adds water-sample
trays at Rill Court and sets a low shelf below each Juniper Walk bedroom window.

![The review table, classroom table and bedroom joinery](design-development-gallery.png)

### Architectural work samples

The [nine-page application portfolio](../output/pdf/architectural-work-samples.pdf) gives each
study an overview and its first four revisions. Three final sheets show the fifth round.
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

![Print ledges, mixing console and equipment rack](application-studies-gallery.png)

### Public Space Studies

The [12-page portfolio](../output/pdf/public-space-studies.pdf) opens each
project with an AI-assisted atmosphere study. Whole-building axonometrics,
plans, detail views and measured sections show how each space fits together.

| Project | What to inspect |
| --- | --- |
| [Oculus Market](oculus-market.osb) | The four folds of each canopy drain to a square brass collector. **Collector and rain leader** follows the offset outlet past the mast and through the paving. The stall and shared table have their own saved sections. [Portfolio board](../output/portfolio/public-spaces/oculus-market.jpg) |
| [Atlas Reading Rooms](atlas-reading-rooms.osb) | **South window and ash blades** cuts through three outward-sloping timber blades and their bronze brackets. The north-facing lanterns light the flat files, and the west porch shelters the entry bench. [Portfolio board](../output/portfolio/public-spaces/atlas-reading-rooms.jpg) |
| [Contour Walk](contour-walk.osb) | Five glass facets enclose each east-facing balcony at the first and third turns. **East balcony at the third turn** cuts the limestone deck and a supporting pier. Other saved sections show the halfway seat and summit map ledge. [Portfolio board](../output/portfolio/public-spaces/contour-walk.jpg) |

![The market stall, map desk and rest bench](public-spaces-gallery.png)

Contour Walk also has an [IFC4 exchange copy](contour-walk.ifc). The native project
contains the saved floor plans and sections. In the IFC file, each ramp flight has
a 14 m horizontal run, a 1.2 m rise and a solid volume of 7.392 m³.

### Portfolio studies

The [eight-page portfolio](../output/pdf/openstructure-selected-works.pdf) pairs
each saved model with an axonometric rendering, plan and long section. The
[detail sheet](../output/portfolio/design-details.jpg) isolates the studio
window, a ceramic sample counter and the lookout's three-stop lift study.
[Light and shelter](../output/portfolio/light-and-shelter.jpg) shows the courtyard canopy,
one north rooflight and the covered upper bridge alongside their saved sections. The last three sheets cover the shared table, glaze library and lift pit.

| Project | What to inspect |
| --- | --- |
| [Compass Mews](compass-mews.osb) · [Board](../output/portfolio/compass-mews.jpg) | Follow the two glazed canopy slopes into the copper valley in the court shelter cross section. The gutter discharges above a flush grate west of the shared table. The eight surrounding studios share one editable wall group. |
| [Kiln Yard](kiln-yard.osb) · [Board](../output/portfolio/kiln-yard.jpg) | Compare the survey and completed roof plans. Three zinc infills are removed to make room for six panes on the north pitch. The north rooflight section cuts through one of the new openings. |
| [Strata Lookout](strata-lookout.osb) · [Board](../output/portfolio/strata-lookout.jpg) | The lift and bridge section follows the route to all three galleries. The upper bridge cross section shows the high west screen, the lower east guard and the fall of the glazed canopy. |

![Compass Mews, Kiln Yard and Strata Lookout](../output/portfolio/selected-works.jpg)

To generate a fresh archive, choose an existing output directory and a new filename.
For example, run `cargo run -p os-ui --example stress_structures -- rotunda tideline.osb`.
The other generator choices are `northlight`, `court`, `contour`, `atlas`, `oculus`,
`mews`, `kiln`, `strata`, `lime-court`, `lantern-stair`, `reedbank`, `loomlight`,
`corbel-garden`, `copper-kite`, `hearth-lane`, `spoke-yard`, `fern-court`,
`quayline`, `pomona`, `rafter-row`, `fold-street`, `stillwater`, `cairn-loop`,
`spindle-hall`, `rill-court`, `juniper-walk`, `sundial`, `tideway`, `helix`,
`saltstep`, `pinefold` and `folio`.
The generator verifies the meshes, undo/redo, native save/reopen and floor-plan
and section output before publishing the file.

To bring a previous portfolio archive forward while keeping the existing entity and view IDs, run `cargo run -p os-ui --example stress_structures -- --refine old-study.osb new-study.osb`.

To reproduce the separate Courtyard House revision, run
`cargo run -p os-ui --example stress_structures -- --refine fixtures/corbel-garden-house.osb fresh-courtyard.osb`.
The source includes the espalier detail. The revision retains the original project name and IDs.
The plant leaves use pitched roof panels and the fitted furniture uses casework.

### Detail section index

| Study | New saved section | Design decision |
| --- | --- | --- |
| [Spindle Hall Materials Exchange](spindle-hall-exchange.osb) | [Material sorting and review bench](../output/portfolio/design-development/spindle-hall-exchange.jpg) | A low ash shelf spans the review trestles. Four divided bays keep boards and brick samples within reach while leaving the worktop clear. |
| [Rill Court Classroom](rill-court-classroom.osb) | [Classroom water sample tray](../output/portfolio/design-development/rill-court-classroom.jpg) | Each worktable holds five stoppered vials in a slotted larch block. A shallow bronze tray beneath the block keeps drips off the tabletop. |
| [Juniper Walk Apartments](juniper-walk-apartments.osb) | [Bedroom shelf below the garden light](../output/portfolio/design-development/juniper-walk-apartments.jpg) | A chestnut shelf bridges the headboard and both bedside supports in each home. A low bronze stop holds books below the garden window. |
| [Fold Street Printworks](fold-street-printworks.osb) | [Print ledge and mounting cleat](../output/portfolio/application-studies/fold-street-printworks.jpg) | A continuous maple cleat closes the gap behind each print ledge. Three steel brackets carry each shelf, with a small lip to catch loose sheets. |
| [Stillwater Listening Room](stillwater-listening-room.osb) | [Mixing console and cable trough](../output/portfolio/application-studies/stillwater-listening-room.jpg) | Two hangers carry a cable tray under the console. A cherry lip retains loose leads between the rack cabinet and the far end of the desk. |
| [Cairn Loop Trailhead](cairn-loop-trailhead.osb) | [Field equipment and wet shelf](../output/portfolio/application-studies/cairn-loop-trailhead.jpg) | The shelves fit between the two end panels. Six larch slats form a low rack where wet boots can drain below the dry storage bays. |
| [Hearth Lane Bakehouse](hearth-lane-bakehouse.osb) | [Cooling rack and tray stops](../output/portfolio/commercial/hearth-lane-bakehouse.jpg) | Each cooling tray runs between the rack uprights. A steel stop at the rear locates the tray, and the front pull sits against the oak edge. |
| [Spoke Yard Cycles](spoke-yard-cycles.osb) | [Rim rail above the wheel jig](../output/portfolio/commercial/spoke-yard-cycles.jpg) | Two steel uprights carry the rim rail down to the worktop above the bench legs. Three pegs hold spare rims clear of the wheel jig. |
| [Fern Court Offices](fern-court-offices.osb) | [Pinboard sill and chalk groove](../output/portfolio/commercial/fern-court-offices.jpg) | The ledge and its end brackets meet the faces of the steel uprights. Two low rails and three stops divide the chalk tray beneath the cork panels. |
| [Quayline Transfer Shed](quayline-transfer-shed.osb) | [Dock rail and flush lane edge](../output/portfolio/warehouses/quayline-transfer-shed.jpg) | The lane strips sit directly on the slab. An ochre-faced rub rail runs below the handrail, marking the edge of the pedestrian route. |
| [Pomona Cold Store](pomona-cold-store.osb) | [Grading bench and crate shelf](../output/portfolio/warehouses/pomona-cold-store.jpg) | Cross ties fit between the four legs. Seven stainless slats rest on the ties below the bowls, forming a draining shelf for empty crates. |
| [Rafter Row Timber Depot](rafter-row-timber-depot.osb) | [Sticker and rack stop](../output/portfolio/warehouses/rafter-row-timber-depot.jpg) | Twelve transverse spacers stop at the faces of the steel uprights. A short stop at each rear end pairs with the existing front restraint. |
| [Loomlight House](loomlight-house.osb) | [Yarn bays beside the loom](../output/portfolio/residential/loomlight-house.jpg) | The shelves now fit between the two end panels. Aligned ash dividers make eight yarn compartments, with low metal lips along the open edges. |
| [Corbel Garden House](corbel-garden-house.osb) | [Espalier and planter sockets](../output/portfolio/residential/corbel-garden-house.jpg) | Bronze sockets surround the two trellis posts where they enter the soil. Four horizontal wires end at the inner faces of the posts. |
| [Copper Kite House](copper-kite-house.osb) | [Flush pantry hinge](../output/portfolio/residential/copper-kite-house.jpg) | Hinges bridge the narrow gaps between the doors and gables. The tallest leaf has a third hinge at mid-height, opposite its pull. |
| [Lime Court House](lime-court-house.osb) | [Pergola post at kitchen doors](../output/portfolio/residential/lime-court-house.jpg) | Moving the end post 870 mm along the ledger clears the kitchen door swing. A bronze foot raises the timber above the court paving. |
| [Lantern Stair House](lantern-stair-house.osb) | [Landing shelves and book stops](../output/portfolio/residential/lantern-stair-house.jpg) | An oak stop runs along the back of each shelf. Four steel bookends divide the open case without filling the entire width of the landing. |
| [Reedbank House](reedbank-house.osb) | [Canopy shoe and gravel margin](../output/portfolio/residential/reedbank-house.jpg) | The gravel edge turns around the two inner pads. Four steel shoes lift the posts clear of the concrete, with an anchor at each corner. |
| [Oculus Market](oculus-market.osb) | [Packing shelf and stall back](../output/portfolio/public-spaces/oculus-market.jpg) | The oak worktops stop against the display walls. Brass lips and paired oak cheeks keep wrapping materials on the raised packing shelves. |
| [Atlas Reading Rooms](atlas-reading-rooms.osb) | [Map desk and paper stop](../output/portfolio/public-spaces/atlas-reading-rooms.jpg) | A raised ash strip catches the edge of the paper. A second, lower bronze rail forms a pencil trough at each of the three window desks. |
| [Contour Walk](contour-walk.osb) | [Rest bench and rising arm](../output/portfolio/public-spaces/contour-walk.jpg) | Two oak arms rise from enamelled sockets. Each follows the rotated seat, leaving a clear stretch of stone between the handholds. |
| [Compass Mews](compass-mews.osb) | [Shared table and drawing rack](../output/portfolio/compass-mews.jpg) | Four slots beneath the oak top hold drawing rolls and folios. The narrow shelf leaves space for knees on both sides of the table. |
| [Kiln Yard](kiln-yard.osb) | [Glaze library and sample rails](../output/portfolio/kiln-yard.jpg) | A shallow larch grid separates two rows of six glaze samples on each counter. The dividers sit below the tile faces so the colors read together. |
| [Strata Lookout](strata-lookout.osb) | [Lift landing and pit return](../output/portfolio/strata-lookout.jpg) | The bridge ends meet the jambs, with bronze sills behind the opening. A continuous pit wall connects the shaft to the base beneath the parked car. |
| [Tideline Rotunda](tideline-rotunda.osb) | [Chart shelf and compass rim](../output/portfolio/original-studies/tideline-rotunda.jpg) | A bronze stop follows the curve of the oak shelf. Nine enamel marks at two-degree intervals carry the geometry of the rotunda onto the desk. |
| [Northlight Works](northlight-works.osb) | [Flat file and paired runners](../output/portfolio/original-studies/northlight-works.jpg) | Each of the twelve flat drawers rests on two steel runners. The rails bridge the side clearances while keeping the drawer fronts separate. |
| [Switchback Court](switchback-court.osb) | [Gallery pier and balcony bearing](../output/portfolio/original-studies/switchback-court.jpg) | Twelve shortened piers receive bronze bearing plates beneath the four lookout girders. The beam depth now fits below each gallery slab. |
