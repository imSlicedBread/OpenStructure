# Native .osb format, container 2 / model schema 119

Schema 119 adds an optional `underlay` object to a floor plan or reflected
ceiling plan. A view without a reference omits the field. For example,
a plan looking down from the next level above its base can store

```json
{"underlay":{"base":"bbc78b15-0cf0-4eda-af6f-e75908f813e0","top":"48154aba-e969-40c4-95b1-93930843b5f4","direction":"LookDown"}}
```

Both UUIDs refer to levels in the plan's building. The top is strictly
higher than the base. A required `top` of `null` means **Unbounded**.
The two directions are `LookDown` and `LookUp`. An explicit null underlay,
an unknown field, an incomplete record or an unresolved level is invalid.
The project stores no copied geometry, source view or cache. Plan settings
remain at version 4. Container 2 is unchanged.

Schema 118 migrates by updating headers, leaving underlays off. Models
labelled 118 or earlier must omit the field, including null values.
The [underlay storage tests](../crates/os-storage/tests/plan_settings.rs)
exercise a two-storey 118 file, its opening locks and sheet, both directions
and invalid payloads. Full-model plugins require native API 99.

Schema 118 adds `Align` to the native `opening_clearances` records. For
example, the following record fixes the End jamb to a grid.

```json
{"end":{"Align":{"anchor":"End","reference":"bbc78b15-0cf0-4eda-af6f-e75908f813e0","target":"Grid"}},"distance":0.0}
```

The moving anchor is `Start`, `Center` or `End`. A target is an opening
station such as `{"Opening":"Start"}`, or one of `Grid`, `WallAxis`,
`LeftFace` and `RightFace`. The reference UUID must resolve to the
corresponding entity. Use the original `AlignedTo` representation for
center-to-center locks. A duplicate representation or a distance other
than positive zero fails validation.

The offset equals the projected station less the anchor's share of the
effective width, within 1e-8 m. Grids, opening targets and wall targets
must share the follower's building. Resolve each wall's level to obtain
the building. Compare plan coordinates in building XY, independently of
storey elevation. Neither the temporary reference plan nor its drawing
is stored. Files with cross-level locks require a reader supporting those
references. Earlier readers restricted wall and opening targets to the
same level. The solver checks all affected openings before committing.
Earlier files keep their existing locks during header
migration. Model or template data labeled 117 or earlier must omit
`Align`. Schema 118 used native Model API 98.

Wall axis and face targets also resolve against circular walls. They use
one crossing on the finite sweep. The wall UUID, path and effective
thickness determine the reference. No sampled segments or intersection
index are stored. Files using these locks require a reader that supports
curved wall references. Earlier schema 118 builds limited them to straight
walls.

Schema 117 adds a directed center alignment to `opening_clearances`. The
key is the opening that follows. Its record stores the reference opening
UUID and a canonical positive zero distance, for example
`{"end":{"AlignedTo":"bbc78b15-0cf0-4eda-af6f-e75908f813e0"},"distance":0.0}`.
The two hosts must be distinct and in the same building. The saved jamb
station must agree with the projected reference center minus half the
effective width to within 1e-8 m. The loader rejects missing references,
cycles (including paths through EQ spans), invalid projections and
inconsistent positions. Group templates use local opening slots.

Migration advances model and entity headers without adding locks. An
alignment record in a file labeled 116 or older fails migration, including
in a group template. Native full-model transport uses API 97.

Schema 116 adds `EqualGaps` to the native `opening_clearances` records.
Each driven opening stores a zero difference, a zero-based index, the
number of driven members, and optional anchor UUIDs. For example, the
first member of a wall-wide pair stores
`{"end":{"EqualGaps":{"anchors":null,"index":0,"count":2}},"distance":0.0}`.

Wall ends bound a series of 2–256 driven openings when anchors are null.
Two distinct opening UUIDs on the same host bound 1–254 interior members.
The ordered pair identifies the facing jambs. Indices must cover exactly
0 through count minus one on that host and span. A driven member cannot
be an anchor. Positions must agree with the calculated gaps within 1e-8 m.
The solver subtracts all effective member widths from the available length,
then divides by the number of members plus one. All gaps must be at least
1 mm. Native group templates store local slot identities for anchor pairs.

Migration advances headers without creating locks and rejects series in
files labeled 115 or earlier, including templates. The container remains at
version 2. Schema 116 used native API 96.

Schema 115 adds the `Equal` variant to `opening_clearances` in the model and
group templates. The canonical record is `{"end":"Equal","distance":0.0}`.
The stored difference between the two gaps must be positive zero. The
opening offset must equal half the host length minus half the effective
opening width within the existing 1e-8 m tolerance. Migration advances native
headers, preserves existing fixed locks and leaves unlocked placements free.
Older files containing an equality record are rejected before migration.
The container stays at version 2. Native full-model transport uses API 95.

Schema 114 allows different positive `rows_per_segment` values at different
orders of one schedule series. The wire fields are unchanged. Null across the
series means even distribution. In manual mode each distinct order consumes
up to its own limit, and the last order receives the remainder. Duplicate
placements of an order must agree on its limit. Mixed modes are rejected.
Migration checks that schema 113 used a uniform limit before advancing its
headers. Full-model transport uses API 94.

Schema 113 adds optional `segment` metadata to a sheet schedule placement.
A non-nil `series` UUID identifies the split. Each distinct zero-based
`order` (0–999) receives a slice in ascending order. Repeated orders display
the same slice. A shared nullable `rows_per_segment` selects even distribution
or a positive line limit (up to 10,000) with the remainder on the last page.
All members reference the same saved schedule. No row snapshots are stored.
Older placements keep the whole table. Migration rejects segment keys in
earlier schemas before adoption. Full-model transport uses API 93.

Schema 112 adds optional ordered schedule `conditional_formatting` rules and
`conditional_format_on_sheets`. Rules reference a selected target column,
reuse the schedule filter condition types, and store an RGB background.
Older archives retain their original appearance. Native full-model transport
uses API 92.

Schema 111 adds optional column headings, horizontal alignment and precision
to saved column formatting. Existing columns retain their headings, left
alignment and default precision. Native full-model transport uses API 91.

Schema 110 adds optional `column_formatting` to saved schedules. Entries
reference selected instance columns and store a mixed-value override and
an optional calculation. Calculations are valid for measured columns. Older
archives retain their schedule-wide mixed-value display. Native full-model
transport uses API 90.

Schema 109 adds optional `collapse_groups`, `mixed_values` and a selectable
`Count` column. A collapsed presentation retains the selected columns and
shows one data row per group. Existing archives retain their presentation
and columns. Native full-model transport uses API 89.

Schema 108 adds optional `itemize_groups` to saved schedule definitions. A
grouped schedule can retain its instance columns and display group headers,
subtotals and spacing around its instance rows. Older archives keep their
saved summary presentation. Native full-model transport uses API 88.

Schema 107 adds optional `group_formatting` and `hide_grand_total` fields.
Formatting is indexed by the four group positions. Each entry can enable a
header or blank row or hide its enclosing subtotal. Older archives keep their
previous grouping output. Native full-model transport uses API 87.

Schema 106 accepts up to four ordered grouping keys in saved schedules and
expands `group_descending` to four Boolean positions. Schema 105 directions
retain their first two positions and new positions default to ascending.
Native full-model transport uses API 86.

Schema 105 adds optional `sort_descending` and `group_descending` settings to
saved schedules. The latter is a pair of Boolean values indexed by the saved
group keys. Older archives default to ascending, and a position without a group
key must remain ascending. Native full-model transport uses API 85.

Schema 104 permits up to two ordered grouping keys in Room Finish schedules.
The existing `group_by` array stores the keys, and legacy Room Finish definitions
retain an empty array. Summary rows and measurements are derived at read time.
Native full-model transport uses API 84.

Schema 103 permits saved room finish filters for text, area, perimeter, and
lifecycle phases. Earlier room schedules keep their empty filter lists.
Native full-model transport uses API 83.

Schema 102 adds the optional Perimeter column and sort to Room Finish
schedules. Perimeter is derived from the current enclosure. Saved schedules
retain their selected columns and sort when upgraded. Native full-model
transport uses API 82.

Schema 101 stores wall instances excluded from room topology in the
sparse `non_room_bounding_walls` set. Each UUID must identify a saved wall.
Older walls migrate as room-bounding. Native full-model transport uses API 81.

Schema 100 adds nested link identities to room boundary signatures. Each
nested side stores the root-to-leaf placement UUIDs and the source project
and boundary UUIDs. Native full-model transport uses API 80.

Schema 99 stores a set of excluded placement UUID paths on opening schedules.
The root must be a link owned by the document. Paths can address a direct
link, a nested placement, or an unavailable child at the link depth limit.
Detaching a root removes its exclusions. Older files migrate with an empty
exclusion set. Native full-model transport uses API 79.

