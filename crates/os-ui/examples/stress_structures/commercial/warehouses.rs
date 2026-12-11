use super::*;

fn freight_type(b: &mut Premises, name: &str, panel: Id, w: f64, h: f64) -> Id {
    let ty = OpeningType::new(
        "core.opening_type",
        OpeningTypeParams {
            name: name.into(),
            kind: OpeningKind::Door,
            width: w,
            height: h,
            sill: 0.,
            window_operation: WindowOperation::Fixed,
            pane_position: WindowPanePosition::Center,
            family: OpeningFamily {
                door_leaves: DoorLeaves::Paired {
                    active_fraction: 0.5,
                },
                frame_width: 0.09,
                frame_material: Some(b.steel),
                panel_material: Some(panel),
                ..Default::default()
            },
        },
    );
    let id = ty.id();
    b.a.commands.push(Command::AddOpeningType(ty));
    id
}

// The four roof faces share their eaves and ridge. A glazed north pitch has real pane openings.
fn hip(
    b: &mut Premises,
    name: &str,
    bounds: [f64; 4],
    eave: f64,
    rise: f64,
    mat: Id,
    northlight: bool,
) {
    let [x0, y0, x1, y1] = bounds;
    let hx = if northlight { 0.48 } else { 2.4 };
    let ry = if northlight {
        y1 - 0.54
    } else {
        (y0 + y1) / 2.
    };
    let r = [p(x0 + hx, ry), p(x1 - hx, ry)];
    let e = rectangle(x0, y0, x1, y1);
    for (side, origin, gradient, polygon) in [
        (
            "south",
            e[0],
            p(0., rise / (ry - y0)),
            vec![e[0], e[1], r[1], r[0]],
        ),
        ("east", e[1], p(-rise / hx, 0.), vec![e[1], e[2], r[1]]),
        ("west", e[0], p(rise / hx, 0.), vec![e[3], e[0], r[0]]),
        (
            "north",
            e[3],
            p(0., -rise / (y1 - ry)),
            vec![e[2], e[3], r[0], r[1]],
        ),
    ] {
        let plane = RoofPlane {
            level: b.level,
            origin,
            elevation: eave,
            gradient,
        };
        let mut holes = Vec::new();
        if northlight && side == "north" {
            let bay = (r[1].x - r[0].x) / 5.;
            for i in 0..5 {
                let left = r[0].x + f64::from(i) * bay + 0.055;
                let pane = rectangle(left, ry + 0.045, left + bay - 0.11, y1 - 0.045);
                plane.polygon(
                    b.a,
                    &format!("{name} / pane {}", i + 1),
                    b.glass,
                    pane.clone(),
                    vec![],
                    (-0.03, 0.04),
                );
                holes.push(pane);
            }
        }
        plane.polygon(
            b.a,
            &format!("{name} / {side}"),
            mat,
            polygon,
            holes,
            (0., 0.15),
        );
    }
}

fn table(b: &mut Premises, bay: &'static str, x: f64, y: f64, w: f64, d: f64) {
    b.parts(bay, "worktop", b.timber, [w, d, 0.07], &[[x, y, 0.83]]);
    b.parts(
        bay,
        "end panel",
        b.steel,
        [0.07, d - 0.15, 0.83],
        &[[x - w / 2. + 0.14, y, 0.], [x + w / 2. - 0.14, y, 0.]],
    );
}

