# IFC wall-exchange slice

Status: experimental Rust IFC4 export/import is implemented through `WallIfc`
and CLI commands. Desktop exchange is enabled (`AVAILABLE = true`) after
[independent viewer acceptance](ifc-viewer-acceptance.md). `UnavailableIfc` remains an explicit disabled adapter,
not the implementation used by the CLI. This is not a general IFC importer.

## Supported subset

- IFC4 STEP, a single project, project → sites → buildings → storeys, wall
  containment and standard compressed UUID GlobalIds.
- SI metres, zero site/building origins, storey elevations, planar wall positions
  and yaw, rectangular profiles, positive vertical extrusions and IfcWall bodies.
- Circular native wall paths are explicitly outside the IFC subset; export rejects
  them rather than exporting endpoint chords or a flattened rectangular profile.
- UTF-16 STEP string escaping, including quotes, backslashes and Unicode names.
- Native wall name, identity, endpoints, length, thickness, height and level are
  reconstructed from actual IFC entities; there is no hidden native JSON payload.
- Rectangular and supported profile-shaped hosted doors/windows through `IfcOpeningElement`,
  `IfcRelVoidsElement`, `IfcDoor`/`IfcWindow`, `IfcRelFillsElement`, and optional
  `IfcDoorType`/`IfcWindowType` with `IfcRelDefinesByType`. See the bounded
  opening contract below; the historical viewer acceptance covers walls only.
- Reusable compound straight walls with ordered material layers and instance
  flips. Supported door and window voids cut the full compound thickness.
- Building-scoped straight architectural grid datums with directed endpoints,
  labels and native identities.
- Horizontal floor slabs with authored outlines, internal voids, elevation
  offsets, thickness and material.
- Vertical rectangular architectural columns with level-relative bases and
  optional material.
- Standalone straight stair and ramp flights with both native level references.
- The native construction phase catalog and explicit wall, slab, column, door and window
  creation and demolition phases.

The importer deliberately rejects other entity types, units, schemas, placement
forms, unsupported solid transforms, extra representations, properties and material forms,
custom opening families and unsupported optional fields. It does not import arbitrary files
produced by other applications. Malformed references, duplicate IDs, incomplete
hierarchies, invalid dimensions and oversized/deeply nested input fail explicitly.
Limits: 16 MiB input/output, 100,000 STEP entities, 1,000,000 parsed values, depth
32; export fewer than 3,000 spatial/wall/opening/type entities and names at most 255 characters.
STEP comments, alternate header layouts, general typed property values and
alternate string escape forms are outside this reader. The bounded project
Length property set uses typed length and scalar values. Export uses a fixed serialization
header timestamp for reproducibility, not the actual filesystem creation time.

## Construction phases

