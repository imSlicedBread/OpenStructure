use super::*;
use os_model::{ElementLifecycle, PhaseFilter, SchedulePhase};

#[test]
fn lifecycle_mixed_rows_sort_filter_and_share_sheet_csv_pdf_cells() {
    let (app, schedule) = saved(ScheduleCategory::All);
    let mut model = app.editor.document.model().clone();
    let existing = model.existing_phase().unwrap();
    let renovation = model.latest_phase().unwrap();
    model.phases.get_mut(&existing).unwrap().parameters.name = "Zulu existing".into();
    model.phases.get_mut(&renovation).unwrap().parameters.name = "Alpha renovation".into();
    let later_phase = os_model::new_phase("Middle later", 2);
    let later = later_phase.id();
    model.phases.insert(later, later_phase);
    let templates = model.openings.values().cloned().collect::<Vec<_>>();
    model.openings.clear();
    let mut ids = Vec::new();
    for (index, lifetime) in [
        None,
        Some((existing, Some(renovation))),
        Some((renovation, Some(renovation))),
        Some((renovation, None)),
        Some((existing, Some(later))),
        Some((later, None)),
    ]
    .into_iter()
    .enumerate()
    {
        let template = &templates[index % templates.len()];
        let host = os_model::Wall::new(
            "core.wall",
            model.walls[&template.parameters.host].parameters.clone(),
        );
        let host_id = host.id();
        model.walls.insert(host_id, host);
        model.element_lifecycles.insert(
            host_id,
            ElementLifecycle {
                created_in: existing,
                demolished_in: None,
            },
        );
        let mut parameters = template.parameters.clone();
        parameters.host = host_id;
        parameters.name = format!("Lifecycle {index}");
        let opening = os_model::Opening::new("core.opening", parameters);
        let id = opening.id();
        model.openings.insert(id, opening);
        if let Some((created_in, demolished_in)) = lifetime {
            model.element_lifecycles.insert(
                id,
                ElementLifecycle {
                    created_in,
                    demolished_in,
                },
            );
        }
        ids.push(id);
    }
    let mut definition = model.schedules[&schedule].parameters.clone();
    definition.columns = vec![
        ScheduleColumn::Id,
        ScheduleColumn::CreatedIn,
        ScheduleColumn::DemolishedIn,
    ];
    for (sort, groups) in [
        (
            ScheduleSort::CreatedIn,
            vec![
                vec![ids[0], ids[1], ids[4]],
                vec![ids[2], ids[3]],
                vec![ids[5]],
            ],
        ),
        (
            ScheduleSort::DemolishedIn,
            vec![
                vec![ids[1], ids[2]],
                vec![ids[4]],
                vec![ids[0], ids[3], ids[5]],
            ],
        ),
    ] {
        definition.sort = sort;
        let expected = groups
            .into_iter()
            .flat_map(|mut group| {
                group.sort();
                group
            })
            .collect::<Vec<_>>();
        let rows = defined_rows(&model, Some(&definition)).unwrap();
        assert_eq!(rows.iter().map(|r| r.id).collect::<Vec<_>>(), expected);
        let legacy = rows.iter().find(|r| r.id == ids[0]).unwrap();
        assert_eq!(legacy.cell(ScheduleColumn::CreatedIn), "Zulu existing");
        assert_eq!(legacy.cell(ScheduleColumn::DemolishedIn), "");
        model.schedules.get_mut(&schedule).unwrap().parameters = definition.clone();
        let paper = paper_table(&model, schedule).unwrap();
        let cells = rows
            .iter()
            .map(|r| {
                definition
                    .columns
                    .iter()
                    .map(|c| r.cell(*c))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        assert_eq!(paper.rows, cells);
        let csv = parse(&report(&model, schedule).unwrap().0);
        assert_eq!(csv[0], paper.columns);
        assert_eq!(csv[1..], paper.rows);
        use os_render::sheet::{PaperRect, SheetPage, append_schedule_table};
        let pdf = String::from_utf8(
            append_schedule_table(
                SheetPage::new(1000., 1000., vec![]).unwrap(),
                PaperRect {
                    min_mm: os_core::Point2::new(0., 0.),
                    max_mm: os_core::Point2::new(950., 950.),
                },
                &paper,
            )
            .unwrap()
            .to_pdf()
            .unwrap(),
        )
        .unwrap();
        for name in ["Zulu existing", "Alpha renovation", "Middle later"] {
            let hex = name.bytes().map(|b| format!("{b:02X}")).collect::<String>();
            assert!(pdf.contains(&format!("<{hex}> Tj")));
        }
    }
    for (filters, mut expected) in [
        (
            vec![ScheduleFilter::CreatedIn { phase: renovation }],
            vec![ids[2], ids[3]],
        ),
        (
            vec![ScheduleFilter::DemolishedIn {
                phase: Some(renovation),
            }],
            vec![ids[1], ids[2]],
        ),
        (
            vec![ScheduleFilter::DemolishedIn { phase: None }],
            vec![ids[0], ids[3], ids[5]],
        ),
        (
            vec![
                ScheduleFilter::CreatedIn { phase: renovation },
                ScheduleFilter::DemolishedIn { phase: None },
            ],
            vec![ids[3]],
        ),
    ] {
        definition.filters = filters;
        let mut actual = defined_rows(&model, Some(&definition))
            .unwrap()
            .iter()
            .map(|r| r.id)
            .collect::<Vec<_>>();
        actual.sort();
        expected.sort();
        assert_eq!(actual, expected);
        model.schedules.get_mut(&schedule).unwrap().parameters = definition.clone();
        assert_eq!(
            parse(&report(&model, schedule).unwrap().0)[1..],
            paper_table(&model, schedule).unwrap().rows
        );
    }
    definition.filters = vec![ScheduleFilter::CreatedIn { phase: renovation }];
    definition.phase = SchedulePhase::PhaseAware {
        target: Some(renovation),
        filter: PhaseFilter::ShowNew,
    };
    assert!(defined_rows(&model, Some(&definition)).unwrap().is_empty());
    let host = model.openings[&ids[3]].parameters.host;
    model.element_lifecycles.get_mut(&host).unwrap().created_in = renovation;
    assert_eq!(
        defined_rows(&model, Some(&definition))
            .unwrap()
            .iter()
            .map(|r| r.id)
            .collect::<Vec<_>>(),
        vec![ids[3]]
    );
    definition.phase = SchedulePhase::LegacyUnphased;
    for filter in [
        ScheduleFilter::CreatedIn { phase: Id::new() },
        ScheduleFilter::DemolishedIn {
            phase: Some(Id::new()),
        },
    ] {
        definition.filters = vec![filter];
        assert!(defined_rows(&model, Some(&definition)).is_err());
    }
    definition.filters.clear();
    model.schedules.get_mut(&schedule).unwrap().parameters = definition.clone();
    let quantity_bytes = quantity_report(&model, schedule).unwrap();
    definition.group_by = vec![os_model::ScheduleGroupField::Kind];
    model.schedules.get_mut(&schedule).unwrap().parameters = definition.clone();
    let grouped_bytes = quantity_report(&model, schedule).unwrap();
    definition.columns = vec![ScheduleColumn::Name];
    model.schedules.get_mut(&schedule).unwrap().parameters = definition;
    assert_eq!(quantity_report(&model, schedule).unwrap(), grouped_bytes);
    model
        .schedules
        .get_mut(&schedule)
        .unwrap()
        .parameters
        .group_by
        .clear();
    assert_eq!(quantity_report(&model, schedule).unwrap(), quantity_bytes);
}

#[test]
fn lifecycle_options_are_opening_only_and_opt_in_without_csv_byte_changes() {
    for category in [
        ScheduleCategory::Door,
        ScheduleCategory::Window,
        ScheduleCategory::All,
        ScheduleCategory::RoomFinish,
    ] {
        let (app, schedule) = saved(category);
        let mut model = app.editor.document.model().clone();
        let baseline = report(&model, schedule).unwrap();
        let mut definition = model.schedules[&schedule].parameters.clone();
        let opening = category != ScheduleCategory::RoomFinish;
        assert_eq!(
            definition.columns,
            if opening {
                ScheduleColumn::ALL.to_vec()
            } else {
                ScheduleColumn::ROOM.to_vec()
            }
        );
        for column in [ScheduleColumn::CreatedIn, ScheduleColumn::DemolishedIn] {
            assert_eq!(definition.available_columns().contains(&column), opening);
            assert!(!definition.columns.contains(&column));
        }
        for sort in [ScheduleSort::CreatedIn, ScheduleSort::DemolishedIn] {
            assert_eq!(definition.available_sorts().contains(&sort), opening);
        }
        assert_eq!(report(&model, schedule).unwrap(), baseline);
        definition.filters = vec![ScheduleFilter::CreatedIn {
            phase: model.existing_phase().unwrap(),
        }];
        assert_eq!(definition.validate().is_ok(), opening);
        definition.filters = vec![ScheduleFilter::DemolishedIn { phase: None }];
        assert_eq!(definition.validate().is_ok(), opening);
        if opening {
            model.schedules.get_mut(&schedule).unwrap().parameters = definition;
            assert_eq!(report(&model, schedule).unwrap(), baseline);
        }
    }
}
