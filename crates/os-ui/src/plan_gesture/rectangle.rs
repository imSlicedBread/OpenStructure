//! Draw a plan-aligned rectangular room perimeter as four native walls.
use super::*;
use os_core::Error;
use os_document::{Command, Document};
use os_model::{WallAnchor, WallEndpoint, WallJoin, WallJoinParams};
use os_plugin_api::{Request, Response};

impl WallGesture {
    pub(crate) fn can_draw_wall_run(&self) -> bool {
        self.edit.is_none() && !self.arc && !self.installed
    }

    /// Preserve the two picked points and compute each remaining corner once.
    /// Shared endpoint coordinates must match exactly for native corner joins.
    pub(crate) fn rectangle_sides(&self, diagonal: &WallParams) -> Result<[WallParams; 4]> {
        ensure(
            self.can_draw_wall_run() && self.rectangle,
            "Choose the bundled straight wall tool for rectangles",
        )?;
        let basis = self.context.basis;
        let a = diagonal.start();
        let c = diagonal.end();
        let u = basis.world_to_plane(a)?;
        let v = basis.world_to_plane(c)?;
        let corners = [
            a,
            basis.plane_to_world(Point2::new(v.x, u.y))?,
            c,
            basis.plane_to_world(Point2::new(u.x, v.y))?,
        ];
        let walls = std::array::from_fn(|i| WallParams {
            path: WallPath::Straight {
                start: corners[i],
                end: corners[(i + 1) % 4],
            },
            ..diagonal.clone()
        });
        for (i, w) in walls.iter().enumerate() {
            ensure(
                w.length() > w.thickness + 1e-9,
                "Both rectangle spans must exceed the wall thickness",
            )?;
            w.validate()?;
            let p = w.path.tangent(0.);
            let q = walls[(i + 1) % 4].path.tangent(0.);
            ensure(
                (p.x * q.x + p.y * q.y).abs() <= 1e-12,
                "Rectangle exceeds corner precision at this location",
            )?;
        }
        Ok(walls)
    }

    pub(super) fn commit_rectangle(
        &self,
        editor: &mut Editor,
        diagonal: &WallParams,
    ) -> Result<()> {
        self.commit_run(
            editor,
            self.rectangle_sides(diagonal)?,
            true,
            "Draw wall rectangle",
        )
        .map(|_| ())
    }
    pub(super) fn commit_run(
        &self,
        editor: &mut Editor,
        sides: impl IntoIterator<Item = WallParams>,
        closed: bool,
        label: &str,
    ) -> Result<Vec<Id>> {
        let mut commands = Vec::new();
        let mut ids = Vec::new();
        for side in sides {
            let Response::Commands(batch) = editor.host.request(
                os_walls::PLUGIN_ID,
                editor.document.model(),
                Request::CreateWall(side),
            )?
            else {
                return Err(Error::Invalid("Expected a wall creation command".into()));
            };
            let [Command::AddWall(wall)] = batch.as_slice() else {
                return Err(Error::Invalid("Expected one new wall per side".into()));
            };
            let id = wall.id();
            ids.push(id);
            commands.extend(batch);
            if !self.new_wall_room_bounding {
                commands.push(Command::SetWallRoomBounding { id, enabled: false });
            }
        }
        for (i, &id) in ids.iter().enumerate() {
            if !closed && i + 1 == ids.len() {
                break;
            }
            let next = ids[(i + 1) % ids.len()];
            commands.push(Command::AddWallJoin(WallJoin::new(
                "core.wall_join",
                WallJoinParams::Corner {
                    a: WallAnchor {
                        wall: id,
                        endpoint: WallEndpoint::End,
                    },
                    b: WallAnchor {
                        wall: next,
                        endpoint: WallEndpoint::Start,
                    },
                    owner: id,
                },
            )));
        }
        // Run joins, regeneration and drawing limits before publishing any side.
        let mut staged = Editor::new()?;
        staged.document = Document::from_model(editor.document.model().clone())?;
        staged.scene = editor.scene.clone();
        staged.pending_geometry = editor.pending_geometry.clone();
        staged.commands(label, commands.clone())?;
        staged.native_drawing(self.context.view_id)?;
        editor.document.execute(label, commands)?;
        editor.scene = staged.scene;
        editor.pending_geometry = staged.pending_geometry;
        Ok(ids)
    }
}
