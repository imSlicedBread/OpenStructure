use super::*;
use std::collections::BTreeMap;

struct Member {
    label: &'static str,
    size: [f64; 3],
    center: Point2,
    base: f64,
}

fn run(members: &mut Vec<Member>, from: Point2, to: Point2) {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let len = dx.hypot(dy);
    let bays = (len / 1.36).ceil() as usize;
    let span = len / bays as f64;
    let at = |s: f64| p(from.x + dx * s / len, from.y + dy * s / len);
    for i in 0..=bays {
        let center = at(i as f64 * span);
        if !members.iter().any(|v| {
            v.label == "stanchion" && (v.center.x - center.x).hypot(v.center.y - center.y) < 1e-7
        }) {
            members.push(Member {
                label: "stanchion",
                size: [0.055, 0.055, 1.082],
                center,
                base: 0.,
            });
        }
    }
    for i in 0..bays {
        let start = i as f64 * span;
        let clear = span - 0.055;
        let center = at(start + span / 2.);
        let size = if dx.abs() > dy.abs() {
            [clear, 0.045, 0.052]
        } else {
            [0.045, clear, 0.052]
        };
        for (label, base) in [("bottom rail", 0.12), ("top rail", 1.03)] {
            members.push(Member {
                label,
                size,
                center,
                base,
            });
        }
        let count = ((clear - 0.096) / (0.022 + 0.096)).ceil() as usize;
        let gap = (clear - count as f64 * 0.022) / (count + 1) as f64;
        for j in 0..count {
            let s = start + 0.0275 + gap + 0.011 + j as f64 * (gap + 0.022);
            members.push(Member {
                label: "picket",
                size: [0.022, 0.022, 0.858],
                center: at(s),
                base: 0.172,
            });
        }
    }
}

// Keep nearby existing members editable under the same IDs. At a shared corner
// only the surviving stanchion is retained; each rail terminates at its face.
fn fit(a: &mut Assembly, m: &Model, level: Id, steel: Id, bay: &str, members: Vec<Member>) {
    let prefix = format!("{bay} / ");
    let mut old: Vec<_> = m
        .casework
        .values()
        .filter(|v| v.parameters.name.starts_with(&prefix))
        .collect();
    let mut types = BTreeMap::new();
    for v in members {
        let name = format!("{prefix}{}", v.label);
        let key = (v.label, v.size.map(|d| (d * 1e7).round() as i64));
        let ty = *types.entry(key).or_insert_with(|| {
            m.casework_types
                .values()
                .find(|t| {
                    let q = &t.parameters;
                    q.name == name
                        && [q.width, q.depth, q.height]
                            .iter()
                            .zip(v.size)
                            .all(|(x, y)| (x - y).abs() < 1e-8)
                })
                .map(CaseworkType::id)
                .unwrap_or_else(|| joinery_type(a, &name, v.size, steel))
        });
        let distance = |c: &Casework| {
            (c.parameters.center.x - v.center.x).hypot(c.parameters.center.y - v.center.y)
        };
        let found = old
            .iter()
            .enumerate()
            .filter(|(_, c)| c.parameters.name.starts_with(&name))
            .min_by(|(_, u), (_, w)| distance(u).total_cmp(&distance(w)))
            .filter(|(_, c)| {
                distance(c)
                    < if v.label.ends_with("rail") {
                        1.36
                    } else {
                        0.11
                    }
            })
            .map(|(i, _)| i);
        if let Some(i) = found {
            let c = old.swap_remove(i);
            let mut parameters = c.parameters.clone();
            parameters.type_id = ty;
            parameters.center = v.center;
            parameters.base_offset = v.base;
            a.commands.push(Command::UpdateCasework {
                id: c.id(),
                parameters,
            });
        } else {
            joinery(a, &name, level, ty, v.center, v.base, 0.);
        }
    }
    a.commands
        .extend(old.into_iter().map(|c| Command::RemoveCasework(c.id())));
}

pub(super) fn refit(a: &mut Assembly, m: &Model, level: Id, steel: Id) {
    let mut walk = Vec::new();
    for (from, to) in [
        (p(0., -1.85), p(7.44, -1.85)),
        (p(9.02, -1.85), p(14.40, -1.85)),
        (p(0., -1.85), p(0., -0.16)),
        (p(14.40, -1.85), p(14.40, -0.16)),
        (p(7.51, -3.71), p(9.02, -3.71)),
        (p(9.02, -3.71), p(9.02, -1.85)),
        (p(7.44, -2.34), p(7.44, -1.85)),
    ] {
        run(&mut walk, from, to);
    }
    fit(a, m, level, steel, "Walk guard", walk);
    // Continue the flight handrail over its last post to the face of the taller landing post.
    Fittings {
        a,
        level,
        bay: "Walk guard",
    }
    .members(
        "flight transition",
        steel,
        [0.0825, 0.040, 0.055],
        &[[7.44125, -3.71, 0.945]],
    );
    let mut loggias = Vec::new();
    for x in [0., 10.80] {
        for (from, to) in [
            (p(x + 0.07, 10.55), p(x + 3.53, 10.55)),
            (p(x + 0.07, 8.55), p(x + 0.07, 10.55)),
            (p(x + 3.53, 8.55), p(x + 3.53, 10.55)),
        ] {
            run(&mut loggias, from, to);
        }
    }
    fit(a, m, level, steel, "Loggia guard", loggias);
}
