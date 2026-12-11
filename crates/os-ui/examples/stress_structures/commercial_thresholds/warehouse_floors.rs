use super::*;

pub(in super::super) fn warehouse_detail(title: &str) -> Option<Detail> {
    Some(match title {
        "Quayline Transfer Shed" => Detail {
            name: "Dispatch window and walking strip",
            ends: [p(4.12, 5.52), p(7.95, 5.52)],
            heights: [-0.28, 4.14],
            build: dispatch,
        },
        "Pomona Cold Store" => Detail {
            name: "Receiving airlock",
            ends: [p(11.40, -2.43), p(11.40, 7.05)],
            heights: [-0.30, 5.19],
            build: airlock,
        },
        "Rafter Row Timber Depot" => Detail {
            name: "Daylit timber rack",
            ends: [p(10.90, -5.88), p(10.90, 0.46)],
            heights: [-0.26, 5.05],
            build: timber_rack,
        },
        _ => return None,
    })
}

fn dispatch(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let door = opening(m, "Dispatch link")?;
    let glass = material(m, "Clear shop glass")?;
    let frame = material(m, "Indigo steel")?;
    let ochre = material(m, "Signal ochre")?;
    let birch = material(m, "Oiled birch")?;
    let finish = a.material("Blue-grey walkway resin", 1480., [142, 164, 165]);
    let hatch = a.opening_type(
        "Dispatch / sliding sash",
        OpeningKind::Window,
        [2.60, 1.26, 1.02],
        WindowOperation::Sliding,
        glass,
        frame,
    );
    a.opening(
        "Dispatch / transfer window",
        door.parameters.host,
        4.12,
        hatch,
        OpeningState::SlidingFraction(1.),
    );
    a.layer(
        "Dispatch / walking strip",
        level,
        rectangle(5.12, 0.78, 7.00, 10.25),
        vec![],
        finish,
        (0.003, 0.003),
    );
    let mut f = Fittings {
        a,
        level,
        bay: "Dispatch",
    };
    f.members(
        "transfer ledge",
        birch,
        [0.38, 2.77, 0.055],
        &[[5.31, 5.42, 0.965]],
    );
    f.members(
        "office ledge",
        birch,
        [0.34, 2.77, 0.055],
        &[[4.71, 5.42, 0.965]],
    );
    for (side, x) in [("floor", 5.27), ("office", 4.74)] {
        f.members(
            &format!("{side} shelf bracket"),
            frame,
            [0.28, 0.055, 0.095],
            &[[x, 4.28, 0.870], [x, 5.42, 0.870], [x, 6.56, 0.870]],
        );
    }
    for (name, size, z) in [
        ("base plate", [0.18, 0.18, 0.035], 0.),
        ("rail post", [0.10, 0.10, 0.98], 0.035),
    ] {
        let at: Vec<_> = (0..5)
            .map(|i| [7.09, 1.16 + 2.18 * f64::from(i), z])
            .collect();
        f.members(name, frame, size, &at);
    }
    f.members(
        "top rail",
        ochre,
        [0.18, 8.93, 0.085],
        &[[7.09, 5.52, 1.015]],
    );
    f.members(
        "mid rail",
        ochre,
        [0.07, 8.90, 0.07],
        &[[7.175, 5.52, 0.51]],
    );
    Ok(())
}

fn airlock(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let shell = material(m, "Pearl insulated panel")?;
    let steel = material(m, "Pine green steel")?;
    let orange = material(m, "Persimmon enamel")?;
    let glass = material(m, "Clear shop glass")?;
    let outer = opening(m, "Inbound produce")?;
    let OpeningDefinition::Typed { type_id } = outer.parameters.definition else {
        return Err(Error::Invalid(
            "Receiving doors need a shared insulated door type".into(),
        ));
    };
    let mut shut = outer.parameters.clone();
    shut.open_state = OpeningState::DoorPairAngles {
        active_degrees: 0.,
        inactive_degrees: 0.,
    };
    a.commands.push(Command::UpdateOpening {
        id: outer.id(),
        parameters: shut,
    });
    let office = opening(m, "Office to marshalling")?;
    let west = office.parameters.host;
    let mut office_door = office.parameters.clone();
    office_door.offset = 4.65;
    a.commands.push(Command::UpdateOpening {
        id: office.id(),
        parameters: office_door,
    });
    let east = a.wall(
        "Airlock / east return",
        level,
        straight(p(13.8, 0.), p(13.8, 3.95)),
        4.85,
        shell,
    );
    let back = a.wall(
        "Airlock / inner wall",
        level,
        straight(p(7., 3.95), p(13.8, 3.95)),
        4.85,
        shell,
    );
    a.opening(
        "Airlock / inner cargo doors",
        back,
        2.80,
        type_id,
        OpeningState::Default,
    );
    let light = a.opening_type(
        "Airlock / sealed observation light",
        OpeningKind::Window,
        [1.65, 1.04, 1.30],
        WindowOperation::Fixed,
        glass,
        steel,
    );
    for (side, host) in [("west", west), ("east", east)] {
        a.opening(
            &format!("Airlock / {side} light"),
            host,
            1.15,
            light,
            OpeningState::Default,
        );
    }
    let mut f = Fittings {
        a,
        level,
        bay: "Airlock",
    };
    for (side, x, pad_x) in [("west", 7.25, 7.155), ("east", 13.55, 13.645)] {
        f.members(
            &format!("{side} rubbing rail"),
            orange,
            [0.12, 3.37, 0.18],
            &[[x, 1.98, 0.29]],
        );
        let pads: Vec<_> = [0.60, 1.98, 3.36]
            .into_iter()
            .map(|y| [pad_x, y, 0.31])
            .collect();
        f.members(
            &format!("{side} rail mount"),
            steel,
            [0.07, 0.13, 0.13],
            &pads,
        );
    }
    let existing = m
        .rooms
        .values()
        .find(|r| r.parameters.name == "Marshalling")
        .ok_or_else(|| Error::Invalid("Missing marshalling room".into()))?;
    let mut paths: Vec<_> = m
        .walls
        .values()
        .filter(|w| w.parameters.level == level)
        .map(|w| (w.id(), w.parameters.path.clone()))
        .collect();
    paths.extend(
        m.room_separation_lines
            .values()
            .filter(|s| s.parameters.level == level)
            .map(|s| (s.id(), straight(s.parameters.start, s.parameters.end))),
    );
    paths.extend(a.commands.iter().filter_map(|c| match c {
        Command::AddWall(w) => Some((w.id(), w.parameters.path.clone())),
        _ => None,
    }));
    let faces = os_geometry::rooms::derive_path_faces(&paths)
        .map_err(|e| Error::Invalid(format!("Receiving rooms: {e:?}")))?;
    let resolve = |seed| {
        faces
            .assign_seed(seed)
            .map(|f| f.key.host_signature())
            .map_err(|e| Error::Invalid(format!("Receiving room seed: {e:?}")))
    };
    let mut hall = existing.parameters.clone();
    hall.boundary_signature = resolve(hall.seed)?;
    let mut lock = hall.clone();
    lock.name = "Receiving airlock".into();
    lock.number = "07".into();
    lock.seed = p(11.40, 2.05);
    lock.boundary_signature = resolve(lock.seed)?;
    a.commands.push(Command::UpdateRoom {
        id: existing.id(),
        parameters: hall,
    });
    a.commands
        .push(Command::AddRoom(Room::new("core.room", lock)));
    Ok(())
}