pub(crate) fn quayline(a: &mut Assembly, level: Id) -> Result<()> {
    let mut b = Premises::new(
        a,
        level,
        ("Harbour blue sheet", 7800., [65, 92, 105]),
        ("Oiled birch", [194, 161, 109]),
        ("Indigo steel", [52, 68, 80]),
    );
    let ochre = b.a.material("Signal ochre", 5200., [219, 156, 47]);
    let zinc = b.a.material("Seamed aluminium", 2700., [166, 176, 174]);
    let panel =
        b.a.material("Silver freight panels", 2700., [178, 192, 193]);
    let dock = freight_type(&mut b, "Paired freight doors", panel, 3.8, 4.4);
    b.slab(
        "Transfer slab",
        [-0.12, -0.12, 30.12, 16.12],
        0.,
        0.30,
        b.stone,
    );
    for (name, y0, y1) in [
        ("Receiving apron", -6., -0.12),
        ("Dispatch apron", 16.12, 21.),
    ] {
        b.slab(name, [-0.35, y0, 30.35, y1], -0.025, 0.22, b.stone);
    }
    b.wall(
        "Receiving face",
        [0., 0.],
        [30., 0.],
        5.65,
        b.shell,
        &[
            ("Staff entrance", 0.72, b.staff),
            ("Dispatch light", 2.39, b.sash),
            ("Receive A", 8., dock),
            ("Receive B", 16., dock),
            ("Receive C", 24., dock),
        ],
    );
    b.wall(
        "Shipping face",
        [0., 16.],
        [30., 16.],
        5.65,
        b.shell,
        &[
            ("Ship A", 8., dock),
            ("Ship B", 16., dock),
            ("Ship C", 24., dock),
        ],
    );
    b.wall(
        "Office flank",
        [0., 0.],
        [0., 16.],
        5.65,
        b.shell,
        &[
            ("Clerk window", 2.15, b.display),
            ("Crew light", 9.5, b.sash),
        ],
    );
    b.wall(
        "East flank",
        [30., 0.],
        [30., 16.],
        5.65,
        b.shell,
        &[("Side exit", 8., b.staff)],
    );
    b.wall(
        "Office spine",
        [5., 0.],
        [5., 16.],
        4.,
        b.lining,
        &[("Dispatch link", 2., b.staff), ("Crew link", 8.9, b.staff)],
    );
    b.wall(
        "Crew partition",
        [0., 8.],
        [5., 8.],
        4.,
        b.lining,
        &[("Crew door", 1.8, b.staff)],
    );
    b.wall(
        "Washroom partition",
        [0., 12.6],
        [5., 12.6],
        4.,
        b.lining,
        &[("Washroom door", 2.65, b.staff)],
    );
    b.washroom(1., 14.95);
    let holes = [6.35, 18.35].map(|x| rectangle(x, 7.10, x + 9.3, 9.45));
    b.lid(
        "Transfer roof",
        rectangle(-0.19, -0.19, 30.19, 16.19),
        holes.to_vec(),
        5.83,
        0.18,
        zinc,
    );
    for (i, x) in [6.35, 18.35].into_iter().enumerate() {
        hip(
            &mut b,
            &format!("Transfer northlight {}", i + 1),
            [x - 0.14, 6.96, x + 9.44, 9.59],
            5.98,
            1.44,
            zinc,
            true,
        );
    }
    for (name, y0, y1, ycol) in [
        ("Receiving canopy", -3.8, -0.1, -3.42),
        ("Shipping canopy", 16.1, 19.2, 18.85),
    ] {
        b.lid(
            name,
            rectangle(6.4, y0, 29.2, y1),
            vec![],
            4.96,
            0.15,
            ochre,
        );
        for (i, x) in [6.85, 14., 22., 28.85].into_iter().enumerate() {
            rectangular_post(
                b.a,
                level,
                format!("{name} post {}", i + 1),
                p(x, ycol),
                [0.16, 0.16, 4.835],
                -0.025,
                b.steel,
            );
        }
    }
    let mut stripes = Vec::new();
    for x in [7.68, 12.12, 15.68, 20.12, 23.68, 28.12] {
        for y in [2., 5., 8., 11., 14.] {
            stripes.push([x, y, 0.002]);
        }
    }
    b.parts(
        "Cross-dock",
        "lane marking",
        ochre,
        [0.08, 1.9, 0.007],
        &stripes,
    );
    for x in [14., 22.] {
        for y in [3.25, 7.95, 12.65] {
            let mark = format!("Transfer pallet {x}-{y}");
            b.slab(
                &mark,
                [x - 0.66, y - 0.54, x + 0.66, y + 0.54],
                0.14,
                0.14,
                b.timber,
            );
            b.slab(
                &format!("{mark} / crate"),
                [x - 0.59, y - 0.48, x + 0.59, y + 0.48],
                1.10,
                0.96,
                panel,
            );
        }
    }
    table(&mut b, "Dispatch counter", 2.5, 3.1, 2.35, 0.85);
    b.parts(
        "Crew room",
        "bench",
        b.timber,
        [2.65, 0.52, 0.46],
        &[[2.5, 11.82, 0.]],
    );
    b.a.rooms(
        level,
        &[
            ("01", "Transfer floor", 17.8, 6.),
            ("02", "Dispatch office", 2.5, 4.8),
            ("03", "Crew room", 2.4, 10.2),
            ("04", "Washroom", 2.4, 14.2),
        ],
    )
}

