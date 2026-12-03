//! Stage wall edits against a picked boundary or wall type donor.
use super::*;
use os_model::WallPath;

#[derive(Clone, Copy)]
struct BoundaryPick {
    id: Id,
    station: f64,
}

#[derive(Default)]
pub(super) struct Batch {
    boundary: Option<BoundaryPick>,
    sources: BTreeMap<Id, Vec<Command>>,
    items: Vec<os_render::plan::PlanItem>,
    lines: Vec<(Point2, Point2)>,
    error: Option<String>,
    batch_preview: Option<std::sync::Arc<PlanDrawing>>,
}

impl Draft {
    pub(in crate::plan_workspace) fn multiple_count(&self) -> usize {
        self.multiple.sources.len()
    }

    pub(in crate::plan_workspace) fn batch_preview(&self) -> Option<std::sync::Arc<PlanDrawing>> {
        self.multiple.batch_preview.clone()
    }

    pub(in crate::plan_workspace) fn staged_commands(&self) -> impl Iterator<Item = &Command> {
        self.multiple.sources.values().flatten()
    }

    fn opening_pick(
        &self,
        app: &DesktopApp,
        point: Point2,
        camera: PlanCamera,
        viewport: [f64; 2],
    ) -> Result<Id> {
        ensure(
            point_in_plan_crop(self.context, point),
            "Pick inside the plan crop",
        )?;
        let drawing = app
            .plans
            .drawing
            .as_ref()
            .ok_or_else(|| Error::Invalid("Wait for the plan drawing".into()))?;
        let pointer = camera.project(point, viewport)?;
        let mut distances = BTreeMap::<Id, f64>::new();
        let live = drawing
            .provider_lines(self.context)?
            .iter()
            .map(|line| (drawing, line));
        let preview = self.multiple.batch_preview.as_deref();
        let staged = preview
            .map(|drawing| {
                drawing
                    .provider_lines(self.context)
                    .map(|lines| (drawing, lines))
            })
            .transpose()?
            .into_iter()
            .flat_map(|(drawing, lines)| lines.iter().map(move |line| (drawing, line)))
            .filter(|(_, line)| self.multiple.sources.contains_key(&line.entity));
        // New targets come from the frozen drawing. A staged symbol can also be removed
        // from its preview position when its inherited dimensions change.
        for (drawing, line) in live.chain(staged) {
            if !drawing.is_native_line(line.entity)
                || self
                    .original
                    .openings
                    .get(&line.entity)
                    .is_none_or(|o| o.header.type_id != "core.opening")
            {
                continue;
            }
            let start = camera.project(line.start, viewport)?;
            let end = camera.project(line.end, viewport)?;
            let segment = WallPath::Straight { start, end };
            let nearest = if start == end {
                start
            } else {
                segment.point(segment.project(pointer))
            };
            let distance = nearest.distance(pointer);
            if distance <= 7. {
                let best = distances.entry(line.entity).or_insert(distance);
                *best = best.min(distance);
            }
        }
        let (&id, &nearest) = distances
            .iter()
            .min_by(|a, b| a.1.total_cmp(b.1))
            .ok_or_else(|| Error::Invalid("Pick a visible opening symbol".into()))?;
        ensure(
            !distances
                .iter()
                .any(|(other, distance)| *other != id && *distance - nearest <= 1e-6),
            "Opening symbols overlap here. Pick a distinct segment",
        )?;
        Ok(id)
    }

    fn batch_pick(&self, point: Point2) -> Result<Id> {
        ensure(
            point_in_plan_crop(self.context, point),
            "Pick inside the plan crop",
        )?;
        // A staged wall can also be removed by clicking its extended footprint.
        let mut ids = BTreeSet::new();
        for item in self.align_targets.iter().chain(&self.multiple.items) {
            if self.original.walls.contains_key(&item.entity) && item.footprint.contains(point) {
                ids.insert(item.entity);
            }
        }
        ensure(ids.len() <= 1, "Pick away from overlapping walls")?;
        let id = ids
            .first()
            .copied()
            .ok_or_else(|| Error::Invalid("Pick a visible wall".into()))?;
        let wall = &self.original.walls[&id];
        ensure(
            wall.header.type_id == os_walls::WALL_TYPE,
            "Pick a native wall",
        )?;
        if self.mode == Mode::TrimAndJoin {
            ensure(
                wall.parameters.path.is_straight(),
                "Tee joining requires straight walls",
            )?;
            ensure(
                self.original.group_instance_for_member(id).is_none(),
                "Grouped walls cannot be Tee members",
            )?;
        }
        Ok(id)
    }