Schema 98 stores the UUIDs of project links set to Attachment in a sparse
`project_link_attachments` set. Every entry must reference a saved project
link. An absent entry means Overlay. Older projects migrate to Overlay and
cannot declare the new field under an earlier schema. Native full-model
transport requires API 78. Container 2 and generic API 2 retain their formats.

Schema 97 stores hidden project link instances per floor plan or reflected
ceiling plan. Each assignment pairs a saved view UUID with attachment UUIDs.
Older projects migrate with their attachments visible in every plan. Native
full-model transport requires API 77, with generic API 2 and container 2.

Schema 96 adds opt-in linked-opening scope and an optional Source column to
saved Door, Window, and All schedules. Older schedules retain their saved
columns and host-only scope. False is omitted from the saved format. Files
declared under an earlier schema reject an authored linked scope or Source
column. Native full-model transport requires API 76. Container 2 and generic
API 2 keep their formats.

Schema 95 adds per-link room level mapping. An absent host-level entry uses
automatic elevation alignment. A source level UUID selects that level for
room topology, and an explicit null excludes the host level from the link’s
room boundaries. Older files keep automatic alignment. Native full-model
transport requires API 75. Container 2 and generic API 2 keep their formats.

Schema 94 saves the **Room Bounding** choice on project links. Earlier links
migrate with the choice off. Room signatures keep the existing UUID encoding
for host boundaries. A linked boundary stores the attachment, source project,
and source boundary UUIDs alongside its direction. Detached signatures remain
valid room records and can be repaired. Native full-model transport requires
API 74. Container 2 and generic API 2 keep their formats.

Schema 93 saves native project link descriptors. Each link has its own UUID,
a path relative to the host project file, the source project UUID and accepted
archive SHA-256, a placement transform, and host-to-source phase UUID pairs.
The host saves the descriptor and continues to reference the separate source
archive. Older projects migrate with an empty link collection. Native
full-model transport requires API 73. Container 2 and generic API 2 retain
their formats.

Schema 92 adds the Created in, Demolished in, and Phase status opening tag
presets. Existing projects keep their saved tag presets. Files declared under
earlier schemas reject the new preset values on authored opening tags. Native
full-model transport requires API 72. Container 2 and generic API 2 retain
their formats.

Schema 90→91 gives each saved Perspective view its own phase setting.
Existing Perspective views migrate to **All phases**. The setting can follow
Latest or pin a project phase UUID. Files declared under earlier schemas
reject the Perspective settings field. Native full-model transport requires
API 71. Container 2, generic API 2, and opening type package 11 keep their formats.