pub(crate) fn pomona(a: &mut Assembly, level: Id) -> Result<()> {
    let mut b = Premises::new(
        a,
        level,
        ("Pearl insulated panel", 110., [204, 215, 202]),
        ("Produce crate pine", [182, 147, 98]),
        ("Pine green steel", [63, 94, 80]),
    );
    let sage = b.a.material("Sage roof sheet", 7700., [124, 151, 137]);
    let orange = b.a.material("Persimmon enamel", 4700., [197, 102, 60]);
    let dark = b.a.material("Fan grille graphite", 7700., [67, 77, 77]);
    let panel = b.shell;
    let dock = freight_type(&mut b, "Insulated paired cargo door", panel, 3.2, 3.65);
    b.slab(
        "Cold store slab",
        [-0.12, -0.12, 22.12, 19.12],
        0.,
        0.30,
        b.stone,
    );
    b.slab(
        "Produce court",
        [-0.33, -4.55, 22.33, -0.12],
        -0.025,
        0.20,
        b.stone,
    );
    b.wall(
        "Loading wall",
        [0., 0.],
        [22., 0.],
        4.85,
        b.shell,
        &[
            ("Packing office entry", 1., b.entry),
            ("Office light", 3.45, b.display),
            ("Inbound produce", 9.8, dock),
            ("Outbound produce", 16.8, dock),
        ],
    );
    b.wall(
        "West wall",
        [0., 0.],
        [0., 19.],
        4.85,
        b.shell,
        &[
            ("Grading light", 8.9, b.display),
            ("Grading yard door", 15.6, b.staff),
        ],
    );
    b.wall("North wall", [0., 19.], [22., 19.], 4.85, b.shell, &[]);
    b.wall(
        "East wall",
        [22., 0.],
        [22., 19.],
        4.85,
        b.shell,
        &[("Packing court exit", 2.75, b.staff)],
    );
    b.wall(
        "Handling spine",
        [7., 0.],
        [7., 19.],
        4.85,
        b.shell,
        &[
            ("Office to marshalling", 1.8, b.staff),
            ("Grading to chill A", 10.5, dock),
        ],
    );
    b.wall(
        "Office back",
        [0., 7.],
        [7., 7.],
        4.85,
        b.lining,
        &[("Grading room door", 4.8, b.staff)],
    );
    b.wall(
        "Chamber front",
        [7., 6.5],
        [22., 6.5],
        4.85,
        b.shell,
        &[
            ("Chill A cargo door", 2.8, dock),
            ("Chill B cargo door", 9.8, dock),
        ],
    );
    b.wall(
        "Chill divider",
        [14.5, 6.5],
        [14.5, 19.],
        4.85,
        b.shell,
        &[],
    );
    b.wall(
        "WC return",
        [2.8, 3.8],
        [2.8, 7.],
        3.15,
        b.lining,
        &[("Staff WC door", 0.8, b.staff)],
    );
    b.wall("WC face", [0., 3.8], [2.8, 3.8], 3.15, b.lining, &[]);
    b.washroom(0.69, 5.96);
    b.lid(
        "Cold store roof",
        rectangle(-0.17, -0.17, 22.17, 19.17),
        vec![],
        5.06,
        0.21,
        sage,
    );
    for (i, x) in [9.8, 16.8].into_iter().enumerate() {
        let label = format!("Loading hood {}", i + 1);
        b.lid(
            &label,
            rectangle(x - 0.28, -2.15, x + 3.48, -0.09),
            vec![],
            4.12,
            0.18,
            orange,
        );
        for (j, sx) in [x - 0.21, x + 3.41].into_iter().enumerate() {
            b.post(
                format!("{label} cheek {}", j + 1),
                [sx, -0.38],
                [0.24, 0.56, 3.94],
                orange,
            );
        }
    }
    let joints: Vec<_> = (1..19).map(|i| [22.125, f64::from(i), 0.17]).collect();
    b.parts(
        "Cold envelope",
        "panel joint",
        sage,
        [0.023, 0.027, 4.62],
        &joints,
    );
    // Roof-mounted units sit above the two cold rooms; concentric open guards reveal the fans.
    for (i, x) in [11.35, 18.45].into_iter().enumerate() {
        let label = format!("Condenser {}", i + 1);
        b.slab(
            &format!("{label} / plinth"),
            [x - 1.03, 11.21, x + 1.03, 15.59],
            5.26,
            0.20,
            dark,
        );
        b.slab(
            &format!("{label} / housing"),
            [x - 0.95, 11.30, x + 0.95, 15.5],
            6.13,
            0.87,
            panel,
        );
        for (j, y) in [12.37, 14.43].into_iter().enumerate() {
            let ring = |r: f64| {
                (0..32)
                    .map(|k| {
                        let t = f64::from(k) * std::f64::consts::TAU / 32.;
                        p(x + r * t.cos(), y + r * t.sin())
                    })
                    .collect::<Vec<_>>()
            };
            b.a.layer(
                &format!("{label} / fan well {}", j + 1),
                level,
                ring(0.77),
                vec![],
                dark,
                (6.16, 0.03),
            );
            for (k, r) in [0.25, 0.46, 0.70].into_iter().enumerate() {
                b.a.layer(
                    &format!("{label} / fan {} guard {}", j + 1, k + 1),
                    level,
                    ring(r),
                    vec![ring(r - 0.035)],
                    b.steel,
                    (6.22, 0.06),
                );
            }
        }
    }
    let mut boxes = Vec::new();
    let mut rims = Vec::new();
    for x in [8.65, 12.85, 16.05, 20.45] {
        for y in [10.3, 13.4, 16.5] {
            for z in [0., 0.85] {
                boxes.push([x, y, z]);
                rims.push([x, y, z + 0.76]);
            }
        }
    }
    b.parts(
        "Produce bins",
        "pine crate",
        b.timber,
        [1.52, 1.35, 0.76],
        &boxes,
    );
    b.parts(
        "Produce bins",
        "stacking lip",
        sage,
        [1.57, 1.40, 0.09],
        &rims,
    );
    table(&mut b, "Grading bench", 3.35, 12.1, 3.4, 1.05);
    table(&mut b, "Dispatch desk", 4.9, 2.25, 2.2, 0.8);
    b.a.rooms(
        level,
        &[
            ("01", "Marshalling", 14.25, 3.3),
            ("02", "Chill room A", 10.7, 14.15),
            ("03", "Chill room B", 18.2, 14.15),
            ("04", "Grading room", 3.55, 14.3),
            ("05", "Dispatch office", 4.6, 4.2),
            ("06", "Staff WC", 1.3, 5.35),
        ],
    )
}

