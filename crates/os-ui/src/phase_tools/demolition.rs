//! Lifecycle command planning for native wall, door and window demolition.
//! Input is a valid document model and an explicitly resolved target phase.
//! Caller owns visible/native selection, provider/pending-work and stale-context
//! checks. Pass the returned batch through Document::preview_commands and affected
//! geometry preflight before executing it once. An empty batch is a successful no-op.
use os_core::{Error, Id, Result, ensure};
use os_document::Command;
use os_model::{ElementLifecycle, Model};
use std::collections::{BTreeMap, BTreeSet};

const NATIVE_WALL: &str = "org.openstructure.walls.wall";

/// Prepare demolition of one native wall (including all hosted openings), or
/// one native opening. Never deletes, retimes creation, extends a lifetime, or
/// mutates the source. Rejects future dependants before returning any commands.
/// Deterministic entity-ID order; Document validates the final transaction graph.
pub(crate) fn demolition_commands(model: &Model, element: Id, target: Id) -> Result<Vec<Command>> {
    batch_demolition_commands(model, &BTreeSet::from([element]), target)
}

/// Plan one transaction for 1..=64 selected native entities. Selected walls own
/// their full hosted cascade, including openings also explicitly selected.
/// The selection cap does not truncate hosted dependencies. Any error rejects
/// the entire proposal; no candidate model is cloned or mutated here.
pub(crate) fn batch_demolition_commands(
    model: &Model,
    selected: &BTreeSet<Id>,
    target: Id,
) -> Result<Vec<Command>> {
    ensure(
        !selected.is_empty() && selected.len() <= 64,
        "Select 1 to 64 native walls, doors or windows to demolish",
    )?;
    let target_order = order(model, target)?;
    let mut walls = BTreeSet::new();
    let mut openings = BTreeSet::new();
    // Validate explicit selection even when an opening is covered by its host.
    for &element in selected {
        if model.walls.contains_key(&element) {
            native_wall(model, element)?;
            walls.insert(element);
        } else if let Some(opening) = model.openings.get(&element) {
            native_opening(model, element)?;
            native_wall(model, opening.parameters.host)?;
            openings.insert(element);
        } else {
            return Err(Error::Invalid(
                "Demolish requires a native wall, door or window".into(),
            ));
        }
    }
    // Index hosted openings once, retaining only selected hosts' dependencies.
    let mut hosted: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
    if !walls.is_empty() {
        for opening in model.openings.values() {
            if walls.contains(&opening.parameters.host) {
                hosted
                    .entry(opening.parameters.host)
                    .or_default()
                    .push(opening.id());
            }
        }
    }
    let mut planned = BTreeMap::new();
    for &element in &walls {
        let wall = shorten(model, element, target, target_order)?;
        let cap = wall
            .demolished_in
            .ok_or_else(|| Error::Invalid("wall demolition is missing".into()))?;
        let cap_order = order(model, cap)?;
        planned.insert(element, wall);
        for &opening in hosted.get(&element).into_iter().flatten() {
            native_opening(model, opening)?;
            let lifecycle = shorten(model, opening, cap, cap_order)?;
            compatible(model, lifecycle, wall)?;
            planned.insert(opening, lifecycle);
        }
    }
    for element in openings {
        let opening = &model.openings[&element];
        if walls.contains(&opening.parameters.host) {
            continue; // Already planned with its host's resulting boundary.
        }
        let host = effective(model, opening.parameters.host)?;
        // Materializing an implicit legacy opening must respect an already
        // demolished host as well as the requested target phase.
        let (cap, cap_order) = match host.demolished_in {
            Some(end) if order(model, end)? < target_order => (end, order(model, end)?),
            _ => (target, target_order),
        };
        let lifecycle = shorten(model, element, cap, cap_order)?;
        compatible(model, lifecycle, host)?;
        planned.insert(element, lifecycle);
    }
    Ok(planned
        .into_iter()
        .filter_map(|(element, lifecycle)| {
            (model.element_lifecycles.get(&element) != Some(&lifecycle))
                .then_some(Command::SetElementLifecycle { element, lifecycle })
        })
        .collect())
}

fn order(model: &Model, phase: Id) -> Result<u32> {
    model
        .phases
        .get(&phase)
        .map(|p| p.parameters.order)
        .ok_or_else(|| Error::Invalid("demolition target or lifecycle phase is missing".into()))
}

