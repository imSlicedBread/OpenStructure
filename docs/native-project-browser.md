# Project Browser and view tabs

Use **Ctrl+F** in the desktop workspace to focus the Project Browser.
Search by name, door or window mark, room number, level, host, opening
type, sheet number or note text. Click **Filter** to restrict the list,
even with the search field empty. A search combines its words in any
order and ignores case. Exact marks, numbers and names come first.
Hover a truncated row to see its full text.

Use the up and down arrows in the search field and press **Enter**,
or click a result. **Esc** in the field or the clear button returns to
the project tree. Search and filter settings are local to this session.

## From a mark to a drawing

1. Search for **D03**. The door result selects the instance and centers
   its visible plan symbol. A separate tag result opens the drawing
   that owns the tag and selects the annotation.
2. Search for **W02**. Use **Split 2D / 3D** and
   [Floor cutaway](native-selection-box.md) to inspect the opening
   alongside the model. **Fit plan** restores an overview.
3. If no native floor plan on that level shows the opening, the
   [visibility review](native-temporary-visibility.md) explains the
   requested symbol in the preferred plan. Choose **Inspect in 3D**
   or **Selection box** to examine it without changing saved hides.
   With no floor plan on its level the opening can still be selected.
4. Search for **A102** in Courtyard studios. The sheet is first.
   Its placed views also match. Select one to go from paper to its
   source, including when that source is the first viewport.

If an opening tag occupies the usual flip button position, the controls
try nearby rows clear of the visible badges. Hinge, swing, pane and lite
controls share the same placement for painting and picking. An area
without enough space can suppress the on-canvas controls.

The opening locator reuses schedule navigation. It checks the current
floor plan first, then other native floor plans on the host level, using
the clipped drawing and temporary display rules. It keeps the current
zoom. Reflected ceiling plans are excluded from this lookup.
A request to explain a missing symbol waits for the matching drawing.
Changing views or editing the document invalidates the request.

## Working with several views

The top bar follows the views you visit. Click a tab to return to a
view, **Ctrl+Tab** to move forward or **Ctrl+Shift+Tab** to move back.
Use **Tabs** for the complete list or **Close other tabs**. Click the
close button or middle-click any tab to close it. **Ctrl+W** closes the
current tab. At least one page stays open. Close and reopen a plan through the
browser to return to its session camera. The project retains the view.

- Plans, ceiling plans, sections, elevations, facades, drafting views,
  3D views and sheets can occupy tabs. Saved schedules use the existing
  schedule window. Switching schedules respects unfinished schedule edits.
- The browser groups section, elevation, facade and drafting views.
  Sheets and schedules have separate groups. A sheet number also finds
  its placed schedules. Search for **unplaced** to find 2D views or
  schedules without a placement.
- Room results reuse the room schedule action. Other model results
  select through Properties. A level result sets the active level.
  Opening types, notes, room and opening tags, and named plugin elements
  are searchable. This is a local project index. It does not traverse
  linked files or index every dimension or parameter.
- Apply or reset a sheet layout draft before switching tabs. Navigation
  leaves undo history intact. Renames follow view IDs and a deleted view drops
  out of the tab list. Reopening a project starts a fresh session.
  Independently docked windows remain open.

## Organize views

Open **Filter → Organize views…** in the Project Browser. Choose a grouping
and click **Apply organization**. **Cancel** and **Esc** discard the draft.

- **Level** lists levels from lowest to highest. Drawings without an
  associated level appear together.
- **View type** separates floor plans, reflected ceiling plans, 3D views,
  sections, elevations, facades and drafting views.
- **Scale** sorts plans, sections and drafting views by their saved paper
  scale. Other views appear under **No view scale**. Zoom and sheet
  viewport overrides leave this grouping unchanged.
- **Phase** lists project phases in order. Pinned views stay in their phase.
  Views that follow the latest phase move when the project sequence changes.
  Legacy unphased views and drawings without a phase appear under **Unphased**.
