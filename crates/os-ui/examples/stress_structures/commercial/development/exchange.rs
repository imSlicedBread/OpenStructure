use super::*;

pub(super) const LIGHTS: [f64; 3] = [5.7, 9.9, 14.1];
const APRON_TOP: f64 = -0.015;

pub(super) fn north_pitch(level: Id) -> RoofPlane {
    RoofPlane {
        level,
        origin: p(0., 10.2),
        elevation: 4.28,
        gradient: p(0., -0.30),
    }
}

pub(crate) fn mill(a: &mut Assembly, l: Id) -> Result<()> {
    let mut b = Premises::new(
        a,
        l,
        ("Mill brick", 1850., [160, 92, 72]),
        ("Reclaimed ash", [193, 158, 108]),
        ("Bottle green steel", [60, 84, 77]),
    );
    let zinc = b.a.material("Weathered zinc", 7100., [118, 137, 134]);
    let mut arch = vec![p(0., 0.), p(1., 0.)];
    for i in 0..=16 {
        let angle = std::f64::consts::PI * f64::from(i) / 16.;
        arch.push(p(0.5 + 0.5 * angle.cos(), 0.56 + 0.44 * angle.sin()));
    }
    let ty = OpeningType::new(
        "core.opening_type",
        OpeningTypeParams {
            name: "Mill arch sash".into(),
            kind: OpeningKind::Window,
            width: 2.35,
            height: 2.95,
            sill: 0.52,
            window_operation: WindowOperation::Fixed,
            pane_position: WindowPanePosition::Center,
            family: OpeningFamily {
                host_cut: OpeningHostCut::Profile,
                cut_profile: arch.clone(),
                profile: arch,
                frame_width: 0.,
                panel_material: Some(b.glass),
                frame_material: Some(b.steel),
                ..Default::default()
            },
        },
    );
    let light = ty.id();
    b.a.commands.push(Command::AddOpeningType(ty));
    b.slab(
        "Mill floor",
        [-0.12, -0.12, 20.12, 10.12],
        0.,
        0.23,
        b.stone,
    );
    b.wall(
        "South mill frontage",
        [0., 0.],
        [20., 0.],
        4.20,
        b.shell,
        &[
            ("Street arch A", 1.2, light),
            ("Public entrance", 5.3, b.entry),
            ("Street arch B", 8.0, light),
            ("Street arch C", 11.5, light),
            ("Office sash", 15.36, b.sash),
        ],
    );
    b.wall(
        "North goods elevation",
        [0., 10.],
        [20., 10.],
        4.20,
        b.shell,
        &[
            ("Yard arch A", 1.2, light),
            ("Yard arch B", 8.0, light),
            ("Yard arch C", 11.5, light),
            ("Goods entrance", 16.1, b.entry),
        ],
    );
    b.wall(
        "West mill end",
        [0., 0.],
        [0., 10.],
        4.20,
        b.shell,
        &[("West arch A", 1.0, light), ("West arch B", 6., light)],
    );
    b.wall(
        "East mill end",
        [20., 0.],
        [20., 10.],
        4.20,
        b.shell,
        &[("Staff sash", 1.0, b.sash), ("Sorting sash", 6.4, b.sash)],
    );
    b.wall(
        "Service spine",
        [14.8, 0.],
        [14.8, 10.],
        3.9,
        b.lining,
        &[
            ("Exchange office door", 1.4, b.staff),
            ("Sorting door", 7.1, b.entry),
        ],
    );
    b.wall(
        "Office partition",
        [14.8, 4.4],
        [20., 4.4],
        3.9,
        b.lining,
        &[],
    );
    b.wall(
        "Washroom partition",
        [17.7, 0.],
        [17.7, 4.4],
        3.9,
        b.lining,
        &[("WC door", 2.6, b.staff)],
    );
    b.washroom(18.25, 1.2);
    for x in [2.38, 9.18, 12.68] {
        b.parts(
            "Mill frontage",
            "sash upright",
            b.steel,
            [0.055, 0.06, 2.85],
            &[[x, -0.06, 0.55]],
        );
        b.parts(
            "Mill frontage",
            "transom",
            b.steel,
            [2.30, 0.06, 0.052],
            &[[x, -0.06, 2.14]],
        );
    }
    for y in [3.3, 6.7] {
        b.slab(
            &format!("Machine plinth at {y}"),
            [5.05, y - 0.8, 7.15, y + 0.8],
            0.46,
            0.46,
            b.stone,
        );
    }
    let south = RoofPlane {
        level: l,
        origin: p(0., -0.2),
        elevation: 4.28,
        gradient: p(0., 0.30),
    };
    let west = RoofPlane {
        level: l,
        origin: p(-0.2, 0.),
        elevation: 4.28,
        gradient: p(0.30, 0.),
    };
    let east = RoofPlane {
        level: l,
        origin: p(20.2, 0.),
        elevation: 4.28,
        gradient: p(-0.30, 0.),
    };
    let north = north_pitch(l);
    south.polygon(
        b.a,
        "Mill street pitch",
        zinc,
        vec![p(-0.2, -0.2), p(20.2, -0.2), p(15., 5.), p(5., 5.)],
        vec![],
        (0., 0.19),
    );
    west.polygon(
        b.a,
        "Mill west hip",
        zinc,
        vec![p(-0.2, -0.2), p(5., 5.), p(-0.2, 10.2)],
        vec![],
        (0., 0.19),
    );
    east.polygon(
        b.a,
        "Mill east hip",
        zinc,
        vec![p(20.2, -0.2), p(20.2, 10.2), p(15., 5.)],
        vec![],
        (0., 0.19),
    );
    north.polygon(
        b.a,
        "Mill yard pitch",
        zinc,
        vec![p(5., 5.), p(15., 5.), p(20.2, 10.2), p(-0.2, 10.2)],
        LIGHTS
            .iter()
            .map(|x| rectangle(x - 0.94, 6.7, x + 0.94, 8.55))
            .collect(),
        (0., 0.19),
    );
    for (i, x) in LIGHTS.into_iter().enumerate() {
        north.panel(
            b.a,
            &format!("Sealed roof bay {}", i + 1),
            zinc,
            [x - 0.94, 6.7, x + 0.94, 8.55],
            vec![],
            (0., 0.19),
        );
    }
    b.a.rooms(
        l,
        &[
            ("01", "Exchange hall", 6., 5.),
            ("02", "Sorting room", 17., 7.),
            ("03", "Office", 16., 2.),
            ("04", "Washroom", 19., 2.),
        ],
    )
}

