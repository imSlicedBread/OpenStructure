# Native plan overhead lines

Native floor plans retain supported model geometry above the cut plane and below
the top clip as `PlanRole::Overhead`. The classifier uses the absolute plan range
and the existing 1e-9 m geometry tolerance. Geometry that crosses the cut remains
cut geometry; overhead applies to the above-cut portion. View range, crop,
visibility, ownership, phase, and model revision checks remain in force.

The current coverage includes straight and profiled walls, hosted doors and
windows, columns, casework, curtain components, railings, sloped roofs, stairs,
ramps, and horizontal slabs.
Upper roof, stair, and ramp fragments carry the overhead role through the shared
plan drawing. Overhead polygon and floor graphics have no fill. Their boundaries
remain visible and selectable; screen hits and area selection use the clipped
outlines, while interior picking is reserved for cut/projected geometry. The
overhead role does not create new snap features, and overhead stair/ramp lines are
excluded from their derived snap segments.

Without a resolved category or element style, overhead uses a 0.18 mm gray dashed
stroke with a 3 mm dash and 1.5 mm gap. Existing projected category/template
styles provide color and weight when configured. Phase styles, graphics rules,
and per-element overrides retain their established precedence; projected rules
also style overhead, so an explicit solid override is honored. Above-cut door
and window symbols keep the default overhead dash under ordinary phase coloring.
Canvas and sheet output use the same resolved appearance.

Door and window symbols wholly above the cut and below or crossing the top
clip use the overhead stroke. Authored aperture and component profiles project
within the visible height band. Side lites and accessory extrusions also follow
the range. Clipped symbol outlines remain selectable and do not create semantic
snaps or jamb dimension targets. The host wall's cut and apertures continue to
use its own range calculation.

Occlusion-based hidden-line removal and independently editable overhead style
libraries remain open.

Focused evidence covers vertical range boundaries at nonzero levels, default
and explicit overhead styles, and outline-only wall, floor, and ramp
acquisition. For a door in a compound wall, the cut area excludes the
aperture and the overhead lintel retains both material layers. The ramp
desktop test checks area selection below the cut and outline selection above
it at both display profiles. Opening tests cover dashed door and window strokes,
outline picking, snap exclusion, the top clip, a paired-door side lite, clipped
profile spans, and moving accessory surface identity. Mixed roof, stair, and
ramp scenes still need combined validation with rotated crops.