fn timber_rack(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let steel = material(m, "Blackened steel")?;
    let red = material(m, "Oxide red seam roof")?;
    let glass = material(m, "Clear shop glass")?;
    let arm = joinery_type(
        a,
        "Picking rack / cantilever arm",
        [0.16, 1.50, 0.10],
        steel,
    );
    let mut counts = [0, 0, 0];
    // Retain the identities of the original porch boards, end grain and stickers.
    for c in m
        .casework
        .values()
        .filter(|c| c.parameters.name.starts_with("Timber packs /") && c.parameters.center.y < 0.)
    {
        let mut q = c.parameters.clone();
        let (kind, above) = if q.name.starts_with("Timber packs / cross sticker") {
            (0, 0.)
        } else if q.name.starts_with("Timber packs / sawn length") {
            (1, 0.10)
        } else if q.name.starts_with("Timber packs / end grain") {
            (2, 0.10)
        } else {
            continue;
        };
        let tier = ((q.base_offset - above) / 0.315).round();
        q.base_offset = 0.47 + tier * 0.63 + above;
        if kind == 0 {
            q.type_id = arm;
            q.center.y = -1.20;
        } else {
            q.center.y += 1.26;
        }
        counts[kind] += 1;
        a.commands.push(Command::UpdateCasework {
            id: c.id(),
            parameters: q,
        });
    }
    ensure(
        counts == [12, 20, 20],
        "Expected the four original porch tiers",
    )?;
    let mut f = Fittings {
        a,
        level,
        bay: "Picking rack",
    };
    let stations = [7.95, 10.90, 13.85];
    for (name, dims, y, z) in [
        ("foot", [0.40, 1.62, 0.07], -1.17, -0.025),
        ("upright", [0.14, 0.18, 2.77], -0.49, 0.045),
    ] {
        f.members(name, steel, dims, &stations.map(|x| [x, y, z]));
    }
    for (i, z) in [0.47, 1.10, 1.73, 2.36].into_iter().enumerate() {
        f.members(
            &format!("tier {} stop", i + 1),
            red,
            [0.16, 0.050, 0.13],
            &stations.map(|x| [x, -1.925, z + 0.10]),
        );
        for (j, x) in stations.into_iter().enumerate() {
            let brace = RoofPlane {
                level,
                origin: p(x, -0.57),
                elevation: z - 0.36,
                gradient: p(0., -0.60),
            };
            brace.panel(
                f.a,
                &format!("Picking rack / knee {}-{}", i + 1, j + 1),
                steel,
                [x - 0.052, -1.17, x + 0.052, -0.57],
                vec![],
                (0., 0.048),
            );
        }
    }
    let host = m
        .roofs
        .values()
        .find(|r| r.parameters.name == "Long-stock porch")
        .ok_or_else(|| Error::Invalid("Missing sorting porch roof".into()))?;
    let mut roof = host.parameters.clone();
    let hole = rectangle(6.45, -3.25, 15.35, -1.45);
    roof.holes.push(hole);
    let plane = RoofPlane {
        level,
        origin: roof.slope_start,
        elevation: roof.top_offset,
        gradient: p(0., roof.rise_per_run),
    };
    f.a.commands.push(Command::UpdateRoof {
        id: host.id(),
        parameters: roof,
    });
    let mut panes = Vec::new();
    for i in 0..4 {
        let x = 6.45 + 2.225 * f64::from(i);
        let pane = rectangle(x + 0.038, -3.21, x + 2.225 - 0.038, -1.49);
        plane.polygon(
            f.a,
            &format!("Picking rack / roof glass {}", i + 1),
            glass,
            pane.clone(),
            vec![],
            (0.020, 0.032),
        );
        panes.push(pane);
    }
    plane.panel(
        f.a,
        "Picking rack / rooflight frame",
        steel,
        [6.41, -3.29, 15.39, -1.41],
        panes,
        (0.055, 0.055),
    );
    Ok(())
}