pub(crate) fn mill_plans(e: &mut Editor, l: Id) -> Result<()> {
    let m = e.document.model();
    let survey = m.existing_phase().unwrap();
    let complete = m.latest_phase().unwrap();
    for (name, phase) in [("Mill survey", survey), ("Exchange conversion", complete)] {
        let id = e.create_floor_plan(name, l)?;
        let mut settings = e.document.model().views[&id].parameters.plan.unwrap();
        settings.target_phase = Some(phase);
        settings.phase_filter = PhaseFilter::ShowComplete;
        e.update_floor_plan(id, name, l, settings)?;
    }
    Ok(())
}

pub(crate) fn mill_view_phases(e: &mut Editor) -> Result<()> {
    let m = e.document.model();
    let mut changes = Vec::new();
    for view in m.views.values() {
        let mut parameters = view.parameters.clone();
        if let Some(s) = parameters.section.as_mut() {
            s.phase = SectionPhase::Latest;
        }
        if let Some(s) = parameters.perspective.as_mut() {
            s.phase = SectionPhase::Latest;
        }
        if let Some(s) = parameters.plan.as_mut() {
            if parameters.name != "Mill survey" {
                s.target_phase = m.latest_phase();
                s.phase_filter = PhaseFilter::ShowComplete;
            }
        }
        if parameters != view.parameters {
            changes.push(Command::UpdateView {
                id: view.id(),
                parameters,
            });
        }
    }
    if !changes.is_empty() {
        e.commands("Set mill drawing phases", changes)?;
    }
    Ok(())
}

pub(super) fn retire(a: &mut Assembly, m: &Model, id: Id) {
    a.commands.push(Command::SetElementLifecycle {
        element: id,
        lifecycle: ElementLifecycle {
            created_in: m.existing_phase().unwrap(),
            demolished_in: m.latest_phase(),
        },
    });
}

pub(crate) fn mill_entry(a: &mut Assembly, m: &Model, l: Id) -> Result<()> {
    for f in m
        .floors
        .values()
        .filter(|v| v.parameters.name.starts_with("Machine plinth"))
    {
        retire(a, m, f.id());
    }
    let steel = material(m, "Bottle green steel")?;
    let ash = material(m, "Reclaimed ash")?;
    let stone = material(m, "Honed aggregate")?;
    plate(
        a,
        l,
        "Public porch / threshold",
        [4.15, -2.6, 8.05, -0.12],
        -0.01,
        0.16,
        stone,
    );
    for x in [4.34, 7.86] {
        rectangular_post(
            a,
            l,
            format!("Public porch / column {x}"),
            p(x, -2.34),
            [0.12, 0.12, 2.93],
            -0.01,
            steel,
        );
    }
    RoofPlane {
        level: l,
        origin: p(0., -2.60),
        elevation: 3.04,
        gradient: p(0., 0.045),
    }
    .panel(
        a,
        "Public porch / folded canopy",
        steel,
        [4.02, -2.66, 8.18, 0.01],
        vec![],
        (0., 0.12),
    );
    let mut f = Fittings {
        a,
        level: l,
        bay: "Public porch",
    };
    f.members("perch", ash, [0.44, 1.6, 0.09], &[[7.65, -1.28, 0.44]]);
    f.members(
        "perch base",
        steel,
        [0.24, 0.12, 0.45],
        &[[7.65, -1.88, -0.01], [7.65, -0.68, -0.01]],
    );
    portfolio::apply_phase(a, 0, m.latest_phase().unwrap(), None);
    Ok(())
}

