# Pin elements in place

Select a wall, door, window or other supported element. Choose **Pin** beside
the Properties heading. Select it again and choose **Unpin** to edit its
position. Both commands support multiple selected elements in one undo step.
With a mixture of pinned and free elements, the heading shows the pinned count.
**Pin** protects the rest and **Unpin** frees the whole selection.

Pins apply across views and survive saving and reopening the project. Copies
start unpinned. To skip pinned elements when picking on the plan, open **Snaps
→ Selection filters** and clear **Select pinned elements**. This leaves existing
selections, visibility and snap points alone. **Reset to All** enables picking
again. The switch lasts for the document session.

## What a pin protects

- A wall keeps its level, elevation and full straight or circular path.
  Its thickness, height, name and material remain editable. Pin the hosted
  openings separately to keep them in place too.
- A door or window keeps its host, level, jamb locations, axis direction,
  width and sill. You can extend a wall past a pinned opening if its placement
  stays fixed. A change to a clearance constraint, shared type or linked array
  that moves the opening fails as a whole. Marks and names remain editable.
- A floor, roof or manually bounded ceiling keeps its loops and placement.
  Roof slope geometry is protected as well. A room-driven ceiling follows
  its room and has no pin control.
- Columns and casework retain their insertion points and base offsets.
  Casework also retains its rotation. Stairs and ramps retain their paths and
  both levels. Curtain systems retain their axis, base and facing direction.
- Grids, detail lines and room separators keep their endpoints. Opening tags,
  room tags and text notes keep their positions. Note leader tips are protected.
- Pin a group instance to keep its transform and definition reference. Shared
  definition edits can still alter group contents. Unpin individual elements
  before grouping them.

Pinned walls, floors and hosted openings hide their plan endpoint, vertex or
movement grips. Some other tools still accept input before reporting a pin
conflict. The document checks the complete result after solving constraints
and before publishing a transaction. A rejected edit leaves history unchanged.

## Storage and limits

The project header uses the existing named relationship
`org.openstructure.position_pins` with sorted, unique live IDs. Removing the
last pin removes that key. The archive schema and plugin protocol are unchanged.
Older builds and external formats such as IFC do not enforce these pins.
Rooms, dimensions, railings, external link instances and plugin-defined objects
are outside this implementation.
