//! Two retained wall portions define one corner on their infinite axes.
use super::*;
use os_model::{WallAnchor, WallEndpoint, WallJoin, WallJoinParams};

impl Draft {
    pub(super) fn begin_corner(app: &DesktopApp, mode: Mode) -> Result<Self> {
        let view = app
            .plans
            .active
            .ok_or_else(|| Error::Invalid("Open a floor plan".into()))?;
        let model = app.editor.document.model();
        ensure(
            model.is_native_floor_plan(view) && app.plans.active_sheet.is_none(),
            "This tool requires a floor plan",
        )?;
        ensure(
            !app.editor.plugin_work_pending()
                && app
                    .editor
                    .host
                    .manifests()
                    .any(|m| m.id == os_walls::PLUGIN_ID && m.entrypoint == "builtin:os-walls"),
            "This tool requires the bundled Wall provider",
        )?;
        let context = app.editor.native_plan_context(view)?;
        let drawing = app
            .plans
            .drawing
            .as_ref()
            .ok_or_else(|| Error::Invalid("Wait for the plan drawing".into()))?;
        ensure(
            mode == Mode::MatchOpeningType || context.show_walls,
            "Walls are hidden in this plan",
        )?;
        Ok(Self {
            context,
            id: app.selected.unwrap_or_default(),
            drawing: drawing.identity(),
            providers: plan_provider_signature(&app.editor),
            adapter: None,
            activation: app.editor.host.activation_id(os_walls::PLUGIN_ID),
            original: model.clone(),
            align_targets: drawing.items(context)?.to_vec(),
            mode,
            degrees: String::new(),
            exact_length: if mode == Mode::Fillet {
                "0.5".into()
            } else {
                String::new()
            },
            axis: None,
            pressed: false,
            corner_press: None,
            multiple: Default::default(),
            split_id: Id::new(),
            split_join_id: Id::new(),
            assembly: None,
            ids: app.selected_ids.clone(),
        })
    }

    pub(super) fn corner_pick(&self, point: Point2) -> Result<Id> {
        ensure(
            point_in_plan_crop(self.context, point),
            "Pick inside the plan crop",
        )?;
        let mut pick = None;
        for item in &self.align_targets {
            if !item.footprint.contains(point) {
                continue;
            }
            let Some(wall) = self.original.walls.get(&item.entity) else {
                continue;
            };
            ensure(
                pick.is_none_or(|id| id == item.entity),
                "Pick away from overlapping walls",
            )?;
            ensure(
                wall.header.type_id == os_walls::WALL_TYPE && wall.parameters.path.is_straight(),
                "Pick a straight native wall",
            )?;
            ensure(
                self.original
                    .group_instance_for_member(item.entity)
                    .is_none(),
                "Pick an ungrouped wall",
            )?;
            pick = Some(item.entity);
        }
        pick.ok_or_else(|| Error::Invalid("Pick a visible wall portion".into()))
    }