    fn source_commands(
        &self,
        boundary: BoundaryPick,
        id: Id,
        pick: Point2,
    ) -> Result<Vec<Command>> {
        if self.mode == Mode::MatchOpeningType {
            ensure(id != boundary.id, "Choose a target distinct from the donor")?;
            ensure(
                self.original.group_instance_for_member(id).is_none(),
                "Cannot assign a type to a grouped opening",
            )?;
            let donor = &self.original.openings[&boundary.id].parameters;
            let ty = &self.original.opening_types[&donor.type_id().unwrap()];
            let source = &self.original.openings[&id].parameters;
            let parameters = crate::plan_workspace::opening_type_assignment::assignment_parameters(
                &self.original,
                source,
                ty,
                false,
            )?;
            ensure(parameters != *source, "Opening already has the donor type")?;
            return Ok(vec![Command::UpdateOpening { id, parameters }]);
        }
        if self.mode == Mode::MatchWallType {
            ensure(id != boundary.id, "Choose a target distinct from the donor")?;
            ensure(
                self.original.group_instance_for_member(id).is_none(),
                "Cannot assign a type to a grouped wall",
            )?;
            let type_id = self.original.wall_type_assignments[&boundary.id].type_id;
            let current = self.original.wall_type_assignments.get(&id);
            ensure(
                current.is_none_or(|a| a.type_id != type_id),
                "Wall already has the donor type",
            )?;
            let assignment = os_model::WallTypeAssignment {
                type_id,
                flipped: current.is_some_and(|a| a.flipped),
            };
            return Ok(vec![Command::AssignWallType {
                wall: id,
                assignment: Some(assignment),
            }]);
        }
        ensure(
            id != boundary.id,
            "Choose a source distinct from the boundary",
        )?;
        ensure(
            self.original.group_instance_for_member(id).is_none(),
            "Grouped source walls cannot be trimmed",
        )?;
        let source = &self.original.walls[&id].parameters;
        let limit = &self.original.walls[&boundary.id].parameters;
        ensure(
            source.level == limit.level,
            "Source and boundary must be on the same level",
        )?;
        let pick = self.context.basis.plane_to_world(pick)?;
        let mut tee_station = None;
        let (path, endpoint, start_shift) = if self.mode == Mode::TrimAndJoin {
            let host = self.original.resolve_wall(boundary.id)?.parameters;
            let branch = self.original.resolve_wall(id)?.parameters;
            let (station, node) = tee_target(&host, &branch)?;
            tee_station = Some(station);
            edit_straight(source.path, pick, node)?
        } else {
            let target = boundary_target(source.path, limit.path, boundary.station)?;
            edit_endpoint(source.path, pick, target)?
        };
        let anchor = os_model::WallAnchor { wall: id, endpoint };
        ensure(
            !self
                .original
                .wall_joins
                .values()
                .any(|j| j.parameters.anchors().contains(&anchor)),
            "Cannot move an occupied source endpoint",
        )?;
        let mut parameters = source.clone();
        let mut commands = Vec::new();
        parameters.path = path;
        if endpoint == os_model::WallEndpoint::Start {
            crate::plan_gesture::compensate_opening_stations(
                &self.original,
                id,
                start_shift,
                &mut commands,
            );
        }
        parameters.validate()?;
        commands.push(Command::UpdateWall { id, parameters });
        if let Some(station) = tee_station {
            commands.push(Command::AddWallJoin(os_model::WallJoin::new(
                "core.wall_join",
                os_model::WallJoinParams::Tee {
                    host: boundary.id,
                    station,
                    branch: anchor,
                },
            )));
        }
        Ok(commands)
    }

