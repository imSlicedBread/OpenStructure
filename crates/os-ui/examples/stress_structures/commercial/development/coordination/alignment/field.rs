use super::*;

pub(crate) fn school_alignment(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let larch = material(m, "Larch")?;
    let steel = material(m, "Oxide red steel")?;
    let zinc = material(m, "Blue grey zinc")?;
    let stone = material(m, "Honed aggregate")?;
    let entry_stone = a.material("Brushed threshold concrete", 2350., [169, 166, 147]);
    thresholds(
        a,
        m,
        "Court paving",
        &["Court doors", "Studio door"],
        0.60,
        entry_stone,
    )?;

    // Join the east door to the court at both existing floor datums.
    let door = opening(m, "Classroom east door")?;
    let host = &m.walls[&door.parameters.host].parameters;
    let inner_x = host.path.start().x + host.thickness / 2.;
    let start = host.path.point(door.parameters.offset).y - 0.35;
    let end = host
        .path
        .point(door.parameters.offset + m.resolve_opening(&door.parameters)?.width)
        .y
        + 0.46;
    let outer_x = inner_x + 1.65;
    plate(
        a,
        level,
        "East return / doorway landing",
        [inner_x, start, outer_x, end],
        0.,
        0.20,
        stone,
    );
    plate(
        a,
        level,
        "East return / court connection",
        [inner_x, 3.65, outer_x, start - 1.20],
        -0.015,
        0.20,
        stone,
    );
    RoofPlane {
        level,
        origin: p(inner_x, start),
        elevation: 0.,
        gradient: p(0., 0.015 / 1.2),
    }
    .panel(
        a,
        "East return / rising walk",
        stone,
        [inner_x, start - 1.20, outer_x, start],
        vec![],
        (0., 0.20),
    );

    // Set the clear opening (top of the frame sill) to the counter and receiving shelf.
    let hatch = opening(m, "Field sample hatch")?;
    let q = m.resolve_opening(&hatch.parameters)?;
    let wall = &m.walls[&hatch.parameters.host].parameters;
    let counter = m
        .casework
        .values()
        .find(|v| v.parameters.name == "Field station / sample counter")
        .ok_or_else(|| Error::Invalid("Missing sample counter".into()))?;
    let worktop = counter.parameters.base_offset
        + m.casework_types[&counter.parameters.type_id]
            .parameters
            .height;
    let rough_sill = worktop - q.family.frame_width;
    let mut parameters = hatch.parameters.clone();
    parameters.sill_override = Some(rough_sill);
    parameters.height_override = Some(q.sill + q.height - rough_sill);
    parameters.open_state = OpeningState::SlidingFraction(1.);
    a.commands.push(Command::UpdateOpening {
        id: hatch.id(),
        parameters,
    });
    let mid = wall.path.point(hatch.parameters.offset + q.width / 2.);
    let half = q.width / 2. - q.family.frame_width;
    let face = wall.thickness / 2.;
    let frame = q.family.frame_depth / 2.;
    for (name, near, far, mat) in [
        ("court sill", mid.y - face, mid.y - frame, steel),
        ("receiving shelf", mid.y + frame, mid.y + face + 0.43, larch),
    ] {
        plate(
            a,
            level,
            &format!("Field hatch / {name}"),
            [mid.x - half, near, mid.x + half, far],
            worktop,
            0.045,
            mat,
        );
    }
    let mut f = Fittings {
        a,
        level,
        bay: "Field hatch",
    };
    let xs = [mid.x - half + 0.20, mid.x + half - 0.20];
    f.members(
        "shelf wall plate",
        steel,
        [0.08, 0.03, 0.19],
        &xs.map(|x| [x, mid.y + face + 0.015, worktop - 0.045 - 0.035 - 0.19]),
    );
    f.members(
        "shelf bracket",
        steel,
        [0.08, 0.40, 0.035],
        &xs.map(|x| [x, mid.y + face + 0.20, worktop - 0.045 - 0.035]),
    );

    // The roof edges used to stop at the outside of the gutter lips. Carry the drip past each lip.
    for (name, y, sign) in [("south", 2.59_f64, -1.), ("north", 2.81_f64, 1.)] {
        let plane = RoofPlane {
            level,
            origin: p(5.30, y),
            elevation: 3.12,
            gradient: p(-0.018, sign * 0.18),
        };
        let tip = y - sign * 0.060;
        let back = y + sign * 0.09;
        plane.panel(
            a,
            &format!("Valley edge / {name} apron"),
            zinc,
            [5.30, tip.min(back), 12.48, tip.max(back)],
            vec![],
            (0.004, 0.004),
        );
        let fold = tip + sign * 0.004;
        plane.panel(
            a,
            &format!("Valley edge / {name} drip hem"),
            zinc,
            [5.315, tip.min(fold), 12.48, tip.max(fold)],
            vec![],
            (0., 0.020),
        );
    }
    Ok(())
}