fn effective(model: &Model, element: Id) -> Result<ElementLifecycle> {
    // Shared bounded catalog/ref/order validation; no candidate model clone.
    model.physical_phase_mask(element)?;
    model
        .element_lifecycle(element)
        .ok_or_else(|| Error::Invalid("demolition lifecycle is unavailable".into()))
}

fn shorten(model: &Model, element: Id, cap: Id, cap_order: u32) -> Result<ElementLifecycle> {
    let mut lifecycle = effective(model, element)?;
    ensure(
        order(model, lifecycle.created_in)? <= cap_order,
        "Cannot demolish before creation; a future hosted opening must be resolved first",
    )?;
    if lifecycle
        .demolished_in
        .is_none_or(|end| model.phases[&end].parameters.order > cap_order)
    {
        lifecycle.demolished_in = Some(cap);
    }
    Ok(lifecycle)
}

fn compatible(model: &Model, opening: ElementLifecycle, host: ElementLifecycle) -> Result<()> {
    ensure(
        order(model, opening.created_in)? >= order(model, host.created_in)?,
        "Opening effective creation precedes its host; repair the lifecycle before demolition",
    )?;
    if let Some(end) = host.demolished_in {
        let end_order = order(model, end)?;
        ensure(
            order(model, opening.created_in)? <= end_order,
            "Cannot demolish a host before a future hosted opening is created",
        )?;
        let demolished = opening
            .demolished_in
            .ok_or_else(|| Error::Invalid("hosted opening demolition is missing".into()))?;
        ensure(
            order(model, demolished)? <= end_order,
            "Opening demolition cannot outlive its host",
        )?;
    }
    Ok(())
}

fn ungrouped(model: &Model, element: Id) -> Result<()> {
    ensure(
        model.group_instance_for_member(element).is_none(),
        "Demolish grouped elements through an explicit group workflow",
    )
}

fn native_wall(model: &Model, element: Id) -> Result<()> {
    let wall = model
        .walls
        .get(&element)
        .ok_or_else(|| Error::Invalid("demolition host wall is missing".into()))?;
    ensure(
        wall.id() == element && wall.header.type_id == NATIVE_WALL,
        "Demolish supports native walls only",
    )?;
    ungrouped(model, element)
}

fn native_opening(model: &Model, element: Id) -> Result<()> {
    let opening = model
        .openings
        .get(&element)
        .ok_or_else(|| Error::Invalid("demolition opening is missing".into()))?;
    ensure(
        opening.id() == element && opening.header.type_id == "core.opening",
        "Demolish supports native doors/windows only",
    )?;
    ungrouped(model, element)
}

#[cfg(test)]
mod tests {
    use super::*;
    use os_core::Point2;
    use os_document::Document;
    use os_model::{
        Opening, OpeningDefinition, OpeningKind, OpeningParams, PhaseStatus, Wall, WallParams,
        WallPath,
    };

    fn fixture() -> (Model, Id, [Id; 3]) {
        let mut model = Model::new("Demolition planner");
        let future = os_model::new_phase("Future", 2);
        let phases = [
            model.existing_phase().unwrap(),
            model.latest_phase().unwrap(),
            future.id(),
        ];
        model.phases.insert(future.id(), future);
        let wall = Wall::new(
            NATIVE_WALL,
            WallParams {
                name: "Host".into(),
                level: *model.levels.keys().next().unwrap(),
                material: None,
                path: WallPath::Straight {
                    start: Point2::new(0., 0.),
                    end: Point2::new(12., 0.),
                },
                thickness: 0.2,
                height: 3.,
            },
        );
        let host = wall.id();
        model.walls.insert(host, wall);
        (model, host, phases)
    }

    fn add(
        model: &mut Model,
        host: Id,
        station: f64,
        kind: OpeningKind,
        lifecycle: Option<ElementLifecycle>,
    ) -> Id {
        let opening = Opening::new(
            "core.opening",
            OpeningParams {
                name: "Opening".into(),
                host,
                offset: station,
                definition: OpeningDefinition::Legacy {
                    kind,
                    width: 0.8,
                    height: 2.,
                    sill: 0.,
                },
                width_override: None,
                height_override: None,
                sill_override: None,
                pane_position_override: None,
                lite_side_override: None,
                hinge: Default::default(),
                swing: Default::default(),
                open_state: Default::default(),
            },
        );
        let id = opening.id();
        model.openings.insert(id, opening);
        if let Some(lifecycle) = lifecycle {
            model.element_lifecycles.insert(id, lifecycle);
        }
        id
    }

    fn life(created_in: Id, demolished_in: Option<Id>) -> ElementLifecycle {
        ElementLifecycle {
            created_in,
            demolished_in,
        }
    }