    fn toggle_source(&mut self, app: &DesktopApp, id: Id, point: Point2) -> Result<()> {
        let Some(boundary) = self.multiple.boundary else {
            if self.mode == Mode::MatchOpeningType {
                ensure(
                    self.original.openings[&id].parameters.type_id().is_some(),
                    "Pick an opening with an assigned type",
                )?;
                self.multiple.boundary = Some(BoundaryPick { id, station: 0. });
                return Ok(());
            }
            if self.mode == Mode::MatchWallType {
                ensure(
                    self.original.wall_type_assignments.contains_key(&id),
                    "Pick a wall with an assigned type",
                )?;
            }
            let world = self.context.basis.plane_to_world(point)?;
            let station = self.original.walls[&id].parameters.path.project(world);
            self.multiple.boundary = Some(BoundaryPick { id, station });
            return Ok(());
        };
        // Publish only after the complete proposed batch passes model, scene and plan checks.
        let mut sources = self.multiple.sources.clone();
        if sources.remove(&id).is_none() {
            ensure(sources.len() < 64, "A batch can contain at most 64 targets")?;
            sources.insert(id, self.source_commands(boundary, id, point)?);
        }
        let mut items = Vec::new();
        let mut lines = Vec::new();
        let mut batch_preview = None;
        if !sources.is_empty() {
            let commands: Vec<_> = sources.values().flatten().cloned().collect();
            let (staged, drawing) = self.preflight_native(app, &commands)?;
            let model = staged.document.model();
            ensure(
                model.walls.get(&boundary.id) == self.original.walls.get(&boundary.id)
                    && model.openings.get(&boundary.id) == self.original.openings.get(&boundary.id),
                "Batch would change the boundary",
            )?;
            let joining = self.mode == Mode::TrimAndJoin;
            let preview_drawing =
                joining || matches!(self.mode, Mode::MatchWallType | Mode::MatchOpeningType);
            let context = if preview_drawing {
                self.context
            } else {
                staged.native_plan_context(self.context.view_id)?
            };
            let aperture_hosts: BTreeSet<_> = sources
                .keys()
                .filter_map(|id| model.openings.get(id).map(|o| o.parameters.host))
                .collect();
            let highlighted = |id: &Id| sources.contains_key(id) || (joining && *id == boundary.id);
            items.extend(
                drawing
                    .items(context)?
                    .iter()
                    .filter(|i| highlighted(&i.entity) || aperture_hosts.contains(&i.entity))
                    .cloned(),
            );
            lines.extend(
                drawing
                    .provider_lines(context)?
                    .iter()
                    .filter(|l| {
                        highlighted(&l.entity)
                            || model
                                .openings
                                .get(&l.entity)
                                .is_some_and(|o| highlighted(&o.parameters.host))
                    })
                    .map(|l| (l.start, l.end)),
            );
            if preview_drawing {
                batch_preview = Some(std::sync::Arc::new(drawing));
            }
        }
        self.multiple.batch_preview = batch_preview;
        self.multiple.sources = sources;
        self.multiple.items = items;
        self.multiple.lines = lines;
        Ok(())
    }