    pub(super) fn corner_candidate(&self, second: Point2) -> Result<Candidate> {
        let first = self
            .axis
            .ok_or_else(|| Error::Invalid("Pick the first wall".into()))?;
        let ids = [self.corner_pick(first)?, self.corner_pick(second)?];
        ensure(ids[0] != ids[1], "Pick two distinct walls")?;
        let [a, b] = ids.map(|id| &self.original.walls[&id].parameters);
        ensure(a.level == b.level, "Pick walls on the same level")?;
        let corner = intersection(a.start(), a.end(), b.start(), b.end())?;
        let mut commands = Vec::new();
        let mut anchors = Vec::with_capacity(2);
        let sides = [
            keep_start(
                a.start(),
                a.end(),
                self.context.basis.plane_to_world(first)?,
                corner,
            )?,
            keep_start(
                b.start(),
                b.end(),
                self.context.basis.plane_to_world(second)?,
                corner,
            )?,
        ];
        let first_profile = self.original.resolve_wall(ids[0])?.parameters;
        let second_profile = self.original.resolve_wall(ids[1])?.parameters;
        let matching_profile = first_profile.height == second_profile.height
            && first_profile.thickness == second_profile.thickness;
        let mut targets = [corner; 2];
        if self.mode == Mode::Fillet {
            let lifecycle = self
                .original
                .element_lifecycle(ids[0])
                .ok_or_else(|| Error::Invalid("Missing wall lifecycle".into()))?;
            ensure(
                Some(lifecycle) == self.original.element_lifecycle(ids[1]),
                "Fillet requires matching wall lifecycles",
            )?;
            ensure(
                matching_profile,
                "Fillet requires matching resolved wall heights and thicknesses",
            )?;
            let radius: f64 = self
                .exact_length
                .trim()
                .parse()
                .map_err(|_| Error::Invalid("Enter a radius in metres".into()))?;
            ensure(
                radius.is_finite() && radius > first_profile.thickness / 2. + 1e-6,
                "Fillet radius must leave a positive inner wall radius",
            )?;
            let fixed = std::array::from_fn(|i| {
                let wall = [a, b][i];
                if sides[i] { wall.start() } else { wall.end() }
            });
            let path = tangent_arc(corner, fixed, radius)?;
            targets = [path.start(), path.end()];
            let mut parameters = a.clone();
            parameters.path = path;
            // Both the standalone fallback and the assigned arc must fit its radius.
            parameters.thickness = first_profile.thickness;
            let mut arc = os_model::Wall::new(os_walls::WALL_TYPE, parameters);
            arc.header.id = self.split_id;
            let room_bounding = self.original.wall_is_room_bounding(ids[0]);
            ensure(
                room_bounding == self.original.wall_is_room_bounding(ids[1]),
                "Fillet requires matching Room Bounding settings",
            )?;
            commands.push(Command::AddWall(arc));
            if !room_bounding {
                commands.push(Command::SetWallRoomBounding {
                    id: self.split_id,
                    enabled: false,
                });
            }
            if let Some(mut assignment) = self.original.wall_type_assignments.get(&ids[0]).copied()
            {
                if !sides[0] {
                    assignment.flipped = !assignment.flipped;
                }
                commands.push(Command::AssignWallType {
                    wall: self.split_id,
                    assignment: Some(assignment),
                });
            }
            commands.push(Command::SetElementLifecycle {
                element: self.split_id,
                lifecycle,
            });
        }
        for (((wall, id), keep_start), target) in
            [a, b].into_iter().zip(ids).zip(sides).zip(targets)
        {
            let mut parameters = wall.clone();
            let endpoint = if keep_start {
                WallEndpoint::End
            } else {
                WallEndpoint::Start
            };
            let anchor = WallAnchor { wall: id, endpoint };
            ensure(
                !self
                    .original
                    .wall_joins
                    .values()
                    .any(|join| join.parameters.anchors().contains(&anchor)),
                "The selected wall end already has a join",
            )?;
            anchors.push(anchor);
            if keep_start {
                *parameters.path.straight_end_mut()? = target;
            } else {
                *parameters.path.straight_start_mut()? = target;
            }
            parameters.validate()?;
            if !keep_start && wall.start() != target {
                crate::plan_gesture::compensate_trim_start(
                    &self.original,
                    id,
                    &parameters,
                    &mut commands,
                );
            }
            commands.push(Command::UpdateWall { id, parameters });
        }
        let u = a.path.tangent(0.);
        let v = b.path.tangent(0.);
        // Match WallJoinParams::validate. Once eligible, every native junction
        // constraint must pass in the same transaction as the endpoint edits.
        if self.mode == Mode::Corner && matching_profile && (u.x * v.x + u.y * v.y).abs() <= 1e-12 {
            let mut join = WallJoin::new(
                "core.wall_join",
                WallJoinParams::Corner {
                    a: anchors[0],
                    b: anchors[1],
                    owner: ids[0],
                },
            );
            join.header.id = self.split_join_id;
            commands.push(Command::AddWallJoin(join));
        }
        let mut staged = Document::from_model(self.original.clone())?;
        staged.execute(self.label(), commands.clone())?;
        if self.mode == Mode::Fillet {
            room_checks::preserve_fillet(
                &self.original,
                &mut staged,
                &mut commands,
                ids,
                self.split_id,
            )?;
        }
        Ok(Candidate {
            model: staged.model().clone(),
            commands,
        })
    }
}

/// Travel from the first fixed end into the bend and out toward the second.
fn tangent_arc(corner: Point2, fixed: [Point2; 2], radius: f64) -> Result<os_model::WallPath> {
    let (ux, uy) = direction(corner, fixed[0])?;
    let (vx, vy) = direction(corner, fixed[1])?;
    let dot = (ux * vx + uy * vy).clamp(-1., 1.);
    let cross = ux * vy - uy * vx;
    ensure(
        cross.abs() > 1e-8 && radius.is_finite() && radius > 0.,
        "Invalid fillet angle or radius",
    )?;
    // cot(theta/2), using the stable half-angle form on each side of 90 degrees.
    let setback = radius
        * if dot >= 0. {
            (1. + dot) / cross.abs()
        } else {
            cross.abs() / (1. - dot)
        };
    ensure(
        fixed.iter().all(|p| corner.distance(*p) - setback >= 0.001),
        "Fillet radius would consume a retained wall",
    )?;
    let start = Point2::new(corner.x + ux * setback, corner.y + uy * setback);
    let sweep = (-cross).atan2(-dot);
    let signed_radius = radius * sweep.signum();
    let center = Point2::new(start.x + uy * signed_radius, start.y - ux * signed_radius);
    Ok(os_model::WallPath::CircularArc {
        center,
        radius,
        start_angle_rad: (start.y - center.y).atan2(start.x - center.x),
        signed_sweep_rad: sweep,
    })
}