pub(crate) fn mill_light(a: &mut Assembly, m: &Model, l: Id) -> Result<()> {
    let zinc = material(m, "Weathered zinc")?;
    let glass = material(m, "Clear shop glass")?;
    let steel = material(m, "Bottle green steel")?;
    for r in m
        .roofs
        .values()
        .filter(|v| v.parameters.name.starts_with("Sealed roof bay"))
    {
        retire(a, m, r.id());
    }
    let plane = north_pitch(l);
    for (i, x) in LIGHTS.into_iter().enumerate() {
        let name = format!("Daylight bay {}", i + 1);
        plane.panel(
            a,
            &format!("{name} / upstand"),
            zinc,
            [x - 1.03, 6.61, x + 1.03, 8.64],
            vec![rectangle(x - 0.87, 6.77, x + 0.87, 8.48)],
            (0.12, 0.15),
        );
        plane.panel(
            a,
            &format!("{name} / north glass"),
            glass,
            [x - 0.87, 6.77, x + 0.87, 8.48],
            vec![],
            (0.10, 0.025),
        );
        plane.panel(
            a,
            &format!("{name} / glazing bar"),
            steel,
            [x - 0.029, 6.77, x + 0.029, 8.48],
            vec![],
            (0.14, 0.04),
        );
    }
    portfolio::apply_phase(a, 0, m.latest_phase().unwrap(), None);
    Ok(())
}

pub(crate) fn mill_library(a: &mut Assembly, m: &Model, l: Id) -> Result<()> {
    let steel = material(m, "Bottle green steel")?;
    let ash = material(m, "Reclaimed ash")?;
    let brick = material(m, "Mill brick")?;
    let zinc = material(m, "Weathered zinc")?;
    let mut f = Fittings {
        a,
        level: l,
        bay: "Sample library",
    };
    let mut uprights = Vec::new();
    let mut shelves = Vec::new();
    for x in [2.3, 4.5, 9.35, 11.55] {
        for dx in [-0.96, 0.96] {
            for y in [8.31, 8.83] {
                uprights.push([x + dx, y, 0.]);
            }
        }
        for z in [0.18, 0.83, 1.48] {
            shelves.push([x, 8.57, z]);
        }
        f.members(
            "clay sample",
            brick,
            [0.38, 0.29, 0.14],
            &[[x - 0.39, 8.57, 0.89], [x + 0.18, 8.57, 1.54]],
        );
        f.members(
            "folded sheet sample",
            zinc,
            [0.46, 0.32, 0.055],
            &[[x + 0.33, 8.57, 0.89]],
        );
    }
    f.members("bolt-up upright", steel, [0.065, 0.065, 1.94], &uprights);
    f.members("removable shelf", ash, [1.98, 0.59, 0.06], &shelves);
    f.members(
        "review surface",
        ash,
        [2.65, 0.94, 0.085],
        &[[9.88, 6.12, 0.84]],
    );
    f.members(
        "review trestle",
        steel,
        [0.12, 0.76, 0.84],
        &[[8.82, 6.12, 0.], [10.94, 6.12, 0.]],
    );
    portfolio::apply_phase(a, 0, m.latest_phase().unwrap(), None);
    Ok(())
}

pub(crate) fn mill_yard(a: &mut Assembly, m: &Model, l: Id) -> Result<()> {
    let steel = material(m, "Bottle green steel")?;
    let ash = material(m, "Reclaimed ash")?;
    let stone = material(m, "Honed aggregate")?;
    let zinc = material(m, "Weathered zinc")?;
    plate(
        a,
        l,
        "Returns yard / sorting apron",
        [14.2, 10.12, 20.4, 14.25],
        APRON_TOP,
        0.18,
        stone,
    );
    let plane = RoofPlane {
        level: l,
        origin: p(0., 13.1),
        elevation: 3.25,
        gradient: p(0., -0.095),
    };
    plane.panel(
        a,
        "Returns yard / shed roof",
        zinc,
        [14.35, 9.99, 20.15, 13.27],
        vec![],
        (0., 0.15),
    );
    for x in [14.63, 19.88] {
        rectangular_post(
            a,
            l,
            format!("Returns yard / post {x}"),
            p(x, 13.),
            [0.15, 0.15, 3.12],
            -0.015,
            steel,
        );
    }
    let mut f = Fittings {
        a,
        level: l,
        bay: "Returns yard",
    };
    f.members(
        "grading bench",
        ash,
        [0.86, 2.25, 0.10],
        &[[19.32, 11.72, 0.82]],
    );
    f.members(
        "bench trestle",
        steel,
        [0.71, 0.12, 0.84],
        &[[19.32, 10.82, -0.015], [19.32, 12.62, -0.015]],
    );
    stock_rack(&mut f, ash, steel, &[]);
    portfolio::apply_phase(a, 0, m.latest_phase().unwrap(), None);
    Ok(())
}