    pub(super) fn multiple_frame(
        &mut self,
        app: &DesktopApp,
        ctx: &egui::Context,
        point: Option<Point2>,
        painter: &egui::Painter,
        camera: PlanCamera,
        rect: egui::Rect,
    ) {
        let pick = point.map(|p| {
            if self.mode == Mode::MatchOpeningType {
                self.opening_pick(app, p, camera, [rect.width() as f64, rect.height() as f64])
            } else {
                self.batch_pick(p)
            }
        });
        if ctx.input(|i| i.pointer.primary_pressed()) {
            self.pressed = point.is_some();
            self.corner_press = pick.as_ref().and_then(|r| r.as_ref().ok().copied());
        }
        if self.pressed && ctx.input(|i| i.pointer.primary_released()) {
            self.pressed = false;
            if let (Some(point), Some(result)) = (point, pick)
                && ctx.input(|i| i.pointer.button_clicked(egui::PointerButton::Primary))
            {
                self.multiple.error = match result {
                    Ok(id) if Some(id) == self.corner_press => self
                        .toggle_source(app, id, point)
                        .err()
                        .map(|e| e.to_string()),
                    Err(e) => Some(e.to_string()),
                    _ => None,
                };
                ctx.request_repaint();
            }
            self.corner_press = None;
        }
        let boundary = self.align_targets.iter().filter(|item| {
            self.multiple.batch_preview.is_none()
                && self
                    .multiple
                    .boundary
                    .is_some_and(|pick| pick.id == item.entity)
        });
        for (a, b) in boundary
            .chain(&self.multiple.items)
            .flat_map(|i| i.outline())
            .chain(self.multiple.lines.iter().copied())
        {
            let _ = paint_line(painter, camera, rect, self.context, a, b);
        }
        let prompt = if self.mode == Mode::MatchOpeningType {
            if self.multiple.boundary.is_some() {
                "Click same-kind opening symbols to add or remove targets. Apply to finish."
            } else {
                "Click a typed door or window symbol."
            }
        } else if self.mode == Mode::MatchWallType {
            if self.multiple.boundary.is_some() {
                "Click targets to add or remove them. Apply to finish."
            } else {
                "Click a wall with the type to match."
            }
        } else if self.multiple.boundary.is_some() {
            "Click a source portion to keep. Click a staged wall to remove it. Apply to finish."
        } else {
            "Click the finite boundary wall. Escape cancels."
        };
        painter.text(
            rect.left_bottom() + egui::vec2(8., -8.),
            egui::Align2::LEFT_BOTTOM,
            self.multiple.error.as_deref().unwrap_or(prompt),
            egui::FontId::proportional(12.),
            if self.multiple.error.is_some() {
                theme::ERROR
            } else {
                theme::ACCENT
            },
        );
    }
}

fn tee_target(host: &os_model::WallParams, branch: &os_model::WallParams) -> Result<(f64, Point2)> {
    ensure(
        host.path.is_straight() && branch.path.is_straight(),
        "Tee joining requires straight walls",
    )?;
    ensure(
        host.level == branch.level
            && host.height == branch.height
            && host.thickness == branch.thickness,
        "Tee members require the same level, resolved height and thickness",
    )?;
    let u = host.path.tangent(0.);
    let v = branch.path.tangent(0.);
    ensure(
        (u.x * v.x + u.y * v.y).abs() <= 1e-12,
        "Tee members must be perpendicular",
    )?;
    let intersection =
        corner::intersection(branch.start(), branch.end(), host.start(), host.end())?;
    let station = (intersection.x - host.start().x) * u.x + (intersection.y - host.start().y) * u.y;
    ensure(
        station > host.thickness / 2. + 0.001
            && station < host.length() - host.thickness / 2. - 0.001,
        "Pick a branch meeting an interior host station",
    )?;
    let node = os_model::wall_point(host, station, 0.);
    let residual = (node.x - branch.start().x) * v.y - (node.y - branch.start().y) * v.x;
    ensure(
        residual.abs() <= 1e-8,
        "The exact Tee station is off the branch axis",
    )?;
    Ok((station, node))
}

fn edit_straight(
    source: WallPath,
    pick: Point2,
    target: Point2,
) -> Result<(WallPath, os_model::WallEndpoint, f64)> {
    let (start, end) = (source.start(), source.end());
    if corner::keep_start(start, end, pick, target)? {
        Ok((
            WallPath::Straight { start, end: target },
            os_model::WallEndpoint::End,
            0.,
        ))
    } else {
        let u = source.tangent(0.);
        let shift = (target.x - start.x) * u.x + (target.y - start.y) * u.y;
        Ok((
            WallPath::Straight { start: target, end },
            os_model::WallEndpoint::Start,
            shift,
        ))
    }
}