pub(crate) fn rafter_row(a: &mut Assembly, level: Id) -> Result<()> {
    let mut b = Premises::new(
        a,
        level,
        ("Umber siding", 590., [133, 103, 79]),
        ("Honey Douglas fir", [181, 139, 89]),
        ("Blackened steel", [63, 68, 65]),
    );
    let zinc = b.a.material("Oxide red seam roof", 7100., [166, 87, 62]);
    let end = b.a.material("Fresh sawn ends", 520., [219, 183, 125]);
    let timber = b.timber;
    let dock = freight_type(&mut b, "Timber hall doors", timber, 3.8, 3.75);
    b.slab(
        "Timber depot slab",
        [-0.12, -0.12, 29.12, 13.12],
        0.,
        0.28,
        b.stone,
    );
    b.slab(
        "Covered sorting apron",
        [-0.3, -6.42, 29.3, -0.12],
        -0.025,
        0.23,
        b.stone,
    );
    b.wall(
        "Sorting frontage",
        [0., 0.],
        [29., 0.],
        4.85,
        b.shell,
        &[
            ("West stock doors", 1.35, dock),
            ("East stock doors", 16.6, dock),
            ("Order office door", 24.5, b.entry),
        ],
    );
    b.wall(
        "North frontage",
        [0., 13.],
        [29., 13.],
        4.85,
        b.shell,
        &[
            ("Stockroom exit", 2.4, b.staff),
            ("Saw shop light", 23.4, b.display),
        ],
    );
    b.wall(
        "Stock hall flank",
        [0., 0.],
        [0., 13.],
        4.85,
        b.shell,
        &[("Long-stock end doors", 5.45, dock)],
    );
    b.wall(
        "Workshop flank",
        [29., 0.],
        [29., 13.],
        4.85,
        b.shell,
        &[
            ("Office casement", 0.46, b.sash),
            ("Cutting shop yard doors", 7.45, dock),
        ],
    );
    b.wall(
        "Workshop divider",
        [21., 0.],
        [21., 13.],
        4.85,
        b.lining,
        &[
            ("Orders to stock", 1.75, b.staff),
            ("Timber transfer doors", 7.35, dock),
        ],
    );
    b.wall(
        "Office partition",
        [21., 5.4],
        [29., 5.4],
        4.35,
        b.lining,
        &[("Office to shop", 1.4, b.staff)],
    );
    b.wall(
        "WC return",
        [26.4, 2.6],
        [26.4, 5.4],
        3.,
        b.lining,
        &[("WC door", 0.65, b.staff)],
    );
    b.wall("WC front", [26.4, 2.6], [29., 2.6], 3., b.lining, &[]);
    b.washroom(27.15, 4.5);
    for (i, (y0, y1)) in [(-0.16, 6.50), (6.50, 13.16)].into_iter().enumerate() {
        hip(
            &mut b,
            &format!("Timber hall roof {}", i + 1),
            [-0.16, y0, 29.16, y1],
            5.0,
            2.25,
            zinc,
            false,
        );
    }
    for (i, x) in [2.4, 8.4, 14.4, 20.4, 26.4].into_iter().enumerate() {
        b.post(
            format!("Valley support {}", i + 1),
            [x, 6.5],
            [0.23, 0.23, 4.61],
            b.steel,
        );
    }
    b.parts(
        "Hall frame",
        "valley beam",
        timber,
        [28.86, 0.29, 0.24],
        &[[14.5, 6.5, 4.61]],
    );
    let shed = RoofPlane {
        level,
        origin: p(0., -5.65),
        elevation: 3.95,
        gradient: p(0., 0.16),
    };
    shed.panel(
        b.a,
        "Long-stock porch",
        zinc,
        [-0.22, -5.65, 29.22, -0.09],
        vec![],
        (0., 0.14),
    );
    let beam_bottom = shed.height(0., -5.15) - 0.14 - 0.25;
    b.parts(
        "Porch",
        "eaves beam",
        timber,
        [29.05, 0.24, 0.25],
        &[[14.5, -5.15, beam_bottom]],
    );
    for (i, x) in [0.52, 6.10, 11.70, 16.1, 21.1, 28.55]
        .into_iter()
        .enumerate()
    {
        rectangular_post(
            b.a,
            level,
            format!("Sorting porch post {}", i + 1),
            p(x, -5.15),
            [0.23, 0.23, beam_bottom + 0.025],
            -0.025,
            timber,
        );
    }
    let mut stock = Vec::new();
    let mut ends = Vec::new();
    let mut sleepers = Vec::new();
    for (x, y) in [(10.9, -2.5), (9.9, 3.3), (9.9, 9.25)] {
        for tier in 0..4 {
            let z = f64::from(tier) * 0.315;
            for sx in [x - 2.95, x, x + 2.95] {
                sleepers.push([sx, y, z]);
            }
            for j in 0..5 {
                let sy = y + (f64::from(j) - 2.) * 0.225;
                stock.push([x, sy, z + 0.10]);
                ends.push([x + 4.155, sy, z + 0.10]);
            }
        }
    }
    b.parts(
        "Timber packs",
        "cross sticker",
        b.steel,
        [0.16, 1.21, 0.10],
        &sleepers,
    );
    b.parts(
        "Timber packs",
        "sawn length",
        timber,
        [8.30, 0.195, 0.215],
        &stock,
    );
    b.parts(
        "Timber packs",
        "end grain",
        end,
        [0.01, 0.195, 0.215],
        &ends,
    );
    table(&mut b, "Cutting shop", 25.15, 9.25, 4.4, 1.);
    table(&mut b, "Order counter", 23.65, 3.8, 2.1, 0.76);
    b.a.rooms(
        level,
        &[
            ("01", "Stock hall", 11.6, 7.45),
            ("02", "Cutting shop", 24.4, 10.65),
            ("03", "Order office", 23.85, 2.65),
            ("04", "Staff WC", 27.6, 4.0),
        ],
    )
}
