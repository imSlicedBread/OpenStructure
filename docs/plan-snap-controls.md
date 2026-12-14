# Plan snap controls

## Circular walls and single-point overrides

In a floor plan, open **Snaps** to enable or disable **Centers**, **Tangents**
and **Quadrants** independently. All three default to on. While drawing or
editing a wall, choose **Snaps → Next wall point** or type a two-key shortcut
over the canvas. The first key is S. Press the second within two seconds.
These bindings follow the corresponding [Autodesk object snap shortcuts](https://help.autodesk.com/cloudhelp/2014/ENU/Revit/files/GUID-3C6FDBDC-8FCC-4CEA-A887-C1FDD189D81C.htm).

| Keys | Target for the next point |
| --- | --- |
| SE | Endpoint |
| SI | Intersection |
| SP | Perpendicular from the current anchor |
| ST | Tangent from the current anchor to a circular wall |
| SM | Midpoint |
| SC | Center of a visible circular wall axis |
| SQ | Quadrant along a horizontal or vertical plan axis |
| SN | Nearest point, including grid axes |
| SO | Raw pointer position |
| SS | Return to the session settings immediately |

For example, drag a straight wall endpoint near a curved wall. Press **ST** to
prefer the tangent even when another endpoint is closer. Release on the
**Tangent** marker. The opposite wall endpoint supplies the anchor. To use
the same target in a new wall, place the first point before pressing **ST**.

The canvas shows the requested mode. A specific target must be within 12
logical pixels. A missed click leaves the draft waiting for a match. A missed
grip release discards the drag. A successful pick restores the session settings,
even if the master switch was off. Canceling the gesture clears the override.
Keyboard input in a field, popup or modal stays with that control. A fully
specified exact destination bypasses acquisition. Trim/Extend still uses its
boundary selection.

## Door and window placement

During placement or copy, **Placement snap** provides a separate set of
choices for the next placement. **Keep centered** attaches an equal-end
lock to that opening. Use **SM** for a one-time wall midpoint, **S2** for the
midpoint along the wall between two picked references, **SO** for a direct
pointer position or **SS** to reset. The host must be visible, and both
references must be on that host. [Door and window placement](native-hosted-openings.md#centering-a-door-or-window-in-plan)
describes measured clearances and the interaction with exact inputs.

## Geometry and limits

The default priority order is endpoint, intersection, perpendicular, tangent,
midpoint, center, quadrant, grid axis, nearest, then optional axis extension.
Intersections include finite line–arc and arc–arc pairs. The signed sweep limits
each candidate. Touching circles give one point, coincident circles give none.
The two possible tangent contacts require an anchor outside the circle.
Quadrants follow the current view basis. Nearest may land on a crop edge
without creating a semantic endpoint there.

The renderer searches up to 10,000 semantic features and at most 256 local
intersection participants across lines and arcs. Each participant keeps its
own crop and exclusion rules. The existing zoom-in diagnostic applies to the
combined bound. The snap result includes the actual settings and tangent anchor
in its validity check.

The shared free-point settings apply to wall tools, lines, floor vertices,
column movement, stairs, ramps and wall assemblies where supported. Door and
window picking stays on the host path. The shortcuts and **Next wall point**
menu apply to the active wall gesture. General constraint solving, user-defined
priority order, cycling, arbitrary plugin curves and other curve types remain
open. All changes are transient UI or derived drawing state.

Use **Enable snapping** for the master switch. The toolbar displays **Snaps off**
when disabled. Session settings survive document changes. **Line axis
extensions** defaults off. Disable **Intersections** to skip dense pair searches.

## Automated checks for circular walls and overrides

- The renderer snapping suite passed 21 tests. Six new cases cover tangent
  anchors, clipped arcs, pair identities, local density, signed sweeps and
  exact pixel thresholds. All three wall arc integration tests passed,
  including the rotated view and hidden source case.
- All five new egui tests passed at 1280×800/100% and 1000×650/150% with
  default and all features. They cover the live marker and switches, missed
  releases, exact input, override reset, history and both kinds of crossing.
- The eight installed Wall-provider regressions passed separately with
  `outputs/rust-wall-install`. These exercise the existing worker path.
  Native-window visual inspection of the new controls remains open.

On 2026-12-12 the full workspace run passed 1,957 tests with zero failures
or skips. The independent IFC4 gate reported 32 fixtures, 128 openings and
zero schema errors. To include those checks, set `OPENSTRUCTURE_WALL_TEST_PLUGIN`
to the installed guest directory and `OS_IFC_PYTHON` to a Python executable
with IfcOpenShell. The run used IfcOpenShell 0.8.5.

```text
cargo test --workspace --all-features --no-fail-fast --locked --offline -j 2 -- --include-ignored
cargo clippy --workspace --all-features --all-targets --locked --offline -j 2 -- -D warnings
cargo build --workspace --all-features --locked --offline -j 2
cargo fmt --all -- --check
```

## Earlier verification (2026-09-12)

- Real egui input tests open the menu at 1280×800/100% and 1000×650/150%, verify
  the options are visible, switch all snapping off/on, and compare raw versus
  endpoint-acquired wall starts. Model and revision stay unchanged on cancel.
- The crossing-wall input test switches intersections off during a draft,
  observes Nearest, re-enables intersections and observes Intersection, then
  commits from that exact point and undoes once.
- Full offline all-feature workspace tests, strict Clippy, formatting and default
  workspace build are checked with this checkpoint. Native-window inspection of
  the menu remains open.

This advances E01.34's override subset, not the complete production snapping or
independent plugin plan contract.

Follow-up [native inspection](native-offset-save.md) verifies visible controls,
the master-off indicator and session-state retention through project reopen.
