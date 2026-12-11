use super::*;

const BED: f64 = -0.270;
const CREST: f64 = BED + 0.160;
const GRATE: f64 = -0.015;

pub(crate) fn classroom_water(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let stone = material(m, "Honed aggregate")?;
    let gravel = material(m, "Washed river gravel")?;
    let bronze = a.material("Patinated grate bronze", 8700., [136, 111, 76]);
    let sill = a.material("Dressed spill stone", 2550., [165, 171, 151]);
    bed_gauge(a, m)?;

    // Join the existing bed excavation to the east edge. Walkers cross the same level on a grate.
    let paving = floor(m, "Court paving")?;
    let mut q = paving.parameters.clone();
    let bed_index = q
        .holes
        .iter()
        .position(|r| r.contains(&p(13.65, 0.30)))
        .ok_or_else(|| Error::Invalid("Missing rain garden in the court".into()))?;
    let ring = q.holes.remove(bed_index);
    let turn = ring.iter().position(|v| *v == p(13.65, 0.30)).unwrap();
    let insert = q
        .boundary
        .windows(2)
        .position(|edge| edge[0].x == 14.12 && edge[1].x == 14.12)
        .ok_or_else(|| Error::Invalid("Missing east court edge".into()))?
        + 1;
    let mut notch = vec![p(14.12, 0.97), p(13.65, 0.97)];
    notch.extend((0..ring.len()).map(|i| ring[(turn + ring.len() - i) % ring.len()]));
    notch.extend([p(13.65, 1.21), p(14.12, 1.21)]);
    // Below the paving, continue its exposed edge below planting level. Leave the
    // break at the spillway open and keep the full section of the original inlet.
    let mut retaining_edge = notch[1..notch.len() - 1].to_vec();
    retaining_edge.extend([
        p(13.75, 1.21),
        p(13.75, 1.85),
        p(13.25, 1.85),
        p(13.25, 3.28),
        p(12.45, 3.28),
        p(12.45, 1.85),
        p(9.35, 1.85),
        p(9.35, 0.20),
        p(13.75, 0.20),
        p(13.75, 0.97),
    ]);
    let underside = q.top_offset - q.thickness;
    a.layer(
        "Bed overflow / retaining edge",
        level,
        retaining_edge,
        vec![],
        stone,
        (underside, underside - (BED - 0.18)),
    );
    q.boundary.splice(insert..insert, notch);
    a.commands.push(Command::UpdateFloor {
        id: paving.id(),
        parameters: q,
    });

    let spill = RoofPlane {
        level,
        origin: p(13.65, 1.09),
        elevation: CREST,
        gradient: p(-0.025, 0.),
    };
    spill.panel(
        a,
        "Bed overflow / spillway",
        sill,
        [13.65, 1., 14.60, 1.18],
        vec![],
        (0., 0.16),
    );
    for (side, lo, hi) in [("south", 0.97, 1.00), ("north", 1.18, 1.21)] {
        plate(
            a,
            level,
            &format!("Bed overflow / {side} grate seat"),
            [13.65, lo, 14.12, hi],
            GRATE - 0.02,
            0.235,
            stone,
        );
        spill.panel(
            a,
            &format!("Bed overflow / {side} outlet cheek"),
            sill,
            [14.12, lo, 14.60, hi],
            vec![],
            (0.045, 0.205),
        );
    }
    let bars = (0..10)
        .map(|i| [13.65 + 0.019 + 0.048 * f64::from(i), 1.09, GRATE - 0.020])
        .collect::<Vec<_>>();
    let mut grate = Fittings {
        a,
        level,
        bay: "Bed overflow",
    };
    grate.members("lift-out grate bar", bronze, [0.038, 0.24, 0.020], &bars);
    grate.members(
        "grate tie",
        bronze,
        [0.45, 0.012, 0.012],
        &[
            [13.885, 1.025, GRATE - 0.032],
            [13.885, 1.155, GRATE - 0.032],
        ],
    );
    plate(
        a,
        level,
        "Bed overflow / gravel splash strip",
        [14.60, 0.86, 15.15, 1.32],
        -0.19,
        0.14,
        gravel,
    );
    studio_abutment(a, m, level)
}

fn bed_gauge(a: &mut Assembly, m: &Model) -> Result<()> {
    let foot = floor(m, "Field station / gauge footing")?;
    let mut footing = foot.parameters.clone();
    let inlet = roof(m, "Rain garden / stone inlet")?;
    let mut q = inlet.parameters.clone();
    let i = q
        .holes
        .iter()
        .position(|hole| hole == &footing.boundary)
        .ok_or_else(|| Error::Invalid("Missing gauge footing pocket".into()))?;
    q.holes.remove(i);
    a.commands.push(Command::UpdateRoof {
        id: inlet.id(),
        parameters: q,
    });
    let (gx, gy) = (13.31, 1.43);
    footing.boundary = rectangle(gx - 0.10, gy - 0.05, gx + 0.10, gy + 0.05);
    footing.top_offset = BED;
    floor_voids(
        a,
        m,
        "Rain garden / planting mix",
        vec![footing.boundary.clone()],
    )?;
    a.commands.push(Command::UpdateFloor {
        id: foot.id(),
        parameters: footing,
    });
    let staff = "Field station / staff gauge";
    resize(a, m, staff, [0.16, 0.06, 0.325])?;
    for item in m.casework.values() {
        let name = &item.parameters.name;
        if name == staff {
            position(a, item, p(gx, gy), BED);
        } else if let Some(index) = name.strip_prefix("Field station / gauge mark ") {
            let n = index
                .parse::<u32>()
                .map_err(|_| Error::Invalid(name.clone()))?
                - 1;
            let width = if n % 5 == 0 { 0.13 } else { 0.075 };
            resize(a, m, name, [width, 0.010, 0.004])?;
            position(a, item, p(gx, gy - 0.035), BED + f64::from(n) * 0.020);
        }
    }
    Ok(())
}

fn studio_abutment(a: &mut Assembly, m: &Model, level: Id) -> Result<()> {
    let zinc = material(m, "Blue grey zinc")?;
    let deck = roof(m, "Low studio roof")?;
    let mut q = deck.parameters.clone();
    let link = m
        .walls
        .values()
        .find(|v| v.parameters.name == "Studio link")
        .ok_or_else(|| Error::Invalid("Missing studio link".into()))?;
    let face = link.parameters.start().y - link.parameters.thickness / 2.;
    for pt in &mut q.boundary {
        pt.y = pt.y.min(face);
    }
    let top = q.top_offset;
    a.commands.push(Command::UpdateRoof {
        id: deck.id(),
        parameters: q,
    });
    let op = m
        .openings
        .values()
        .find(|o| o.parameters.name == "Clerestory above studio")
        .ok_or_else(|| Error::Invalid("Missing studio clerestory".into()))?;
    let mut q = op.parameters.clone();
    q.sill_override = Some(top + 0.20);
    q.height_override = Some(0.41);
    a.commands.push(Command::UpdateOpening {
        id: op.id(),
        parameters: q,
    });
    plate(
        a,
        level,
        "Studio abutment / zinc upstand",
        [0., face - 0.005, 4.99, face],
        top + 0.15,
        0.15,
        zinc,
    );
    plate(
        a,
        level,
        "Studio abutment / zinc apron",
        [0., face - 0.145, 4.99, face - 0.005],
        top + 0.004,
        0.004,
        zinc,
    );
    Ok(())
}
