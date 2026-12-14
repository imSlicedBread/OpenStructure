//! An orthogonal run stays private until Finish or Close.
use super::*;
use os_core::Error;

#[derive(Default)]
pub(crate) struct Chain {
    sides: Vec<WallParams>,
}

impl WallGesture {
    pub(crate) fn chain_sides(&self) -> &[WallParams] {
        self.chain.as_ref().map_or(&[], |c| c.sides.as_slice())
    }

    pub(crate) fn chain_closed(&self) -> bool {
        let sides = self.chain_sides();
        !sides.is_empty() && sides[0].start() == sides.last().unwrap().end()
    }

    pub(crate) fn chain_target(&self, point: Point2) -> Result<Point2> {
        let Some(start) = self.start else {
            return Ok(point);
        };
        let horizontal = if let Some(last) = self.chain_sides().last() {
            let prev = self.context.basis.world_to_plane(last.start())?;
            (prev.y - start.y).abs() > (prev.x - start.x).abs()
        } else {
            (point.x - start.x).abs() >= (point.y - start.y).abs()
        };
        Ok(if horizontal {
            Point2::new(point.x, start.y)
        } else {
            Point2::new(start.x, point.y)
        })
    }

    pub(crate) fn check_chain_side(&self, mut side: WallParams) -> Result<WallParams> {
        let sides = self.chain_sides();
        ensure(
            sides.len() < 256,
            "Finish this chain before adding more than 256 walls",
        )?;
        ensure(
            !self.chain_closed(),
            "Chain closed. Finish or undo the last side",
        )?;
        let basis = self.context.basis;
        let a = basis.world_to_plane(side.start())?;
        let b = basis.world_to_plane(side.end())?;
        ensure(
            self.chain_target(b)?.distance(b) <= 1e-9,
            "Use the perpendicular plan axis for the next wall",
        )?;
        ensure(
            side.length() > side.thickness + 1e-9,
            "Chain sides must exceed wall thickness",
        )?;
        let closing = sides
            .first()
            .is_some_and(|s| s.start().distance(side.end()) <= 1e-9);
        if closing {
            ensure(
                sides.len() >= 3 && sides.len() % 2 == 1,
                "Close with a perpendicular corner",
            )?;
            *side.path.straight_end_mut()? = sides[0].start();
        }
        for (i, prior) in sides.iter().enumerate() {
            if i + 1 == sides.len() || (closing && i == 0) {
                let p = prior.path.tangent(0.);
                let q = side.path.tangent(0.);
                ensure(
                    (p.x * q.x + p.y * q.y).abs() <= 1e-12,
                    "Chain corner must be perpendicular",
                )?;
                continue;
            }
            // Axis-aligned plan segments intersect iff both interval pairs overlap.
            let c = basis.world_to_plane(prior.start())?;
            let d = basis.world_to_plane(prior.end())?;
            let separate = |x: f64, y: f64, u: f64, v: f64| {
                x.max(y) + 1e-9 < u.min(v) || u.max(v) + 1e-9 < x.min(y)
            };
            ensure(
                separate(a.x, b.x, c.x, d.x) || separate(a.y, b.y, c.y, d.y),
                "A wall chain cannot cross or touch itself",
            )?;
        }
        Ok(side)
    }

    fn chain_anchor(&mut self, world: Point2) -> Result<()> {
        let plane = self.context.basis.world_to_plane(world)?;
        self.start = None;
        self.accept_wall_anchor(plane, Some(world));
        Ok(())
    }

    pub(crate) fn add_chain_side(&mut self, side: WallParams) -> Result<()> {
        self.chain_anchor(side.end())?;
        self.chain
            .as_mut()
            .expect("active wall chain")
            .sides
            .push(side);
        Ok(())
    }

    pub(crate) fn undo_chain_side(&mut self) -> Result<()> {
        if let Some(side) = self.chain.as_mut().and_then(|c| c.sides.pop()) {
            self.chain_anchor(side.start())?;
        }
        Ok(())
    }

    pub(crate) fn finish_chain(
        &self,
        editor: &mut Editor,
        active: Option<Id>,
        close: bool,
    ) -> Result<Vec<Id>> {
        ensure(
            self.current(editor, active) && self.can_draw_wall_run(),
            "Wall chain is stale",
        )?;
        let mut sides = self.chain_sides().to_vec();
        let first = sides
            .first()
            .ok_or_else(|| Error::Invalid("Pick a wall side first".into()))?
            .start();
        if close && !self.chain_closed() {
            let mut side = self.parameters.clone();
            side.path = WallPath::Straight {
                start: sides.last().unwrap().end(),
                end: first,
            };
            side.validate()?;
            sides.push(self.check_chain_side(side)?);
        }
        self.commit_run(
            editor,
            sides,
            close || self.chain_closed(),
            "Draw wall chain",
        )
    }
}