Schema 89→90 upgrades world-oriented facade settings from v1 to v2. Existing
facades migrate to **All phases**, preserving their baseline, side, crop,
depth, and linked sheet references. A facade can follow Latest or pin a
phase UUID. Native full-model transport requires API 70. Container 2,
generic API 2, and opening type package 11 retain their formats.
See [facade settings](native-elevations.md#world-oriented-multi-wall-facades-schema-66).
The schema 90 build passed all 44 storage unit tests, including the frozen
facade v1 migration and its malformed-input checks.
Schema 90 also accepts the Complete, Existing + demolished, and New +
demolished filter choices in plans and native schedules. A file declared under
an earlier schema must use one of its original filter choices.

Schema 88→89 upgrades linked wall elevation settings from v1 to v2. Existing
elevations migrate to **All phases**, preserving their crops and wall links.
Phase modes can follow Latest or pin a phase UUID. A named pin must resolve
in the project. Native full-model transport requires API 69. Container 2,
generic API 2, and opening type package 11 retain their formats.
See [linked elevations](native-elevations.md#phase-specific-elevations).

Schema 87→88 upgrades section settings from v2 to v3. Every section now stores
its phase mode. Migration preserves existing section geometry and assigns
**All phases**. New settings can follow the latest project phase or pin a phase
UUID. A saved pin must reference an existing phase. Native full-model transport
requires API 68. See [native sections](native-sections.md).

Schema 86→87 adds optional creation and demolition fields, sorts, and phase
filters to native opening schedules. Migration advances native headers and
preserves existing definitions. Native full-model transport for schema 87 used
API 67. See [native phases](native-phases.md#phase-aware-opening-and-room-finish-schedules-schema-48).

Both upgrades reject section or schedule phase data declared under an older
schema that cannot represent it. Container 2, generic API 2, and opening type
package 11 retain their formats.

Schema 85→86 adds Mark sorting and text filtering to saved opening schedules.
Migration advances native headers and preserves existing definitions. A legacy
payload carrying either new option is rejected. Native full-model transport
for schema 86 used API 66. Container 2, generic API 2 and opening type package 11 retain
their existing formats.

Schema 84→85 adds the required `opening_marks` map keyed by native opening UUID,
the Mark tag preset, and the optional Mark schedule column. Migration gives
older openings no mark and preserves their names, tags, and schedules. The
native full-model transport advances to API 65. Container 2, generic API 2,
and opening type package 11 retain their existing formats.

Schema 83→84 adds paired casement window types, independent Start and End
sash angles, and sash accessory attachments. It upgrades opening family v10
to v11 without changing existing opening operations or poses. Native full
Model transport used API 64. See [hosted openings](native-hosted-openings.md#paired-casement-windows-schema-8384).

Schema 82→83 adds required `plan_graphics_rules`: ordered predicates per authored
FloorPlan, evaluated against live resolved model values. The strict migration
rejects any pre-83 occurrence (including empty/null), inserts an empty map and
advances native headers. Current-schema payloads must contain the map. Native
full-model transport for this increment used API 63/schema 83. Container 2, generic API 2,
PlanSettings and family/package 10 are unchanged. See
[rule-based plan graphics](native-plan-graphics-rules.md) for bounds and semantics.

Schema 81→82 adds required `plan_element_graphics_overrides`, sparse per-view
stroke overrides for native FloorPlan walls, door/window symbols, and slab
boundaries. Each element can override cut and/or projected color, paper weight,
and solid/dashed pattern; absent roles inherit the current phase/category result.
The map is independent of category/template bindings and retains assignments
while elements are hidden or cropped. Drawing resolution applies overrides only
to currently visible geometry. Migration inserts an empty map and advances
native headers; nonempty override data declared under an older schema is
rejected. This increment used native full-model API 62/schema 82. Generic API 2,
container 2, family/package 10, and issue-bundle contracts are unchanged.

See [per-element plan graphics](native-plan-element-overrides.md).

Schema 80→81 adds typed `group_definitions` and `group_instances` maps for
wall-rooted groups, with stable template slots mapped to live member UUIDs.
Migration initializes both maps and advances native headers. Native API 61
requires schema 81. Family/package 10, generic API 2, container 2 and issue-bundle
contracts are unchanged. See [native model groups](native-model-groups.md).

Schema 79→80 adds required `plan_hidden_openings`, a map from authored FloorPlan
view UUIDs to nonempty sets of native opening UUIDs hosted on the plan level.
Limits are 4096 openings per view and 10000 view/opening assignments per project.
Migration rejects any legacy occurrence, including null or empty, then inserts
an empty map and advances native headers. Current wire rejects missing maps,
empty sets, duplicate IDs, invalid references and excessive assignments.
Native API 61 carried this field in schema 81 model transport. The current
schema 84 transport carries it through API 64.
Family/package 10, generic API 2, container 2 and issue-bundle contracts are
unchanged. See [hidden openings](native-hidden-openings.md).

Schema 78→79 adds optional `plan.annotation_crop` in the existing view-plane
basis. It requires and contains a finite rectangular model crop, and is limited
to floor plans, including enlarged-plan targets. Absent preserves legacy output.
Migration rejects the new field even when null in legacy input, preserves
existing parameters and advances native headers. API 60 accompanies this change;
family/package 10, generic API 2 and container 2 are unchanged.
See [annotation crops](native-annotation-crops.md).

Schema 77→78 adds annotation-only Drafting views with required crop/scale
settings and no level or model projection. Existing view parameters and UUIDs
are preserved; legacy drafting fields (including null) or Drafting kinds are
rejected atomically. Native API 59 requires schema 78; family/package remain 10.
See [standalone drafting views](native-drafting-views.md).

Schema 76→77 adds required nullable parameter formulas, Scalar units and family-10
extrusion bindings. Legacy Length values migrate as literals; UUIDs and existing
payloads are preserved. Legacy input containing formulas/bindings is rejected.
Native API 58 and package 10 accompany this wire change. See
[typed parameter formulas](native-parameter-formulas.md).

Schema 75→76 adds required `text_notes` and permits configured Section owners
for `detail_lines`. Existing Plan line parameters and world-XY interpretation
are preserved. Section coordinates are discriminated by the owning immutable
ViewKind and mean station/project elevation, not world XY. Notes store view
UUID, strict position, text, width/text height in paper mm, Left/Center/Right
alignment and required nullable leader tip. The new map or Section detail lines
in old input is rejected atomically. Current input requires `text_notes`.
See [detail drafting](native-detail-drafting.md) for text limits and layout.

Schema 74→75 adds required `section_callouts`, keyed by stable marker UUID. Each
`core.section_callout` stores parent/target Section UUIDs, ownership, a strict
station/elevation rectangle (`min`/`max`, x=station, y=elevation), and optional
viewport destination UUID. Legacy input containing this map is rejected even
when empty or null; current input must contain it. Migration adds an empty map
and advances native headers without modifying existing payloads. Native API 56
requires schema 75; container/generic API and opening-family/package versions
are unchanged. See [section callouts](native-section-callouts.md).

Schema 73→74 adds model-linked rectangular plan callouts and a required,
sheet-local `detail_number` on each viewport. Migration assigns existing
viewports deterministic numbers in order and rejects ambiguous callout/detail
fields in schema-73 input. Callouts preserve parent/target/marker identities;
they do not duplicate model elements. Native full-model providers require API
55/schema 74. At that milestone opening family and `.osot` versions remained 9; container 2, generic
API 2, and drawing-issue bundle bytes are unchanged. See
[native plan callouts](native-callouts.md).

Schema 72→73 advances opening families 8→9 with explicit `ActiveLeaf` and
`InactiveLeaf` attachments on rectangular paired doors. The strict migration
preserves existing attachment values and rejects new semantics in legacy wires.
That increment required API 54/schema 73; `.osot` uses version 9. Container 2,
generic API 2 and drawing-issue records/bundle bytes were unchanged.
Frozen schema72/package8 evidence is in `os-storage/tests/paired_leaf_accessories.rs`.

Schema 71→72 advances opening families from 7 to 8 for explicit `MovingSash`
accessory attachments on rectangular Casement and Sliding Start sashes. Migration
preserves old `OpeningFixed`/`PrimaryPanel` values, IDs, pins and instance poses;
it rejects new semantics in legacy wire versions. Frozen model/package fixtures
and roundtrip tests are in `os-storage/tests/moving_sash_accessories.rs`. Native
full-model providers then required API 53/schema 72; `.osot` packages used version 8.
Drawing-issue metadata and archived bundle bytes are not rewritten by this step.
Container 2 and generic API 2 remain unchanged.

Schema 70→71 adds ordered `sheet_sets` and `drawing_issues` metadata collections.
Empty maps may be omitted on the wire; migration introduces empty collections,
rejects ambiguous pre-existing fields in older inputs atomically, and advances
native headers without changing existing geometry or opaque payloads. Each set
stores ID/name/ordered sheet IDs. Issue metadata stores ID/set/sequence/revision,
description/ISO date/recipients/ordered sheets/supersedes, Draft/Review/Issued state,
a frozen manifest and its SHA256, and the chosen archive path after issuance.
Issued records do not require their original live sheet/view definitions to remain
present. Attachments and archive bytes are not added to native model snapshots or
Document auxiliary files.

A separate `.osissue` ZIP v1 contains exactly three regular files: canonical UTF-8
`manifest.json`, ordered A3 vector `drawings.pdf`, and `integrity.sha256`. The latter
hashes the exact manifest/PDF bytes; native issue metadata anchors the manifest
hash. The manifest includes schema/API/application versions, source-model SHA256,
source session/revision, source-view settings revisions, ordered sheet identities
and labels, provider activation/software/API versions, and warning decisions.
Readers enforce entry/size/path/version/hash checks, reject duplicate directory
entries and symlinks, and never regenerate historic bytes. Maximum bundle size is
32 MiB, manifest 2 MiB, and set 100 sheets. Publication is synced, atomic, same-directory
and no-clobber; successful issue establishes an explicit undo/redo boundary.
Native-project save remains separate from bundle publication. See
[native sheet issues](native-sheet-preview.md#frozen-ordered-drawing-issues-schema-71--native-api-52).

This increment introduced API 52/schema 71; generic API 2 and native
container 2 remain unchanged.

Schema 69→70 adds the project `material_patterns` collection and optional
`MaterialParams.cut_pattern` reference. Existing schema-69 materials receive no
pattern and continue to render solid fills. Pre-existing pattern fields in
schema-69 input are treated as ambiguous and rejected atomically. Material
pattern definitions are bounded, project-owned parallel cut hatches used by
native Sections; opening-type package v7 transfers only referenced definitions.
This increment introduced native API 51/schema 70; current providers require
API 58/schema 77. Generic API 2 and container 2 remain unchanged. See
[native material patterns](native-material-patterns.md).

Schema 68→69 advances native entity headers for new dimension discriminants:
`SectionHorizontal`/`SectionVertical` layouts and `SectionWall`/`SectionOpening`
UUID+feature references. Existing payloads, identities, view settings and opaque
metadata remain unchanged; schema-68 input claiming the new discriminants is
rejected atomically. Section dimensions resolve only in their owning Section
frame, independently of Elevation references. At schema 69, native Model API 50
was required; current providers use API 58/schema 77. Generic API 2 and container 2 remain unchanged. Frozen migration and
populated live/orphan save/reopen evidence: `os-storage/tests/section_dimensions.rs`.

Schema 67→68 migrates configured section definitions from settings version 1
to version 2. The new fields persist viewer side, cut-only versus finite-depth
background projection, station crop, far depth and drawing scale. Existing
sections migrate to Left / CutOnly, a 30 m far-depth default, the full marker
station interval and scale 1:100; their UUIDs, endpoints, elevations, view
metadata and extension payloads are preserved. Ambiguous or malformed legacy
section definitions reject the migration atomically. Native API 49/schema 68
is required; generic API 2 and container 2 are unchanged. Frozen fixture,
migration and save/reopen evidence: `tests/section_v2.rs`.

Schema 66→67 advances native headers and migrates each opening family from version
6 to 7, adding a required empty `extrusions` list. Legacy families already carrying
that field, including null, are rejected atomically. IDs, opaque metadata and
existing geometric parameters remain intact. Family 7 stores up to 16 additive
profile extrusions, each with a stable type-local UUID, name, simple normalized
profile, metric position, exact depth/normal offset, explicit attachment frame
and nullable material reference. Derived meshes and drawing contours are not
stored. Model validation checks every effective instance, including dimension
overrides. Native API 48/schema 67 is required; generic API 2 and container 2 are
unchanged. `.osot` independently advances from package 5 to 6. Frozen migration,
ambiguity and populated round-trip evidence: `tests/opening_extrusions.rs`.

Schema 65→66 adds distinct `ViewKind::Facade` and optional `ViewParams.facade`.
Strict version-1 settings persist world `origin`, horizontal unit `axis`, viewer
`side`, `marker_length`, station/elevation crop and ordered finite `near_depth` /
`far_depth`. The required associated level identifies the building and plan
marker level; no mesh, hidden-line result or separate marker entity is stored.
The view UUID identifies its derived marker. Existing wall-local Elevation
settings and dimensions retain their semantics. Header-only migration rejects
legacy Facade kinds or facade fields (including null) before mutation, preserving
IDs and opaque metadata. Tests: `os-storage/tests/facades.rs`. This introduced
native API 47/schema 66; at the later section-dimension increment providers
required API 50/schema 69. Current providers require API 58/schema 77.

Schema 64→65 adds `DimensionLayout::ElevationHorizontal/ElevationVertical` and
explicit `DimensionReference::ElevationWall/ElevationOpening` variants. Each
reference stores its entity UUID and `Start/End/Bottom/Top` nominal feature.
Horizontal dimensions require Start/End; vertical dimensions require Bottom/Top.
The existing dimension entity stores two references, a signed offset and orphan
hint in station/absolute-project-elevation coordinates. Measurements remain
derived; existing Plan references retain world-XY semantics. Header-only
migration rejects these new layouts/references in legacy payloads, including
additional anchors, without touching opaque properties/extensions. The frozen
schema-64 fixture and live/orphan round trips are in storage elevation tests.
This increment introduced native Model API 46; the later section-dimension
increment required API 50, and current providers require API 58/schema 77.
Generic API 2 and container 2 are unchanged.

Schema 63→64 introduces linked native straight-wall `Elevation` views and optional
`ViewParams.elevation`. The strict migration changes only root/native-header
versions, rejecting any legacy elevation field (including null) or Elevation
kind while preserving opaque properties/extensions. Settings version 1 persists
`host`, `side` (`Left`/`Right`), `min_station`, `max_station`, `bottom_elevation`
and `top_elevation`. Both sides use the current wall start-to-end station axis;
vertical coordinates are absolute project elevations. Crops must be finite,
strictly ordered and within +/- 1000000 metres. The stable host UUID follows
moves, rotations and endpoint reversal; side means current directed-wall side.
Reversing start/end flips the physical viewed face for a stored Left or Right
side. Station zero moves to the new start; existing crop offsets keep their
numeric values relative to the current start. No world-facing direction is stored.
Missing/deleted or subsequently curved hosts remain persisted orphans, including
sheet placements. Creating/editing views and deriving geometry require a current
native straight-wall host. Elevation views may have no associated level.
Container 2 and generic API 2 remain unchanged. Migration and save/reopen coverage
is in `crates/os-storage/tests/elevations.rs`.

Schema 62→63 introduces `DimensionLayout::ArcLength`. The migration changes only
model/native-header versions. Existing parameters, IDs, relationships and opaque
properties/extensions remain intact. Legacy files containing the new layout or
inconsistent native headers are rejected atomically. The frozen schema-62 fixture
and live/orphan save/reopen tests are in `os-storage/tests/arc_dimensions.rs`.
The layout stores paired Start/End anchors of one wall and a signed radial
offset; analytic measurements and display samples remain derived. Native API
44/schema 63 is required; ZIP container 2 and generic API 2 are unchanged.

Schema 61→62 adds the required `casework_types` and `casework` root
collections. Migration rejects either pre-existing key, inserts both empty,
advances native headers, and validates before adoption. Native full-model
plugins then required API 50/schema 69; current providers require API 56/schema
75. Container 2 and generic plugin API 2 are unchanged. See [native casework](native-casework.md) for current scope and
limitations.

Schema 60→61 adds the required `ramps` root collection for native straight-run
ramps. Migration rejects a pre-existing key, inserts an empty map, advances
native headers, and validates before adoption. Ramp rise and slope remain derived
from the referenced levels; container 2 and generic plugin API 2 are unchanged.
At that increment, native full-model plugins required API 50/schema 69; current
providers require API 58/schema 77.

Schema 59→60 adds the required `railings` and `railing_types` root collections.
The strict migration requires both keys to be absent, inserts empty maps,
advances native entity headers and validates before adoption. Stair-hosted
railing instances persist a stair reference, shared-type reference and side;
member positions are derived. Native full-model plugins now require API
58/schema 77. Container 2 and generic plugin API 2 are unchanged.

Schema 58→59 adds required root collections for curtain systems, curtain panel
types and mullion types. The strict migration requires all three collections to
be absent, inserts them empty, advances native entity headers and validates the
migrated model before adoption. Curtain assemblies persist level ownership,
baseline dimensions, grid identities, panel assignments and mullion spans;
their components are derived from that topology. Native full-model plugins now
require API 46/schema 65. Container 2 and generic plugin API 2 are unchanged.
Current geometry support and remaining curtain-system limitations are recorded
in [native curtain systems](native-curtain-systems.md).

Schema 57→58 adds required `OpeningFamily.door_leaves` (family version 6).
Existing opening types migrate to `Single`; placed opening poses are preserved.
The strict migration requires family version 5 and absence of the new field,
then advances model and entity headers atomically. Native full-model plugins now
require API 40/schema 59. Container 2 and generic plugin API 2 are unchanged.
Opening type packages advance independently to version 5.

Schema 56→57 adds required `OpeningParams.open_state`, a tagged per-instance
pose: `Default`, `DoorAngle` (0–90 degrees), `SlidingFraction` (0–1), or
`CasementAngle` (0–90 degrees). Door `Default` preserves the historical 90°
leaf pose; window `Default` preserves closed geometry. Sliding and Casement
states apply only to eligible rectangular components on straight hosts; other
openings retain their prior pose and report that editing is unsupported. The
strict migration requires the field to be absent, inserts `Default` on every
existing opening, advances native headers and validates a copy before adoption.
Native full-model plugins now require API 58/schema 77. Container 2, generic API
2 and opening-type package format remain unchanged. See
`crates/os-storage/tests/opening_states.rs` for persistence and migration.

Schema 55→56 adds required root maps `length_parameters` and
`opening_type_length_bindings`. Parameters are `core.length_parameter` entities
with stable UUIDs, a name, explicit `Metres` unit and a finite nonnegative value
(maximum 64 per project). Bindings are keyed by opening-type UUID with required
nullable `width`, `height`, and `sill` parameter UUIDs. Empty bindings are omitted;
door sill bindings are forbidden. The authoritative type resolver validates
effective dimensions, including unplaced types. Instance pins take precedence.
Migration requires both new maps to be absent, adds empty maps and advances
native entity headers; existing dimensions remain literals. That milestone
introduced API 37/schema 56; current native plugins use API 58/schema 77.
Container 2 and generic API 2 remain unchanged.
See `os-storage/tests/opening_lengths.rs` for persistence and legacy migration.

Schema 54→55 adds the required root `opening_clearances` map. Its keys are
native opening UUIDs; each value stores one Start/End host endpoint and a
nonnegative centerline distance in metres. The explicit migration requires the
map to be absent, inserts an empty map (existing openings stay unlocked), and
advances native headers atomically. Current full-model native plugins use API
58/schema 77; generic API 2 and container 2 are unchanged. IFC export rejects a document
with these locks because the exchange format cannot preserve their constraint.
See `os-storage/tests/opening_clearances.rs` for migration and save/reopen
coverage.

Schema 53→54 replaces `WallParams.start`/`end` with the required tagged
`WallParams.path`. `Straight { start, end }` preserves existing endpoints;
`CircularArc { center, radius, start_angle_rad, signed_sweep_rad }` stores an
analytic circular centerline. Arc samples are derived for bounded display and
are not persisted. Migration wraps every schema-53 straight wall, advances all
native entity headers, and rejects pre-existing path data or malformed legacy
endpoints atomically. Frozen schema-53 migration and straight/arc save-reopen
evidence is in `crates/os-storage/tests/wall_arcs.rs`. At schema 54 the native
model API was 35; current compatibility is API 58/schema 77. Generic API 2 and
container 2 are unchanged.

Schema 52→53 adds `DimensionReference::WallFace { wall, side, station_m }` for
linear dimensions. Left/Right are relative to stored Start→End; stations are
metric distances from Start. Resolution uses the live effective wall thickness,
including compound layer totals. Angular dimensions remain endpoint-only.
The migration changes only the root and all native entity headers, requires
schema-52 headers, rejects face variants in any older-schema dimension, and
validates a copy before adoption. Missing or shortened hosts remain repairable
orphans. Frozen migration, ambiguity and save/reopen evidence:
`os-storage/tests/dimension_faces.rs`. At that milestone native model API was
34/schema 53; current API is 58/schema 77. Generic API 2,
container 2 and opening-type package 3 are unchanged.

Schema 51→52 adds required type-level `OpeningTypeParams.window_operation`
(`Fixed`, `Sliding`, or `Casement`). Existing types migrate to `Fixed`; legacy
windows also resolve as Fixed. This metadata selects a 2D plan symbol only and
does not animate or change generated 3D window geometry. The migration advances
all native headers, rejects ambiguous preexisting values, and validates a copy
before adoption. Current native full-model plugins use API 58/schema 77;
generic API 2 and container 2 are unchanged. Opening-type packages are version
3; v1/v2 imports default the field to Fixed.

Schema 50→51 adds required nullable `OpeningParams.lite_side_override`. Null
inherits a typed two-bay family's default Start/End lite; a value pins the
instance side, including when it matches the type default. Migration adds null
to every opening and advances all native headers, rejecting ambiguous fields
and validating the migrated copy before adoption. At schema 51, native full-model
plugins used API 32/schema 51; current plugins use API 58/schema 77. Generic API
2 and container 2 are unchanged.

Schema 49→50 advances each opening family from version 4 to 5 and adds the
required nullable `side_lite` field for bounded fixed-lite/two-bay door and
window types. Existing families migrate to null and retain their previous
single-panel geometry. The strict migration rejects ambiguous fields or family
versions and validates the complete migrated copy before adoption; all native
headers advance. Frozen schema-49 migration and failure coverage is in
`crates/os-storage/tests/two_bay_families.rs`. At schema 50, native full-model
plugins used API 31/schema 50; schema 51 used API 32; current plugins use API
58/schema 77. Generic API 2 and container 2 are unchanged.

Schema 48→49 adds required `PlanVisibility.doors` and `windows` booleans inside
version-4 `PlanSettings`; both default to true. They independently control
door/window symbols and dependent plan annotations for that view without
removing the hosted openings from wall-cut geometry. The strict atomic
migration requires version-3 plan settings without either new key, adds `true`
for both, advances every native header, and validates a copy before adoption.
Partial/ambiguous old settings and missing or invalid current fields reject.
Frozen schema-48 preservation and save/reopen evidence is in
`crates/os-storage/tests/opening_visibility.rs`. Native full-model transport is API
30; generic API 2 and container 2 remain unchanged.

Schema 47→48 adds required `ScheduleParams.phase` to every saved schedule.
Door/Window/All schedules store either `LegacyUnphased` or phase-aware settings
with a nullable target UUID (null follows Latest) and a required `PhaseFilter`.
RoomFinish remains unphased. Existing schema-47 schedules migrate to
`LegacyUnphased` to preserve report results; the migration rejects an ambiguous
preexisting phase field, validates/advances all native headers, and validates a
copy before adoption. Missing or invalid current-schema values reject. Pinned
phase references cannot be deleted. Frozen fixture and round-trip evidence is in
`crates/os-storage/tests/schedule_phases.rs`. Native full-model transport is API
30; generic API 2 and container 2 are unchanged.

Schema 46→47 inserts required `ScheduleParams.group_by: []` on every saved
schedule and advances all native headers. At most two distinct ordered opening
group keys are supported; RoomFinish requires an empty list. Preexisting grouping,
malformed collections/headers and missing current-schema fields reject atomically.
See `crates/os-storage/tests/schedule_grouping.rs` for the frozen migration and
save/reopen tests. Current native full-model transport is API 58/schema 77;
generic API 2 and container 2 remain unchanged.

Schema 45→46 adds required `pane_position_override` to every opening. Explicit
null inherits the type default; Center/LeftFace/RightFace pin a typed window.
Doors and legacy openings require null. Equal-to-default overrides remain pinned.
Migration validates all native collections and schema-45 entity headers, rejects
preexisting override fields (including null), adds null, advances headers and
validates a disposable model before adopting it. Malformed/partial data and
missing fields in schema 46 are rejected atomically. Frozen migration/save-reopen
coverage is in `crates/os-storage/tests/window_panes.rs`.

Schema 45 upgrades strict `PlanSettings` from version 2 to 3. Each plan stores
`target_phase` (a project phase UUID, or explicit null to follow the latest phase)
and `phase_filter` (`ShowAll`, `ShowExisting`, `ShowNew`, `ShowDemolished`, or
`ShowTemporary`). The 44→45 migration pins older plans to the latest project
phase and `ShowAll`, preserving all other settings and advancing native headers.
Both fields are required in version 3. Partial/ambiguous legacy fields, invalid
references and unknown filters reject atomically. A pinned phase is a view
reference and cannot be removed while that reference remains. Native full-model
transport currently requires API 58/schema 77; generic API 2 and container 2 are unchanged.

Schema 44 adds ordered project phases and element lifecycles. New documents
contain `Existing` and `New Construction`; native walls, openings, floors,
stairs, roofs, ceilings, columns, rooms and room separators can reference
creation/demolition phases. The explicit 43→44 migration assigns all existing
phaseable elements to Existing and advances native headers. Generated phase IDs
are deterministic per project. Ambiguous preexisting phase fields are rejected.
Migration validates a copy before adoption; the
container remains version 2. See [native phase coverage](native-phases.md).
Current native full-model plugins use API 58/schema 77; generic API 2 is
unchanged.

Schema 43 adds tagged associative dimension references for native wall endpoints
and opening jambs. The 42→43 migration strictly converts legacy wall endpoint
objects, advances native headers, and rejects ambiguous reference shapes
atomically. The frozen `schema-42-dimension-anchors.json` fixture verifies
preservation; `dimension_anchors.rs` covers `.osb` save/reopen. Container 2 is
unchanged. At that historical schema, native full-model plugins used API 24;
current compatibility is API 58/schema 77. Generic API 2 remains unchanged.

Schema 42 adds required `ScheduleParams.filters`, empty for new definitions.
Rules have an explicit `kind` tag (`text` or `numeric`), snake_case field and
operator names, and a `value` string or f64 metre threshold. For example:
`{"kind":"text","field":"name","operator":"contains","value":"Entry"}`.
Door/Window/All definitions support at most 32 AND rules. Text is trimmed,
nonempty, bounded to 256 UTF-8 bytes without controls; numeric values are finite.
Typed fields/operators reject incompatible combinations. RoomFinish requires
empty filters. The explicit 41→42 migration requires the schedules map, adds
empty filters to every existing schedule, rejects any preexisting filters field
as ambiguous, and advances all native entity headers. Migration validates a copy
before adoption. Current-schema schedules missing filters are rejected.
The dedicated `schema-41-schedule-filters.json` fixture and
`crates/os-storage/tests/schedule_filters.rs` cover migration, preservation,
round trips and atomic failure. Rows remain derived, never persisted.

Schema 41 adds the required opening-tag `label_preset` enum. The explicit
40→41 migration assigns `Full` to existing tags and advances native headers;
an ambiguous preexisting preset is rejected atomically. At that milestone,
native full-model plugins used API 24/schema 43; API 39/schema 58 was a later
compatibility level. Current compatibility is API 58/schema 77. Generic API 2
and container 2 are unchanged.

Schema 38 adds the required `roofs` map of native single-plane roof entities.
Each roof stores its level, optional material, outer boundary and opening rings,
vertical thickness/top offset, slope anchor/direction, and signed rise per run.
The atomic 37→38 migration adds an empty map and advances native headers; an
already-present roof map in schema 37 is rejected as ambiguous. Roofs are not
exchanged through IFC in this increment; both import
and export fail closed when an IFC roof is encountered. See
[native roofs](native-roofs.md).

Schema 39 adds the required `ceilings` map of horizontal level-relative native
ceiling entities and upgrades saved plan settings to version 2 for the distinct
upward-looking reflected-ceiling range. The atomic 38→39 migration adds an empty
map, advances headers, and preserves prior floor-plan ranges. See
[native ceilings](native-ceilings.md).

Schema 40 adds the nullable `CeilingParams.boundary_room` source identity. The
atomic 39→40 migration initializes existing ceilings as manually bounded and
advances native headers. Room-backed ceilings resolve their current boundary
from the accepted room topology; unresolved links retain their last saved outline
for repair or detachment. Schema 40 is an intermediate model version.

Schema 37 added the required `stairs` map for native straight flights between
two levels. Rise and going derive from the referenced level elevations and the
authored plan run/riser count. The atomic 36→37 migration added an empty map and
advanced native headers; at schema 37 native full-model plugins used API 18/schema 37.
Stair geometry remains unsupported by IFC export until stair exchange is
implemented. See [native stairs](native-stairs.md).

Schema 36 adds required `FloorParams.holes`, an authored list of strictly
contained, disjoint inner boundary rings. The atomic 35→36 migration inserts an
empty list for every existing floor and advances native headers/root, preserving
all floor data, IDs, and opaque extension payloads. Current-schema missing
opening lists are rejected. At the schema-36 milestone, native full-model API 17
required schema 36;
generic API 2 and container 2 remain unchanged. See
[native slab openings](native-floor-slabs.md).

Schema 35 adds required nullable `RoomParams.floor_material`, `wall_material`,
and `ceiling_material` UUID fields. Each non-null reference must exist in the
project materials map; whole-model transaction validation rejects removal of a
referenced material. Finish code strings remain independent, with no inference
between codes and references. The atomic 34→35 migration inserts null for all
three fields in every room and advances the root and every native header.
Any pre-existing reference field in schema 34 (including null) is rejected.
Room IDs, signatures, finish strings, material RGB, extensions and schedule
definitions are preserved. Current schema requires all three fields and rejects
missing or dangling references. At the schema-35 milestone, native API 16
required schema 35; generic API 2 and container 2 remain unchanged. See
[native rooms](native-rooms.md).

Schema 34 adds required `MaterialParams.color`, exactly three integer RGB bytes
in 0..=255. The atomic 33→34 migration assigns each existing material its prior
`SurfaceIdentity.color()` swatch: `[140 + b[0] % 80, 140 + b[1] % 80,
140 + b[2] % 80]` from the material UUID bytes. Any pre-existing `color` field
is ambiguous and rejected. All native headers/root advance; IDs, geometry,
density, assignments, room finish strings and opaque extensions are preserved.
Current files reject missing/malformed colors. At the schema-34 milestone,
native full-model API 15 required schema 34; generic API 2 and container 2
remain unchanged. See
[shared material colors](native-material-colors.md) for evidence and limitations.

Schema 33 adds required nullable `RoomParams.floor_finish`, `wall_finish` and
`ceiling_finish` strings. Present codes are trimmed, nonempty, at most 128 UTF-8
bytes and contain no control characters. They represent finish intent only.
Saved schedules add `RoomFinish`, eight room columns and room sorts; incompatible
column/category/sort combinations are rejected. Existing Door/Window/All
definitions retain their meaning. Derived room area and rows are never stored.
The atomic 32→33 migration inserts null fields, advances all native headers/root,
rejects ambiguous fields or legacy room-category schedules, and preserves UUIDs,
boundary signatures, definitions and opaque extension payloads. Current-schema
missing finish fields are errors. Native full-model API 14 required schema 33;
generic API 2 and container 2 are unchanged. See [native rooms](native-rooms.md).

Schema 32 advances reusable opening families from version 3 to 4 and adds
required nullable `panel_material` and `frame_material` UUID references. The
panel assignment applies to the door leaf or window pane; the frame assignment
applies to generated rails. The atomic 31→32 migration inserts null assignments
for existing families and advances native headers/root. Ambiguous preexisting
fields are rejected. Native full-model plugin API 13 carries schema 32; generic
API 2 and container version 2 are unchanged. See
[door/window material assignments](native-opening-materials.md).

Schema 31 adds the required `opening_tags` map. Each `core.opening_tag`
stores its owning plan view UUID, opening UUID and world XY position. Labels
derive from live instance/type parameters; missing and wrong-level targets remain
persisted with visible diagnostics. One tag per opening per view is enforced.
The atomic 30→31 migration rejects an existing map, inserts an empty map and
advances native headers/root; all prior fields and opaque extensions survive.
See [opening-tag evidence](native-opening-tags.md).

IFC behavior is documented separately; plugin schema/API compatibility does
not alter the bounded IFC exchange protocol.

Schema 30 adds required serialized `OpeningParams.width_override` and
`height_override`, each `Option<f64>`. Null inherits the shared type default;
a number pins the instance, including an explicit value equal to the default.
Legacy definitions keep their dimensions and require both overrides to be null.
Resolved dimensions must be finite and at least 1 mm, fit the family/frame and
host, and pass whole-model overlap/clearance validation.
The explicit atomic 29→30 migration inserts null into both fields on every
opening and advances all native headers/root. Either pre-existing field is
ambiguous and rejected. IDs, definitions, existing sill overrides, geometry and
opaque extensions are preserved; missing fields in current files are rejected.
Frozen schema-29 coverage and save/reopen checks live in
`crates/os-storage/tests/opening_dimensions.rs`. The earlier 28→29 sill
migration remains an independent step in the chain.

Schema 29 adds required `OpeningParams.sill_override: Option<f64>`. Explicit
`null` inherits a typed window's `OpeningTypeParams.sill`; a number pins that
instance, even when equal to the default. Legacy definitions retain their sill
and require `null`. Doors reject sill overrides. Effective sill must be finite,
zero or at least 1 mm, and satisfy existing host clearance and separation rules.
The explicit 28→29 migration inserts `null` into every opening and advances
all native headers and the root version. A pre-existing override is ambiguous
and rejected atomically. IDs, type references, legacy sills, geometry and opaque
extension payloads are preserved. Current-schema missing fields are errors.
Container version 2 and generic plugin API 2 are unchanged; current native API is 58/schema 77.

Schema 25 adds optional frame width/depth fields to reusable opening families
and advances their family payload to version 2. The 24→25 migration defaults
frame width to zero and depth to 50 mm, preserving the pre-frame opening geometry.
Frame members are derived; they add no independent model entities or UUIDs.
At the schema-37 milestone, native full-model plugins used API 18/schema 37.
The 27→28 migration adds empty
plan-graphics template and view-binding maps and advances native headers without
rewriting opaque plugin payloads. The 26→27 migration added the first-class
native `columns` map. Generic API 2 is unchanged.

Schema 25→26 advances opening families to version 3 and adds an independent
`cut_profile`, defaulting to the full rectangle so existing door/window host
geometry remains unchanged. A family may select the profile as its host cut;
straight-wall meshes, plan cut/projection footprints, sections, and layer
quantities are derived from the same bounded polygon partition. The component
profile must fit inside the host cut. Generated rectangular frame rails require
a rectangular host cut. Migration updates native headers and preserves all
other fields, identities, and opaque extensions.

Schema 23 adds `pane_position` to project-owned opening types. Existing window
types migrate to `Center`, preserving their current geometry; doors are valid
only with `Center`. Legacy opening definitions remain independent and resolve
to `Center` without acquiring a type field. Migration 22→23 rejects ambiguous
pre-existing values, advances native entity headers, and preserves all other
fields and identities. See [native hosted openings](native-hosted-openings.md)
for the plan/3D behavior. At the schema-23 milestone, native full-model plugins
used API 5/schema 23;
generic API 2 is unchanged.

Schema 22 adds required `wall_types` and `wall_type_assignments` maps for
project-owned compound wall assemblies and per-wall type/flip assignments.
Migration 21→22 rejects pre-existing fields, adds empty maps, advances native
entity headers, and leaves pre-existing walls independent with their saved
dimensions and material; no legacy walls are automatically grouped into shared
types. See [native wall types and layers](native-wall-types.md) for the profile
resolver, geometry, quantities, and export boundaries. A frozen schema-21
fixture verifies identity-preserving migration and save/reopen.

Schema 21 adds the required `wall_joins` UUID map of tagged `core.wall_join`
entities for explicit butt, perpendicular corner and perpendicular tee
relationships between native straight walls. Geometry is derived from stable
wall UUIDs, endpoint anchors, and (for tees) a host station; contact alone never
creates a join. Migration 20→21 preserves explicit butt-join UUIDs and anchors
as tagged butt joins, rejects ambiguous payloads, and advances the model/native
header versions. Migration 19→20 still creates an empty join map without
inferring connectivity from coincident endpoints. See
[native-wall-joins.md](native-wall-joins.md) for constraints and limitations.
Frozen schema-19 and schema-20 fixtures are under
`crates/os-storage/tests/fixtures/`.

Schema 19 adds the required `room_separation_lines` UUID map of
`core.room_separation_line` entities. Each line stores an existing level and
two world XY endpoints in metres. It has no thickness or 3D solid. Level-owned
lines join same-level wall centerlines in the room face solver, independent of
view crop; crop only clips their visible plan graphics, picking, and snapping.
The existing room `boundary_signature` remains an ordered directed cycle of
globally unique UUIDs, so wall-only signatures retain their exact representation
and mixed wall/separator boundaries need no source tag. A topology change may
leave an existing room unresolved without changing its saved identity or seed.
Migration 18→19 rejects any pre-existing `room_separation_lines` field, inserts
an empty map, and advances the model and native entity header versions. The
focused migration and save/reopen test is
`crates/os-storage/tests/room_separation_lines.rs`; native-window and print
qualification remain open.

Schema 18 adds the required `detail_lines` UUID map of `core.detail_line`
entities. Each line stores `view`, `start` and `end`; points are world XY metres.
The view must be a configured Plan with a valid level. Endpoints must be finite,
within ±1,000,000 m, and more than 1e-9 m apart. Identity is globally unique,
and the collection is limited to 10,000 lines. Line data is independent of
walls and 3D solids. The explicit 17→18 migration rejects any pre-existing
`detail_lines` field, adds an empty map, and advances every native entity header,
including sheets and schedules. Opaque extension payloads are unchanged. The
frozen schema-17 fixture and atomic rejection tests live in
`crates/os-storage/tests/detail_lines.rs`.

Schema 17 adds required `schedule_placements` to every sheet. Each placement has
an independent UUID, a saved schedule UUID and `paper_rect_mm` (`min_mm`, `max_mm`).
Paper coordinates use millimetres from the top-left, +X right, +Y down. Validation
checks global IDs, schedule references, a 16-placement bound, page/frame bounds,
and overlap with viewports, other tables and the fixed title block. Rows are never
stored in placements. Removing a referenced schedule fails document validation.
The explicit 16→17 migration adds an empty array to every old sheet, rejects any
pre-existing placement field, and advances native headers including schedules.
The bounded UI currently composes one viewport and one table per page.

An `.osb` file is a ZIP container, not a directory or a proprietary BIM format:

```text
project.osb
  manifest.toml
  model.json
  assets/
  previews/
```

The manifest contains `format = "OpenStructure"`, `container_version = 2`,
`schema_version = 43`, a UUID `project_id`, `model_entry = "model.json"`, and
`units = "metres"`. The same project identity and model schema must match the
model. Unknown future container or model versions fail with an explicit error.

Every entity has a header with stable UUID, namespaced type identifier, entity
schema, extensible JSON properties and named relationships. Concrete parameters
hold semantic parent references. Maps are keyed by UUID; map keys and entity IDs
must match and IDs must be globally unique and non-nil. All relationships must
resolve. Geometry is derived and is regenerated on open. Doors and windows are
stored as hosted openings in the `openings` map; each keeps its name, straight
host wall reference, along-wall offset and explicit `definition`. A definition
is either `{"Legacy":{"kind":"Door","width":0.9,"height":2.1,"sill":0.0}}`
or `{"Typed":{"type_id":"<UUID>"}}`. Typed instances never store duplicate
dimensions. The required `opening_types` map holds project-owned
`core.opening_type` entities, whose parameters are `name`, `kind`, `width`,
`height`, and `sill` in metres. Type names may change without changing identity;
type kind is immutable through update commands. Unused types are also validated.
History, selection and navigation camera state are not persisted in model schema 23. Named plan
settings are persisted separately from navigation; see below.

The reader never extracts paths from the archive. It reads the manifest, model
and bounded opaque auxiliary files, rejects missing/duplicate required entries, caps entry count at 1,024,
manifest size at 64 KiB and decompressed model size at 64 MiB. Malformed UTF-8,
ZIP, JSON, TOML and invalid model graphs fail before replacing the open document.
Required-name checks are preceded by a raw central-directory scan: the ZIP
library's lookup index deduplicates names, so counting that index alone would
silently accept duplicate model files. Duplicate archive names are rejected.

The writer validates and serializes first, creates a unique temporary file in
the destination directory, finishes and syncs it, then atomically replaces the
destination. The original file survives errors before replacement. Crash
durability ultimately depends on the operating system and filesystem. The UI
asks before overwriting a different existing file.

Auxiliary files (including unknown extension files) and empty directories are
preserved by name and bytes across edit/undo/save/reopen. Each file is capped at
16 MiB and combined auxiliary contents at 64 MiB, both declared and actual
decompressed sizes. All entries, including empty directories, count toward 1,024.
Paths must be canonical relative UTF-8 paths with slash separators; traversal,
absolute/device paths, control/reserved characters, case collisions, file/parent
collisions and special entries such as symlinks are rejected. No bytes are executed.
Compression, timestamps, comments and platform attributes are not preserved.

`Document::from_model_and_files` and `auxiliary_files()` retain inert contents
outside semantic history snapshots; no mutable file accessor or attachment editor
exists. Storage validates the file map on save, before touching the destination.
Model commands do not edit attachments. Model schema 2 separately preserves
plugin entities in `extensions`, keyed by UUID, and exact owner versions in
`plugin_requirements`. See [extension envelopes](semantic-extension-durability.md).
Unknown root model fields and unknown envelope fields/versions are rejected;
opaque payload values are preserved. This is not arbitrary unknown-field support
for existing native entity structs. IFC document export separately reports omitted
auxiliary files and requires loss consent; unsupported extension entities block
IFC export entirely until a mapping exists.

## Migrations

The synthetic schema-0 fixture records levels with `z` rather than `elevation`
and headers without metadata fields. Migration 0→1 renames `z`, fills header
schema/properties/relationships, and then runs full model validation. The fixture
is an engineering compatibility baseline, not a claim of an earlier release.
Tests also package the old model in an actual `.osb`, open and migrate it, then
resave and reopen it with current manifest/model versions and unchanged UUIDs.

Container 1 remains readable, including its auxiliary files. Saving writes
container 2 and model schema 51 without changing model IDs; older builds reject newer versions
instead of silently dropping opaque contents. Opening never rewrites the source.
See the earlier container-only change in
[ADR 0007](decisions/0007-opaque-container-files.md).

Migration 1→2 adds empty extension/requirement maps and updates native header
schemas from 1 to 2. Contradictory old headers or pre-existing new fields fail.
Migration 0 chains through 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13 and 14. Schema 4→5 adds the required empty
`openings` map and advances native core headers; extension payload schemas and
data remain unchanged. Schema 5→6 adds the required empty `rooms` map and advances
native core headers; extension payload schemas and data remain unchanged.
Schema 6→7 adds the required empty `dimensions` map and updates every native
entity header (including rooms) to 7. Existing dimension fields in schema 6,
missing entity maps and contradictory header versions fail atomically. Extension
envelopes and their payload schema versions remain unchanged. The
public migration function operates on a
copy and validates the entire graph before replacing its input. The frozen
`intersecting-walls.osb` tests schema-1 compatibility. No plugin code runs during
native migration. Future versions are rejected. Each additional
version must add an explicit migration and a frozen fixture test. Do not infer
versions from arbitrary property shapes.

Schema 8→9 adds the required empty `floors` map and advances all native entity
headers to 9. Existing `floors` in schema 8, missing maps or contradictory native
header versions fail atomically. Extension envelopes and opaque payloads remain
unchanged. The frozen schema-8 fixture embedded in
`crates/os-storage/src/tests/floors.rs` verifies migration and real archive
save/reopen independently of current model constructors.

Schema 9→10 adds required `hinge: "Start"` and `swing: "Left"` to every
`core.opening` instance and advances every native header, including floors and
opening types, to 10. Start/Left retains the previous leaf endpoints and positive
host-normal swing. It is also the default for new doors. Hinge accepts Start/End;
swing accepts Left/Right relative to the stored wall start→end direction. Reversing
the host reverses that frame, without rewriting orientation. Windows require the
default values and retain existing graphics. These fields do not belong to opening
types and do not affect aperture dimensions. Schema-9 input containing either new
field, missing native maps, or inconsistent headers fails atomically. Schema 10
requires both fields rather than supplying deserialization defaults. IDs, shared
type definitions, dimensions, opaque extensions and payload schemas are preserved.
Frozen schema-9 typed/legacy fixtures in `crates/os-storage/src/tests/openings.rs`
verify exact migration, old archive load/save/reopen and source-file preservation.

Schema 11→12 enables the `Angular` dimension layout and advances the model and
native entity headers. Existing dimension parameters, IDs and other header
metadata are preserved. The frozen schema-11 aligned-dimension fixture and
Angular save/reopen test cover this transition; container version remains 2.

Schema 10→11 adds `layout = "Aligned"`, an empty `additional` endpoint list,
and `baseline_spacing_m = 0.25` to existing dimensions, then advances every
native entity header. Contradictory pre-existing dimension fields or header
versions fail atomically. The schema-10 dimension migration test checks these
defaults, stable IDs, and rejection of ambiguous inputs.

Each `core.floor` stores `name`, `level`, optional `material`, an ordered XY
`boundary`, positive `thickness`, and `top_offset`, in metres. Its stable UUID
identifies the whole floor. Absolute top elevation is level elevation plus
`top_offset`; bottom elevation is top minus thickness. The authored ring has
3–256 vertices with no duplicated closing vertex. Either winding and simple
concave polygons are supported; nonfinite/out-of-range coordinates (beyond
±1,000,000 m), duplicate vertices/edges of at most one micrometre,
self-intersections, backtracking and area at most 1e-8 m² are rejected.
Thickness must exceed one micrometre and be at most 1,000,000 m; top offset
must be finite and within ±1,000,000 m. Level and material references must resolve.
Area, CCW triangulation and closed outward-wound extrusion are derived, never
persisted. Floor commands participate in atomic history and level/material/plan
invalidation. Holes, slopes, layers and wall/floor joins are unsupported. The
restricted IFC wall exporter explicitly refuses models containing floors.

Schema 7→8 adds an empty `opening_types` map and wraps each opening's exact
kind/width/height/sill in `definition.Legacy`. It preserves UUID, name, host,
offset, metadata and geometry, without implicitly sharing sizes between old
instances. It advances every native header (including rooms and dimensions)
to 8; extension envelopes, payload schemas and payload data remain untouched.
An existing `opening_types` map, new or unknown opening parameter fields,
missing legacy fields/maps, or contradictory native headers fail atomically.
The frozen schema-7 test in `crates/os-storage/src/tests/openings.rs` combines
the fixed schema-3 building fixture with explicit old opening data, independently
of current constructors and serializers. It verifies exact preservation and
real `.osb` migration/save/reopen. The map counts toward both serialized model
limits and document-history memory accounting.

`AddOpeningType`, `UpdateOpeningType`, and `RemoveOpeningType` use whole-model
transaction validation. An edit must preserve every affected opening's host fit,
end/head clearance and non-overlap. Removing a type with remaining references
fails; reassignment/removal of its instances may be included in the same atomic
transaction. `UpdateOpening` assigns a type or converts a legacy definition;
creating a type and converting an instance can be one undoable transaction.
Type edits invalidate referenced openings, their host walls and plan views.

Migration 2→3 updates native header schemas to 3 and adds `settings_revision = 0`
and `plan` to each view's parameters. Plan views receive settings version 1:
level-relative top/cut/bottom/depth of 2.5/1.2/0/−1 metres, XY origin (0,0),
zero yaw, no crop, scale denominator 100, and walls/extensions visible. Other
view kinds receive `plan = null`. Existing IDs, names, level references, metadata,
opaque extension payloads and provider requirements are preserved. Legacy plans
without an assigned level stay unassigned; deriving or editing them requires an
explicit valid level, never a guessed one. Contradictory schema-2 headers or
pre-existing new fields are rejected. `fixtures/schema-2-plans.json` is the frozen
compatibility fixture, also packaged into real ZIP round-trip tests.

Schema 12→13 adds the required empty `room_tags` map and advances every native
entity header. Each `core.room_tag` stores a plan-view UUID, room UUID, and world
XY position; label text is resolved live from the room and is not duplicated in
the tag. Missing or differently leveled room references remain diagnostic
orphans, while a tag's plan-view reference must remain valid. The frozen
`schema-12-room.json` fixture verifies that migration preserves existing IDs,
headers, parameters, and maps apart from the explicit version advancement and
new empty map. Migration tests also reject a pre-existing `room_tags` map,
missing native maps and inconsistent header versions atomically. Current-schema
archive round trips preserve both live and orphan tags; see
`crates/os-storage/tests/room_tags.rs`.

Tag parameters are exactly `view`, `room` and `position` in metres. Positions
must be finite and within ±1,000,000 m; each room/view pair is unique. Creation
requires a live room on the owning plan's level. Tags must be removed before
their view, which may be done in one document transaction. Transient previews
and history are not persisted.

Plan settings have their own version, independent of native model schema 23,
container 2, extension envelope 1 and plugin APIs 2/5. Range offsets must be finite,
ordered depth ≤ bottom ≤ cut ≤ top with positive total span, and remain usable at
the associated level elevation. Basis is a finite origin and horizontal yaw in
radians; optional crop is a finite positive rectangle in view-plane metres.
Scale denominator must be finite and within 0.001–1,000,000. These are development
bounds/defaults, not office standards or qualified plotting limits. Visibility
currently distinguishes only native walls and extensions. Unknown plan settings
fields or versions are rejected. View edits advance a host-managed revision;
undo restores settings while the document revision still invalidates old drawings.

Before adopting an opened/migrated model, storage also checks its pretty-serialized
size against the writer's 64 MiB limit with a counting sink. This rejects defaults
or formatting expansion that would otherwise make a successfully opened model
unsavable. Opening never modifies the original archive; explicit saving writes
the current schema. See [persisted plan settings](persisted-plan-settings.md).

## Architectural grids (introduced in model schema 4)

`grids` is a required UUID-keyed map of `core.grid` entities. Grid parameters
contain a building reference, unique case-sensitive trimmed name within that
building (1-256 UTF-8 bytes, no controls), and finite XY start/end extents in
metres. Extent length must be finite and greater than one micrometre. Identity,
header metadata and references follow normal model validation. Unknown parameter
and point fields are rejected. See [grid semantics and tests](architectural-grids.md).

Migration 3→4 adds the empty map and changes native header versions from 3 to 4;
it leaves all existing parameters, plan-settings versions, UUIDs, metadata and
opaque extensions unchanged. Contradictory headers and a pre-existing grid map
in schema 3 reject before adoption. `fixtures/schema-3-pointer-walls.json` is the
frozen compatibility fixture, packaged into actual ZIP migration/save tests.
Old archives are never rewritten on open. Container 2 and plan settings 1 remain
unchanged, as do independent plugin contracts.

## Sheet and view viewport persistence (introduced in schema 14)

`sheets` is a required UUID-keyed map of `core.sheet` entities, distinct from
`views`. A sheet has the ordinary native header and `SheetParams`: `number`,
`name`, `paper_size`, and an ordered `viewports` collection. The number is unique
across the document after trimming whitespace and ASCII case folding. Numbers
are 1–64 UTF-8 bytes; names are 1–256 bytes. Both must contain non-whitespace text
and no control characters. At most 1,000 sheets and 64 viewports per sheet are
allowed. Empty sheets are valid.

The only supported `paper_size` is `"A3Landscape"`, also the constructor default:
420 × 297 mm. Page dimensions are derived from that fixed enum, not stored as
unbounded numbers. Paper coordinates use a bottom-left origin, +X to the right
and +Y up. The document manifest still declares architectural model units as
metres; explicitly suffixed paper fields use millimetres.

Each `SheetViewport` stores:

- `id`: a stable, non-nil UUID, globally unique against all native entities,
  extension entities, and other embedded viewport IDs.
- `view`: an existing configured Plan or Section view UUID with an associated
  marker level and its corresponding settings.
- `model_center_m`: the persisted center in source view-plane metres: the
  plan-plane coordinates after the plan basis transform, or section station and
  absolute elevation for a Section. This is independent of navigation cameras.
  Both coordinates must be finite and within ±1,000,000 m.
- `paper_center_mm`, `width_mm`, and `height_mm`: finite paper geometry, at least
  0.01 mm wide/high and entirely within the fixed page, including its edges.
- `scale_denominator`: a finite value in 0.001–1,000,000. Model metres convert to
  paper millimetres using `1000 / scale_denominator`. Scale belongs to each
  viewport independently of its source view context.
- `title_override`: null (inherit the source view name) or nonempty text of
  1–256 UTF-8 bytes without control characters.

Overlapping viewports and repeated placements of a 2D view are representable;
each has its own ID, model center and scale. Unknown sheet/viewport parameter
fields and unknown point fields are rejected. No title block, title layout,
sheet preview, UI placement, rendering, or PDF output is provided by this
persistence foundation. Storing multiple viewport scales is not evidence of
integrated multi-scale rendering or publishing.

`AddSheet`, `UpdateSheet`, and `RemoveSheet` validate the complete candidate
document and commit atomically with one-step undo/redo. Updating parameters
preserves the sheet header; retained viewport IDs remain stable. A placed view
cannot be removed. To remove it in one transaction, first remove all placements
with `UpdateSheet`/`RemoveSheet`, then issue `RemoveView` (and remove any other
view-owned annotations as required by their existing rules). The reverse order
is rejected without changing the document, revision, events, or history.

Change events identify edited sheets and added/edited/removed viewport IDs.
Placement edits invalidate both old and new source views, sheets and viewports.
Invalidated source views also invalidate their placed viewports and sheets;
this includes model geometry edits, view-setting or section-definition changes,
removal, undo and redo. The before/after dependency union also propagates to
extension dependents.
Sheet maps, headers, strings, viewport capacity and title strings count toward
the existing document-history memory budget.

Migration 13→14 inserts an empty `sheets` map and advances the root and all native
headers (including room tags) from 13 to 14. All earlier IDs, parameters,
properties, relationships, plugin requirements, extension envelopes and payload
schemas remain unchanged. A pre-existing `sheets` field, missing/invalid native
maps, or contradictory native header version rejects atomically. The frozen
`crates/os-storage/src/tests/schema-13-sheets.json` fixture includes a room tag
and opaque extension data. Tests in `crates/os-storage/src/tests/sheets.rs`
verify exact preservation, real archive migration without rewriting the source,
and schema-14 save/reopen of viewport IDs, centers, sizes, titles and independent
scales with a rotated source plan. Container version remains 2. The desktop paper
preview and PDF path currently support a single Plan or Section viewport per
sheet; multiple persisted viewports are not yet composed.

## Schedule definitions (schema 16)

The required `schedules` map contains model-owned `core.schedule` entities with
stable native headers. They are independent of geometric views and sheet
viewports. `ScheduleParams` stores `name`, `category` (`Door`, `Window`, `All`),
ordered `columns` (`Name`, `Type`, `Level`, `Host`, `Width`, `Height`, `Sill`, `Id`),
and ascending `sort` (`LevelKindName`, `Name`, `Type`, `Width`, `Height`, `Sill`).
Stable instance ID breaks row sort ties. Row values are never persisted.

At most 256 schedules are allowed. Names must be trimmed, nonempty, at most 128
UTF-8 bytes, and free of control characters; Unicode lowercase names must be
unique in the model. Columns must contain 1–8 distinct supported enum values.
Unknown fields/enum values, wrong header types/versions, nil/duplicate/mismatched
IDs and dangling header relationships fail validation. Header allocations, name
capacity and column capacity count toward snapshot retention memory.

`AddSchedule`, `UpdateSchedule`, and `RemoveSchedule` use atomic document
transactions and change events, with one-step undo/redo. Updates preserve headers
and UUIDs. Definition drafts are UI-only and cancel on stale session/revision.

Migration 15→16 requires `schedules` to be absent (even an empty or null value is
ambiguous), inserts `{}`, and advances the model and every existing native entity
header from 15 to 16. All existing native maps and source header versions must be
valid. Opaque properties, extension envelopes/payloads, IDs, and plugin requirements
are preserved. Migration runs on a copy, validates the complete resulting model
and serialized size, then adopts it. The 14→15 step continues into 15→16; no old
document receives an invented schedule. Container version remains 2.
`crates/os-storage/tests/schedules.rs` covers representative schema-15 input built
independently from a frozen fixture, atomic malformed/ambiguous rejection, opaque
data preservation, and multiple configured definitions saved/reopened together.
Schedule sheet placements, table pagination, CSV, room schedules and family
authoring are outside this slice.

## Section view definition (schema 68)

`ViewParams.section` is an optional, versioned `SectionViewSettings` object.
When present, it is valid only for a `Section` view and carries finite start/end
points in world XY, absolute bottom/top elevations, viewer side, display mode,
far depth, station crop and scale denominator; lengths and elevations are in
metres. The associated `ViewParams.level` is the plan-marker level. The line
must be longer than one micrometre and no longer than 10,000 km; the vertical
range must be positive and bounded. Plan and perspective views may not carry
section settings. Creating a Section view requires both its marker level and
section definition.

Migration 67→68 upgrades configured version-1 section settings and advances
the model/native headers while preserving unrelated view parameters and opaque
metadata. Ambiguous or malformed legacy section definitions are rejected.
Unconfigured legacy Section views remain repairable. See
[native-sections.md](native-sections.md) for cut/projection behavior, UI and
qualification limits. The separate `os-geometry::section::vertical_section`
kernel operates on already-built closed meshes.

## SQLite migration path

`StorageBackend` isolates the format implementation. A future container version
will use `model.sqlite`, normalized entity/relationship tables and a schema
migration table. Its importer must still read the current ZIP/JSON format and
produce the identical semantic model with unchanged UUIDs. Choose the new format
through manifest version dispatch; do not silently reinterpret `model.json` as
SQLite or discard extensible properties.
