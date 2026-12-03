# Native compound wall types and layers

Status: bounded native implementation, automated-tested; not a claim of Revit
parity or production qualification.

## Circular wall centerlines (schema 54)

Native walls store one analytic `WallPath`: a straight segment or a bounded
circular arc defined by center, radius, start angle and signed sweep. Plan
authoring uses three clicks (start, a point on the curve, end); arc length,
station, tangent and projection remain analytic model values. Rendering derives
an adaptive annular shell and plan footprints with a 1 mm sagitta tolerance and
a hard 4096-segment cap. Per-layer arc volume and mass remain analytic. The same
committed wall UUID appears in plan, 3D, section and sheet projections; preview
does not mutate the document or 3D scene. Center/radius/sweep are editable in
Properties. Schema 53 straight walls migrate losslessly to `Straight` paths.

Circular walls host native doors and windows using analytic centerline stations,
radial apertures and per-layer quantities; curved plan placement and door swing
symbols are covered by bounded egui/model/geometry tests. Circular-wall joins
and room-boundary participation remain unsupported. Straight-only endpoint
transforms and wall-face/angular dimensions, generic API-2 wall commands,
rectangular-Solid export and IFC export also do not convert arcs. Arc authoring
currently requires the bundled native Wall provider; installed API-2 Wall
gestures cannot express analytic paths.
Evidence: `crates/os-model/tests/wall_arcs.rs`,
`crates/os-geometry/tests/wall_arcs.rs`,
`crates/os-storage/tests/wall_arcs.rs`,
`crates/os-ui/src/plan_workspace/arc_tests.rs`, and
`crates/os-ui/tests/wall_arcs.rs`. This bounded increment is not Revit parity or
visual/production qualification.

Schema 22 adds project-owned `core.wall_type` entities and a per-wall assignment
map. A type contains an ordered set of one to 32 layers. Every layer has its own
stable UUID, name, thickness, function, and optional project material reference.
Thicknesses are finite and positive, and a complete assembly is limited to 10 m.
Each wall assignment references one type and stores a per-instance layer flip.
The wall retains its UUID, level, name, height, and other identity; its effective
thickness and material profile come from the assigned type.

The shared `Model::resolve_wall` resolver is the source of effective wall
parameters and layer offsets. Legacy walls resolve as independent one-layer
walls and are not automatically shared. The “Create type from this wall” editor
starts from that resolved profile. Type, material, assignment, and wall edits use
validated document transactions and normal undo/redo. The revision-bound type
editor commits its staged type/material changes and optional wall assignment as
one history entry; Cancel and stale-document saves do not apply the draft.

## Match a wall type in plan

Open **Snaps → Wall transforms → Match Wall Type** and pick a wall with an
assigned type. Click each target wall to preview the same type on it. Click a
staged target again to remove it, then use **Apply** to commit the batch in
one undo step. Escape cancels the preview.

Straight and circular walls can share a type. Each target retains its path,
wall properties, hosted openings, and layer flip. An independent target starts
with the type's default layer order. The tool rejects a target if the new
profile would invalidate a wall join, opening, or curved wall radius.

## Select all walls of a type

In an assigned wall's **Properties**, choose **Select all instances** and
select **Active floor plan** or **Entire project**. The active plan scope
uses the current crop, phase, and wall visibility. The project scope includes
matching independent walls on other levels and walls hidden in plan.

With multiple walls selected, choose a project type in **Properties** and
click **Apply wall type**. Each wall retains its path, existing layer flip,
and hosted openings. The batch is checked as a whole, so compatible joined
walls can change type together in one undo step. An invalid batch leaves the
selection and model intact.

The desktop regression covers both DPI profiles, active-plan and project
scopes, and a joined pair that can change type together. It also verifies
selection preservation through undo and redo.

Select multiple typed walls and open **Layer order** in Properties. **Flip each**
reverses every wall relative to its current order. **Set as assigned** and
**Set flipped** give the selection the same orientation. Each wall keeps its
own type, path, and hosted openings. The batch regenerates the scene and uses
one undo step. Choosing the current order leaves history unchanged.

The native wall geometry kernel derives straight layer cells or segmented
annular shells from the effective profile. Straight-wall hosted openings cut
each layer, while straight and circular layer quantities reconcile with net wall
volume, and mass is computed only when a referenced material supplies a density.
Plan footprints and section lines carry layer/material identity while selection
and picking remain owned by the original wall UUID. Shared type changes
invalidate dependent walls and views. Explicit butt/corner/tee joins use the
resolved compound profile and require compatible joined profiles; arbitrary
layer termination and compound-profile junction design remain unresolved.

The current built-in native Wall plugin path uses API 55 / model schema 74. The
older single-Solid wall export rejects assigned compound walls. Bounded IFC4
exchanges straight, unjoined compound types, layer IDs and materials, wall
assignments and flips, and full-depth rectangular hosted openings. It preserves
the wall's dormant base thickness and material. API-2 generic DTO
contracts and envelopes are unchanged; this feature does not grant arbitrary
plugin pointer gestures or compound-type authoring by plugins.

Automated evidence is in `crates/os-ui/tests/wall_types.rs`,
`crates/os-ui/src/desktop_tests/wall_type_tests.rs`, and
`crates/os-storage/tests/wall_types.rs`. These cover shared type edits and
invalidation, reorder/flip, materials and density-based quantities, openings,
plan/section/mesh identity, equal-profile joins, save/reopen, migration,
atomic rejection, UI cancel/stale/save/history, and refusal of lossy single-Solid
exports. IFC round trips recover native layer meshes and quantities, with an
independent IFC4 check for layer order, flips and cut wall volume.
The plan test measures cut and overhead footprints separately. It checks that
the door aperture stays open for interior picks and that the lintel retains each
layer's material.

Remaining scope includes curved-wall joins/hosts, variable/compound junction semantics,
textures, transparency, PBR and hatch standards, independent architectural parts,
wall-type schedules, broader IFC layer-set interoperability, and visual/production
qualification. Material identity, density and editable shared RGB are implemented;
[material-color evidence](native-material-colors.md) covers 3D layers, opening
panels/frames, family preview, plan/sheet fills, migration and history. Rendered
textures and drafting hatch libraries remain absent.
