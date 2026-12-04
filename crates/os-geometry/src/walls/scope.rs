//! Filter wall dependencies without copying the model or retaining absent joins.
use super::*;
use std::collections::BTreeSet;

pub(super) fn capture(
    model: &Model,
    entity: Id,
    included: Option<&BTreeSet<Id>>,
) -> Result<NativeWall> {
    let wall = model
        .walls
        .get(&entity)
        .ok_or_else(|| os_core::Error::Invalid("native wall missing".into()))?;
    let mut interfaces = Vec::new();
    for join in model.wall_joins.values() {
        if join.parameters.members().contains(&entity)
            && included
                .is_none_or(|ids| join.parameters.members().iter().all(|id| ids.contains(id)))
        {
            join.parameters.validate(model)?;
            interfaces.push(os_model::wall_join_trace_in_scope(
                model,
                &join.parameters,
                included,
            )?);
        }
    }
    let resolved = model.resolve_wall(wall.id())?;
    let mut parameters = resolved.parameters;
    parameters.name = "Native wall geometry".into();
    let elevation = model
        .levels
        .get(&parameters.level)
        .ok_or_else(|| os_core::Error::Invalid("wall level missing".into()))?
        .parameters
        .elevation;
    let openings = model
        .openings
        .values()
        .filter(|o| o.parameters.host == entity && included.is_none_or(|ids| ids.contains(&o.id())))
        .map(|o| model.resolve_opening(&o.parameters))
        .collect::<Result<Vec<_>>>()?;
    Ok(NativeWall {
        layers: resolved.layers,
        entity,
        parameters,
        elevation,
        openings,
        stations: os_model::wall_station_limits_in_scope(model, entity, included)?,
        interfaces,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use os_model::{Wall, WallAnchor, WallEndpoint, WallJoin};

    #[test]
    fn scoped_capture_uses_shared_join_stations_and_removes_absent_contacts() {
        let mut model = Model::new("Scoped joins");
        let level = *model.levels.keys().next().unwrap();
        let parameters = |start, end| WallParams {
            name: "Joined wall".into(),
            level,
            path: os_model::WallPath::Straight { start, end },
            thickness: 0.2,
            height: 3.,
            material: None,
        };
        let a = Wall::new(
            "core.wall",
            parameters(Point2::new(0., 0.), Point2::new(4., 0.)),
        );
        let b = Wall::new(
            "core.wall",
            parameters(Point2::new(4., 0.), Point2::new(4., 4.)),
        );
        let (a_id, b_id) = (a.id(), b.id());
        model.walls.insert(a_id, a);
        model.walls.insert(b_id, b);
        let join = WallJoin::new(
            "core.wall_join",
            WallJoinParams::Corner {
                a: WallAnchor {
                    wall: a_id,
                    endpoint: WallEndpoint::End,
                },
                b: WallAnchor {
                    wall: b_id,
                    endpoint: WallEndpoint::Start,
                },
                owner: a_id,
            },
        );
        model.wall_joins.insert(join.id(), join);
        let all = BTreeSet::from([a_id, b_id]);
        for id in [a_id, b_id] {
            let full = NativeWall::from_model(&model, id).unwrap();
            let scoped = NativeWall::from_model_scoped(&model, id, &all).unwrap();
            assert_eq!(scoped.stations, full.stations);
            assert_eq!(scoped.interfaces, full.interfaces);
            assert_eq!(scoped.mesh().unwrap(), full.mesh().unwrap());
            let alone = NativeWall::from_model_scoped(&model, id, &BTreeSet::from([id])).unwrap();
            assert_eq!(alone.stations, (0., 4.));
            assert!(alone.interfaces.is_empty());
            assert!((alone.mesh().unwrap().signed_volume() - 2.4).abs() < 1e-8);
        }
    }
}