fn stock_rack(f: &mut Fittings<'_>, ash: Id, steel: Id, original_parts: &[&Casework]) {
    let (x, y) = (15.34, 11.38);
    let (back, front) = (y - 0.85, y + 0.85);
    let (left, right) = (x - 0.48, x + 0.48);
    let sleeper_height = 0.10;
    let bearing = APRON_TOP + sleeper_height;
    let bed = [x, y, bearing];
    let uprights = [
        [left, back, bearing],
        [right, back, bearing],
        [left, front, bearing],
        [right, front, bearing],
    ];
    if original_parts.is_empty() {
        f.members("stock cradle", ash, [0.88, 2.04, 0.12], &[bed]);
        f.members("cradle end", steel, [0.08, 0.08, 0.93], &uprights);
    } else {
        for (item, [x, y, z]) in original_parts
            .iter()
            .zip(std::iter::once(bed).chain(uprights))
        {
            let mut parameters = item.parameters.clone();
            parameters.center = p(x, y);
            parameters.base_offset = z;
            f.a.commands.push(Command::UpdateCasework {
                id: item.id(),
                parameters,
            });
        }
    }
    f.members(
        "rack sleeper",
        steel,
        [1.04, 0.14, sleeper_height],
        &[[x, back, APRON_TOP], [x, front, APRON_TOP]],
    );
    f.members(
        "rack side rail",
        steel,
        [0.06, 1.62, 0.065],
        &[[left, y, bearing + 0.54], [right, y, bearing + 0.54]],
    );
    let boards = f.a.material("Returned floorboards", 620., [159, 112, 75]);
    let stock_base = bearing + 0.12;
    let thickness = 0.055;
    f.members(
        "returned floorboard",
        boards,
        [0.19, 1.78, thickness],
        &[
            [x - 0.24, y, stock_base],
            [x, y, stock_base],
            [x + 0.24, y, stock_base],
            [x - 0.24, y, stock_base + thickness],
            [x, y, stock_base + thickness],
        ],
    );
}

// Older fourth-round archives already contain the bed and stakes. Keep their native IDs
// when seating them. A rack that someone has moved or retyped keeps their adjustments.
pub(crate) fn seat_original_stock_rack(editor: &mut Editor) -> Result<bool> {
    let m = editor.document.model();
    if m.casework
        .values()
        .any(|v| v.parameters.name == "Returns yard / rack sleeper 1")
    {
        return Ok(false);
    }
    let mut original_parts = Vec::new();
    for (name, x, y, z, size) in [
        ("stock cradle", 15.16, 11.72, 0.04, [0.88, 2.04, 0.12]),
        ("cradle end 1", 14.77, 10.78, 0., [0.08, 0.08, 0.93]),
        ("cradle end 2", 15.55, 10.78, 0., [0.08, 0.08, 0.93]),
        ("cradle end 3", 14.77, 12.66, 0., [0.08, 0.08, 0.93]),
        ("cradle end 4", 15.55, 12.66, 0., [0.08, 0.08, 0.93]),
    ] {
        let mark = format!("Returns yard / {name}");
        let Some(part) = m.casework.values().find(|v| v.parameters.name == mark) else {
            return Ok(false);
        };
        let instance = &part.parameters;
        let ty = &m.casework_types[&instance.type_id].parameters;
        let type_name = if name == "stock cradle" {
            "Returns yard / stock cradle"
        } else {
            "Returns yard / cradle end"
        };
        if ty.name != type_name
            || instance.center != p(x, y)
            || instance.base_offset != z
            || instance.yaw != 0.
            || [ty.width, ty.depth, ty.height] != size
        {
            return Ok(false);
        }
        original_parts.push(part);
    }
    let mut a = Assembly::default();
    let mut f = Fittings {
        a: &mut a,
        level: original_parts[0].parameters.level,
        bay: "Returns yard",
    };
    stock_rack(
        &mut f,
        material(m, "Reclaimed ash")?,
        material(m, "Bottle green steel")?,
        &original_parts,
    );
    portfolio::apply_phase(&mut a, 0, m.latest_phase().unwrap(), None);
    early_studies::apply_assembly(editor, "Seat stock rack on returns apron", a)?;
    Ok(true)
}