/// Select a boundary crossing before testing the retained source and its dependents.
fn boundary_target(source: WallPath, boundary: WallPath, pick_station: f64) -> Result<Point2> {
    use WallPath::{CircularArc, Straight};
    let roots = match (source, boundary) {
        (Straight { start, end }, Straight { start: a, end: b }) => {
            vec![corner::intersection(start, end, a, b)?]
        }
        (Straight { .. }, CircularArc { center, radius, .. }) => {
            line_circle(source, center, radius)?
        }
        (CircularArc { center, radius, .. }, Straight { .. }) => {
            line_circle(boundary, center, radius)?
        }
        (
            CircularArc {
                center: a,
                radius: r,
                ..
            },
            CircularArc {
                center: b,
                radius: s,
                ..
            },
        ) => circle_circle(a, r, b, s)?,
    };
    let tolerance = 1e-8_f64.max(16. * f64::EPSILON * boundary.length());
    let mut hits = Vec::with_capacity(2);
    for root in roots {
        let station = boundary.project(root);
        // project() clamps to the finite segment or sweep, including its endpoints.
        if root.distance(boundary.point(station)) <= tolerance {
            hits.push((root, (station - pick_station).abs()));
        }
    }
    match hits.as_slice() {
        [(root, _)] => Ok(*root),
        [(a, da), (b, db)] => {
            ensure(
                (da - db).abs() > tolerance,
                "Crossings are equally close to the boundary pick",
            )?;
            Ok(if da < db { *a } else { *b })
        }
        _ => Err(Error::Invalid(
            "Source axis misses the finite boundary".into(),
        )),
    }
}

fn chord_roots(foot: Point2, tangent: Point2, half_chord: f64) -> Vec<Point2> {
    if half_chord == 0. {
        return vec![foot];
    }
    [-half_chord, half_chord]
        .into_iter()
        .map(|s| Point2::new(tangent.x.mul_add(s, foot.x), tangent.y.mul_add(s, foot.y)))
        .collect()
}

fn line_circle(line: WallPath, center: Point2, radius: f64) -> Result<Vec<Point2>> {
    let u = line.tangent(0.);
    let start = line.start();
    let dx = center.x - start.x;
    let dy = center.y - start.y;
    let offset = u.x.mul_add(dy, -u.y * dx);
    let gap = radius - offset.abs();
    let roundoff = 16. * f64::EPSILON * (radius + dx.abs() + dy.abs());
    ensure(
        gap >= -roundoff,
        "Source axis misses the finite boundary circle or line",
    )?;
    let foot = Point2::new(center.x + u.y * offset, center.y - u.x * offset);
    let half = (gap.max(0.) * (radius + offset.abs())).sqrt();
    Ok(chord_roots(foot, u, half))
}

fn circle_circle(a: Point2, r: f64, b: Point2, s: f64) -> Result<Vec<Point2>> {
    let d = a.distance(b);
    ensure(
        d != 0. || r != s,
        "Coincident circles have no unique crossing",
    )?;
    let outer = r + s;
    let inner = (r - s).abs();
    let outer_tol = 16. * f64::EPSILON * (d + outer);
    let inner_tol = 16. * f64::EPSILON * (d + inner);
    ensure(
        d > 0. && d <= outer + outer_tol && d >= inner - inner_tol,
        "Source circle misses the boundary circle",
    )?;
    let u = Point2::new((b.x - a.x) / d, (b.y - a.y) / d);
    let along = 0.5 * (d + (r - s) / d * outer);
    let foot = Point2::new(u.x.mul_add(along, a.x), u.y.mul_add(along, a.y));
    // Factored triangle altitude avoids subtracting nearly equal squared radii.
    let half = 0.5
        * ((outer - d).max(0.) * (outer + d) * ((d - inner).max(0.) / d) * ((d + inner) / d))
            .sqrt();
    Ok(chord_roots(foot, Point2::new(-u.y, u.x), half))
}