fn direction(a: Point2, b: Point2) -> Result<(f64, f64)> {
    let length = a.distance(b);
    ensure(length.is_finite() && length > 1e-6, "Degenerate wall axis")?;
    Ok(((b.x - a.x) / length, (b.y - a.y) / length))
}

pub(super) fn intersection(a: Point2, b: Point2, c: Point2, d: Point2) -> Result<Point2> {
    let (ux, uy) = direction(a, b)?;
    let (vx, vy) = direction(c, d)?;
    let cross = ux * vy - uy * vx;
    ensure(cross.abs() > 1e-8, "Wall axes are parallel")?;
    let station = ((c.x - a.x) * vy - (c.y - a.y) * vx) / cross;
    let corner = Point2::new(a.x + ux * station, a.y + uy * station);
    ensure(corner.is_finite(), "Invalid corner")?;
    Ok(corner)
}

pub(super) fn keep_start(start: Point2, end: Point2, pick: Point2, corner: Point2) -> Result<bool> {
    let (x, y) = direction(start, end)?;
    let side = |p: Point2| (p.x - corner.x) * x + (p.y - corner.y) * y;
    let picked = side(pick);
    ensure(
        picked.abs() > 1e-6,
        "Choose a portion away from the intersection",
    )?;
    let keep_start = picked < 0.;
    ensure(
        if keep_start {
            side(start) < -1e-6
        } else {
            side(end) > 1e-6
        },
        "Retained wall would collapse",
    )?;
    Ok(keep_start)
}

#[test]
fn corner_geometry_preserves_direction_for_trim_extend_and_mixed_axes() {
    let origin = Point2::new(0., 0.);
    for (a_end, b_start) in [(2., -2.), (-1., 1.), (2., 1.), (-1., -2.)] {
        let a = Point2::new(-3., 0.);
        let b = Point2::new(a_end, 0.);
        let c = Point2::new(0., b_start);
        let d = Point2::new(0., 3.);
        let corner = intersection(a, b, c, d).unwrap();
        assert_eq!(corner, origin);
        assert!(keep_start(a, b, Point2::new(-2., 0.), corner).unwrap());
        assert!(!keep_start(c, d, Point2::new(0., 2.), corner).unwrap());
        assert!(!keep_start(b, a, Point2::new(-2., 0.), corner).unwrap());
        assert!(keep_start(d, c, Point2::new(0., 2.), corner).unwrap());
        assert!(keep_start(a, b, origin, corner).is_err());
    }
    let x = Point2::new(1., 0.);
    assert!(intersection(origin, x, Point2::new(0., 1.), Point2::new(2., 1.)).is_err());
    assert!(keep_start(origin, x, Point2::new(-0.01, 0.), origin).is_err());
}

#[test]
fn fillet_oblique_minor_arc_tangency_and_radius_limits() {
    let corner = Point2::new(3., -2.);
    for degrees in [-135_f64, -45., 45., 135.] {
        let angle = degrees.to_radians();
        let (s, c) = angle.sin_cos();
        let fixed = [Point2::new(7., -2.), Point2::new(3. + 4. * c, -2. + 4. * s)];
        let r = 0.5;
        let arc = tangent_arc(corner, fixed, r).unwrap();
        let setback = r / (angle.abs() * 0.5).tan();
        assert!(arc.start().distance(Point2::new(3. + setback, -2.)) < 1e-10);
        assert!(
            arc.end()
                .distance(Point2::new(3. + setback * c, -2. + setback * s))
                < 1e-10
        );
        assert!(arc.tangent(0.).distance(Point2::new(-1., 0.)) < 1e-10);
        assert!(arc.tangent(arc.length()).distance(Point2::new(c, s)) < 1e-10);
        assert!((arc.length() / r - (std::f64::consts::PI - angle.abs())).abs() < 1e-10);
        assert!(tangent_arc(corner, fixed, 20.).is_err());
    }
    let fixed = [Point2::new(4., -2.), Point2::new(5., -2.)];
    assert!(tangent_arc(corner, fixed, 0.5).is_err());
}