    #[test]
    fn wall_cascade_preserves_creation_and_earlier_demolition_materializes_implicit_and_is_atomic()
    {
        let (mut model, host, p) = fixture();
        let implicit = add(&mut model, host, 1., OpeningKind::Door, None);
        let early = add(
            &mut model,
            host,
            3.,
            OpeningKind::Window,
            Some(life(p[0], Some(p[0]))),
        );
        let later = add(
            &mut model,
            host,
            5.,
            OpeningKind::Window,
            Some(life(p[0], Some(p[2]))),
        );
        let before = model.clone();
        let commands = demolition_commands(&model, host, p[1]).unwrap();
        let ids = commands
            .iter()
            .map(|c| match c {
                Command::SetElementLifecycle { element, .. } => *element,
                _ => panic!("demolition must only set lifecycles"),
            })
            .collect::<Vec<_>>();
        assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(!ids.contains(&early));
        let mut doc = Document::from_model(model).unwrap();
        let preview = doc.preview_commands(commands.clone()).unwrap();
        assert_eq!(doc.model(), &before);
        assert_eq!(
            preview.element_lifecycle(host),
            Some(life(p[0], Some(p[1])))
        );
        assert_eq!(
            preview.element_lifecycle(implicit),
            Some(life(p[0], Some(p[1])))
        );
        assert_eq!(
            preview.element_lifecycle(later),
            Some(life(p[0], Some(p[1])))
        );
        assert_eq!(
            preview.element_lifecycle(early),
            Some(life(p[0], Some(p[0])))
        );
        assert_eq!(preview.walls, before.walls);
        assert_eq!(preview.openings, before.openings);
        doc.execute("Demolish host and openings", commands).unwrap();
        assert_eq!(doc.model(), &preview);
        doc.undo();
        assert_eq!(doc.model(), &before);
        doc.redo();
        assert_eq!(doc.model(), &preview);
        assert!(
            demolition_commands(doc.model(), host, p[1])
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn future_hosted_opening_rejects_entire_wall_batch_without_mutation_or_history() {
        let (mut model, host, p) = fixture();
        add(&mut model, host, 1., OpeningKind::Door, None);
        add(
            &mut model,
            host,
            3.,
            OpeningKind::Window,
            Some(life(p[2], None)),
        );
        let doc = Document::from_model(model).unwrap();
        let before = doc.model().clone();
        let history = doc.history_stats();
        let revision = doc.revision();
        assert!(
            demolition_commands(doc.model(), host, p[1])
                .unwrap_err()
                .to_string()
                .contains("future hosted opening")
        );
        assert_eq!(doc.model(), &before);
        assert_eq!(doc.history_stats(), history);
        assert_eq!(doc.revision(), revision);
    }

    #[test]
    fn opening_only_preserves_host_and_sibling_and_same_phase_is_temporary() {
        for kind in [OpeningKind::Door, OpeningKind::Window] {
            let (mut model, host, p) = fixture();
            let opening = add(&mut model, host, 1., kind, Some(life(p[1], None)));
            let sibling = add(&mut model, host, 3., kind, None);
            let before = model.clone();
            let commands = demolition_commands(&model, opening, p[1]).unwrap();
            assert_eq!(commands.len(), 1);
            let doc = Document::from_model(model).unwrap();
            let candidate = doc.preview_commands(commands).unwrap();
            assert_eq!(
                candidate.phase_status(opening, p[1]).unwrap(),
                PhaseStatus::Temporary
            );
            assert_eq!(
                candidate.element_lifecycle(host),
                before.element_lifecycle(host)
            );
            assert_eq!(
                candidate.element_lifecycle(sibling),
                before.element_lifecycle(sibling)
            );
            assert_eq!(candidate.openings, before.openings);
        }
    }

    #[test]
    fn historical_replacement_demolition_does_not_reopen_earlier_occurrence() {
        let (mut model, host, p) = fixture();
        let old = add(
            &mut model,
            host,
            1.,
            OpeningKind::Door,
            Some(life(p[0], Some(p[1]))),
        );
        let new = add(
            &mut model,
            host,
            1.,
            OpeningKind::Window,
            Some(life(p[1], None)),
        );
        let doc = Document::from_model(model).unwrap();
        assert!(
            demolition_commands(doc.model(), old, p[2])
                .unwrap()
                .is_empty()
        );
        let candidate = doc
            .preview_commands(demolition_commands(doc.model(), new, p[2]).unwrap())
            .unwrap();
        assert_eq!(
            candidate.element_lifecycle(old),
            Some(life(p[0], Some(p[1])))
        );
        assert_eq!(
            candidate.element_lifecycle(new),
            Some(life(p[1], Some(p[2])))
        );
        assert_eq!(
            candidate.physical_phase_mask(old).unwrap()
                & candidate.physical_phase_mask(new).unwrap(),
            0
        );
    }

    #[test]
    fn early_host_boundary_is_preserved_and_applied_to_implicit_children() {
        let (mut model, host, p) = fixture();
        model
            .element_lifecycles
            .insert(host, life(p[0], Some(p[1])));
        let opening = add(&mut model, host, 1., OpeningKind::Door, None);
        let doc = Document::from_model(model).unwrap();
        let candidate = doc
            .preview_commands(demolition_commands(doc.model(), host, p[2]).unwrap())
            .unwrap();
        assert_eq!(
            candidate.element_lifecycle(host),
            Some(life(p[0], Some(p[1])))
        );
        assert_eq!(
            candidate.element_lifecycle(opening),
            Some(life(p[0], Some(p[1])))
        );
    }

    #[test]
    fn missing_phase_unsupported_entity_before_creation_and_malformed_refs_are_errors() {
        let (mut model, host, p) = fixture();
        assert!(demolition_commands(&model, host, Id::new()).is_err());
        assert!(demolition_commands(&model, model.project.id(), p[1]).is_err());
        model.element_lifecycles.insert(host, life(p[1], None));
        assert!(demolition_commands(&model, host, p[0]).is_err());
        model.element_lifecycles.insert(host, life(Id::new(), None));
        assert!(demolition_commands(&model, host, p[1]).is_err());
        model.element_lifecycles.remove(&host);
        model.walls.get_mut(&host).unwrap().header.type_id = "extension.wall".into();
        assert!(demolition_commands(&model, host, p[1]).is_err());
    }

    fn planned_lifecycles(commands: &[Command]) -> BTreeMap<Id, ElementLifecycle> {
        let mut result = BTreeMap::new();
        for command in commands {
            let Command::SetElementLifecycle { element, lifecycle } = command else {
                panic!("demolition must only set lifecycles");
            };
            assert!(
                result.insert(*element, *lifecycle).is_none(),
                "duplicate lifecycle command"
            );
        }
        result
    }

    fn second_host(model: &mut Model, source: Id) -> Id {
        let mut wall = model.walls[&source].clone();
        wall.header.id = Id::new();
        wall.parameters.path = WallPath::Straight {
            start: Point2::new(0., 5.),
            end: Point2::new(12., 5.),
        };
        let id = wall.id();
        model.walls.insert(id, wall);
        id
    }

    #[test]
    fn batch_mixed_selection_deduplicates_hosted_children_and_commits_in_one_history_step() {
        let (mut model, host, p) = fixture();
        let door = add(&mut model, host, 1., OpeningKind::Door, None);
        let early = add(
            &mut model,
            host,
            3.,
            OpeningKind::Window,
            Some(life(p[0], Some(p[0]))),
        );
        let cascade = add(&mut model, host, 5., OpeningKind::Window, None);
        let other = second_host(&mut model, host);
        let window = add(
            &mut model,
            other,
            1.,
            OpeningKind::Window,
            Some(life(p[1], None)),
        );
        let sibling = add(&mut model, other, 3., OpeningKind::Door, None);
        let selected = BTreeSet::from([host, door, early, window]);
        let before = model.clone();
        let commands = batch_demolition_commands(&model, &selected, p[1]).unwrap();
        let planned = planned_lifecycles(&commands);
        assert_eq!(planned.len(), 4);
        for id in [host, door, cascade] {
            assert_eq!(planned[&id], life(p[0], Some(p[1])));
        }
        assert_eq!(planned[&window], life(p[1], Some(p[1])));
        assert!(!planned.contains_key(&early));
        assert!(!planned.contains_key(&sibling));
        let ids = commands
            .iter()
            .map(|command| match command {
                Command::SetElementLifecycle { element, .. } => *element,
                _ => unreachable!(),
            })
            .collect::<Vec<_>>();
        assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));
        let mut doc = Document::from_model(model).unwrap();
        let preview = doc.preview_commands(commands.clone()).unwrap();
        assert_eq!(doc.model(), &before);
        assert_eq!(preview.walls, before.walls);
        assert_eq!(preview.openings, before.openings);
        assert_eq!(
            preview.element_lifecycle(other),
            before.element_lifecycle(other)
        );
        assert_eq!(
            preview.element_lifecycle(sibling),
            before.element_lifecycle(sibling)
        );
        doc.execute("Demolish selected", commands).unwrap();
        assert_eq!(doc.model(), &preview);
        assert!(doc.undo());
        assert_eq!(doc.model(), &before);
        assert!(doc.redo());
        assert_eq!(doc.model(), &preview);
        assert!(
            batch_demolition_commands(doc.model(), &selected, p[1])
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn batch_future_dependent_or_unsupported_selection_rejects_everything_atomically() {
        let (mut model, host, p) = fixture();
        add(&mut model, host, 1., OpeningKind::Door, None);
        let other = second_host(&mut model, host);
        let future = add(
            &mut model,
            other,
            1.,
            OpeningKind::Window,
            Some(life(p[2], None)),
        );
        let doc = Document::from_model(model).unwrap();
        let before = doc.model().clone();
        let history = doc.history_stats();
        let revision = doc.revision();
        for selected in [
            BTreeSet::from([host, other]),
            BTreeSet::from([host, other, future]),
        ] {
            assert!(
                batch_demolition_commands(doc.model(), &selected, p[1])
                    .unwrap_err()
                    .to_string()
                    .contains("future hosted opening")
            );
        }
        assert!(
            batch_demolition_commands(
                doc.model(),
                &BTreeSet::from([host, doc.model().project.id()]),
                p[1]
            )
            .is_err()
        );
        assert_eq!(doc.model(), &before);
        assert_eq!(doc.history_stats(), history);
        assert_eq!(doc.revision(), revision);
    }

    #[test]
    fn batch_preserves_distinct_same_station_history_and_singleton_results() {
        let (mut model, host, p) = fixture();
        let old = add(
            &mut model,
            host,
            1.,
            OpeningKind::Door,
            Some(life(p[0], Some(p[1]))),
        );
        let replacement = add(
            &mut model,
            host,
            1.,
            OpeningKind::Window,
            Some(life(p[1], None)),
        );
        for id in [host, old, replacement] {
            assert_eq!(
                planned_lifecycles(&demolition_commands(&model, id, p[2]).unwrap()),
                planned_lifecycles(
                    &batch_demolition_commands(&model, &BTreeSet::from([id]), p[2]).unwrap()
                )
            );
        }
        let commands =
            batch_demolition_commands(&model, &BTreeSet::from([host, old, replacement]), p[2])
                .unwrap();
        let planned = planned_lifecycles(&commands);
        assert_eq!(planned.len(), 2);
        assert!(!planned.contains_key(&old));
        assert_eq!(planned[&replacement], life(p[1], Some(p[2])));
        let doc = Document::from_model(model).unwrap();
        let candidate = doc.preview_commands(commands).unwrap();
        assert_eq!(
            candidate.element_lifecycle(old),
            Some(life(p[0], Some(p[1])))
        );
        assert_eq!(
            candidate.physical_phase_mask(old).unwrap()
                & candidate.physical_phase_mask(replacement).unwrap(),
            0
        );
    }

    #[test]
    fn batch_caps_selected_entities_at_64_but_not_the_hosted_cascade() {
        let (mut model, host, p) = fixture();
        assert!(batch_demolition_commands(&model, &BTreeSet::new(), p[1]).is_err());
        let mut selected = BTreeSet::from([host]);
        for _ in 1..64 {
            selected.insert(second_host(&mut model, host));
        }
        assert_eq!(
            batch_demolition_commands(&model, &selected, p[1])
                .unwrap()
                .len(),
            64
        );
        selected.insert(second_host(&mut model, host));
        assert!(
            batch_demolition_commands(&model, &selected, p[1])
                .unwrap_err()
                .to_string()
                .contains("1 to 64")
        );

        let (mut model, host, p) = fixture();
        *model
            .walls
            .get_mut(&host)
            .unwrap()
            .parameters
            .path
            .straight_end_mut()
            .unwrap() = Point2::new(1000., 0.);
        for index in 0..65 {
            add(
                &mut model,
                host,
                1. + 2. * f64::from(index),
                OpeningKind::Door,
                None,
            );
        }
        let before = model.clone();
        let commands = batch_demolition_commands(&model, &BTreeSet::from([host]), p[1]).unwrap();
        assert_eq!(planned_lifecycles(&commands).len(), 66);
        let doc = Document::from_model(model).unwrap();
        doc.preview_commands(commands).unwrap();
        assert_eq!(doc.model(), &before);
    }
}