/// Return the edited path, moved end, and signed station of the new start
/// relative to the old one (negative when extending Start).
fn edit_endpoint(
    source: WallPath,
    pick: Point2,
    target: Point2,
) -> Result<(WallPath, os_model::WallEndpoint, f64)> {
    use os_model::WallEndpoint::{End, Start};
    ensure(
        source.start().distance(target) > 1e-8 && source.end().distance(target) > 1e-8,
        "Source already meets the boundary",
    )?;
    match source {
        WallPath::Straight { .. } => edit_straight(source, pick, target),
        WallPath::CircularArc {
            center,
            radius,
            start_angle_rad,
            signed_sweep_rad,
        } => {
            use std::f64::consts::TAU;
            let sign = signed_sweep_rad.signum();
            let span = signed_sweep_rad.abs();
            let angle = (target.y - center.y).atan2(target.x - center.x);
            let travel = ((angle - start_angle_rad) * sign).rem_euclid(TAU);
            let (move_start, delta) = if travel <= span {
                let side = source.project(pick) - radius * travel;
                ensure(
                    side.abs() > 1e-6,
                    "Choose a retained source portion away from the crossing",
                )?;
                (side > 0., travel)
            } else {
                let back = TAU - travel;
                let ahead = travel - span;
                ensure(
                    (back - ahead).abs() * radius > 1e-8,
                    "Both source ends are equally close to this crossing",
                )?;
                if back < ahead {
                    (true, -back)
                } else {
                    (false, travel)
                }
            };
            let (start, sweep, end, shift) = if move_start {
                (angle, sign * (span - delta), Start, radius * delta)
            } else {
                (start_angle_rad, sign * delta, End, 0.)
            };
            let path = WallPath::CircularArc {
                center,
                radius,
                start_angle_rad: start,
                signed_sweep_rad: sweep,
            };
            // Includes native minimum sweep, near-full-circle and length limits.
            path.validate(0.)?;
            Ok((path, end, shift))
        }
    }
}

impl DesktopApp {
    pub(in crate::plan_workspace) fn apply_wall_batch(&mut self) {
        let Some(draft) = self.plans.transform.take() else {
            return;
        };
        self.plans.transform_claimed = true;
        let commands: Vec<_> = draft.staged_commands().cloned().collect();
        if !draft.mode.is_wall_batch() || commands.is_empty() {
            self.plans.transform = Some(draft);
            return;
        }
        let success = format!("{} applied.", draft.label());
        let result = draft.commit_native(self, commands);
        if result.is_err() && draft.current(self) {
            self.plans.transform = Some(draft);
        }
        self.report(result, &success);
    }
}

#[test]
fn trim_multiple_arc_roots_respect_signed_sweep_endpoints_and_station_ties() {
    use std::f64::consts::{FRAC_PI_4, PI};
    let line = |y| WallPath::Straight {
        start: Point2::new(-2., y),
        end: Point2::new(2., y),
    };
    let arc = |start, sweep| WallPath::CircularArc {
        center: Point2::default(),
        radius: 1.,
        start_angle_rad: start,
        signed_sweep_rad: sweep,
    };
    for sign in [1., -1.] {
        let major = arc(-sign * FRAC_PI_4, sign * 1.5 * PI);
        assert_eq!(
            boundary_target(line(0.), major, 0.).unwrap(),
            Point2::new(1., 0.)
        );
        assert_eq!(
            boundary_target(line(0.), major, major.length()).unwrap(),
            Point2::new(-1., 0.)
        );
        let error = boundary_target(line(0.), major, 0.75 * PI)
            .unwrap_err()
            .to_string();
        assert!(error.contains("equally close"), "{error}");
        let cap = arc(sign * FRAC_PI_4, sign * 2. * FRAC_PI_4);
        assert!(boundary_target(line(0.), cap, 0.).is_err());
        assert_eq!(
            boundary_target(line(sign), cap, 0.).unwrap(),
            Point2::new(0., sign)
        );
        assert!(boundary_target(line(sign * 1.0001), cap, 0.).is_err());
        // The negative-X endpoint sits on atan2's wrap seam.
        let endpoint = arc(sign * 3. * FRAC_PI_4, sign * FRAC_PI_4);
        assert_eq!(
            boundary_target(line(0.), endpoint, 0.).unwrap(),
            Point2::new(-1., 0.)
        );
        assert!(boundary_target(line(-sign * 1e-5), endpoint, 0.).is_err());
    }
}