- **Sheet** groups drawings by sheet number and name. Expand a group to
  open its source drawings or choose **Open sheet** for paper. A view
  appears once per sheet, even with multiple placements.
- **Only unplaced drawings** filters out placed views and 3D views.
  Clear this option to show the whole tree again. Search still covers
  the project. **Reverse name order** reverses the view list in each group.
- **Folders** lets you build your own groups. Enter a folder name,
  choose **Add folder**, then check the drawings to move there.
  Filter the checklist by name or view type. Each drawing can belong
  to one folder. Unchecking it returns it to **Unfiled**. Select another
  folder from the list to change its members. Enter a new name and choose
  **Rename folder** to keep its drawings and subfolders.

To nest folders, create both folders, select the child and choose its
**Parent folder**. Choose **Top level** to bring it back to the root.
The list excludes choices that would create a loop or exceed five levels.
**Remove folder** moves its direct drawings to **Unfiled** and promotes
each child one level. Counts include drawings inside subfolders. Folders
with no matching drawings anywhere inside stay in the organizer.

For a second grouping, choose **Then by**. For example, choose **Level**
and then **By scale** to check which drawings on each floor share a scale.
This also works inside sheets and folders. **None** clears the second
grouping. Changes to drawing properties and undo refresh both levels.

Use **Default** with both options cleared to restore the standard tree.
Applying a layout clears the current search. Folder assignments follow
view IDs through renames. Save a workspace to keep this layout across
restarts or to switch between documentation and design layouts. Each
workspace supports up to 128 folders with globally unique names
of up to 64 characters. Sheets and schedules retain their own lists.

## Save and restore a workspace

1. Save the project and open the plans, elevations, drafting views, sheets
   and 3D views you want. Set the plan zoom and pan. Use **Split 2D / 3D**
   to include the visible model camera in a plan workspace.
2. Open **Tabs → Saved workspaces…**, enter a name and click **Save workspace**.
3. After reopening the project, choose the saved name in the same dialog.
   This replaces the tab list, selects the active page and restores the
   saved plan cameras. The 3D camera includes orbit, target and zoom.
   Each open view also restores its [section box](native-selection-box.md),
   including orientation, grip display, camera and linked floor behavior.
   Hide and isolate rules stay local to the session.
4. Choose **Use name** and **Update workspace** to replace a snapshot.
   **Remove** followed by **Confirm** deletes only that snapshot.

For example, save an overview with no clipping. Frame a door with **BX**
in one plan, open a second plan and choose **Floor cutaway**. Save this
as a second workspace. After restarting, restore the second workspace
to inspect both views. Changing the second plan's cut height updates its
linked box. The first box stays fixed in model coordinates even if the
door moves. Restore the overview to clear clipping on its tabs.
Older snapshots without box information keep existing clipping unchanged.

For `Studio.osb`, snapshots live beside the project in `Studio.osb.views.json`.
Copy both files together to carry workspaces to another computer. Save As
starts a separate collection at the new path. The project itself, its dirty
flag and undo history are unaffected. Use a fresh workspace after changing
a drawing's coordinate basis. A deleted active view prevents restoration.
Missing background tabs are skipped.

The file accepts up to 128 names of 64 characters each and 256 tabs per
workspace, within 2 MiB. Loading checks project identity and camera bounds.
Writing checks whether the file changed while the dialog was open and
replaces it via a temporary file in the same directory. Simultaneous
multi-user writes are unsupported.

## Checks

The desktop navigation tests in
[os-ui](../crates/os-ui/src/desktop_tests/navigation_tests.rs) use native
egui input. The two primary profiles are 1280×800 at 100% and 1000×650
at 150%. They cover exact and partial matches, filters, mark navigation,
sheet and schedule destinations, close and reopen, keyboard cycling,
split selection and plan camera retention. Separate cases exercise
overflow, dirty paper layouts, rename, undo, deletion, project replacement,
hidden symbols and stale results. A door tag placed at the default hinge
button position remains selectable. The moved button clears the room
caption and flips the hinge in one undoable transaction. These are
headless checks.