The `OpenStructure_Phases` project property set preserves the ordered phase
catalog, including names and stable native IDs. Explicit lifecycles for
supported walls, slabs, columns, doors, windows, straight flights and stair railings use an
`OpenStructure_ElementLifecycle` set with CreatedPhase and optional
DemolishedPhase labels and native phase references. Unassigned elements still
inherit the earliest phase. Import verifies phase identity, order, labels,
chronology and the hosted opening's relationship to its wall. Legacy IFC files
without the property set receive the existing default phase catalog.
The default IFC export contains the full supported model. The native writer
also accepts an explicit phase UUID through `WallIfc::export_report_at_phase`.
That export includes physically present occurrences, with matching host walls,
opening voids and fillings. It retains native identities and the full phase
catalog and reports the selected scope. Desktop and CLI export both default to
all phases. Native view filters remain outside exchange.
[IFC4 occurrence property sets](https://standards.buildingsmart.org/IFC/RELEASE/IFC4/FINAL/HTML/schema/ifckernel/lexical/ifcpropertyset.htm)

## Architectural grids

Two consistent, nonparallel families of native axes in a building export as
one `IfcGrid`. Orthogonal families use `RECTANGULAR` and oblique families use
`IRREGULAR`. The standard 2D footprint reuses the axis curves, and native IDs
are recorded in axis order. Single-direction, multi-direction and ambiguous
collections use one labeled `IfcAnnotation` per datum with a directed polyline
and the `OpenStructure.GridDatum` object type. Both forms preserve exact
endpoints and building containment on reimport. Other IFC applications may
display those annotations without converting them into editable grids.
[IFC4 grids](https://standards.buildingsmart.org/IFC/RELEASE/IFC4/ADD2_TC1/HTML/schema/ifcproductextension/lexical/ifcgrid.htm)
[IFC4 annotation geometry](https://standards.buildingsmart.org/IFC/RELEASE/IFC4/ADD2/HTML/schema/templates/annotation-2d-geometry.htm)

## Floor slabs

Native horizontal slabs export as `IfcSlab` with predefined type `FLOOR`.
The slab placement records the authored top offset relative to its storey.
The Body extrudes vertically from the slab bottom to that elevation. Straight
closed outlines use `IfcArbitraryClosedProfileDef`, and slabs with internal
cutouts use `IfcArbitraryProfileDefWithVoids`. The exterior and interior
polylines preserve the native vertices. Import validates the loops and checks
that the slab can regenerate as a native solid. Shared material assignments,
opaque RGB and explicit construction phases round-trip. Sloping slabs,
compound assemblies and joined slab geometry remain outside this exchange.
[IFC4 profiles with voids](https://standards.buildingsmart.org/IFC/RELEASE/IFC4/FINAL/HTML/schema/ifcprofileresource/lexical/ifcarbitraryprofiledefwithvoids.htm)

## Architectural columns

Native axis-aligned rectangular columns export as `IfcColumn` with predefined
type `COLUMN`. Placement records the center and the base offset from the
storey. The Body extrudes a centered rectangle vertically by the authored
height. Import validates and regenerates the same native prism. Materials,
opaque RGB and explicit lifecycle assignments round-trip. Rotated, slanted
and nonrectangular columns and reusable column types remain outside this
exchange.
[IFC4 column swept solids](https://standards.buildingsmart.org/IFC/RELEASE/IFC4/ADD2_TC1/HTML/schema/ifcsharedbldgelements/lexical/ifccolumnstandardcase.htm)

## Straight stairs and ramps

Native straight flights export as `IfcStairFlight` or `IfcRampFlight` with
predefined type `STRAIGHT`. They are contained by the lower storey and aligned
from the authored start toward the upper endpoint. Their Body sweeps a
stepped stair or sloping ramp profile across the flight width. Standard stair
attributes carry the riser and tread counts and dimensions. The description
preserves the exact upper storey reference, endpoint and structural thickness,
and import checks that data against the swept solid. Materials, opaque RGB
and explicit lifecycle assignments round-trip. Landings, turns and slab
connections remain outside this exchange.
[IFC4 stair flights](https://standards.buildingsmart.org/IFC/RELEASE/IFC4/FINAL/HTML/schema/ifcsharedbldgelements/lexical/ifcstairflight.htm)

### Stair-hosted railings

Straight stair-hosted railings export as `IfcRailing` with predefined type
`GUARDRAIL`. Each railing connects to its stair flight, shares the flight's
lower-storey containment and uses the flight's placement as its local frame.
The Body carries a closed triangulated face set per top rail or post.
Reusable `IfcRailingType` definitions preserve the six native dimensions and
optional shared material, including for unplaced types. The occurrence
preserves its left or right side and any explicit lifecycle. Import validates
the connection, placement, type and member geometry before restoring the
editable native railing. Free-standing and slab-hosted railings and custom
profiles remain outside this exchange.
[IFC4 railing connections and typing](https://standards.buildingsmart.org/IFC/RELEASE/IFC4/ADD2_TC1/HTML/schema/ifcsharedbldgelements/lexical/ifcrailing.htm)

## Compound straight walls

Reusable types use `IfcWallType` and an ordered `IfcMaterialLayerSet`, including
unused project wall types. Each layer preserves its name, thickness, function,
optional material and native ID. A typed wall exports a straight centerline and
`IfcMaterialLayerSetUsage` along local `AXIS2`. For an unflipped wall, the layer
sequence runs from negative to positive local Y. For a flipped wall, it starts
at the opposite face and runs toward negative Y. A native occurrence description
preserves the wall's dormant base thickness and material for later type removal.
The body remains one uncut prism at the effective type thickness. The layer set
defines the composition, and hosted voids span all layers. Import verifies the
centerline, total thickness and consistent assignment before regenerating native
layer geometry. IFC per-layer solids, curved walls, joins and layer wrapping
remain outside this exchange.
[IFC4 material layer set usage](https://standards.buildingsmart.org/IFC/RELEASE/IFC4/ADD2_TC1/HTML/schema/ifcmaterialresource/lexical/ifcmateriallayersetusage.htm)

## Bounded hosted opening contract

The host body remains the uncut source wall prism (stored start/end, full length,
thickness and height). Each opening is placed relative to that wall at
`(offset, 0, sill)`. Its solid has origin `(0, thickness/2, 0)`, axis
`(0,-1,0)` and reference direction `(1,0,0)`. The cut profile lies in
wall XZ and extrudes through the full wall thickness toward wall -Y. The
filling's placement is relative to the opening. Only the wall and filling are
contained in the storey; the opening is never spatially contained.

For typed openings, the type description can preserve two ordered normalized
polygons. The component profile controls the filling mesh. The cut profile
controls the wall void when the type uses a Profile cut, and exports as a
closed two-dimensional `IfcPolyline` in an `IfcArbitraryClosedProfileDef`.
Its points are scaled using the occurrence's nominal width and height, and the
extrusion spans the full effective wall thickness. A shaped component can also
use a rectangular void. Import verifies the actual void and filling geometry
against the native profile data before recreating the editable type. Curves,
multiple rings, holes and partial-depth cuts remain outside this exchange.
[IFC4 arbitrary closed profiles](https://standards.buildingsmart.org/IFC/RELEASE/IFC4/ADD2/HTML/schema/ifcprofileresource/lexical/ifcarbitraryclosedprofiledef.htm)

Instance UUID/name live on the filling root; type UUID/name live on the type
root. The native instance Mark maps to the filling's IFC4 `IfcElement.Tag`
attribute on `IfcDoor` or `IfcWindow`. An unset Mark exports as `$`. Import
validates present tags against the native Mark limits before saving them.
The plan annotation that displays a Mark stays in the native project.
Void and relationship roots receive new UUIDs. Native offset, sill,
dimensions, kind, type assignment and door orientation are reconstructed from
the entities and placements. Legacy fillings retain `OpenStructure.Legacy.v1`;
historical typed doors/windows accept `OpenStructure.Typed.v1`. Typed windows with v1
descriptions and null type descriptions import with inherited sills; all v1
occurrences of a type must agree on dimensions and sill.

Historical v2 typed windows accept `IFCWINDOWTYPE.Description` as
`OpenStructure.WindowType.v2;default_sill=<canonical Rust f64 debug decimal>`.
Each filling's Description is exactly `OpenStructure.Typed.v2;sill=inherit` or
`OpenStructure.Typed.v2;sill=override`. Placement Z always carries the effective
sill. Thus `Some(default)` survives as pinned, independently of occurrence order.
Missing, malformed, mixed-version or inconsistent markers are rejected;
inherited placement Z must equal the type default. Shared width/height must
still agree. Unused v1/v2 types remain outside this exchange.
This is an OpenStructure dialect: other applications may discard descriptions
and are not qualified to preserve native inheritance semantics.

Current typed door/window export uses strict v3 metadata. Type Description is
`OpenStructure.Type.v3;width=<default>;height=<default>`, with
`;sill=<default>` appended only for windows. Numbers use canonical Rust f64
debug decimals. Occurrence Description is
`OpenStructure.Typed.v3;width=inherit|override;height=inherit|override`, with
`;sill=inherit|override` only for windows (each choice is one literal token).
Opening placement Z, aperture and filling dimensions carry effective values.
An inherited value must match its declared type default; an override preserves
an explicit pin even when equal to that default. Defaults therefore survive even
when all occurrences are overridden. Missing, extra, reordered, mixed-version,
noncanonical or inconsistent metadata is rejected, as are door sill markers.
Legacy v1 remains independent; v1 and v2 dimensions import as inherited and
v2 window sill intent is retained. Frozen v1/v2 fixtures and v3 multi-instance
roundtrips cover compatibility. These markers are a bounded native dialect,
not a claim of general IFC interoperability or additional viewer qualification.

Reusable v3 door and window types can be exported before they have any
instances. An unplaced type carries its dimensions, operation, materials,
profiles, construction and parameter bindings with an explicit `unplaced=1`
field. The type has no occurrence relationship or fabricated filling geometry.
Unplaced single doors have undefined IFC handedness until placed. Ordinary
unplaced paired doors record the active fraction in the left panel entry as
the exchange convention. Import restores the native type and checks that the
unplaced marker agrees with the occurrence relationships.
[IFC4 door type exchange](https://standards.buildingsmart.org/IFC/RELEASE/IFC4/FINAL/HTML/schema/ifcsharedbldgelements/lexical/ifcdoortype.htm)

The mapping follows [IfcDoor placement and operation](https://standards.buildingsmart.org/IFC/RELEASE/IFC4/ADD2_TC1/HTML/schema/ifcsharedbldgelements/lexical/ifcdoor.htm)
and [IfcDoorTypeOperationEnum](https://standards.buildingsmart.org/IFC/RELEASE/IFC4/ADD2_TC1/HTML/schema/ifcsharedbldgelements/lexical/ifcdoortypeoperationenum.htm),
using host-relative jambs rather than national handedness names:

| Native hinge / swing | Filling origin relative to void | Filling X direction | IFC operation |
| --- | --- | --- | --- |
| Start / Left | `(0,0,0)` | `+X` | `SINGLE_SWING_LEFT` |
| End / Left | `(0,0,0)` | `+X` | `SINGLE_SWING_RIGHT` |
| Start / Right | `(width,0,0)` | `-X` | `SINGLE_SWING_RIGHT` |
| End / Right | `(width,0,0)` | `-X` | `SINGLE_SWING_LEFT` |

Filling +Y determines swing; -X above is a 180-degree yaw, with +Z still up.
Typed occurrences take operation from the type and leave occurrence
PredefinedType/OperationType unset. One shared native type is never split or
merged: occurrences requiring different IFC operation values cause export to
fail. Opposite hinge **and** swing can share one type through the placement
mapping. Windows use identity placement relative to the void and reflect their
effective pane alignment in the filling solids. Legacy and typed Fixed windows
retain `SINGLE_PANEL` with no panel
properties. Ordinary typed Casement windows use `SINGLE_PANEL` with a
`SIDEHUNGLEFTHAND` panel. Ordinary typed Sliding windows use
`DOUBLE_PANEL_VERTICAL` with a `SLIDINGHORIZONTAL` panel at `LEFT` and
`FIXEDCASEMENT` at `RIGHT`. The type owns the panel properties. Import checks
the supported layouts and rejects missing, shared or orphaned panel records.
Typed paired casements use `DOUBLE_PANEL_VERTICAL` with outward side-hung
panels at `LEFT` and `RIGHT`. A type-owned `IfcWindowLiningProperties` carries
the mullion width and normalized centerline offset, including the authored
frame inset. The lining description
preserves the exact native Start sash fraction. Off-center pairs require the
effective opening width to match the type width so the shared IFC offset stays
accurate. Centered pairs support width overrides. Sidelight types use the
separate classification below.
[IFC4 window operation and panel layout](https://standards.buildingsmart.org/IFC/RELEASE/IFC4/ADD2/HTML/schema/ifcsharedbldgelements/lexical/ifcwindow.htm)
[IFC4 window lining properties](https://standards.buildingsmart.org/IFC/RELEASE/IFC4/FINAL/HTML/schema/ifcarchitecturedomain/lexical/ifcwindowliningproperties.htm)

Typed paired hinged doors use `DOUBLE_DOOR_SINGLE_SWING` with left and right
`SWINGING` panel properties. Their complementary width ratios follow the filling's
local jambs. The v3 occurrence description adds `active=left` or `active=right`
to preserve which leaf is active. The single-door yaw convention still controls
swing direction. A shared type must have consistent left and right ratios across
occurrences.
[IFC4 door operations](https://standards.buildingsmart.org/IFC/RELEASE/IFC4/ADD2_TC1/HTML/schema/ifcsharedbldgelements/lexical/ifcdoortypeoperationenum.htm)
[IFC4 door panel properties](https://standards.buildingsmart.org/IFC/RELEASE/IFC4/FINAL/HTML/schema/ifcarchitecturedomain/lexical/ifcdoorpanelproperties.htm)

Supported typed doors and windows preserve component depth, frame width and
frame depth in an optional type `construction=` field. Typed windows also
preserve their default pane alignment and any `pane=` occurrence pin, including
a pin equal to the current type default. The standard filling tessellation
carries the dimensioned frames and pane positions. Import requires that
geometry to match the restored construction. These fields use the native
resolution rules for host thickness, clear opening dimensions and frame fit.
Custom property maps, tilt, mirrored occurrences, transverse movement of the
void, and partial-depth cuts remain outside this exchange. The parser accepts
exactly 9 arguments for OpeningElement, 13 for
Door/Window and their types, 9 for DoorPanelProperties/WindowPanelProperties,
16 for WindowLiningProperties, and 6 for
Voids/Fills/DefinesByType relationships.
Missing, duplicate, wrong-kind and orphan relationships fail. Every filling
must share its host's storey. Import constructs a temporary model and runs
`Model::validate` (including clearance/overlap checks) before returning it.
The optional occurrence field `clearance=Start:<metres>`,
`clearance=End:<metres>` or `clearance=Equal:0.0` preserves a fixed host-end
lock or equal end gaps on straight walls. The equality record is native
metadata and requires the canonical zero difference. Each lock is
checked against the IFC placement, host length and effective opening width
before import succeeds. OpenStructure restores the native lock so later
host-length and opening-width edits continue to settle it. Other IFC tools
can use the exported placement and dimensions.

For a series on one straight wall, the OpenStructure occurrence field
`clearance=Gaps:<index>:<count>` identifies a wall-wide series. Two further
colon-separated UUIDs identify the first and last opening for an anchored
span. The reader requires canonical integers, complete unique positions
and valid references. It checks measured placement against the reconstructed
gaps. The IFC4 test suite checks both record forms, and the independent
validator compares wall-wide gaps on the exported typed and legacy cases.
External tools can read the geometry without implementing these native rules.

For supported straight walls, `clearance=Align:<reference-uuid>` in the
OpenStructure occurrence description identifies the opening that drives
the exported center. The native reader verifies the canonical UUID, the
projection against the stored placement and the complete dependency graph.
The Rust exchange test covers legacy doors and typed windows, moving the
reference after import and corrupt records. The independent validator
derives each center from the IFC void's world placement, the wall's
direction and the filling's overall width. It compares both projected
stations in building XY, verifies the expected elevation of each containing
storey and checks that both storeys belong to one building. Typed fixtures
retain two storeys for opening centers, jambs, wall axes and outer faces.
The rule is specific to
OpenStructure. Interoperability with other editors is limited to the
exported geometry and placement.

Other opening alignments use
`clearance=Anchor:<moving>:<target>:<reference-uuid>` in the same field.
Moving anchors are `Start`, `Center` and `End`. A target is one of those
opening features or `Grid`, `Axis`, `Left` or `Right`. A center-to-center
pair retains the shorter `Align` record above. The reader rejects aliases,
unknown features, malformed UUIDs and inconsistent stations. For the
independent check, IfcOpenShell reads world placements, jamb widths, grid
polylines and wall solids. The validator compares each exported moving
point with the stated reference.

Supported fillings export a `Body`/`Tessellation` representation at their authored pose,
with a closed `IfcTriangulatedFaceSet` per native panel, pane, sash part or mullion.
Coordinates are relative to each filling placement. Import checks these solids
against geometry regenerated from the filling semantics and still accepts older
bodyless exports for Default poses. For nondefault poses a final `pose=` field
in the existing Legacy.v1 or Typed.v3 occurrence description carries exact
single- or paired-door angles, the sliding fraction, or single- or paired-casement
angles. Paired door angles follow active/inactive leaf identity. Paired casement
angles follow Start/End sash identity. Import requires matching tessellation and
validates ranges and operation compatibility. Other IFC readers can render the
posed tessellation without interpreting the native description.
General family relationships remain outside exchange. The export report
describes these omissions and `IfcAdapter::export` requires loss acknowledgement.
General third-party IFC import and interactive viewer qualification for these
fillings remain open.
[IFC4 triangulated face sets](https://standards.buildingsmart.org/IFC/RELEASE/IFC4/ADD2_TC1/HTML/schema/ifcgeometricmodelresource/lexical/ifctriangulatedfaceset.htm)

An assigned material on a supported homogeneous straight wall is exported
through a direct `IfcRelAssociatesMaterial` relationship. The uncut wall prism
carries its opaque RGB style. The opening void geometry stays unstyled. A wall
and an opening type using the same project material reference one `IfcMaterial`
and recover the same native material ID on import.
[IFC4 material associations](https://standards.buildingsmart.org/IFC/RELEASE/IFC4/ADD2_TC1/HTML/schema/ifcproductextension/lexical/ifcrelassociatesmaterial.htm)

Supported typed openings can assign project materials to their Panel, Frame
and optional Lite roles through an `IfcMaterialConstituentSet`. The assigned material's native ID,
density and exact opaque RGB are preserved in its description. Styled filling
solids carry standard IFC RGB values, and import checks those values against
the reconstructed assignments. A role can retain its material even if the
current type has no visible solid for that role. Unreferenced materials and
native cut patterns remain outside this exchange.
[IFC4 material constituent sets](https://standards.buildingsmart.org/IFC/RELEASE/IFC4/ADD2_TC1/HTML/schema/ifcmaterialresource/lexical/ifcmaterialconstituentset.htm)
[IFC4 surface shading](https://standards.buildingsmart.org/IFC/RELEASE/IFC4/ADD2_TC1/HTML/schema/ifcpresentationappearanceresource/lexical/ifcsurfacestyleshading.htm)

Sidelight doors and windows use IFC4's `USERDEFINED` operation or partition
with the label `OpenStructure.Sidelight`. The type description preserves the
fixed side, its nominal width fraction, mullion width and primary operation.
Occurrence data preserves any explicit side pin and the door hinge in the
primary bay. An assigned sidelight material has a separate Lite role. When
that role is unset, the sidelight uses the Panel material. The tessellation
shows the actual frame, divider and both bays. OpenStructure restores the
editable layout, including paired and operable primary bays and width
overrides. Other IFC readers can display the geometry. Editing the native
sidelight layout requires support for the OpenStructure classification.
[IFC4 door types](https://standards.buildingsmart.org/IFC/RELEASE/IFC4/ADD2_TC1/HTML/schema/ifcsharedbldgelements/lexical/ifcdoortype.htm)
[IFC4 window types](https://standards.buildingsmart.org/IFC/RELEASE/IFC4/ADD2_TC1/HTML/schema/ifcsharedbldgelements/lexical/ifcwindowtype.htm)

Authored opening accessories round-trip on supported typed doors and windows.
The type description preserves ordered accessory IDs, names, normalized
profiles, offsets, depth and attachment mode. An explicitly assigned material
has an `Accessory:<id>` constituent, and each accessory solid carries its own
geometry and color. The Body shows hardware in its authored position, including
parts attached to moving panels, leaves and sashes. Import checks the Body and
restores editable accessories so they follow later pose changes in OpenStructure.
Generic IFC family editing remains outside this scope.

Shared project Length and Scalar parameters export through the project property
set `OpenStructure_LengthParameters`, including unused parameters. Each standard
`IfcPropertySingleValue` carries its evaluated `IfcLengthMeasure` or `IfcReal`.
Its description preserves the native parameter ID, literal fallback and exact
formula source. Opening type metadata preserves width, height and sill bindings,
their inactive literal values, and accessory position, depth and offset bindings.
The exported solids use the evaluated dimensions. Import reevaluates the
bounded graph, checks the published values and filling geometry, and restores
the drivers so later edits propagate to inherited dimensions. Instance pins
retain their authored values. Other applications can read the evaluated IFC
properties. Editing the native graph requires support for this dialect.
[IFC4 single-value properties](https://standards.buildingsmart.org/MVD/RELEASE/IFC4/ADD2_TC1/RV1_2/HTML/schema/ifcpropertyresource/lexical/ifcpropertysinglevalue.htm)

## Data loss and commands

Export reports omitted native views,
materials unused by supported walls or openings, cut patterns,
extension properties and additional named relationships. CLI export requires
`--allow-loss` when there are warnings. Keep the original `.osb` file. Import
creates a fresh default 3D view and reports that original native-only data cannot
be recovered. Native save is still `.osb`; IFC is an exchange copy, not a backup.

Model-schema-2 extension entities have no IFC mapping and block export, including
with `--allow-loss`. This avoids making an incomplete wall-only representation
of a plugin model. Unused plugin requirement records are separately reported as
omitted metadata. Supported wall exchange remains IFC4, not IFC4.3.

```powershell
.\tools\cargo.ps1 run -p os-app '--' --export-ifc project.osb exchange.ifc --allow-loss
.\tools\cargo.ps1 run -p os-app '--' --import-ifc exchange.ifc imported.osb
```

Add `--phase <phase-uuid>` to `--export-ifc` to export a physical snapshot for
that project phase. The selected scope is reported as an exchange warning and
requires `--allow-loss`. A missing or invalid phase UUID leaves the output path
untouched.

Both CLI outputs must be new paths in existing directories. Publication uses a
same-directory temporary file and no-clobber persistence. Rejected input creates
no output, cannot overwrite an existing file and cannot mutate an open document.
Import validates the complete native graph and regenerates wall geometry before
publishing a native project.

`IfcAdapter::export` rejects losses; use `WallIfc::export_report` to obtain the
bytes plus warnings for an explicit acknowledgement workflow. Prefer
`import_report` for its default-view diagnostic. Neither API writes files.

## Verification performed

Final desktop-slice local workspace check: 46 tests passed (including one doctest), strict
Clippy, rustfmt, locked/offline executable build and 333-package Rust license
metadata check passed. The IFC implementation adds no Rust package versions.

- Rust round trips: stable semantic IDs, spatial relationships, all dimensions,
  rotated endpoints, elevations and identical regenerated meshes; Unicode names,
  empty models, loss reporting, malformed/unsupported input and bounded parsing.
- CLI integration tests: full native→IFC→native flow, acknowledgement refusal,
  no-clobber behavior, invalid input and extension/argument rejection.
- `fixtures/wall-exchange.ifc`: independent IfcOpenShell 0.8.5 schema/EXPRESS
  validation with zero errors. Open CASCADE tessellation gives 12 triangles,
  volume 7.35 m³ and bounds (0, −0.15, 3) to (7, 0.15, 6.5) metres.
- `fixtures/rotated-walls.ifc`: independent schema/EXPRESS validation with zero
  errors; two 12-triangle walls, 5.25 m³ each, verified rotated bounds and storey
  elevations 0 and 4.2 metres. These are independently authored native examples.
- Reproducible independent checks are configured in CI for frozen fixtures and
  freshly exported CLI output. Hosted CI has not been run locally.
  Supplying the original `.osb` as a second validator argument additionally checks
  standard IFC GUID expansion against source UUIDs and compares wall placements,
  directions and dimensions directly with the native source.

```sh
python -m pip install -r tools/ifc-validation-requirements.txt
python tools/validate-ifc.py fixtures/wall-exchange.ifc
python tools/validate-ifc.py fixtures/rotated-walls.ifc
cargo test --workspace --all-features --locked
```

On this development machine the validator is isolated under `work/venv`;
invoke `work/venv/Scripts/python.exe` for the commands above. No Python runtime is needed by the
application. IfcOpenShell metadata declares LGPLv3+; it is development-only, not
linked or bundled into the Rust binary. Project license/legal review is still
pending. The Rust adapter adds no third-party runtime packages beyond existing
workspace dependencies. Validation transitive Python dependencies are not a
fully locked supply-chain environment.

Hosted-opening evidence (2026-09-23): `cargo test -p os-ifc --all-features`
passes 17 tests, with one independent gate ignored by default. The tests include
both kinds, typed/Legacy/mixed instances, shared and equal-but-distinct types,
all four door orientations, reversed/rotated/elevated hosts, regenerated cut
geometry, malformed links/transforms, nondefault families, atomic failure and
the STEP entity/value/size/depth limits. Package all-target Clippy with warnings
denied and the workspace formatting check pass.

The configured environment is now `work/venv/Scripts/python.exe` with
IfcOpenShell 0.8.5. `tools/validate-ifc.py` passes both existing wall fixtures;
it intentionally expects gross wall volumes and is not the hosted-hole gate.
`crates/os-ifc/tests/validate_hosted.py`, invoked by the ignored Rust test,
independently validates 32 generated fixtures / 128 openings using IFC4 EXPRESS
rules, source UUID/name/type/Mark comparisons, physical hinge/swing and placement
checks, paired door widths, window panel layouts, paired casement mullions, authored poses,
shaped void profiles, frame and pane dimensions, sidelights, accessory attachments,
shared Length and Scalar property measures, formula source, construction phases,
element lifecycles, slab outlines/voids, column prisms, straight flights, stair
railing hosts, type dimensions, closed members and world bounds, and host-end clearance locks,
per-solid transverse positions,
wall and opening material identity, opening roles and surface RGB, compound
layer order and wall instance flips,
closed filling meshes, Open CASCADE filling and void bounds and volumes, and
net host volumes. Generated IFC and source
TSV evidence is retained in a unique temporary directory printed by the test.
No Python dependency is added to the application.

```powershell
$env:OS_IFC_PYTHON = (Resolve-Path work/venv/Scripts/python.exe).Path
cargo test -p os-ifc --test exchange independently_validate_hosted -- --ignored --nocapture
cargo clippy -p os-ifc --all-features --all-targets -- -D warnings
cargo fmt --all -- --check
```

## Desktop workflow

Open **File → IFC4 wall exchange** and enter the separate `.ifc` path. Choose
**All phases** or a named phase for export. **Export IFC…** shows the selected
scope and exchange warnings for acknowledgement. A document change while that
confirmation is open requires a new export preview. Existing IFC files require
explicit replacement consent, and a race-created destination triggers another
confirmation. Export includes committed changes and leaves the native save
path and dirty state unchanged.

**Import IFC…** parses and regenerates a staged document before confirmation.
If there are unsaved edits, cancel and save them first or choose **Discard and
import**. Cancellation/errors preserve the current model, history, scene, paths,
selection and drafts. Acceptance replaces the document with the prepared snapshot,
clears the native path, marks it unsaved and asks you to choose a new `.osb` path.
Import cannot be undone. Unapplied property drafts are explicitly warned about.

The external-viewer gate passed in the localhost-only upstream viewer. See the
[inspection report](ifc-viewer-acceptance.md) for fixtures, screenshots, reproduction
and dependency limitations. The desktop acceptance tests additionally exercise
File-menu input, acknowledgement/cancellation, overwrite races, blocked shortcuts,
compact/DPI layouts and the import→native-save dirty-state lifecycle.

General third-party IFC import, material/property mappings, custom opening families and
multiple unit systems are later work. Native proprietary BIM formats remain out
of scope.

## Public references

- [buildingSMART IFC4 ADD2 TC1 schema](https://standards.buildingsmart.org/IFC/RELEASE/IFC4/ADD2_TC1/HTML/)
- [IfcOpenShell validation API](https://docs.ifcopenshell.org/autoapi/ifcopenshell/validate/index.html)
- [ADR 0003](decisions/0003-ifc-wall-exchange.md)