#[test]
fn trim_multiple_curved_source_preserves_direction_and_selects_the_nearest_extension() {
    use os_model::WallEndpoint::{End, Start};
    use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};
    for sign in [1., -1.] {
        let source = WallPath::CircularArc {
            center: Point2::default(),
            radius: 2.,
            start_angle_rad: 3.,
            signed_sweep_rad: sign * PI,
        };
        for (angle, keep, end, shift, span) in [
            (FRAC_PI_2, 0.2, End, 0., FRAC_PI_2),
            (FRAC_PI_2, 2.5, Start, PI, FRAC_PI_2),
            (-FRAC_PI_4, 0.2, Start, -FRAC_PI_2, PI + FRAC_PI_4),
            (PI + FRAC_PI_4, 2.5, End, 0., PI + FRAC_PI_4),
        ] {
            let root = source.point(2. * angle);
            let (path, moved, station) =
                edit_endpoint(source, source.point(2. * keep), root).unwrap();
            assert_eq!(moved, end);
            assert!((station - shift).abs() < 1e-10);
            assert!(
                matches!(path,WallPath::CircularArc {center,radius,signed_sweep_rad,..}
                if center==Point2::default() && radius==2. && (signed_sweep_rad-sign*span).abs()<1e-10)
            );
            let (fixed, old_fixed, new_end) = if end == Start {
                (path.end(), source.end(), path.start())
            } else {
                (path.start(), source.start(), path.end())
            };
            assert!(fixed.distance(old_fixed) < 1e-10 && new_end.distance(root) < 1e-10);
        }
        let midpoint_gap = source.point(2. * 1.5 * PI);
        assert!(edit_endpoint(source, source.point(1.), midpoint_gap).is_err());
        let root = source.point(1.);
        assert!(edit_endpoint(source, root, root).is_err());
        let nearly_full = WallPath::CircularArc {
            center: Point2::default(),
            radius: 2.,
            start_angle_rad: 0.,
            signed_sweep_rad: sign * (TAU - 1.5e-6),
        };
        assert!(
            edit_endpoint(
                nearly_full,
                nearly_full.point(1.),
                nearly_full.point(-2. * 0.6e-6)
            )
            .is_err()
        );
    }
}

#[test]
fn trim_multiple_two_circles_use_finite_boundary_stations_before_source_constraints() {
    use std::f64::consts::{FRAC_PI_2, PI};
    let circle = |x, r, a, s| WallPath::CircularArc {
        center: Point2::new(x, 0.),
        radius: r,
        start_angle_rad: a,
        signed_sweep_rad: s,
    };
    let source = circle(0., 1., 0., PI);
    let boundary = circle(1., 1., FRAC_PI_2, PI);
    let top = Point2::new(0.5, 3_f64.sqrt() / 2.);
    assert!(boundary_target(source, boundary, 0.).unwrap().distance(top) < 1e-12);
    assert!(
        boundary_target(source, boundary, PI)
            .unwrap()
            .distance(Point2::new(top.x, -top.y))
            < 1e-12
    );
    assert!(boundary_target(source, boundary, FRAC_PI_2).is_err());
    assert!(boundary_target(source, circle(1., 1., -0.1, 0.2), 0.).is_err());
    assert!(boundary_target(source, source, 0.).is_err());
    assert!(boundary_target(source, circle(0., 2., 0., PI), 0.).is_err());
    assert!(boundary_target(source, circle(3., 1., 0., PI), 0.).is_err());
    assert_eq!(
        boundary_target(source, circle(2., 1., PI, -PI), 0.).unwrap(),
        Point2::new(1., 0.)
    );
    // The circles are almost concentric, but their common chord is long.
    let close = circle(1e-15, 1. + 2. * f64::EPSILON, -2.9, 5.8);
    let low = boundary_target(source, close, 0.).unwrap();
    let high = boundary_target(source, close, close.length()).unwrap();
    assert!(high.y > 0.8 && low.y < -0.8);
    for root in [high, low] {
        assert!((root.distance(Point2::default()) - 1.).abs() < 1e-14);
        assert!((root.distance(Point2::new(1e-15, 0.)) - (1. + 2. * f64::EPSILON)).abs() < 1e-14);
    }
    let segment = WallPath::Straight {
        start: Point2::new(-2., 0.),
        end: Point2::new(2., 0.),
    };
    assert_eq!(
        boundary_target(source, segment, 0.).unwrap(),
        Point2::new(-1., 0.)
    );
    assert_eq!(
        boundary_target(source, segment, 4.).unwrap(),
        Point2::new(1., 0.)
    );
    assert!(boundary_target(source, segment, 2.).is_err());
}
