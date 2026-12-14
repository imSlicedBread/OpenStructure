use super::*;

// Corners run counterclockwise. The ridge is parallel to the first eave.
// Each face has its own native roof plane, so the glazed face can be edited independently.
struct Hip {
    corners: [Point2; 4],
    ridge: [Point2; 2],
    eave: f64,
    rise: f64,
    thickness: f64,
}

fn between(a: Point2, b: Point2, t: f64) -> Point2 {
    p(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

impl Hip {
    fn build(&self, h: &mut House<'_>, name: &str, faces: [Id; 4], trim: Id, divisions: u32) {
        let [a, b, c, d] = self.corners;
        let [u, v] = self.ridge;
        for (i, outline) in [
            vec![a, b, v, u],
            vec![b, c, v],
            vec![c, d, u, v],
            vec![d, a, u],
        ]
        .into_iter()
        .enumerate()
        {
            let (start, end, peak) = (outline[0], outline[1], outline[2]);
            let length = start.distance(end);
            let normal = p((start.y - end.y) / length, (end.x - start.x) / length);
            let run = (peak.x - start.x) * normal.x + (peak.y - start.y) * normal.y;
            let plane = RoofPlane {
                level: h.level,
                origin: start,
                elevation: self.eave,
                gradient: p(normal.x * self.rise / run, normal.y * self.rise / run),
            };
            if outline.len() == 4 {
                // Trim follows the pitch from the eave to the ridge on both long faces.
                for j in 1..divisions {
                    let t = f64::from(j) / f64::from(divisions);
                    let half = 0.022 / length;
                    let strip = vec![
                        between(start, end, t - half),
                        between(start, end, t + half),
                        between(outline[3], peak, t + half),
                        between(outline[3], peak, t - half),
                    ];
                    plane.polygon(
                        h.a,
                        &format!("{name} / face {} bar {j}", i + 1),
                        trim,
                        strip,
                        vec![],
                        (0.035, 0.035),
                    );
                }
            }
            plane.polygon(
                h.a,
                &format!("{name} / face {}", i + 1),
                faces[i],
                outline,
                vec![],
                (0.0, self.thickness),
            );
        }
    }
}

pub(crate) fn loomlight(a: &mut Assembly, ground: Id) -> Result<()> {
    let mut h = House::new(
        a,
        ground,
        ("Ochre brick", [184, 128, 88], 1950.0),
        ("Waxed ash", [184, 146, 99]),
        ("Graphite joinery", [66, 75, 74]),
    );
    let zinc = h.a.material("Blue slate zinc", 7150.0, [104, 129, 139]);
    h.floor(
        "House floor",
        [-0.12, -0.12, 14.12, 8.12],
        h.stone,
        0.0,
        0.24,
    );
    h.wall(
        "Lane front",
        [0., 0.],
        [14., 0.],
        true,
        &[
            ("Studio delivery doors", 1.48, h.garden),
            ("House entrance", 5.75, h.entry),
            ("Dining picture", 9.10, h.picture),
        ],
    );
    h.wall(
        "Orchard wall",
        [0., 8.],
        [14., 8.],
        true,
        &[
            ("Studio north casement", 1.38, h.sash),
            ("Bath light", 6.04, h.high),
            ("Bedroom north casement", 10.18, h.sash),
        ],
    );
    h.wall(
        "Studio west wall",
        [0., 0.],
        [0., 8.],
        true,
        &[
            ("Loom casement", 2.04, h.sash),
            ("Dye table light", 5.13, h.sash),
        ],
    );
    h.wall(
        "East wall",
        [14., 0.],
        [14., 8.],
        true,
        &[
            ("Living garden doors", 1.22, h.garden),
            ("Bedroom side light", 5.64, h.sash),
        ],
    );
    h.wall(
        "Studio partition",
        [5.2, 0.],
        [5.2, 8.],
        false,
        &[("Studio house door", 1.17, h.door)],
    );
    h.wall(
        "Night partition",
        [5.2, 4.7],
        [14., 4.7],
        false,
        &[("Bath door", 1.25, h.door), ("Bedroom door", 3.25, h.door)],
    );
    h.wall("Bath partition", [7.85, 4.7], [7.85, 8.], false, &[]);
    h.rooms(&[
        ("01", "Weaving studio", 2.64, 3.82),
        ("02", "Living and kitchen", 9.20, 2.05),
        ("03", "Bathroom", 6.42, 6.32),
        ("04", "Bedroom", 10.6, 6.48),
    ])?;
    h.kitchen(11.80, 4.25);
    h.table(10.9, 1.74);
    h.sofa(7.42, 3.87, [7.52, 2.76]);
    h.bed("Orchard room", 11.65, 6.66, 1.60);
    h.bath(5.45, 6.83);
    h.basin(5.78, 5.21);
    let ash = h.oak;
    for x in [1.88, 3.76] {
        h.fit(
            &format!("Loom / trestle {x}"),
            "Loom trestle",
            [x, 2.38, 0.0],
            [0.14, 1.04, 0.76],
            ash,
        );
        h.post(
            &format!("Loom / castle upright {x}"),
            p(x, 2.47),
            0.76,
            0.80,
            0.08,
            ash,
        );
    }
    h.fit(
        "Loom / weaving bed",
        "Weaving bed",
        [2.82, 2.38, 0.76],
        [2.04, 1.08, 0.10],
        ash,
    );
    h.fit(
        "Loom / heddle beam",
        "Heddle beam",
        [2.82, 2.47, 1.56],
        [2.04, 0.10, 0.12],
        ash,
    );
    for i in 0..17 {
        h.fit(
            &format!("Loom / warp {}", i + 1),
            "Warp cord",
            [2.02 + f64::from(i) * 0.10, 2.47, 0.86],
            [0.014, 0.018, 0.70],
            h.cloth,
        );
    }
    h.fit(
        "Studio / cutting bench",
        "Cutting bench",
        [2.37, 6.42, 0.0],
        [2.86, 0.90, 0.88],
        ash,
    );
    for z in [0.16, 0.85, 1.55] {
        h.fit(
            &format!("Studio / yarn shelf {z}"),
            "Yarn shelf",
            [4.86, 5.85, z],
            [0.48, 3.12, 0.06],
            ash,
        );
    }
    for y in [4.34, 7.36] {
        h.fit(
            &format!("Studio / shelf end {y}"),
            "Shelf end",
            [4.86, y, 0.0],
            [0.48, 0.075, 1.65],
            ash,
        );
    }
    h.floor(
        "Lane apron",
        [0.50, -1.72, 7.29, -0.12],
        h.stone,
        -0.025,
        0.14,
    );
    h.floor(
        "Dining step",
        [14.12, 0.72, 15.50, 3.55],
        h.stone,
        -0.025,
        0.14,
    );
    let mut wells = Vec::new();
    let glass = h.glass;
    for (i, y) in [0.55, 4.22].into_iter().enumerate() {
        wells.push(rectangle(0.55, y + 0.10, 4.66, y + 3.04));
        let far_y = y + 3_140.0 / 1_000.0;
        let corners = [p(0.45, y), p(4.76, y), p(4.76, far_y), p(0.45, far_y)];
        Hip {
            corners,
            ridge: [p(1.03, y + 2.42), p(4.18, y + 2.42)],
            eave: 3.02,
            rise: 1.06,
            thickness: 0.11,
        }
        .build(
            &mut h,
            &format!("Northlight {}", i + 1),
            [zinc, zinc, glass, zinc],
            zinc,
            6,
        );
    }
    h.flat(
        "Roof around studio lights",
        rectangle(-0.20, -0.23, 14.2, 8.20),
        wells,
        3.00,
        0.20,
        zinc,
    );
    Ok(())
}

pub(crate) fn corbel_garden(a: &mut Assembly, ground: Id) -> Result<()> {
    let mut h = House::new(
        a,
        ground,
        ("Lime render", [229, 217, 188], 1850.0),
        ("Smoked oak", [166, 115, 72]),
        ("Dark bronze", [92, 77, 61]),
    );
    let brick = h.a.material("Garden brick", 1980.0, [178, 96, 70]);
    let roof = h.a.material("Sage mineral roof", 1700.0, [145, 155, 131]);
    let outline = |d: f64| {
        vec![
            p(-d, -d),
            p(8. + d, -d),
            p(8. + d, 2.85 - d),
            p(15. + d, 2.85 - d),
            p(15. + d, 9.6 + d),
            p(-d, 9.6 + d),
        ]
    };
    h.a.layer(
        "House floor",
        ground,
        outline(0.12),
        vec![],
        h.stone,
        (0.0, 0.24),
    );
    h.wall(
        "Sleeping wing front",
        [0., 0.],
        [8., 0.],
        true,
        &[
            ("West bedroom casement", 1.18, h.sash),
            ("East bedroom casement", 5.12, h.sash),
        ],
    );
    h.wall(
        "Loggia return",
        [8., 0.],
        [8., 2.85],
        true,
        &[("Garden side casement", 1.16, h.narrow)],
    );
    h.wall(
        "Loggia wall",
        [8., 2.85],
        [15., 2.85],
        true,
        &[
            ("Front door", 0.67, h.entry),
            ("Dining garden doors", 3.37, h.garden),
        ],
    );
    h.wall(
        "Family room flank",
        [15., 2.85],
        [15., 9.6],
        true,
        &[
            ("Living garden window", 1.05, h.picture),
            ("Kitchen casement", 4.76, h.sash),
        ],
    );
    h.wall(
        "North wall",
        [0., 9.6],
        [15., 9.6],
        true,
        &[
            ("Main bedroom casement", 1.25, h.sash),
            ("Bath light", 5.52, h.high),
            ("Kitchen north light", 10.58, h.sash),
        ],
    );
    h.wall(
        "West wall",
        [0., 0.],
        [0., 9.6],
        true,
        &[
            ("Passage light", 3.99, h.narrow),
            ("Main side casement", 7.32, h.sash),
        ],
    );
    h.wall("Children's partition", [4., 0.], [4., 3.75], false, &[]);
    h.wall(
        "Children's room doors",
        [0., 3.75],
        [8., 3.75],
        false,
        &[
            ("West bedroom door", 2.85, h.door),
            ("East bedroom door", 4.30, h.door),
        ],
    );
    h.wall("South wing return", [8., 2.85], [8., 3.75], false, &[]);
    h.wall(
        "North room doors",
        [0., 5.2],
        [8., 5.2],
        false,
        &[
            ("Main bedroom door", 3.54, h.door),
            ("Bathroom door", 5.37, h.door),
        ],
    );
    h.wall("Bath west", [4.8, 5.2], [4.8, 9.6], false, &[]);
    h.wall("Bath east", [8., 5.2], [8., 9.6], false, &[]);
    h.divide([8., 3.75], [8., 5.2]);
    h.divide([8., 7.08], [15., 7.08]);
    h.rooms(&[
        ("01", "Family room", 11.4, 5.13),
        ("02", "Kitchen and dining", 11.1, 8.15),
        ("03", "Passage", 4.87, 4.45),
        ("04", "West bedroom", 2.0, 1.97),
        ("05", "East bedroom", 6.06, 2.09),
        ("06", "Main bedroom", 2.29, 7.53),
        ("07", "Bathroom", 6.57, 7.28),
    ])?;
    h.bed("West room", 1.46, 2.47, 1.12);
    h.bed("East room", 6.54, 2.46, 1.12);
    h.bed("Main room", 2.07, 8.18, 1.64);
    h.bath(5.04, 8.45);
    h.basin(7.55, 6.02);
    h.kitchen(11.10, 9.08);
    h.table(13.35, 7.55);
    h.sofa(10.08, 6.53, [10.15, 5.37]);
    h.flat(
        "L-shaped main roof",
        outline(0.23),
        vec![],
        3.02,
        0.22,
        roof,
    );
    h.floor(
        "Brick loggia paving",
        [8.12, -0.39, 15.24, 2.73],
        brick,
        -0.02,
        0.14,
    );
    h.floor(
        "Garden approach",
        [8.27, -1.62, 10.18, -0.39],
        h.stone,
        -0.04,
        0.13,
    );
    for (i, x) in [8.71, 10.66, 12.61, 14.56].into_iter().enumerate() {
        let name = format!("Garden pier {}", i + 1);
        rectangular_post(
            h.a,
            ground,
            name.clone(),
            p(x, 0.30),
            [0.36, 0.44, 1.68],
            -0.02,
            brick,
        );
        for (j, w) in [0.54, 0.74, 0.94, 1.16].into_iter().enumerate() {
            rectangular_post(
                h.a,
                ground,
                format!("{name} / course {}", j + 1),
                p(x, 0.30),
                [w, 0.46, 0.16],
                1.66 + j as f64 * 0.16,
                brick,
            );
        }
    }
    h.fit(
        "Garden arcade / lintel",
        "Arcade lintel",
        [11.635, 0.30, 2.30],
        [7.03, 0.46, 0.22],
        brick,
    );
    h.fit(
        "Loggia / ledger",
        "Roof ledger",
        [11.59, 2.60, 2.38],
        [6.96, 0.20, 0.14],
        h.oak,
    );
    for i in 0..13 {
        h.fit(
            &format!("Loggia / joist {}", i + 1),
            "Loggia joist",
            [8.22 + f64::from(i) * 0.55, 1.43, 2.52],
            [0.085, 2.83, 0.14],
            h.oak,
        );
    }
    h.flat(
        "Loggia roof",
        rectangle(8.12, -0.11, 15.19, 2.81),
        vec![],
        2.76,
        0.10,
        roof,
    );
    h.fit(
        "Loggia / bench",
        "Garden bench",
        [14.37, 1.52, 0.38],
        [0.45, 1.59, 0.075],
        h.oak,
    );
    for y in [0.87, 2.17] {
        h.fit(
            &format!("Bench foot {y}"),
            "Garden bench foot",
            [14.37, y, -0.02],
            [0.38, 0.14, 0.40],
            brick,
        );
    }
    Ok(())
}

pub(crate) fn copper_kite(a: &mut Assembly, ground: Id, building: Id) -> Result<()> {
    let mut h = House::new(
        a,
        ground,
        ("Carbon-stained timber", [84, 82, 72], 560.0),
        ("Honey larch", [182, 134, 82]),
        ("Patinated steel", [74, 84, 80]),
    );
    let pale = h.a.material("Warm lime plaster", 1850.0, [229, 217, 188]);
    let copper = h.a.material("Weathered copper", 8940.0, [103, 149, 134]);
    let rib = h.a.material("Folded copper seams", 8940.0, [83, 124, 111]);
    let upper = h.level("Upper floor", building, 3.04);
    h.floor(
        "Ground floor",
        [-0.12, -0.12, 7.32, 8.92],
        h.stone,
        0.0,
        0.24,
    );
    h.wall(
        "Entrance front",
        [0., 0.],
        [7.2, 0.],
        true,
        &[
            ("Living picture", 0.91, h.picture),
            ("Entrance", 4.94, h.entry),
        ],
    );
    h.wall(
        "Kitchen front",
        [0., 8.8],
        [7.2, 8.8],
        true,
        &[
            ("Utility light", 0.83, h.high),
            ("Kitchen light", 3.44, h.sash),
        ],
    );
    h.wall(
        "Living west wall",
        [0., 0.],
        [0., 8.8],
        true,
        &[("Dining garden doors", 2.85, h.garden)],
    );
    h.wall(
        "Ground stair wall",
        [7.2, 0.],
        [7.2, 8.8],
        true,
        &[
            ("Foot of stair light", 2.01, h.narrow),
            ("Stair side light", 4.80, h.narrow),
        ],
    );
    h.wall(
        "Utility east",
        [2.65, 5.65],
        [2.65, 8.8],
        false,
        &[("Utility door", 0.52, h.door)],
    );
    h.wall("Utility south", [0., 5.65], [2.65, 5.65], false, &[]);
    h.rooms(&[
        ("01", "Living and kitchen", 3.70, 3.88),
        ("02", "Utility room", 1.31, 7.12),
    ])?;
    h.sofa(1.80, 1.17, [1.94, 2.18]);
    h.table(2.23, 4.14);
    h.kitchen(4.95, 8.29);
    h.fit(
        "Utility / wash counter",
        "Wash counter",
        [1.28, 8.24, 0.0],
        [2.07, 0.65, 0.9],
        h.oak,
    );
    h.floor(
        "Entrance terrace",
        [-0.12, -1.80, 7.32, -0.12],
        h.stone,
        -0.02,
        0.15,
    );
    for x in [0.29, 6.92] {
        h.post(
            &format!("Porch column {x}"),
            p(x, -1.13),
            -0.02,
            2.82,
            0.14,
            h.metal,
        );
    }
    h.fit(
        "Porch / seat",
        "Porch seat",
        [2.03, -0.48, 0.40],
        [2.40, 0.49, 0.06],
        h.oak,
    );
    for x in [1.06, 3.00] {
        h.fit(
            &format!("Porch / foot {x}"),
            "Seat foot",
            [x, -0.48, -0.02],
            [0.10, 0.41, 0.42],
            h.metal,
        );
    }
    h.stair(
        "Gallery stair",
        (ground, upper),
        p(5.96, 2.53),
        p(5.96, 7.10),
        1.12,
        17,
    );
    h.level = upper;
    h.shell = pale;
    h.a.layer(
        "Upper floor and porch soffit",
        upper,
        rectangle(-0.12, -1.47, 7.32, 8.92),
        vec![rectangle(5.30, 2.49, 6.62, 7.10)],
        h.oak,
        (0.0, 0.24),
    );
    h.wall(
        "Bedroom bay front",
        [0., -1.35],
        [7.2, -1.35],
        true,
        &[
            ("West bay casement", 0.85, h.sash),
            ("East bay casement", 4.78, h.sash),
        ],
    );
    h.wall(
        "Upper north front",
        [0., 8.8],
        [7.2, 8.8],
        true,
        &[
            ("Bathroom light", 0.98, h.high),
            ("Landing picture", 4.05, h.picture),
        ],
    );
    h.wall(
        "Study flank",
        [0., -1.35],
        [0., 8.8],
        true,
        &[
            ("Bedroom side light", 0.38, h.narrow),
            ("Study casement", 4.22, h.sash),
        ],
    );
    h.wall(
        "Upper stair flank",
        [7.2, -1.35],
        [7.2, 8.8],
        true,
        &[("Upper stair casement", 5.99, h.sash)],
    );
    h.wall(
        "Bedroom partition",
        [0., 2.18],
        [7.2, 2.18],
        false,
        &[("Bedroom door", 3.86, h.door)],
    );
    h.wall(
        "Bath east",
        [2.75, 5.30],
        [2.75, 8.8],
        false,
        &[("Bath door", 0.64, h.door)],
    );
    h.wall("Bath south", [0., 5.30], [2.75, 5.30], false, &[]);
    h.rooms(&[
        ("11", "Bedroom", 3.08, 0.41),
        ("12", "Study landing", 3.91, 4.29),
        ("13", "Bathroom", 1.52, 7.42),
    ])?;
    h.bed("Bay room", 1.81, 0.89, 1.64);
    h.bath(0.24, 7.62);
    h.basin(0.62, 5.80);
    h.fit(
        "Study / writing top",
        "Writing top",
        [0.58, 3.78, 0.73],
        [0.83, 2.47, 0.07],
        h.oak,
    );
    for y in [2.66, 4.90] {
        h.fit(
            &format!("Study / writing end {y}"),
            "Desk end",
            [0.58, y, 0.0],
            [0.75, 0.07, 0.73],
            h.oak,
        );
    }
    let guard = FramedGlass::new(h.a, h.glass, h.metal);
    for (i, ends) in [
        [p(5.27, 2.45), p(5.27, 7.10)],
        [p(6.65, 2.45), p(6.65, 7.10)],
        [p(5.27, 2.45), p(6.65, 2.45)],
    ]
    .into_iter()
    .enumerate()
    {
        guard.screen(
            h.a,
            upper,
            format!("Gallery guard {}", i + 1),
            ends,
            0.0,
            1.05,
        )?;
    }
    h.flat(
        "Copper roof soffit",
        rectangle(-0.35, -1.72, 7.55, 9.16),
        vec![],
        2.91,
        0.13,
        h.oak,
    );
    Hip {
        corners: [
            p(7.55, -1.72),
            p(7.55, 9.16),
            p(-0.35, 9.16),
            p(-0.35, -1.72),
        ],
        ridge: [p(3.02, 1.96), p(3.02, 5.86)],
        eave: 3.04,
        rise: 1.83,
        thickness: 0.13,
    }
    .build(&mut h, "Copper hip", [copper; 4], rib, 15);
    Ok(())
}
